//! What a type is on the wire, and how large.

use std::collections::BTreeMap;

use indexmap::IndexMap;

use super::{Misfit, limited, limited_integer, padded};
use crate::ast::{Field, FieldType, Shape, Type, TypeName, Wire, WireItem};
use crate::definitions::Document;
use crate::words::{NumberType, PlainType, TypeKind, Word};

/// The type of one item, without its place in a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemType<'a> {
    /// A number.
    Number(NumberType),
    /// `str` or `bytes`.
    Plain(PlainType),
    /// A type with a definition.
    Named(&'a str),
}

impl<'a> ItemType<'a> {
    /// How it is written.
    #[must_use]
    pub fn word(self) -> &'a str {
        match self {
            Self::Number(number) => number.word(),
            Self::Plain(plain) => plain.word(),
            Self::Named(name) => name,
        }
    }
}

/// What a field has: items of one type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Items<'a> {
    /// The type of each.
    pub ty: ItemType<'a>,
    /// How many are in a row. A list has 1.
    pub times: u64,
    /// Whether there are as many as another field says.
    pub is_list: bool,
    /// Whether they are big-endian.
    pub big_endian: bool,
}

impl<'a> Items<'a> {
    /// One number, as the message itself has it.
    #[must_use]
    pub const fn one(number: NumberType) -> Self {
        Self {
            ty: ItemType::Number(number),
            times: 1,
            is_list: false,
            big_endian: false,
        }
    }

    /// Those of a field, or `None` for a port and for another layout.
    ///
    /// # Errors
    ///
    /// If there are too many.
    pub fn of(ty: &'a FieldType) -> Result<Option<Self>, Misfit> {
        let shape = match ty {
            FieldType::Inline(shape) | FieldType::Memory(shape) => shape,
            // These are always the same number (T2).
            FieldType::SizeOf(_) | FieldType::CountOf(_) => {
                return Ok(Some(Self::one(NumberType::U32)));
            }
            FieldType::Port { .. } | FieldType::Layout(_) => return Ok(None),
        };
        let (Shape::One(element) | Shape::Times(element, _) | Shape::List(element)) = shape;
        let ty = match &element.name {
            TypeName::Number(number) => ItemType::Number(*number),
            TypeName::Plain(plain) => ItemType::Plain(*plain),
            TypeName::Named(name) => ItemType::Named(&name.value),
        };
        Ok(Some(Self {
            ty,
            times: match shape {
                Shape::Times(_, times) => limited_integer(times)?,
                Shape::One(_) | Shape::List(_) => 1,
            },
            is_list: matches!(shape, Shape::List(_)),
            big_endian: element.big_endian,
        }))
    }
}

/// A field of a struct with its place.
#[derive(Clone, Debug)]
pub struct StructField<'a> {
    /// The field.
    pub field: &'a Field,
    /// What it has.
    pub items: Items<'a>,
    /// Its offset in the struct.
    pub at: u64,
}

/// What a type is made of.
#[derive(Clone, Debug)]
pub enum Members<'a> {
    /// So many numbers of one kind.
    Numbers(NumberType, u64),
    /// The fields of a struct. Each starts at a multiple of 4.
    Fields(Vec<StructField<'a>>),
}

/// What an item is on the wire, for a reader. As a text it is `u32`, `f64[4]` or `12 bytes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnWire {
    /// One number.
    One(NumberType),
    /// So many numbers of one kind.
    Several(NumberType, u64),
    /// A struct of this size with several kinds of numbers.
    Bytes(u64),
}

impl std::fmt::Display for OnWire {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::One(number) => number.fmt(f),
            Self::Several(number, count) => write!(f, "{number}[{count}]"),
            Self::Bytes(size) => write!(f, "{size} bytes"),
        }
    }
}

#[derive(Clone, Debug)]
struct Laid<'a> {
    members: Members<'a>,
    size: u64,
    /// The kind of all its numbers, if it has only one.
    only: Option<NumberType>,
}

/// All types with a definition.
#[derive(Clone, Debug)]
pub struct Types<'a> {
    all: &'a IndexMap<String, Document<Type>>,
    laid: BTreeMap<&'a str, Result<Laid<'a>, Misfit>>,
}

/// How many bytes a number has.
#[must_use]
pub const fn number_size(number: NumberType) -> u64 {
    match number {
        NumberType::U8 => 1,
        NumberType::U16 => 2,
        NumberType::U32 | NumberType::I32 | NumberType::F32 => 4,
        NumberType::U64 | NumberType::I64 | NumberType::F64 => 8,
    }
}

impl<'a> Types<'a> {
    pub(super) fn new(all: &'a IndexMap<String, Document<Type>>) -> Self {
        let mut types = Self {
            all,
            laid: BTreeMap::new(),
        };
        for name in all.keys() {
            types.lay_out(name);
        }
        types
    }

    /// Works out a type after those that it is made of.
    fn lay_out(&mut self, name: &'a str) {
        let Some(document) = self.all.get(name) else {
            return;
        };
        if self.laid.contains_key(name) {
            return;
        }
        // Who asks for it before it is done is a part of it.
        let inside_itself = Misfit(format!("`{name}` is a part of itself"));
        self.laid.insert(name, Err(inside_itself));
        for inner in document.content.fields().filter_map(Field::named_type) {
            self.lay_out(&inner.value);
        }
        let laid = self.laid_out(name, &document.content);
        self.laid.insert(name, laid);
    }

