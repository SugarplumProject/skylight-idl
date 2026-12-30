//! Reads numbers, and what is made of them.

use uuid::Uuid;

use crate::layout::{ItemType, Items, Members, Types, number_size, padded};
use crate::value::Value;
use crate::words::NumberType;

/// A UUID is so many `u8`.
const UUID_BYTES: u64 = 16;

/// The little-endian word at an offset.
pub(crate) fn read_u32(data: &[u8], at: usize) -> Option<u32> {
    data.get(at..)?
        .first_chunk()
        .map(|bytes| u32::from_le_bytes(*bytes))
}

fn read_number(number: NumberType, big_endian: bool, data: &[u8]) -> Option<Value> {
    let size = usize::try_from(number_size(number)).ok()?;
    let mut bytes = [0; 8];
    let own = &mut bytes[..size];
    own.copy_from_slice(data.get(..size)?);
    if big_endian {
        own.reverse();
    }
    let word = u64::from_le_bytes(bytes);
    // A smaller number is in the lowest bytes, and the others are 0.
    let low = word as u32;
    Some(match number {
        NumberType::U8 | NumberType::U16 | NumberType::U32 | NumberType::U64 => {
            Value::Integer(word.into())
        }
        NumberType::I32 => Value::Integer(low.cast_signed().into()),
        NumberType::I64 => Value::Integer(word.cast_signed().into()),
        NumberType::F32 => Value::Float(short(f32::from_bits(low))),
        NumberType::F64 => Value::Float(f64::from_bits(word)),
    })
}

/// An `f32` as the shortest number that stands for it: 0.44, and not 0.4399999976158142. The largest one is a limit and not a
/// measure, so it stays as it is.
fn short(value: f32) -> f64 {
    let exact = f64::from(value);
    if !value.is_finite() || value.abs() == f32::MAX {
        return exact;
    }
    // With 9 digits it is always the same number again.
    let mut shorter = (2..9).filter_map(|digits| format!("{exact:.digits$e}").parse::<f64>().ok());
    shorter.find(|each| *each as f32 == value).unwrap_or(exact)
}

/// So many numbers in a row: one of them alone, and more as a list. `None` if the bytes are too few.
pub(crate) fn read_numbers(
    number: NumberType,
    count: u64,
    big_endian: bool,
    data: &[u8],
) -> Option<Value> {
    if count == 1 {
        return read_number(number, big_endian, data);
    }
    let size = usize::try_from(number_size(number)).ok()?;
    let own = data.get(..size.checked_mul(usize::try_from(count).ok()?)?)?;
    let values = own
        .chunks(size)
        .map(|each| read_number(number, big_endian, each));
    values.collect::<Option<_>>().map(Value::List)
}

fn read_item<'a>(
    types: &Types<'a>,
    ty: &ItemType<'a>,
    big_endian: bool,
    data: &[u8],
) -> Option<Value> {
    match types.members(ty).ok()? {
        Members::Numbers(NumberType::U8, UUID_BYTES) => {
            let bytes = data.first_chunk()?;
            let uuid = Uuid::from_bytes(*bytes).hyphenated();
            Some(Value::Text(format!("{uuid:X}")))
        }
        Members::Numbers(number, count) => read_numbers(number, count, big_endian, data),
        Members::Fields(fields) => {
            let values = fields.iter().map(|field| {
                let own = data.get(usize::try_from(field.at).ok()?..)?;
                read_items(types, &field.items, own)
            });
            values.collect::<Option<_>>().map(Value::List)
        }
    }
}

/// What a field says that starts with these bytes: a number, a list for several or for a struct, or a UUID as a text. For a list
/// it is all items for which there are enough bytes. `None` if the bytes are too few.
pub(crate) fn read_items<'a>(types: &Types<'a>, items: &Items<'a>, data: &[u8]) -> Option<Value> {
    let Items { ty, big_endian, .. } = items;
    let big_endian = *big_endian;
    if items.times == 1 && !items.is_list {
        return read_item(types, ty, big_endian, data);
    }
    let each = usize::try_from(types.item_size(ty).ok()?).ok()?;
    let count = if items.is_list {
        data.len().checked_div(each)?
    } else {
        usize::try_from(items.times).ok()?
    };
    let own = data.get(..each.checked_mul(count)?)?;
    let values = own
        .chunks(each)
        .map(|each| read_item(types, ty, big_endian, each));
    values.collect::<Option<_>>().map(Value::List)
}

/// The length of something with the padding behind it.
pub(super) fn padded_length(length: usize) -> Option<usize> {
    usize::try_from(padded(u64::try_from(length).ok()?)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_float_is_the_shortest_number_for_it() {
        for (value, wanted) in [
            (0.44, 0.44),
            (-2.5, -2.5),
            (0.0, 0.0),
            (16_777_216.0, 16_777_216.0),
            (1.0 / 3.0, 0.333_333_34),
            (1e-45, 1.4e-45),
            (f32::MAX, 3.402_823_466_385_288_6e38),
        ] {
            assert_eq!(short(value), wanted, "{value}");
        }
        assert!(short(f32::NAN).is_nan());
    }

    #[test]
    fn numbers_have_a_sign_and_an_order() {
        let read = |number, big_endian| read_number(number, big_endian, &[0xfe, 0xff, 0xff, 0xff]);
        assert_eq!(read(NumberType::I32, false), Some(Value::Integer(-2)));
        assert_eq!(
            read(NumberType::U32, false),
            Some(Value::Integer(0xffff_fffe))
        );
        assert_eq!(
            read(NumberType::U32, true),
            Some(Value::Integer(0xfeff_ffff))
        );
        assert_eq!(read(NumberType::U16, false), Some(Value::Integer(0xfffe)));
        assert_eq!(read(NumberType::U64, false), None);
    }
}
