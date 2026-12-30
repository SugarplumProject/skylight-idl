//! Regions: areas made of rectangles.

use std::collections::BTreeMap;

use super::REGION;
use crate::decode::FormatPiece;
use crate::layout::{Layouts, Misfit, Place};
use crate::value::Value;

/// The rectangles of a region in words, up to this many.
const MOST_RECTANGLES: usize = 3;

struct Rectangle {
    left: i64,
    top: i64,
    right: i64,
    bottom: i64,
}

/// The bytes as numbers, if they are whole ones.
fn words(data: &[u8]) -> Option<Vec<i32>> {
    let (words, rest) = data.as_chunks();
    rest.is_empty()
        .then(|| words.iter().map(|word| i32::from_le_bytes(*word)).collect())
}

/// A region in words if it has at most three rectangles, and otherwise their number. `None` for what is no region.
#[must_use]
pub fn region_text(data: &[u8]) -> Option<String> {
    if data.is_empty() {
        return Some("no bytes".to_owned());
    }
    let words = words(data)?;
    let [i32::MIN, words @ .., i32::MAX] = &words[..] else {
        return None;
    };
    rectangles(words).map(|rectangles| in_words(&rectangles))
}

/// Reads bands of edges with a y between each two: a band is from the y above it to the y below it. The first and the last one
/// have no edges.
fn rectangles(mut words: &[i32]) -> Option<Vec<Rectangle>> {
    let mut rectangles = Vec::new();
    let mut top = None;
    loop {
        let (count, rest) = words.split_first()?;
        let edges = usize::try_from(*count).ok()?.checked_sub(2)?;
        let (band, rest) = rest.split_at_checked(edges)?;
        let (pairs, []) = band.as_chunks::<2>() else {
            return None;
        };
        let Some((bottom, rest)) = rest.split_first() else {
            return band.is_empty().then_some(rectangles);
        };
        for [left, right] in pairs {
            rectangles.push(Rectangle {
                left: (*left).into(),
                top: top?,
                right: (*right).into(),
                bottom: (*bottom).into(),
            });
        }
        top = Some((*bottom).into());
        words = rest;
    }
}

fn in_words(rectangles: &[Rectangle]) -> String {
    if rectangles.is_empty() {
        return "empty".to_owned();
    }
    if rectangles.len() > MOST_RECTANGLES {
        return format!("{} rectangles", rectangles.len());
    }
    let each = rectangles.iter().map(|each| {
        let Rectangle { left, top, .. } = each;
        let (width, height) = (each.right - left, each.bottom - top);
        format!("{width}×{height} at ({left}, {top})")
    });
    each.collect::<Vec<_>>().join(" and ")
}

/// Each word, under the name that it has in the layouts of the definition.
pub(super) fn read<'a, 'd>(
    layouts: &Layouts<'a>,
    data: &'d [u8],
) -> Result<Vec<FormatPiece<'a, 'd>>, Misfit> {
    let values = words(data).filter(|values| !values.is_empty() && region_text(data).is_some());
    let values = values.ok_or_else(|| Misfit("this is no region".to_owned()))?;

    let mut fields = BTreeMap::new();
    if let Some(definition) = layouts.definitions.formats.get(REGION) {
        for layout in definition.content.layouts() {
            for part in layouts.block(layout, None)? {
                fields.insert(part.name.clone(), part);
            }
        }
    }

    let mut names = vec!["start"];
    let mut left = 0;
    for value in &values[1..values.len() - 1] {
        names.push(match names.last() {
            Some(&("start" | "y")) => {
                left = value - 2;
                "count"
            }
            _ if left > 0 => {
                left -= 1;
                "x"
            }
            _ => "y",
        });
    }
    names.push("end");

    let (bytes, _) = data.as_chunks::<4>();
    let offsets = (0..).step_by(4);
    let pieces = names.iter().zip(values).zip(bytes).zip(offsets);
    pieces
        .map(|(((name, value), data), offset)| {
            let part = fields.get(*name);
            let part = part.ok_or_else(|| Misfit(format!("no field `{name}`")))?;
            Ok(FormatPiece {
                name: (*name).to_owned(),
                place: Place::Offset(Some(offset)),
                field: part.field,
                data,
                value: Some(Value::Integer(value.into())),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definitions::Bytes;

    #[track_caller]
    fn text(hex: &str) -> Option<String> {
        region_text(&Bytes::from_hex(hex).unwrap().0)
    }

    #[test]
    fn regions_in_words() {
        let one =
            "00000080 02000000 00000000 04000000 0a000000 00050000 18000000 02000000 ffffff7f";
        assert_eq!(text(one).as_deref(), Some("1270×24 at (10, 0)"));
        assert_eq!(text("00000080 02000000 ffffff7f").as_deref(), Some("empty"));
        assert_eq!(text("").as_deref(), Some("no bytes"));
        assert_eq!(region_text(b"abcd"), None);
    }

    #[test]
    fn a_region_has_whole_bands() {
        // Without an end, with edges that are not there, with an odd number of them, and with edges above the first y.
        for wrong in [
            "00000080 02000000",
            "00000080 02000000 00000000 04000000 0a000000 ffffff7f",
            "00000080 02000000 00000000 03000000 0a000000 18000000 02000000 ffffff7f",
            "00000080 04000000 00000000 0a000000 18000000 02000000 ffffff7f",
            "00000080 01000000 ffffff7f",
            "00000080 ffffff7f",
        ] {
            assert_eq!(text(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn many_rectangles_are_only_counted() {
        let four = "00000080 02000000 00000000 0a000000 00000000 01000000 02000000 03000000 04000000 05000000
                    06000000 07000000 01000000 02000000 ffffff7f";
        assert_eq!(text(four).as_deref(), Some("4 rectangles"));
    }
}
