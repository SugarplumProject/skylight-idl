//! What a type is on the wire, and how large.

use std::borrow::Cow;
use std::collections::BTreeMap;

use indexmap::IndexMap;

use super::{Misfit, limited, limited_integer, padded};
use crate::ast::{Field, FieldType, Name, Shape, Type, TypeName, Wire, WireItem};
use crate::definitions::Document;
use crate::words::{GenericType, NumberType, PlainType, TypeKind};

/// The type of one item, without its place in a file. As a text it is how it is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemType<'a> {
    /// A number.
    Number(NumberType),
    /// `Bool<…>`: a yes or no, with the number that has it.
    Bool(NumberType),
    /// `str` or `bytes`.
    Plain(PlainType),
    /// A type with a definition.
    Named(&'a str),
    /// A type with a definition and its argument.
    With(&'a str, Box<Self>),
}

impl<'a> ItemType<'a> {
    /// The one that is written in a file. The parameter of a struct is a name like any other.
    #[must_use]
    pub fn of(ty: &'a TypeName) -> Self {
        match ty {
            TypeName::Number(number) => Self::Number(*number),
            TypeName::Bool(number) => Self::Bool(*number),
            TypeName::Plain(plain) => Self::Plain(*plain),
            TypeName::Named(name) => Self::Named(&name.value),
            TypeName::With(name, argument) => {
                Self::With(&name.value, Box::new(Self::of(&argument.ty)))
            }
        }
    }

    /// The name of the type if it has a definition, without its argument.
    #[must_use]
    pub const fn name(&self) -> Option<&'a str> {
        match self {
            Self::Named(name) | Self::With(name, _) => Some(name),
            Self::Number(_) | Self::Bool(_) | Self::Plain(_) => None,
        }
    }

    /// The same with an argument in place of the parameter of a struct, also inside of its own argument.
    #[must_use]
    pub fn replace(self, parameter: &str, argument: &Self) -> Self {
        match self {
            Self::Named(name) if name == parameter => argument.clone(),
            Self::With(name, inner) => {
                Self::With(name, Box::new(inner.replace(parameter, argument)))
            }
            other => other,
        }
    }
}

impl std::fmt::Display for ItemType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Number(number) => number.fmt(f),
            Self::Bool(number) => write!(f, "{}<{number}>", GenericType::Bool),
            Self::Plain(plain) => plain.fmt(f),
            Self::Named(name) => f.write_str(name),
            Self::With(name, argument) => write!(f, "{name}<{argument}>"),
        }
    }
}

