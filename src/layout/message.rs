//! The layout of a request and of a reply.

use std::collections::BTreeMap;

use super::{ItemType, Items, Layouts, Misfit, limited, limited_integer, padded};
use crate::ast::{Answer, Field, FieldType, List, Routine};
use crate::definitions::Way;
use crate::diagnostic::Diagnostic;
use crate::words::{AttributeWord, GenericType, NumberType, PlainType, TypeKind};

/// What a part of a message is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The header, which every message has.
    Header,
    /// The number of descriptors.
    DescriptorCount,
    /// The descriptor of out-of-line memory.
    Memory,
    /// The descriptor of a port.
    Port,
    /// How the sender writes numbers.
    Ndr,
    /// The status of a reply.
    Status,
    /// A field of a fixed size: one or more numbers, or a struct.
    Number,
    /// An inline string.
    Text,
    /// Inline bytes.
    Bytes,
    /// An inline list.
    List,
    /// What fills a field up to a multiple of 4.
    Padding,
}

/// A length that another field says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Varying {
    /// The part with the count, by its index.
    pub count: usize,
    /// How many bytes there are for each.
    pub each: u64,
    /// Whether padding follows.
    pub is_padded: bool,
}

/// How long a part is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    /// Always this many bytes.
    Fixed(u64),
    /// As long as another field says.
    Varies(Varying),
}

/// The field that a part comes from.
#[derive(Clone, Copy, Debug)]
pub enum PartField<'a> {
    /// One that is in the definition.
    Written(&'a Field),
    /// The offset word of this inline string.
    TextOffset(&'a Field),
    /// The length of this inline string.
    TextLength(&'a Field),
}

impl<'a> PartField<'a> {
    /// The field, if this is not one of the numbers in front of a string.
    #[must_use]
    pub const fn written(self) -> Option<&'a Field> {
        match self {
            Self::Written(field) => Some(field),
            Self::TextOffset(_) | Self::TextLength(_) => None,
        }
    }

    /// What it has, or `None` for a port.
    #[must_use]
    pub fn items(self) -> Option<Items<'a>> {
        match self {
            Self::Written(field) => field
                .ty
                .as_ref()
                .and_then(|ty| Items::of(ty).ok().flatten()),
            Self::TextOffset(_) | Self::TextLength(_) => Some(Items::one(NumberType::U32)),
        }
    }
}

/// One piece of a message.
#[derive(Clone, Debug)]
pub struct Part<'a> {
    /// The name of the field. One without a name has that of its offset, such as `unknown_36`.
    pub name: String,
    /// What it is.
    pub role: Role,
    /// Its offset if everything in [`after`](Self::after) has no items.
    pub at: u64,
    /// The parts in front of it whose length varies.
    pub after: Vec<Varying>,
    /// How long it is.
    pub length: Length,
    /// The field, if it is one.
    pub field: Option<PartField<'a>>,
}

/// The layout of one message.
#[derive(Clone, Debug)]
pub struct Message<'a> {
    /// All parts in their order.
    pub parts: Vec<Part<'a>>,
    /// The smallest size.
    pub least: u64,
    /// The largest size.
    pub most: u64,
}

impl<'a> Message<'a> {
    /// The parts that are fields.
    pub fn fields(&self) -> impl Iterator<Item = (&Part<'a>, PartField<'a>)> {
        self.parts
            .iter()
            .filter_map(|part| Some((part, part.field?)))
    }
}

/// The fields of a message as they are written.
pub(crate) fn written(routine: &Routine, way: Way) -> impl Iterator<Item = &Field> {
    let fields = match way {
        Way::Request => routine.request(),
        Way::Reply => routine.reply(),
    };
    fields.into_iter().flat_map(List::values)
}

/// Whether a field is a descriptor, which is in front of the body.
const fn is_descriptor(field: &Field) -> bool {
    matches!(
        field.ty,
        Some(FieldType::Memory(_) | FieldType::Port { .. })
    )
}

