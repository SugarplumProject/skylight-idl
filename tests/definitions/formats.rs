//! The formats: how their examples are read.

use std::collections::BTreeSet;

use skylight_idl::decode::{FormatPiece, examples, read_format};
use skylight_idl::layout::{Layouts, Place};
use skylight_idl::value::Value;

use crate::support::{Set, bytes, list, text, with_layouts};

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
fn said(pieces: &[FormatPiece<'_>]) -> Vec<(String, Option<Value>)> {
    let said = |piece: &FormatPiece<'_>| (piece.name.clone(), piece.value.clone());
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
