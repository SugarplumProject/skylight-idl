//! What the counts of the recordings and the numbers in front of a string say, without the export.

use skylight_idl::definitions::{AllSeen, SeenValues, Way};
use skylight_idl::layout::StringWord;
use skylight_idl::value::Value;
use skylight_idl::words::Evidence;

use crate::support::{Set, text, with_layouts};

const COUNTS: &str = "counts/one.toml";

/// The set with a second recording, whose counts are these.
fn twice(counts: &str) -> Set {
    let set = Set::new();
    let recordings = set.text("recordings.toml");
    let second = recordings.replace("[one]", "[two]");
    set.with("recordings.toml", &format!("{recordings}\n{second}"))
        .with("counts/two.toml", counts)
}

#[track_caller]
fn check(set: &Set, field: &str, wanted: Option<&AllSeen<'_>>) {
    let (definitions, _) = set.loaded();
    let found = definitions.seen("GetName", Way::Reply, field);
    assert_eq!(found.as_ref(), wanted);
}

#[test]
fn the_values_of_all_recordings_are_put_together() {
    let (empty, ab, other) = (text(""), text("ab"), text("x"));
    let each = |values: &[_], not_saved| AllSeen {
        values: SeenValues::Each(values.to_vec()),
        not_saved,
    };
    let one = each(&[(&empty, 2), (&ab, 1)], 0);
    check(&Set::new(), "name", Some(&one));
    check(&Set::new(), "tags", None);

    let both = "[GetName]\nsamples = 6\n[GetName.reply]\nname = { values = [[\"ab\", 5], [\"x\", 2]], not_saved = 3 }\n";
    // Those with the same number stay in the order of the recordings.
    let wanted = each(&[(&ab, 6), (&empty, 2), (&other, 2)], 3);
    check(&twice(both), "name", Some(&wanted));
}

#[test]
fn many_values_are_only_a_number() {
    let distinct = |number, at_least| AllSeen {
        values: SeenValues::Distinct { number, at_least },
        not_saved: 0,
    };
    // One recording has only a number, so there can be more than the larger one.
    let number = "[GetName]\nsamples = 60\n[GetName.reply]\nname = { distinct = 50 }\n";
    check(&twice(number), "name", Some(&distinct(50, true)));
    let set = Set::new().replace(COUNTS, "values = [[\"ab\", 1], [\"\", 2]]", "distinct = 50");
    check(&set, "name", Some(&distinct(50, false)));
    // Both have all their values, and together they are too many.
    let values: Vec<_> = (0..7)
        .map(|value| format!("[{}, 1]", Value::Integer(value)))
        .collect();
    let values = format!(
        "[GetName]\nsamples = 7\n[GetName.reply]\nname = {{ values = [{}] }}\n",
        values.join(", ")
    );
    check(&twice(&values), "name", Some(&distinct(9, false)));
}

#[test]
fn only_one_error_with_a_code_has_the_requests() {
    let (definitions, _) = Set::new().loaded();
    let routine = &definitions.routines["GetName"].content.routine;
    let errors = routine.errors().expect("two errors");
    let refused: Vec<Vec<_>> = errors
        .values()
        .map(|error| definitions.refused_with(routine, error).collect())
        .collect();
    assert_eq!(refused, [vec![("one", 1)], vec![]]);
}

#[test]
fn the_numbers_in_front_of_a_string_have_texts() {
    let words = |routine: &str, way| {
        with_layouts(&Set::new(), |layouts| {
            let routine = &layouts.definitions.routines[routine].content.routine;
            let message = layouts.message(routine, way).expect("a layout");
            let message = message.expect("a message");
            let words = message
                .fields()
                .filter_map(|(_, field)| field.string_word(way));
            words.collect::<Vec<_>>()
        })
    };
    let word = |text: &str, is_ignored| StringWord {
        text: text.to_owned(),
        is_ignored,
        evidence: Evidence::Binary,
    };
    assert_eq!(
        words("GetName", Way::Reply),
        [
            word("The string's offset word. It is not initialized.", true),
            word("Length of `name` with its NUL, at most 8.", false),
        ]
    );
    assert_eq!(
        words("SetName", Way::Request)[0],
        word(
            "The string's offset word. The server does not read it.",
            true
        )
    );
    assert_eq!(words("GetThing", Way::Request), []);
}
