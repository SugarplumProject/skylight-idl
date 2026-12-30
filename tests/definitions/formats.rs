//! The formats: how their examples are read, and what can be wrong with them.

use std::collections::BTreeSet;

use skylight_idl::decode::{FormatPiece, examples, read_format};
use skylight_idl::layout::{Layouts, Place};
use skylight_idl::value::Value;

use crate::support::{Set, broken, bytes, list, text, with_layouts};

const EVENT: &str = "formats/Event.sky";
const REGION: &str = "formats/Region.sky";
const STREAM: &str = "formats/EventStream.sky";
const NOTIFICATION: &str = "formats/Notification.sky";
const BOARD: &str = "formats/Board.sky";
const WAKEUP: &str = "vectors/Wakeup.toml";

/// The bytes of a format's only example.
#[track_caller]
fn example(layouts: &Layouts<'_>, format: &str) -> Vec<u8> {
    let examples = examples(layouts, format).expect("examples");
    let [(_, data)] = examples[..] else {
        panic!("{} examples", examples.len());
    };
    data.to_vec()
}

/// The names and the values of the pieces.
fn said(pieces: &[FormatPiece<'_, '_>]) -> Vec<(String, Option<Value>)> {
    let said = |piece: &FormatPiece<'_, '_>| (piece.name.clone(), piece.value.clone());
    pieces.iter().map(said).collect()
}

#[track_caller]
fn error(layouts: &Layouts<'_>, format: &str, data: &[u8]) -> String {
    let error = read_format(layouts, format, data).expect_err("an error");
    error.to_string()
}

#[test]
fn every_example_is_read_to_its_last_byte() {
    with_layouts(&Set::new(), |layouts| {
        let mut seen = BTreeSet::new();
        for name in layouts.definitions.formats.keys() {
            for (_, data) in examples(layouts, name).expect("examples") {
                let pieces = read_format(layouts, name, data).expect("its pieces");
                let all: Vec<u8> = pieces
                    .iter()
                    .flat_map(|piece| piece.data)
                    .copied()
                    .collect();
                assert_eq!(all, data, "{name}");
                seen.insert(name.as_str());
            }
        }
        assert_eq!(
            Vec::from_iter(seen),
            ["Event", "EventStream", "Notification", "Region", "Wakeup"]
        );
    });
}

#[test]
fn the_words_of_a_region_have_names() {
    with_layouts(&Set::new(), |layouts| {
        let data = example(layouts, "Region");
        let pieces = read_format(layouts, "Region", &data).expect("its pieces");
        let names: Vec<_> = pieces.iter().map(|piece| piece.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "start", "count", "y", "count", "x", "x", "y", "count", "end"
            ]
        );
        assert_eq!(error(layouts, "Region", &data[..8]), "this is no region");
        assert_eq!(error(layouts, "Region", &[]), "this is no region");
    });
}

#[test]
fn the_fields_of_an_event_are_found_by_their_key() {
    with_layouts(&Set::new(), |layouts| {
        let read = |data: &[u8]| said(&read_format(layouts, "Event", data).expect("its pieces"));
        let data = example(layouts, "Event");
        let number = |number| Some(Value::Integer(number));
        let place = list([Value::Float(640.0), Value::Float(400.0)]);
        let wanted = [
            ("format", number(3)),
            ("type", number(8)),
            // A field without a name is named after its number.
            ("unknown_53", number(3)),
            ("location", Some(place)),
            ("lines", number(-1)),
            ("device_event", Some(text("010203"))),
        ];
        assert_eq!(
            read(&data),
            wanted.map(|(name, value)| (name.to_owned(), value))
        );

        // One without a definition is too, in another way.
        let undefined = read(&bytes("00000003 c8400100 07000000"));
        assert_eq!(undefined[1], ("field_200".to_owned(), number(7)));

        let ends = "the event ends before its field 109 does";
        assert_eq!(error(layouts, "Event", &data[..data.len() - 1]), ends);
        let wrong_type = [&data[..4], &bytes("35800100 03000000")].concat();
        assert_eq!(
            error(layouts, "Event", &wrong_type),
            "field 53 has values of type 8"
        );
        assert_eq!(
            error(layouts, "Event", &data[..2]),
            "the event ends before its format word does"
        );
        assert_eq!(
            error(layouts, "Event", &data[..6]),
            "the event ends in a key"
        );
        assert_eq!(
            error(layouts, "EventStream", &[0; 7]),
            "the stream ends in the middle of a record"
        );
        assert_eq!(
            error(layouts, "EventStream", &bytes("02000000 00000000")),
            "no kind of record 2"
        );
    });
}

