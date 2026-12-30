//! The formats that this tool knows by name: `Region`, `Event` and `EventStream`, with `Notification` as a record in one.
//!
//! The language can say what these formats have in them, but not yet how to read them: that a region's bands have as many edges as
//! their count says, that an event's field starts with its key, and which record a stream has next. So this module knows it, and
//! nothing else does. It goes when the definitions can say it themselves (SugarplumProject/sugarplum#224). Only the names of the
//! fields come from the definitions.

mod events;
mod region;

pub use region::region_text;

use std::collections::BTreeMap;

use crate::ast::Field;
use crate::decode::FormatPiece;
use crate::definitions::Definitions;
use crate::layout::{Layouts, Misfit};

/// The format with the fields of an event. Fields of other formats can have only a key of one.
pub(crate) const EVENT: &str = "Event";
const EVENT_STREAM: &str = "EventStream";
const NOTIFICATION: &str = "Notification";
/// The format, and the type of the same bytes in a message.
pub(crate) const REGION: &str = "Region";

/// Reads all bytes of one example.
pub(crate) type Reader =
    for<'a, 'd> fn(&Layouts<'a>, &'d [u8]) -> Result<Vec<FormatPiece<'a, 'd>>, Misfit>;

/// How to read a format, if it is one of these.
pub(crate) fn reader(format: &str) -> Option<Reader> {
    match format {
        REGION => Some(region::read),
        EVENT => Some(events::read_event),
        EVENT_STREAM => Some(events::read_stream),
        _ => None,
    }
}

/// The records of a format in an event stream, or `None` for a format that is no record in one.
pub(crate) fn records_of<'d>(
    layouts: &Layouts<'_>,
    format: &str,
    stream: &'d [u8],
) -> Option<Result<Vec<&'d [u8]>, Misfit>> {
    let kind = events::RecordKind::of_format(format)?;
    let records = events::records(layouts, stream).map(|records| {
        let wanted = records.into_iter().filter(|record| record.kind == kind);
        wanted.map(|record| record.body).collect()
    });
    Some(records)
}

/// Whether a format is a record in an event stream.
#[cfg(feature = "book")]
pub(crate) fn is_record(format: &str) -> bool {
    events::RecordKind::of_format(format).is_some()
}

/// The fields of an event by their keys.
pub(crate) fn event_fields(definitions: &Definitions) -> BTreeMap<i128, &Field> {
    let layouts = definitions
        .formats
        .get(EVENT)
        .into_iter()
        .flat_map(|event| event.content.layouts());
    layouts
        .flat_map(|layout| layout.fields.values())
        .filter_map(|field| Some((field.key.as_ref()?.value, field)))
        .collect()
}
