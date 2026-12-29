//! Where the fields of a message are, and what the bytes say.

use skylight_idl::ast::Common;
use skylight_idl::decode::decode;
use skylight_idl::definitions::{Bytes, Way};
use skylight_idl::layout::{ItemType, Role};
use skylight_idl::value::Value;

use crate::support::{Set, bytes, list, offsets, size, text, values, with_layouts};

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
fn good_definitions_have_no_problems() {
    assert_eq!(Set::new().problems(), [""; 0]);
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
fn a_message_of_varying_length_is_read() {
    with_layouts(&Set::new(), |layouts| {
        let routine = &layouts.definitions.routines["SetName"].content.routine;
        let message = layouts.message(routine, Way::Request);
        let message = message.expect("a layout").expect("a request");
        let mut data = bytes(
            "00110080 44000000 00000000 00000000 00000000 65000000 01000000 00000000 00000000 \
             01010001 2a000000 00000000 01000000 00000000 03000000 61620000 2a000000",
        );
        let list = bytes(
            "62706c6973743030 09 08 0000000000000101 0000000000000001 0000000000000000 \
             0000000000000009",
        );
        let memory = [Bytes(list)];
        let pieces = decode(&layouts.types, &message, &data, &memory).expect("its pieces");
        let named: Vec<_> = message
            .parts
            .iter()
            .map(|part| &part.name)
            .zip(&pieces)
            .collect();
        let value = |name: &str| {
            let found = named.iter().find(|(own, _)| *own == name);
            found.and_then(|(_, piece)| piece.value.clone())
        };
        assert_eq!(value("key"), Some(text("ab")));
        assert_eq!(value("value_size"), Some(Value::Integer(42)));
        assert_eq!(value("value"), Some(text("true")));

        let error = |data: &[u8], memory: &[Bytes]| {
            let error = decode(&layouts.types, &message, data, memory);
            error.expect_err("an error").to_string()
        };
        data.extend([0; 4]);
        assert_eq!(
            error(&data, &memory),
            "the fields end at 68, the message at 72"
        );
        assert_eq!(
            error(&data[..66], &memory),
            "the message ends before `value_size` does"
        );
        let no_list = [Bytes(b"bplist00 but no more".to_vec())];
        assert!(error(&data[..68], &no_list).starts_with("this is no property list: "));
    });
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
    let values = values(&Set::new(), "GetPoints", 0);
    let point = |x, y| list([Value::Integer(x), Value::Integer(y)]);
    assert_eq!(values["from"], point(1, 2));
    assert_eq!(values["points"], list([point(1, 2), point(3, -1)]));
    assert_eq!(values["count"], Value::Integer(2));
}

#[test]
fn what_messages_say() {
    let set = Set::new();
    let drawn = values(&set, "DrawArea", 0);
    assert_eq!(drawn["shape"], text("empty"));
    assert_eq!(drawn["scale"], Value::Float(0.44));
    let named = values(&set, "GetName", 0);
    assert_eq!(named["name"], text("ab"));
    assert_eq!(named["tags"], Value::Integer(0x800));
    // The memory of a cut vector says nothing.
    assert!(values(&set, "SetName", 0).contains_key("value"));
    assert!(!values(&set, "SetName", 1).contains_key("value"));
    assert_eq!(
        values(&set, "SetArea", 0)["area"],
        text("1270×24 at (10, 0)")
    );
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
            "/// A.\n#[binary]\nstruct Flags { #[binary, plain] a: u8, #[binary, plain] b: [u8; 5] }\n",
        );
    with_layouts(&set, |layouts| {
        let words = |name| {
            layouts
                .types
                .on_wire(&ItemType::Named(name))
                .expect("words")
                .to_string()
        };
        assert_eq!(words("ThingId"), "u32");
        assert_eq!(words("Uuid"), "u8[16]");
        assert_eq!(words("Point"), "i32[2]");
        assert_eq!(words("Frame"), "24 bytes");
        // Every field starts at a multiple of 4.
        assert_eq!(words("Flags"), "u8[12]");
        let error = layouts.types.on_wire(&ItemType::Named("Region"));
        assert_eq!(
            error.expect_err("an error").to_string(),
            "`Region` is a `blob`, whose size varies"
        );
    });
}

#[test]
fn a_type_can_not_be_a_part_of_itself() {
    let around = |name: &str, inner: &str| {
        format!("/// A.\n#[binary]\nstruct {name} {{ #[binary] a: {inner} }}\n")
    };
    let problems = Set::new()
        .with("types/One.sky", &around("One", "Two"))
        .with("types/Two.sky", &around("Two", "One"))
        .problems();
    assert_eq!(
        problems,
        [
            "types/One.sky: `One` is a part of itself",
            "types/Two.sky: `One` is a part of itself",
        ]
    );
}

#[test]
fn a_size_can_be_too_large() {
    let path = "routines/things/GetPoints.sky";
    for times in ["1073741824", "18446744073709551615"] {
        let set = Set::new().replace(path, "[u32; 2]", &format!("[u32; {times}]"));
        let problems = set.problems();
        assert!(
            problems.contains(&format!("{path}: this is larger than 4294967295 bytes")),
            "{problems:?}"
        );
    }
}

#[test]
fn facts_stay_with_their_definition() {
    let (definitions, _) = Set::new().loaded();
    let facts = |name: &str| definitions.types[name].content.facts().count();
    assert_eq!((facts("Tags"), facts("Mode")), (1, 0));
}
