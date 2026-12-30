//! What Rust code calls what the definitions name. The book uses it, and so does everything that writes Rust from the definitions.

/// How the name of a field without one starts. A definition can give a field such a name too, but none does.
const NAMELESS: &str = "unknown_";

/// The name of a field: that of the definition, except for the one that is a keyword of Rust.
#[must_use]
pub fn field(name: &str) -> &str {
    if name == "type" { "kind" } else { name }
}

/// The name of a field that has none: `unknown_36`, by its place.
#[must_use]
pub fn nameless(place: impl std::fmt::Display) -> String {
    format!("{NAMELESS}{place}")
}

/// Whether a field has a name that [`nameless`] made.
#[must_use]
pub fn is_nameless(name: &str) -> bool {
    name.starts_with(NAMELESS)
}

/// The type of the reply of a routine. That of the request has the name of the routine.
#[must_use]
pub fn reply(routine: &str) -> String {
    format!("{routine}Reply")
}

/// The type of a record of the event stream.
#[must_use]
pub fn record(format: &str) -> String {
    format!("{format}Record")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_has_a_name_that_rust_can_have() {
        assert_eq!((field("type"), field("types")), ("kind", "types"));
        assert_eq!(nameless(36), "unknown_36");
        assert!(is_nameless("unknown_36") && !is_nameless("known"));
        assert_eq!(
            (reply("GetThing").as_str(), record("Event").as_str()),
            ("GetThingReply", "EventRecord")
        );
    }
}