impl<'a> Layouts<'a> {
    /// Lays out a request or a reply. It is `None` for a reply that is not sent.
    ///
    /// # Errors
    ///
    /// If a field has no size, or is in the wrong place.
    pub fn message(
        &self,
        routine: &'a Routine,
        way: Way,
    ) -> Result<Option<Message<'a>>, Diagnostic> {
        let has_reply =
            !matches!(&routine.answer, Some(answer) if matches!(answer.value, Answer::None(_)));
        if way == Way::Reply && !has_reply {
            return Ok(None);
        }
        let fields: Vec<_> = written(routine, way).collect();
        let descriptors = fields
            .iter()
            .take_while(|field| is_descriptor(field))
            .count();
        let (descriptors, body) = fields.split_at(descriptors);

        let mut builder = Builder::default();
        builder.fixed("header", Role::Header, 24);
        if way == Way::Request && fields.is_empty() {
            return Ok(Some(builder.finish()));
        }
        if !descriptors.is_empty() {
            builder.fixed("count", Role::DescriptorCount, 4);
        }
        for field in descriptors {
            let (role, size) = match field.ty {
                Some(FieldType::Memory(_)) => (Role::Memory, 16),
                _ => (Role::Port, 12),
            };
            builder.field(field, role, size);
        }
        if !body.is_empty() || way == Way::Reply && descriptors.is_empty() {
            builder.fixed("NDR", Role::Ndr, 8);
        }
        if way == Way::Reply && descriptors.is_empty() {
            builder.fixed("status", Role::Status, 4);
        }
        for field in body {
            self.add(&mut builder, field, &fields)
                .map_err(|Misfit(message)| {
                    let name = field.named_type().map(|name| name.span);
                    Diagnostic::error(name.unwrap_or_else(|| field.place()), message)
                })?;
        }
        Ok(Some(builder.finish()))
    }

    /// Whether the values of a field are worth writing down, and may be. A text could name a person or a file, so it is written
    /// only where a definition says so.
    #[must_use]
    pub fn is_counted(&self, role: Role, field: PartField<'_>) -> bool {
        let (Some(field), Some(items)) = (field.written(), field.items()) else {
            // A string's offset word is counted, and its length is not.
            return matches!(field, PartField::TextOffset(_));
        };
        if role == Role::Port || matches!(field.ty, Some(FieldType::SizeOf(_))) {
            return false;
        }
        let definition = self.types.definition(&items.ty);
        let of_type = definition.and_then(|definition| definition.front.attributes.tally());
        let is_plain = !matches!(items.ty, ItemType::Plain(PlainType::Str | PlainType::Bytes))
            && !definition.is_some_and(|definition| {
                matches!(definition.kind, TypeKind::Blob | TypeKind::Struct)
            });
        let of_field = field.front.attributes.tally();
        of_field.or(of_type).unwrap_or(is_plain)
    }

    /// Whether the values of a field are easier to read in hexadecimal.
    #[must_use]
    pub fn is_hex(&self, field: PartField<'_>) -> bool {
        let of_field = field
            .written()
            .and_then(|field| field.front.attributes.hex());
        let of_type = || {
            let definition = self.types.definition(&field.items()?.ty)?;
            definition.front.attributes.hex()
        };
        of_field.or_else(of_type).unwrap_or(false)
    }

    /// Adds a field of the body.
    fn add(
        &self,
        builder: &mut Builder<'a>,
        field: &'a Field,
        all: &[&'a Field],
    ) -> Result<(), Misfit> {
        if is_descriptor(field) {
            let message = "memory and ports come before all other fields";
            return Err(Misfit(message.to_owned()));
        }
        let items = field.ty.as_ref().map(Items::of).transpose()?.flatten();
        let items = items.ok_or_else(|| Misfit("this has no size".to_owned()))?;
        let name = field.name.as_ref().map(|name| name.value.as_str());
        let max = field
            .front
            .attributes
            .max()
            .map(limited_integer)
            .transpose()?;

        // Things of a varying length. Their number is in a part before them.
        if items.ty == ItemType::Plain(PlainType::Str) {
            let (Some(name), Some(max)) = (name, max) else {
                let message = format!("a `str` needs a name and a `{}`", AttributeWord::Max);
                return Err(Misfit(message));
            };
            let length = builder.text_numbers(field, name, all)?;
            return builder.varying(field, Role::Text, Count { part: length, max }, 1);
        }
        let (role, each, word) = if self.types.is_bytes(&items.ty) {
            (Role::Bytes, 1, GenericType::SizeOf)
        } else if items.is_list {
            let each = self.types.item_size(&items.ty)?;
            (Role::List, each, GenericType::CountOf)
        } else {
            let size = self.types.size(&items)?;
            let count = match &field.ty {
                Some(FieldType::SizeOf(of)) => Some((GenericType::SizeOf, of)),
                Some(FieldType::CountOf(of)) => Some((GenericType::CountOf, of)),
                _ => None,
            };
            if let (Some((word, of)), Some(max)) = (count, max) {
                let count = Count {
                    part: builder.parts.len(),
                    max,
                };
                builder.counts.insert((word, &of.value), count);
            }
            builder.field(field, Role::Number, size);
            return limited(Some(builder.at)).map(|_| ());
        };
        let count = name.and_then(|name| builder.counts.get(&(word, name)).copied());
        let count = count.ok_or_else(|| {
            let name = name.unwrap_or("_");
            Misfit(format!(
                "`{name}` needs a field `{word}<{name}>` before it, and that a `{}`",
                AttributeWord::Max
            ))
        })?;
        builder.varying(field, role, count, each)
    }
}