#[test]
fn the_other_records_of_a_stream_are_found_next_to_an_unknown_one() {
    let set = Set::new().replace(
        "vectors/GetEvents.toml",
        "00000000 2f000000",
        "02000000 2f000000",
    );
    with_layouts(&set, |layouts| {
        assert!(examples(layouts, "Event").expect("examples").is_empty());
        assert!(!example(layouts, "Notification").is_empty());
        let stream = example(layouts, "EventStream");
        assert_eq!(
            error(layouts, "EventStream", &stream),
            "no kind of record 2"
        );
    });
}

#[test]
fn an_event_can_have_bytes_and_signed_integers() {
    with_layouts(&Set::new(), |layouts| {
        // The bytes have no padding, whatever their number.
        let event = bytes("00000003 6d100300 010203 0b400100 ffffffff");
        let pieces = read_format(layouts, "Event", &event).expect("its pieces");
        let values: Vec<_> = pieces.into_iter().filter_map(|piece| piece.value).collect();
        assert_eq!(
            values,
            [Value::Integer(3), text("010203"), Value::Integer(-1)]
        );
        // A list has as many as there are, also none.
        for (event, wanted) in [
            (
                "00000003 52400200 61000000 62000000",
                list([Value::Integer(0x61), Value::Integer(0x62)]),
            ),
            ("00000003 52400000", list([])),
        ] {
            let event = bytes(event);
            let pieces = read_format(layouts, "Event", &event).expect("its pieces");
            assert_eq!(pieces[1].value, Some(wanted));
        }
        let error = |event: &str| error(layouts, "Event", &bytes(event));
        assert_eq!(
            error("00000003 6d400100 01000000"),
            "field 109 has 1 u32, and its definition says 1 u8"
        );
        assert_eq!(
            error("00000003 38400200 01000000 02000000"),
            "field 56 has 2 u32, and its definition says 2 big-endian f32"
        );
    });
}

#[test]
fn a_page_has_gaps() {
    with_layouts(&Set::new(), |layouts| {
        let board = &layouts.definitions.formats["Board"].content;
        let size = board.page().and_then(|page| page.size.as_ref());
        let page = board.layouts().next().expect("a layout");
        let block = layouts.block(page, size).expect("its parts");
        let parts: Vec<_> = block
            .iter()
            .map(|part| (part.field.is_some(), part.place, part.size))
            .collect();
        let at = |offset| Place::Offset(Some(offset));
        assert_eq!(
            parts,
            [
                (false, at(0), Some(0x10)),
                (true, at(0x10), Some(6)),
                (false, at(0x16), Some(2)),
                (true, at(0x18), Some(4)),
                (false, at(0x1c), Some(0x24)),
            ]
        );
    });
}

#[test]
fn an_event_field_elsewhere_is_that_of_event() {
    with_layouts(&Set::new(), |layouts| {
        let layout = layouts.definitions.formats["ThingEvents"]
            .content
            .layouts()
            .next()
            .expect("a layout");
        let block = layouts.block(layout, None).expect("its parts");
        let fields: Vec<_> = block
            .iter()
            .filter_map(|part| part.field)
            .map(|field| {
                let has_type = field.ty().is_some();
                (field.name(), has_type, field.event.is_some())
            })
            .collect();
        assert_eq!(
            fields,
            [
                (Some("type"), true, true),
                (Some("location"), true, true),
                (None, true, true),
                // One that has a type of its own keeps it.
                (Some("distance"), true, false),
            ]
        );
    });
    let things = "formats/ThingEvents.sky";
    broken(
        things,
        "_ = 55",
        "_ = 54",
        "`Event` has no field 54 with a type",
    );
}

