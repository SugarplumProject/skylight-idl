//! The formats that this tool knows by name: `Region`, `Event` and `EventStream`, with `Notification` as a record in one.
//!
//! The language can say what these formats have in them, but not yet how to read them: that a region's bands have as many edges as
//! their count says, that an event's field starts with its key, and which record a stream has next. So this module knows it, and
//! nothing else does. It goes when the definitions can say it themselves (SugarplumProject/sugarplum#224). Only the names of the
//! fields come from the definitions.

use std::collections::BTreeMap;

use crate::ast::Field;
use crate::definitions::Definitions;

/// The format with the fields of an event. Fields of other formats can have only a key of one.
pub(crate) const EVENT: &str = "Event";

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
