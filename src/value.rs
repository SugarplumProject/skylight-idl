//! The values that messages have: those read from bytes, and those that the counts of the recordings write down.

use std::fmt;

use serde::de::{Deserialize, Deserializer, Error, SeqAccess, Visitor};

/// What a field says.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// A number without a point.
    Integer(i128),
    /// A number with a point. It can be infinite, or no number.
    Float(f64),
    /// A text, such as a string, a UUID or a region in words.
    Text(String),
    /// Several values: a list, a struct, or a number that is there several times.
    List(Vec<Self>),
}

impl Value {
    /// The number, if it is one that can count bytes or items.
    #[must_use]
    pub fn as_length(&self) -> Option<usize> {
        match self {
            Self::Integer(value) => usize::try_from(*value).ok(),
            _ => None,
        }
    }
}

impl From<u32> for Value {
    fn from(value: u32) -> Self {
        Self::Integer(value.into())
    }
}

/// As Python writes it, which the texts of the counts have too: a float always has a point or an exponent.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        /// `1.0`, `0.0001`, `1e-05`, `1e+16`: the shortest digits that stand for the number, with an exponent only if it is far from 1.
        fn write_float(value: f64, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            /// From this exponent on, and below the other one, Python writes it.
            const LARGE: i32 = 16;
            const SMALL: i32 = -4;

            if value.is_nan() {
                return f.write_str("nan");
            }
            if value.is_infinite() {
                return f.write_str(if value > 0.0 { "inf" } else { "-inf" });
            }
            let scientific = format!("{value:e}");
            let (digits, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
            let exponent: i32 = exponent.parse().unwrap_or_default();
            if (SMALL..LARGE).contains(&exponent) {
                // This form never has an exponent, and has no point if it needs none.
                let plain = format!("{value}");
                let point = if plain.contains('.') { "" } else { ".0" };
                write!(f, "{plain}{point}")
            } else {
                let sign = if exponent < 0 { '-' } else { '+' };
                write!(f, "{digits}e{sign}{:02}", exponent.unsigned_abs())
            }
        }

        match self {
            Self::Integer(value) => value.fmt(f),
            Self::Float(value) => write_float(*value, f),
            Self::Text(text) => text.fmt(f),
            Self::List(values) => {
                f.write_str("[")?;
                for (index, value) in values.iter().enumerate() {
                    let comma = if index == 0 { "" } else { ", " };
                    write!(f, "{comma}{value}")?;
                }
                f.write_str("]")
            }
        }
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct AnyValue;

        impl<'de> Visitor<'de> for AnyValue {
            type Value = Value;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a number, a text or a list of them")
            }

            fn visit_i64<E: Error>(self, value: i64) -> Result<Value, E> {
                Ok(Value::Integer(value.into()))
            }

            fn visit_u64<E: Error>(self, value: u64) -> Result<Value, E> {
                Ok(Value::Integer(value.into()))
            }

            fn visit_f64<E: Error>(self, value: f64) -> Result<Value, E> {
                Ok(Value::Float(value))
            }

            fn visit_str<E: Error>(self, value: &str) -> Result<Value, E> {
                Ok(Value::Text(value.to_owned()))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Value, A::Error> {
                let mut values = Vec::new();
                while let Some(value) = items.next_element()? {
                    values.push(value);
                }
                Ok(Value::List(values))
            }
        }

        deserializer.deserialize_any(AnyValue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_float_is_written_as_python_writes_it() {
        for (value, text) in [
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (1.0, "1.0"),
            (0.44, "0.44"),
            (-1234.5, "-1234.5"),
            (0.0001, "0.0001"),
            (0.000_01, "1e-05"),
            (0.000_012_5, "1.25e-05"),
            (1e15, "1000000000000000.0"),
            (1e16, "1e+16"),
            (f64::from(f32::MAX), "3.4028234663852886e+38"),
            (f64::MAX, "1.7976931348623157e+308"),
            (5e-324, "5e-324"),
            (f64::INFINITY, "inf"),
            (f64::NEG_INFINITY, "-inf"),
            (f64::NAN, "nan"),
        ] {
            assert_eq!(Value::Float(value).to_string(), text);
        }
    }

    #[test]
    fn only_a_number_that_is_not_negative_is_a_length() {
        assert_eq!(Value::Integer(3).as_length(), Some(3));
        assert_eq!(Value::Integer(-3).as_length(), None);
        assert_eq!(Value::Float(3.0).as_length(), None);
    }
}