#[test]
fn mistakes_are_problems() {
    broken(
        "formats/Wakeup.sky",
        "message Wakeup",
        "letter Wakeup",
        "Wakeup.sky: ",
    );
    broken(REGION, "from server, client", "from me", "Region.sky: ");
    broken(
        REGION,
        "[\"Each band\"]",
        "[\"Each hand\"]",
        "no layout \"Each hand\" in this file",
    );
    broken(
        REGION,
        "#[recorded, plain] x",
        "#[sure] x",
        "no attribute `sure`",
    );
    broken(
        EVENT,
        "type: EventType",
        "type: Tags",
        "field 55 has 1 u32, and its definition says 1 u64",
    );
    broken(
        EVENT,
        "lines: i32 = 11",
        "lines: i32 = 55",
        "the field 55 is there twice",
    );
    // In another layout too.
    broken(
        EVENT,
        "lines: i32 = 11",
        "location: i32 = 11",
        "the field `location` is there twice",
    );
    broken(
        STREAM,
        "SizeOf<record>",
        "SizeOf<rest>",
        "no other field `rest`",
    );
    broken(
        NOTIFICATION,
        "It counts up.",
        "0 in every sample.",
        "the values that were seen go in `seen`",
    );
    broken(
        NOTIFICATION,
        "/// It counts up.\n",
        "",
        "it needs a `///` text, `unknown`, values, or a type",
    );
    broken(
        BOARD,
        "offset = 0x18",
        "offset = 0x14",
        "`count` starts before the field in front of it ends",
    );
    broken(
        BOARD,
        "size: 0x40",
        "size: 0x18",
        "the fields end at 28, and there are 24 bytes",
    );
    broken(
        BOARD,
        "GetBoard.board",
        "GetBoards.board",
        "`GetBoards.board` is no port in a reply",
    );
    broken(
        BOARD,
        "GetBoard.board",
        "GetEvents.events",
        "`GetEvents.events` is no port in a reply",
    );
    broken(
        EVENT,
        "#[recorded, plain] key: u32",
        "#[recorded, plain] _: u32",
        "only an `unknown` field can be without a name",
    );
    broken(
        EVENT,
        ", plain] text: [u32]",
        "] text: [Mood]",
        "no type `Mood`",
    );
    broken(
        EVENT,
        "\"GetEvents.both\"",
        "\"GetEvents.none\"",
        "`GetEvents.none` is no vector with one piece of memory",
    );
    broken(
        EVENT,
        "\"GetEvents.both\"",
        "\"GetThing.seven\"",
        "`GetThing.seven` is no vector with one piece of memory",
    );
    broken(
        STREAM,
        "record: bytes",
        "record: ThingId",
        "has other fields than a kind, a length and a record",
    );
    broken(
        REGION,
        "#[recorded, plain] y:",
        "#[recorded, plain] why:",
        "can't read the example `box`: no field `y`",
    );
    broken(
        NOTIFICATION,
        "rest: bytes",
        "rest: ThingId",
        "it ends before `rest` does",
    );
    broken(
        NOTIFICATION,
        "rest: bytes",
        "rest: Mode",
        "does not cover all of its 10 bytes",
    );
}

#[test]
fn the_fields_of_a_stream_have_an_order() {
    let set = Set::new();
    let text = set.text(STREAM);
    let record = "        /// The event or the notification.\n        #[recorded] record: bytes,\n";
    assert!(text.contains(record), "{text}");
    let without = text.replacen(record, "", 1);
    let start = "layout \"Each record\" {\n";
    let swapped = without.replacen(start, &format!("{start}{record}"), 1);
    let problems = set.with(STREAM, &swapped).problems();
    let expected = "has other fields than a kind, a length and a record";
    assert!(
        problems.iter().any(|each| each.contains(expected)),
        "{problems:?}"
    );
}

#[test]
fn a_message_names_no_port() {
    broken(
        WAKEUP,
        "00000000 00000000\"",
        "030a0000 00000000\"",
        "`wakeup`: it has a port name or an address",
    );
    broken(
        WAKEUP,
        "18000000 00000000",
        "18000000 01000000",
        "`wakeup`: it has a port name or an address",
    );
    broken(
        WAKEUP,
        "18000000",
        "19000000",
        "it is 24 bytes, and its header does not say so",
    );
    let short = " 18000000 00000000 00000000 00000000 00000000";
    broken(
        WAKEUP,
        short,
        "",
        "it is 4 bytes, and its header does not say so",
    );
    broken(WAKEUP, "message =", "request =", "no `message`");
    broken(
        WAKEUP,
        "message =",
        "status = 1\nmessage =",
        "has only a `message`, and is no call",
    );
}

#[test]
fn a_message_with_descriptors_has_them() {
    let expected = "`wakeup`: its header says that it has memory or ports, and they are not there";
    broken(WAKEUP, "13001300", "13001380", expected);
    // A number of 0, and a descriptor of which only the start is there.
    let end = "00000000 00000000\"";
    broken(
        WAKEUP,
        &format!("13001300 18000000 00000000 00000000 {end}"),
        "13001380 1c000000 00000000 00000000 00000000 00000000 00000000\"",
        expected,
    );
    broken(
        WAKEUP,
        &format!("13001300 18000000 00000000 00000000 {end}"),
        "13001380 24000000 00000000 00000000 00000000 00000000 01000000 00000000 00000000\"",
        expected,
    );
}
