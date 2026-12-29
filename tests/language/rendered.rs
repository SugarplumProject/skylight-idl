//! Whole errors as a person sees them (E1 to E5).

use skylight_idl::diagnostic::{Color, render_without_place};
use skylight_idl::source::Source;

use crate::support::Place::{self, *};
use crate::support::diagnostics;

/// All errors of a piece.
fn rendered(place: Place, piece: &str) -> String {
    let source = Source::new("things/MoveThing.sky", place.file(piece));
    let errors = diagnostics(source.text());
    let rendered: Vec<_> = errors
        .iter()
        .map(|error| error.render(&source, Color::Off))
        .collect();
    rendered.join("\n")
}

#[test]
fn an_error_with_a_second_place_and_help() {
    assert_eq!(
        rendered(
            Layout,
            "#[recorded] kind = 1,\n#[recorded] _ = 2,\n#[recorded] kind = 0x1,"
        ),
        "\
error: `kind` is there twice
 --> things/MoveThing.sky:5:21
  |
3 |         #[recorded] kind = 1,
  |                     ---- the first one
4 |         #[recorded] _ = 2,
5 |         #[recorded] kind = 0x1,
  |                     ^^^^ the second one
  |
help: use `_` for a field that has no name

error: `0x1` is there twice
 --> things/MoveThing.sky:5:28
  |
3 |         #[recorded] kind = 1,
  |                            - the first one
4 |         #[recorded] _ = 2,
5 |         #[recorded] kind = 0x1,
  |                            ^^^ the second one
"
    );
}

#[test]
fn a_number_without_a_type() {
    assert_eq!(
        rendered(Request, "#[binary] duration: f32,"),
        "\
error: a number needs a type that says what it is
 --> things/MoveThing.sky:4:19
  |
4 |         #[binary] duration: f32,
  |                   ^^^^^^^^
  |
help: name its type, such as `Seconds<f32>` or `Bool<u8>`, or write `#[plain]` for a plain number and `unknown` if it is not known what it is
"
    );
}

#[test]
fn a_place_far_away_leaves_the_lines_between_out() {
    let fields: String = ('a'..='h')
        .map(|name| format!("#[recorded] {name}: Pid,\n"))
        .collect();
    assert_eq!(
        rendered(Request, &format!("{fields}#[recorded] a: Pid,")),
        "\
error: `a` is there twice
  --> things/MoveThing.sky:12:21
   |
 4 |         #[recorded] a: Pid,
   |                     - the first one
...
12 |         #[recorded] a: Pid,
   |                     ^ the second one
   |
help: use `_` for a field that has no name
"
    );
}

#[test]
fn the_first_place_is_the_first_one_in_the_file() {
    assert_eq!(
        rendered(Layout, "#[recorded, bits(0..=3), offset = 4] x,"),
        "\
error: a field has only one of a key, `offset` and `bits`
 --> things/MoveThing.sky:3:34
  |
3 |         #[recorded, bits(0..=3), offset = 4] x,
  |                     -----------  ^^^^^^^^^^
  |                     |
  |                     the first one
"
    );
}

#[test]
fn an_attribute_in_the_wrong_place() {
    assert_eq!(
        rendered(Request, "/// Where it goes.\n#[binary, offset = 4] x: Pid,"),
        "\
error: a message field has no `offset`
 --> things/MoveThing.sky:5:19
  |
5 |         #[binary, offset = 4] x: Pid,
  |                   ^^^^^^^^^^
  |
help: a message field can have `unknown`, `ignored`, `plain`, `hex`, `tally`, `max`, `none` or `note`
"
    );
}

#[test]
fn e5_a_text_that_goes_into_the_next_one() {
    assert_eq!(
        rendered(
            Facts,
            "#[recorded] \"It moves.\",\n#[recorded] \"It is \"new\",\n"
        ),
        "\
error: this text ends with a space: is its closing `\"` missing?
 --> things/MoveThing.sky:5:21
  |
5 |         #[recorded] \"It is \"new\",
  |                     ^^^^^^^^
"
    );
}

#[test]
fn e5_a_text_over_an_empty_line() {
    assert_eq!(
        rendered(
            Facts,
            "#[recorded] \"It moves.,\n\n#[recorded] \"It has no status.\","
        ),
        "\
error: this text has no closing `\"` before the empty line 5
 --> things/MoveThing.sky:4:21
  |
4 |         #[recorded] \"It moves.,
  |                     ^^^^^^^^^^^
"
    );
}

#[test]
fn an_open_brace_at_the_end_of_the_file() {
    assert_eq!(
        rendered(
            File,
            "record Thing from server {\n    facts {\n        #[binary] \"A.\",\n    }"
        ),
        "\
error: expected `}`, found the end of the file
 --> things/MoveThing.sky:4:6
  |
1 | record Thing from server {
  |                          - this brace is still open
...
4 |     }
  |      ^ expected `}`
"
    );
}

#[test]
fn a_routine_that_says_two_things() {
    let text =
        "/// A.\nroutine MoveThing = 1 on session -> status {\n    reply { #[binary] x: Pid }\n}";
    assert_eq!(
        rendered(File, text),
        "\
error: say what comes back in one way: a `reply` block, `-> status` or `-> none`
 --> things/MoveThing.sky:2:9
  |
2 | routine MoveThing = 1 on session -> status {
  |         ^^^^^^^^^                   ------ `status` says one thing
3 |     reply { #[binary] x: Pid }
  |     ----- and `reply` another one
"
    );
}

#[test]
fn an_error_without_a_place() {
    let help = Some("write `syntax 2;` in it");
    assert_eq!(
        render_without_place("no `syntax.sky` here", Some("things"), help, Color::Off),
        "\
error: no `syntax.sky` here
--> things
 |
help: write `syntax 2;` in it
"
    );
}