    fn laid_out(&self, name: &str, definition: &'a Type) -> Result<Laid<'a>, Misfit> {
        let (number, times) = match (&definition.wire, definition.kind) {
            (_, TypeKind::Blob) => {
                let message = format!("`{name}` is a `{}`, whose size varies", TypeKind::Blob);
                return Err(Misfit(message));
            }
            (None, _) => {
                let mut at = 0;
                let mut fields = Vec::new();
                let mut numbers = Vec::new();
                for field in definition.fields() {
                    let items = field.ty.as_ref().map(Items::of).transpose()?.flatten();
                    let items = items.ok_or_else(|| Misfit(format!("`{name}` has no size")))?;
                    fields.push(StructField { field, items, at });
                    numbers.push(self.only_number(items.ty));
                    let size = padded(self.size(items)?);
                    at = limited(Some(at + size))?;
                }
                return Ok(Laid {
                    members: Members::Fields(fields),
                    size: at,
                    only: numbers
                        .first()
                        .copied()
                        .flatten()
                        .filter(|first| numbers.iter().all(|number| *number == Some(*first))),
                });
            }
            (Some(Wire::One(WireItem::Number(number))), _) => (*number, 1),
            (Some(Wire::Times(WireItem::Number(number), times)), _) => {
                (*number, limited_integer(times)?)
            }
            (Some(Wire::One(item) | Wire::Times(item, _) | Wire::List(item)), _) => {
                let message = format!(
                    "`{name}` is `{}` on the wire, and only a number or `[…; n]` has a size",
                    item.word()
                );
                return Err(Misfit(message));
            }
        };
        Ok(Laid {
            members: Members::Numbers(number, times),
            size: limited(Some(number_size(number) * times))?,
            only: Some(number),
        })
    }

    /// The definition of a type.
    #[must_use]
    pub fn definition(&self, ty: ItemType<'_>) -> Option<&'a Type> {
        match ty {
            ItemType::Named(name) => Some(&self.all.get(name)?.content),
            ItemType::Number(_) | ItemType::Plain(_) => None,
        }
    }

    /// Whether these are bytes that a message does not explain, such as a property list.
    #[must_use]
    pub fn is_bytes(&self, ty: ItemType<'_>) -> bool {
        ty == ItemType::Plain(PlainType::Bytes)
            || self
                .definition(ty)
                .is_some_and(|definition| definition.kind == TypeKind::Blob)
    }

    fn laid(&self, name: &str) -> Result<&Laid<'a>, Misfit> {
        match self.laid.get(name) {
            Some(Ok(laid)) => Ok(laid),
            Some(Err(error)) => Err(error.clone()),
            None => Err(Misfit(format!("no type `{name}`"))),
        }
    }

    /// What one item is made of.
    ///
    /// # Errors
    ///
    /// If the type has no definition, or its size is not known.
    pub fn members(&self, ty: ItemType<'_>) -> Result<Members<'a>, Misfit> {
        match ty {
            ItemType::Number(number) => Ok(Members::Numbers(number, 1)),
            ItemType::Plain(plain) => Err(Misfit(format!("the size of `{plain}` varies"))),
            ItemType::Named(name) => Ok(self.laid(name)?.members.clone()),
        }
    }

    /// How many bytes one item has, without padding behind it.
    ///
    /// # Errors
    ///
    /// As for [`members`](Self::members).
    pub fn item_size(&self, ty: ItemType<'_>) -> Result<u64, Misfit> {
        match ty {
            ItemType::Number(number) => Ok(number_size(number)),
            ItemType::Plain(plain) => Err(Misfit(format!("the size of `{plain}` varies"))),
            ItemType::Named(name) => Ok(self.laid(name)?.size),
        }
    }

    /// How many bytes all items in a row have, without padding behind them. For a list it is one item.
    ///
    /// # Errors
    ///
    /// As for [`members`](Self::members), or if it is too much.
    pub fn size(&self, items: Items<'_>) -> Result<u64, Misfit> {
        limited(self.item_size(items.ty)?.checked_mul(items.times))
    }

    /// The one kind of number that an item is made of.
    fn only_number(&self, ty: ItemType<'_>) -> Option<NumberType> {
        match ty {
            ItemType::Number(number) => Some(number),
            ItemType::Plain(_) => None,
            ItemType::Named(name) => self.laid(name).ok()?.only,
        }
    }

    /// A type as numbers, for a reader.
    ///
    /// # Errors
    ///
    /// As for [`members`](Self::members).
    pub fn on_wire(&self, ty: ItemType<'_>) -> Result<OnWire, Misfit> {
        Ok(match self.members(ty)? {
            Members::Numbers(number, 1) => OnWire::One(number),
            Members::Numbers(number, count) => OnWire::Several(number, count),
            Members::Fields(_) => {
                let size = self.item_size(ty)?;
                match self.only_number(ty) {
                    Some(number) => OnWire::Several(number, size / number_size(number)),
                    None => OnWire::Bytes(size),
                }
            }
        })
    }
}
