//! Where the fields of a message are, and what the bytes say.

use skylight_idl::ast::Common;
use skylight_idl::definitions::Way;
use skylight_idl::layout::{ItemType, Role};

use crate::support::{Set, offsets, size, with_layouts};

/// The parts of a message with their offsets, and its smallest and its largest size.
#[track_caller]
fn laid_out(routine: &str, way: Way) -> (Vec<(String, String)>, u64, u64) {
    with_layouts(&Set::new(), |layouts| {
        let routine = &layouts.definitions.routines[routine].content.routine;
        let message = layouts.message(routine, way).expect("a layout");
        let message = message.expect("a message");
        (offsets(&message), message.least, message.most)
    })
}

fn pairs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = |(name, offset): &(&str, &str)| ((*name).to_owned(), (*offset).to_owned());
    pairs.iter().map(owned).collect()
}

#[test]
fn offsets_follow_from_order_and_types() {
    let wanted = pairs(&[
        ("header", "0"),
        ("count", "24"),
        ("value", "28"),
        ("NDR", "44"),
        ("key_offset", "52"),
        ("key_length", "56"),
        ("key", "60"),
        ("value_size", "60 + n"),
    ]);
    assert_eq!(laid_out("SetName", Way::Request), (wanted, 64, 80));
    let wanted = pairs(&[
        ("header", "0"),
        ("NDR", "24"),
        ("count", "32"),
        ("things", "36"),
        ("unknown_36", "36 + 4n"),
    ]);
    assert_eq!(laid_out("SetThings", Way::Request), (wanted, 40, 72));
}

#[test]
fn a_byte_is_followed_by_padding() {
    with_layouts(&Set::new(), |layouts| {
        let routine = |name: &str| &layouts.definitions.routines[name].content.routine;
        let reply = layouts.message(routine("GetThing"), Way::Reply);
        let reply = reply.expect("a layout").expect("a reply");
        let [.., mode, padding] = &reply.parts[..] else {
            panic!("no fields");
        };
        assert_eq!(
            (mode.name.as_str(), mode.at, size(mode)),
            ("mode", 36, Some(1))
        );
        assert_eq!(
            (padding.role, padding.at, size(padding)),
            (Role::Padding, 37, Some(3))
        );
        assert_eq!((reply.least, reply.most), (40, 40));
        let none = layouts.message(routine("SetName"), Way::Reply);
        assert!(none.expect("no error").is_none());
    });
}

#[test]
fn a_reply_with_only_a_status_and_one_with_only_a_port() {
    let wanted = pairs(&[("header", "0"), ("NDR", "24"), ("status", "32")]);
    assert_eq!(laid_out("SetArea", Way::Reply), (wanted, 36, 36));
    let wanted = pairs(&[("header", "0"), ("count", "24"), ("board", "28")]);
    assert_eq!(laid_out("GetBoard", Way::Reply), (wanted, 40, 40));
    let wanted = pairs(&[("header", "0")]);
    assert_eq!(laid_out("GetBoard", Way::Request), (wanted, 24, 24));
}

#[test]
fn structures_and_an_array_in_the_memory_of_a_reply() {
    with_layouts(&Set::new(), |layouts| {
        let routine = &layouts.definitions.routines["GetPoints"].content.routine;
        let request = layouts.message(routine, Way::Request);
        let request = request.expect("a layout").expect("a request");
        let fields: Vec<_> = request
            .fields()
            .map(|(part, _)| (part.name.as_str(), part.at, size(part)))
            .collect();
        assert_eq!(fields, [("from", 32, Some(8)), ("unknown_40", 40, Some(8))]);
    });
}

#[test]
fn a_type_in_words() {
    let set = Set::new()
        .with("types/Uuid.sky", "/// A.\n#[binary]\nid Uuid: [u8; 16];\n")
        .with(
            "types/Frame.sky",
            "/// A.\n#[binary]\nstruct Frame { #[binary] at: Point, #[binary] tags: [Tags; 2] }\n",
        )
        .with(
            "types/Flags.sky",
            "/// A.\n#[binary]\nstruct Flags { #[binary] a: u8, #[binary] b: [u8; 5] }\n",
        );
    with_layouts(&set, |layouts| {
        let words = |name| layouts.types.on_wire(ItemType::Named(name)).expect("words");
        assert_eq!(words("ThingId"), "u32");
        assert_eq!(words("Uuid"), "u8[16]");
        assert_eq!(words("Point"), "i32[2]");
        assert_eq!(words("Frame"), "24 bytes");
        // Every field starts at a multiple of 4.
        assert_eq!(words("Flags"), "u8[12]");
        let error = layouts.types.on_wire(ItemType::Named("Region"));
        assert_eq!(
            error.expect_err("an error").to_string(),
            "`Region` is a `blob`, whose size varies"
        );
    });
}

#[test]
fn facts_stay_with_their_definition() {
    let (definitions, _) = Set::new().loaded();
    let facts = |name: &str| definitions.types[name].content.facts().count();
    assert_eq!((facts("Tags"), facts("Mode")), (1, 0));
}
