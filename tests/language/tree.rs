//! Reading a definition from the tree, as another program does.

use skylight_idl::ast::{Common, Content, FieldType, Item, Level, Senders, Wire, WireItem};
use skylight_idl::words::{Evidence, NameSource, NumberType};

use crate::support::parsed;

fn item(text: &str) -> Item {
    match parsed(text).content.value {
        Content::Item(item) => *item,
        Content::Version(_) => panic!("no item"),
    }
}

#[test]
fn a_routine() {
    let item = item(
        "/// A.\nroutine MoveThing = 0x10 on session { request { #[tested, max = 8, tally = false, note = \"N.\"] a: u32, \
         #[binary] b: CountOf<a> } reply { /// C.\n#[recorded, unknown] c: u8 } errors { /// E.\n#[binary] 1001 } \
         rules { /// W.\n#[binary] server should not do_it { \"do it\" } } facts { #[header] \"F.\" } }",
    );
    let texts: Vec<_> = item.facts().map(|fact| fact.text.value.as_str()).collect();
    assert_eq!(texts, ["F."]);
    let rule = item.rules().next().expect("a rule");
    assert_eq!(rule.level, Level::ShouldNot);
    assert_eq!(item.unknowns().count(), 0);
    let Item::Routine(routine) = item else {
        panic!("a routine")
    };
    assert_eq!(routine.id.value, 16);
    let fields: Vec<_> = routine.request().expect("a request").values().collect();
    let attributes = &fields[0].front.attributes;
    assert_eq!(fields[0].front.evidence(), Some(Evidence::Tested));
    assert_eq!((attributes.tally(), attributes.hex()), (Some(false), None));
    assert_eq!(attributes.max().expect("a maximum").value, 8);
    assert_eq!(attributes.note().expect("a note").value, "N.");
    assert!(matches!(&fields[1].ty, Some(FieldType::CountOf(name)) if name.value == "a"));
    let reply = routine
        .reply()
        .expect("a reply")
        .values()
        .next()
        .expect("a field");
    assert!(reply.front.is_unknown() && !reply.front.is_ignored());
    let errors = routine.errors().expect("errors");
    assert_eq!(
        errors
            .values()
            .map(|error| error.code.value)
            .collect::<Vec<_>>(),
        [1001]
    );
}

#[test]
fn a_type() {
    let item = item(
        "/// A.\n#[binary, apple = \"T\", source = community, found_in = \"P\"]\nenum Mode: u32 { #[binary] ON = 1, \
         /// O.\n#[binary] others, #[binary] lifetime { made_by: \"M.\" } }",
    );
    assert_eq!(item.name().value, "Mode");
    let Item::Type(definition) = item else {
        panic!("a type")
    };
    let attributes = &definition.front.attributes;
    assert_eq!(attributes.source(), Some(NameSource::Community));
    assert_eq!(attributes.apple().expect("a name").value, "T");
    assert_eq!(definition.values().count(), 1);
    assert_eq!(definition.fields().count(), 0);
    assert_eq!(
        definition
            .others()
            .and_then(|front| front.text.as_ref())
            .expect("a text")
            .value,
        "O."
    );
    assert_eq!(
        definition.lifetime().expect("a lifetime").properties.len(),
        1
    );
}

#[test]
fn what_is_on_the_wire() {
    let wire = |text: &str| match item(&format!("/// A.\n#[binary]\nblob Data: {text};")) {
        Item::Type(definition) => definition.wire.expect("a wire"),
        _ => panic!("a type"),
    };
    let one = wire("u32");
    assert!(matches!(one, Wire::One(WireItem::Number(NumberType::U32))));
    let other = wire("bplist00");
    assert!(matches!(&other, Wire::One(WireItem::Other(name)) if name.value == "bplist00"));
    let times = wire("[u8; 16]");
    assert!(
        matches!(&times, Wire::Times(WireItem::Number(NumberType::U8), times) if times.value == 16)
    );
}

#[test]
fn formats() {
    let Item::Format(board) = item(
        "shmem Board from server { #[binary] page { port: GetBoard.page } layout \"All\" { #[binary, bits(0..=3)] a } \
         examples { \"E\" } }",
    ) else {
        panic!("a format")
    };
    assert_eq!(board.senders, Senders::Server);
    let port = &board.page().expect("a page").port;
    let places = (port.routine.span.start, port.field.span.start);
    assert_eq!(
        (port.routine.value.as_str(), port.field.value.as_str()),
        ("GetBoard", "page")
    );
    assert_eq!(places, (49, 58));
    let layout = board.layouts().next().expect("a layout");
    let field = layout.fields.values().next().expect("a field");
    let bits = field.front.attributes.bits().expect("bits");
    assert_eq!((bits.first.value, bits.last.value), (0, 3));
    assert_eq!(board.examples().count(), 1);
}
