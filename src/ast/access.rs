//! One part of an item at a time, for those who only read it.

use super::{
    Argument, Attribute, Attributes, Bits, CommonBlock, Element, ErrorStatus, Fact, Field,
    FieldType, Format, FormatBlock, Front, Integer, Item, Layout, Lifetime, List, Name, NoneValue,
    Page, Routine, RoutineBlock, Rule, Shape, Text, Type, TypeMember, TypeName, Value,
};
use crate::source::Span;
use crate::words::{AttributeWord, Evidence, NameSource};

/// Methods that give what is in one variant.
macro_rules! parts {
    ($($(#[$doc:meta])* $name:ident($variant:pat => $value:expr) -> $type:ty;)+) => {
        impl Attributes {$(
            $(#[$doc])*
            #[must_use]
            pub fn $name(&self) -> Option<$type> {
                self.others.iter().find_map(|each| match &each.value {
                    $variant => Some($value),
                    _ => None,
                })
            }
        )+}
    };
}

parts! {
    /// Whether the number is shown in hexadecimal, if that is written.
    hex(Attribute::Hex(value) => *value) -> bool;
    /// Whether the values are counted in the recordings, if that is written.
    tally(Attribute::Tally(value) => *value) -> bool;
    /// The largest value.
    max(Attribute::Max(value) => value) -> &Integer;
    /// The value that means that there is none.
    none(Attribute::None(value) => value) -> &NoneValue;
    /// The offset.
    offset(Attribute::Offset(value) => value) -> &Integer;
    /// The bits.
    bits(Attribute::Bits(bits) => bits) -> &Bits;
    /// Apple's name.
    apple(Attribute::Apple(text) => text) -> &Text;
    /// Where Apple's name comes from.
    source(Attribute::Source(source) => *source) -> NameSource;
    /// The place of Apple's name.
    found_in(Attribute::FoundIn(text) => text) -> &Text;
    /// The function that sends the message.
    client(Attribute::Client(text) => text) -> &Text;
    /// Which events have the field, or the fields.
    events(Attribute::Events(text) => text) -> &Text;
    /// Which values were seen.
    seen(Attribute::Seen(text) => text) -> &Text;
    /// Something else to know.
    note(Attribute::Note(text) => text) -> &Text;
}

impl Front {
    /// How we know it.
    #[must_use]
    pub fn evidence(&self) -> Option<Evidence> {
        self.attributes.evidence.map(|evidence| evidence.value)
    }

    /// Whether the text says what is not known (A5).
    #[must_use]
    pub fn is_unknown(&self) -> bool {
        self.attributes.has(AttributeWord::Unknown)
    }

    /// Whether the text says what nobody reads (A5).
    #[must_use]
    pub fn is_ignored(&self) -> bool {
        self.attributes.has(AttributeWord::Ignored)
    }

    /// Whether the number is no more than a number.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        self.attributes.has(AttributeWord::Plain)
    }
}

/// Everything in the braces of an item, or nothing for a `;`.
fn values<T>(list: Option<&List<T>>) -> impl Iterator<Item = &T> {
    list.into_iter().flat_map(List::values)
}

impl Routine {
    fn all(&self) -> impl Iterator<Item = &RoutineBlock> {
        values(self.blocks.as_ref())
    }

    /// The fields of the request.
    #[must_use]
    pub fn request(&self) -> Option<&List<Field>> {
        self.all().find_map(|block| match block {
            RoutineBlock::Request(_, fields) => Some(fields),
            _ => None,
        })
    }

    /// The fields of the reply.
    #[must_use]
    pub fn reply(&self) -> Option<&List<Field>> {
        self.all().find_map(|block| match block {
            RoutineBlock::Reply(_, fields) => Some(fields),
            _ => None,
        })
    }

    /// The errors.
    #[must_use]
    pub fn errors(&self) -> Option<&List<ErrorStatus>> {
        self.all().find_map(|block| match block {
            RoutineBlock::Errors(_, errors) => Some(errors),
            _ => None,
        })
    }
}

impl Type {
    fn all(&self) -> impl Iterator<Item = &TypeMember> {
        values(self.members.as_ref())
    }

    /// The fields of a struct.
    pub fn fields(&self) -> impl Iterator<Item = &Field> {
        self.all().filter_map(|member| match member {
            TypeMember::Field(field) => Some(field),
            _ => None,
        })
    }

    /// The values or the bits.
    pub fn values(&self) -> impl Iterator<Item = &Value> {
        self.all().filter_map(|member| match member {
            TypeMember::Value(value) => Some(value),
            _ => None,
        })
    }

    /// What stands in front of `others`.
    #[must_use]
    pub fn others(&self) -> Option<&Front> {
        self.all().find_map(|member| match member {
            TypeMember::Others(_, front) => Some(front),
            _ => None,
        })
    }

    /// How it comes and goes.
    #[must_use]
    pub fn lifetime(&self) -> Option<&Lifetime> {
        self.all().find_map(|member| match member {
            TypeMember::Lifetime(_, lifetime) => Some(lifetime),
            _ => None,
        })
    }
}

impl Format {
    fn all(&self) -> impl Iterator<Item = &FormatBlock> {
        values(self.blocks.as_ref())
    }

    /// The shared memory.
    #[must_use]
    pub fn page(&self) -> Option<&Page> {
        self.all().find_map(|block| match block {
            FormatBlock::Page(_, page) => Some(page),
            _ => None,
        })
    }

    /// The layouts.
    pub fn layouts(&self) -> impl Iterator<Item = &Layout> {
        self.all().filter_map(|block| match block {
            FormatBlock::Layout(_, layout) => Some(layout),
            _ => None,
        })
    }

    /// The names of the recorded examples.
    pub fn examples(&self) -> impl Iterator<Item = &Text> {
        let lists = self.all().filter_map(|block| match block {
            FormatBlock::Examples(_, names) => Some(names),
            _ => None,
        });
        lists.flat_map(List::values)
    }
}

/// What a routine, a type and a format can all have.
pub trait Common {
    /// The blocks that every item can have.
    fn common(&self) -> Vec<&CommonBlock>;

    /// What is known.
    fn facts(&self) -> impl Iterator<Item = &Fact> {
        let lists = self.common().into_iter().filter_map(|block| match block {
            CommonBlock::Facts(facts) => Some(facts),
            _ => None,
        });
        lists.flat_map(List::values)
    }

    /// What the sides have to do.
    fn rules(&self) -> impl Iterator<Item = &Rule> {
        let lists = self.common().into_iter().filter_map(|block| match block {
            CommonBlock::Rules(rules) => Some(rules),
            _ => None,
        });
        lists.flat_map(List::values)
    }

    /// What is not known.
    fn unknowns(&self) -> impl Iterator<Item = &Text> {
        let lists = self.common().into_iter().filter_map(|block| match block {
            CommonBlock::Unknowns(texts) => Some(texts),
            _ => None,
        });
        lists.flat_map(List::values)
    }
}

impl Common for Routine {
    fn common(&self) -> Vec<&CommonBlock> {
        let blocks = self.all().filter_map(|block| match block {
            RoutineBlock::Common(_, block) => Some(block),
            _ => None,
        });
        blocks.collect()
    }
}

impl Common for Type {
    fn common(&self) -> Vec<&CommonBlock> {
        let blocks = self.all().filter_map(|member| match member {
            TypeMember::Common(_, block) => Some(block),
            _ => None,
        });
        blocks.collect()
    }
}

impl Common for Format {
    fn common(&self) -> Vec<&CommonBlock> {
        let blocks = self.all().filter_map(|block| match block {
            FormatBlock::Common(_, block) => Some(block),
            _ => None,
        });
        blocks.collect()
    }
}

impl Common for Item {
    fn common(&self) -> Vec<&CommonBlock> {
        match self {
            Self::Routine(routine) => routine.common(),
            Self::Type(definition) => definition.common(),
            Self::Format(format) => format.common(),
        }
    }
}

impl Field {
    /// Where a message points: the name, or what stands in front of a field without one.
    #[must_use]
    pub fn place(&self) -> Span {
        let name = self.name.as_ref().map(|name| name.span);
        name.or(self.front.attributes.first).unwrap_or_default()
    }

    /// The type of its items, or `None` for a port, another layout and the size or the number of something.
    #[must_use]
    pub fn type_name(&self) -> Option<&TypeName> {
        match self.ty.as_ref()? {
            FieldType::Inline(shape) | FieldType::Memory(shape) => Some(&shape.element().name),
            _ => None,
        }
    }

    /// The type with a definition that it has, or whose list or memory it is, without its argument. In a struct with a parameter
    /// it can be that one.
    #[must_use]
    pub fn named_type(&self) -> Option<&Name> {
        self.type_name()?.name()
    }
}

impl Shape {
    /// One item of it.
    #[must_use]
    pub const fn element(&self) -> &Element {
        match self {
            Self::One(element) | Self::Times(element, _) | Self::List(element) => element,
        }
    }
}

impl TypeName {
    /// The name of the type if it has a definition, without its argument.
    #[must_use]
    pub const fn name(&self) -> Option<&Name> {
        match self {
            Self::Named(name) | Self::With(name, _) => Some(name),
            Self::Number(_) | Self::Bool(_) | Self::Plain(_) => None,
        }
    }

    /// What stands in its `<…>`, other than the number of a `Bool`.
    #[must_use]
    pub fn argument(&self) -> Option<&Argument> {
        match self {
            Self::With(_, argument) => Some(argument),
            _ => None,
        }
    }

    /// The type, its argument, the argument of that one, and so on.
    pub fn levels(&self) -> impl Iterator<Item = &Self> {
        std::iter::successors(Some(self), |ty| ty.argument().map(|argument| &argument.ty))
    }
}