/// A part with the number of items of another one.
#[derive(Clone, Copy)]
struct Count {
    part: usize,
    max: u64,
}

/// A message up to some part.
#[derive(Default)]
struct Builder<'a> {
    parts: Vec<Part<'a>>,
    at: u64,
    after: Vec<Varying>,
    /// How many bytes all in `after` can have.
    most: u64,
    /// The numbers with a `max`, by what they are and the field that they are about.
    counts: BTreeMap<(GenericType, &'a str), Count>,
}

impl<'a> Builder<'a> {
    fn push(&mut self, name: String, role: Role, length: Length, field: Option<PartField<'a>>) {
        self.parts.push(Part {
            name,
            role,
            at: self.at,
            after: self.after.clone(),
            length,
            field,
        });
        if let Length::Fixed(size) = length {
            self.at += size;
        }
    }

    /// A part that is no field.
    fn fixed(&mut self, name: &str, role: Role, size: u64) {
        self.push(name.to_owned(), role, Length::Fixed(size), None);
    }

    fn name_of(&self, field: &Field) -> String {
        let name = field.name.as_ref().map(|name| name.value.clone());
        name.unwrap_or_else(|| format!("unknown_{}", self.at))
    }

    /// A field of a fixed size, and the padding behind it.
    fn field(&mut self, field: &'a Field, role: Role, size: u64) {
        let from = Some(PartField::Written(field));
        self.push(self.name_of(field), role, Length::Fixed(size), from);
        if padded(size) > size {
            self.fixed("padding", Role::Padding, padded(size) - size);
        }
    }

    /// The two numbers in front of an inline string. Gives the part with the length.
    fn text_numbers(
        &mut self,
        field: &'a Field,
        name: &str,
        all: &[&Field],
    ) -> Result<usize, Misfit> {
        for (end, from) in [
            ("offset", PartField::TextOffset(field)),
            ("length", PartField::TextLength(field)),
        ] {
            let own = format!("{name}_{end}");
            let mut names = all.iter().filter_map(|field| field.name.as_ref());
            if names.any(|name| name.value == own) {
                let message = format!("two fields are named `{own}`: a `str` has one of its own");
                return Err(Misfit(message));
            }
            self.push(own, Role::Number, Length::Fixed(4), Some(from));
        }
        Ok(self.parts.len() - 1)
    }

    /// A field whose length varies.
    fn varying(
        &mut self,
        field: &'a Field,
        role: Role,
        count: Count,
        each: u64,
    ) -> Result<(), Misfit> {
        let varying = Varying {
            count: count.part,
            each,
            is_padded: role != Role::List,
        };
        let from = Some(PartField::Written(field));
        self.push(self.name_of(field), role, Length::Varies(varying), from);
        self.after.push(varying);
        self.most = limited(each.checked_mul(count.max).map(|size| size + self.most))?;
        Ok(())
    }

    fn finish(self) -> Message<'a> {
        Message {
            least: self.at,
            most: self.at + self.most,
            parts: self.parts,
        }
    }
}
