//! The checks that need the whole file (C2). What each finds in a piece of a file is with the rule that it belongs to.

use skylight_idl::checks::check;

use crate::support::Place::Request;
use crate::support::{errors, parsed};

/// The messages for a file with this name.
fn messages(name: &str, text: &str) -> Vec<String> {
    let errors = check(&parsed(text), Some(name));
    errors.into_iter().map(|error| error.message).collect()
}

#[test]
fn c2_the_file_has_the_name_of_its_item() {
    let text = "/// A.\nroutine MoveThings = 1 on session -> none;\n";
    assert_eq!(messages("MoveThings.sky", text), [""; 0]);
    assert_eq!(
        messages("MoveThing.sky", text),
        ["the file is named `MoveThing.sky`, and its item `MoveThings`"]
    );
    assert_eq!(
        messages("MoveThings.txt", text),
        ["the file is named `MoveThings.txt`, and its item `MoveThings`"]
    );
}

#[test]
fn v1_only_the_file_with_the_version_has_one() {
    assert_eq!(messages("syntax.sky", "syntax 1;\n"), [""; 0]);
    assert_eq!(
        messages("MoveThing.sky", "syntax 1;\n"),
        ["the version is in a file of its own, `syntax.sky`"]
    );
    assert_eq!(
        messages("syntax.sky", "/// A.\n#[binary]\nid ThingId: u32;\n"),
        ["`syntax.sky` holds only the version, such as `syntax 1;`"]
    );
}

#[test]
fn e4_the_checks_report_all_they_find_in_the_order_of_the_file() {
    let text = Request.file(
        "#[binary] size: SizeOf<gone>,\n#[binary] a: u32,\n#[binary] a: u32,\n#[binary] b: CountOf<b>,",
    );
    assert_eq!(
        errors(&text),
        [
            "4:32: no other field `gone` in this `request`",
            "6:19: `a` is there twice",
            "7:30: no other field `b` in this `request`",
        ]
    );
}
