//! Property lists, of which only a single value is short enough to say it.

use std::io::Cursor;

use crate::layout::Misfit;
use crate::value::Value;

/// The type of memory that has one.
pub(super) const PROPERTY_LIST: &str = "PropertyList";

/// How the binary form begins.
const MAGIC: &[u8] = b"bplist00";

/// The value in words, or `None` for one that has others in it.
pub(super) fn text(data: &[u8]) -> Result<Option<String>, Misfit> {
    // The other forms are texts, and the reader would take nearly every text for one.
    if !data.starts_with(MAGIC) {
        return Err(Misfit(
            "this is no property list in the binary form".to_owned(),
        ));
    }
    let value = plist::Value::from_reader(Cursor::new(data))
        .map_err(|error| Misfit(format!("this is no property list: {error}")))?;
    Ok(match value {
        plist::Value::Boolean(value) => Some(value.to_string()),
        plist::Value::Integer(value) => Some(value.to_string()),
        plist::Value::Real(value) => Some(Value::Float(value).to_string()),
        plist::Value::String(text) => Some(format!("\"{text}\"")),
        _ => None,
    })
}