/// What a field has: items of one type.
#[derive(Clone, Debug, PartialEq, Eq)]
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
        let element = shape.element();
        Ok(Some(Self {
            ty: ItemType::of(&element.name),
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
    /// What it has. If its type is the parameter of the struct, this is the argument.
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

impl Laid<'_> {
    fn numbers(number: NumberType, times: u64) -> Result<Self, Misfit> {
        Ok(Laid {
            members: Members::Numbers(number, times),
            size: limited(number_size(number).checked_mul(times))?,
            only: Some(number),
        })
    }
}

/// All types with a definition.
#[derive(Clone, Debug)]
pub struct Types<'a> {
    all: &'a IndexMap<String, Document<Type>>,
    /// The types by their names. `None` is one that has a size only with an argument.
    laid: BTreeMap<&'a str, Result<Option<Laid<'a>>, Misfit>>,
}

/// How many structs one type can have in it, each as often as it is there. More would take too long, because one with an argument is
/// worked out each time.
const MOST_STRUCTS: u32 = 4096;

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
        let types = document.content.fields().filter_map(Field::type_name);
        for inner in types.flat_map(TypeName::levels).filter_map(TypeName::name) {
            self.lay_out(&inner.value);
        }
        let laid = self.laid_out(name, &document.content);
        self.laid.insert(name, laid);
    }

    fn laid_out(&self, name: &str, definition: &'a Type) -> Result<Option<Laid<'a>>, Misfit> {
        match (&definition.wire, definition.kind) {
            (_, TypeKind::Blob) => {
                let message = format!("`{name}` is a `{}`, whose size varies", TypeKind::Blob);
                Err(Misfit(message))
            }
            (_, TypeKind::Unit) => Ok(None),
            (None, _) => match &definition.parameter {
                None => self
                    .fields(definition, None, &mut { MOST_STRUCTS })
                    .map(Some),
                Some(parameter) => {
                    // The smallest argument finds what is wrong with every other one too.
                    let smallest = ItemType::Number(NumberType::U8);
                    let left = &mut { MOST_STRUCTS };
                    self.fields(definition, Some((parameter, &smallest)), left)?;
                    Ok(None)
                }
            },
            (Some(Wire::One(WireItem::Number(number))), _) => Laid::numbers(*number, 1).map(Some),
            (Some(Wire::Times(WireItem::Number(number), times)), _) => {
                Laid::numbers(*number, limited_integer(times)?).map(Some)
            }
            (Some(Wire::One(item) | Wire::Times(item, _) | Wire::List(item)), _) => {
                let message = format!(
                    "`{name}` is `{}` on the wire, and only a number or `[…; n]` has a size",
                    item.word()
                );
                Err(Misfit(message))
            }
        }
    }

    /// A struct, with the argument in place of its parameter. `left` is how many more there can be.
    fn fields(
        &self,
        definition: &'a Type,
        argument: Option<(&Name, &ItemType<'a>)>,
        left: &mut u32,
    ) -> Result<Laid<'a>, Misfit> {
        let name = &definition.name.value;
        let too_many = || Misfit(format!("this has more than {MOST_STRUCTS} structs in it"));
        *left = left.checked_sub(1).ok_or_else(too_many)?;
        let mut at = 0;
        let mut fields = Vec::new();
        let mut numbers = Vec::new();
        for field in definition.fields() {
            let items = field.ty.as_ref().map(Items::of).transpose()?.flatten();
            let mut items = items.ok_or_else(|| Misfit(format!("`{name}` has no size")))?;
            if let Some((parameter, argument)) = argument {
                items.ty = items.ty.replace(&parameter.value, argument);
            }
            let one = self.laid_with(&items.ty, left)?;
            let size = limited(one.size.checked_mul(items.times))?;
            numbers.push(one.only);
            fields.push(StructField { field, items, at });
            at = limited(Some(at + padded(size)))?;
        }
        let first = numbers.first().copied().flatten();
        Ok(Laid {
            members: Members::Fields(fields),
            size: at,
            only: first.filter(|first| numbers.iter().all(|number| *number == Some(*first))),
        })
    }

    /// The definition of a type, whatever its argument is.
    #[must_use]
    pub fn definition(&self, ty: &ItemType<'_>) -> Option<&'a Type> {
        Some(&self.all.get(ty.name()?)?.content)
    }

    /// Whether numbers of this type are shown in hexadecimal, if its definition says it.
    pub(crate) fn is_hex(&self, ty: &ItemType<'_>) -> Option<bool> {
        self.definition(ty)?.front.attributes.hex()
    }

    /// Whether these are bytes that a message does not explain, such as a property list.
    #[must_use]
    pub fn is_bytes(&self, ty: &ItemType<'_>) -> bool {
        *ty == ItemType::Plain(PlainType::Bytes)
            || self
                .definition(ty)
                .is_some_and(|definition| definition.kind == TypeKind::Blob)
    }

    /// One item.
    fn laid(&self, ty: &ItemType<'a>) -> Result<Cow<'_, Laid<'a>>, Misfit> {
        self.laid_with(ty, &mut { MOST_STRUCTS })
    }

    /// One item with at most `left` structs in it. A type with an argument is worked out each time.
    fn laid_with(&self, ty: &ItemType<'a>, left: &mut u32) -> Result<Cow<'_, Laid<'a>>, Misfit> {
        let name = match ty {
            ItemType::Number(number) | ItemType::Bool(number) => {
                return Laid::numbers(*number, 1).map(Cow::Owned);
            }
            ItemType::Plain(plain) => {
                return Err(Misfit(format!("the size of `{plain}` varies")));
            }
            ItemType::Named(name) | ItemType::With(name, _) => *name,
        };
        let laid = match self.laid.get(name) {
            Some(Ok(laid)) => laid,
            Some(Err(error)) => return Err(error.clone()),
            None => return Err(Misfit(format!("no type `{name}`"))),
        };
        let ItemType::With(_, argument) = ty else {
            let laid = laid.as_ref().map(Cow::Borrowed);
            return laid.ok_or_else(|| Misfit(format!("`{name}` needs a `<…>` behind it")));
        };
        let definition = self.definition(ty);
        let definition = definition.ok_or_else(|| Misfit(format!("no type `{name}`")))?;
        let laid = match (definition.kind, &definition.wire, &definition.parameter) {
            (TypeKind::Struct, _, Some(parameter)) => {
                self.fields(definition, Some((parameter, argument)), left)?
            }
            (TypeKind::Struct, _, None) => {
                return Err(Misfit(format!("`{name}` has no parameter")));
            }
            (TypeKind::Unit, ..) | (_, Some(Wire::One(WireItem::Number(_))), _) => {
                let ItemType::Number(number) = **argument else {
                    return Err(Misfit(format!("the argument of `{name}` is a number")));
                };
                Laid::numbers(number, 1)?
            }
            _ => return Err(Misfit(format!("`{name}` is not one number"))),
        };
        Ok(Cow::Owned(laid))
    }

    /// What one item is made of. With an argument, the fields of a struct have it in place of the parameter.
    ///
    /// # Errors
    ///
    /// If the type has no definition, or its size is not known.
    pub fn members(&self, ty: &ItemType<'a>) -> Result<Members<'a>, Misfit> {
        self.laid(ty).map(|laid| laid.into_owned().members)
    }

    /// How many bytes one item has, without padding behind it.
    ///
    /// # Errors
    ///
    /// As for [`members`](Self::members).
    pub fn item_size(&self, ty: &ItemType<'a>) -> Result<u64, Misfit> {
        self.laid(ty).map(|laid| laid.size)
    }

    /// How many bytes all items in a row have, without padding behind them. For a list it is one item.
    ///
    /// # Errors
    ///
    /// As for [`members`](Self::members), or if it is too much.
    pub fn size(&self, items: &Items<'a>) -> Result<u64, Misfit> {
        limited(self.item_size(&items.ty)?.checked_mul(items.times))
    }

    /// A field of a struct that a field is, by its name. `None` if it is no single struct, or has no such field.
    #[must_use]
    pub fn field_of(&self, items: &Items<'a>, name: &str) -> Option<Items<'a>> {
        if items.is_list || items.times != 1 {
            return None;
        }
        let Members::Fields(fields) = self.members(&items.ty).ok()? else {
            return None;
        };
        let is_named = |field: &Field| field.name.as_ref().is_some_and(|own| own.value == name);
        let field = fields.into_iter().find(|each| is_named(each.field))?;
        Some(field.items)
    }

    /// A type as numbers, for a reader.
    ///
    /// # Errors
    ///
    /// As for [`members`](Self::members).
    pub fn on_wire(&self, ty: &ItemType<'a>) -> Result<OnWire, Misfit> {
        let laid = self.laid(ty)?;
        Ok(match (&laid.members, laid.only) {
            (Members::Numbers(number, 1), _) => OnWire::One(*number),
            (Members::Numbers(number, count), _) => OnWire::Several(*number, *count),
            (Members::Fields(_), Some(number)) => {
                OnWire::Several(number, laid.size / number_size(number))
            }
            (Members::Fields(_), None) => OnWire::Bytes(laid.size),
        })
    }
}
