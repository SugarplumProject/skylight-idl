//! Files, routines and their blocks (rules G1 to G3 and R1 to R6).

use crate::support::Place::*;
use crate::support::check;

#[test]
fn a_file_has_one_item() {
    check(&[
        (
            File,
            "",
            &["1:1: expected a routine, a type or a format, found the end of the file"],
        ),
        (
            File,
            "// only a comment",
            &["1:18: expected a routine, a type or a format, found the end of the file"],
        ),
        (File, "module X;", &["1:1: no item starts with `module`"]),
        (
            File,
            "/// A.\nroutine MoveThing = 1 on session -> none;\n/// B.\nroutine MoveOther = 2 on session -> none;",
            &["3:1: expected the end of the file, found a `///` text"],
        ),
        (
            File,
            "syntax 2;\nsyntax 2;",
            &["2:1: expected the end of the file, found `syntax`"],
        ),
        (
            File,
            "/// Text.\nsyntax 2;",
            &["1:1: the version has no `///` text"],
        ),
        (
            File,
            "#[binary] syntax 2;",
            &["1:1: the version has no attributes"],
        ),
        (
            File,
            "syntax 0;",
            &["1:8: the syntax has no version 0: this tool knows version 2"],
        ),
        (
            File,
            "syntax 2",
            &["1:9: expected `;`, found the end of the file"],
        ),
        (
            File,
            "syntax one;",
            &["1:8: expected the number of the version, found `one`"],
        ),
    ]);
}

#[test]
fn routines() {
    check(&[
        (
            File,
            "routine MoveThing = 1 on session -> none;",
            &["1:1: no text: a routine starts with a `///` text"],
        ),
        (
            File,
            "/// A.\nroutine moveThing = 1 on session -> none;",
            &[
                "2:9: `moveThing` can't be the name of a routine: it starts with a capital letter, and has only letters and digits",
            ],
        ),
        (
            File,
            "/// A.\nroutine Move_Thing = 1 on session -> none;",
            &[
                "2:9: `Move_Thing` can't be the name of a routine: it starts with a capital letter, and has only letters and digits",
            ],
        ),
        (
            File,
            "/// A.\nroutine MoveThing 1 on session -> none;",
            &["2:19: expected `=`, found `1`"],
        ),
        (
            File,
            "/// A.\nroutine MoveThing = on session -> none;",
            &["2:21: expected the id of the routine, found `on`"],
        ),
        (
            File,
            "/// A.\nroutine MoveThing = 1 -> none;",
            &["2:23: expected `on`, found `->`"],
        ),
        (
            File,
            "/// A.\nroutine MoveThing = 1 on window -> none;",
            &["2:26: expected `service`, `session` or `connection`, found `window`"],
        ),
        (
            File,
            "/// A.\nroutine MoveThing = 1 on session, service, session -> none;",
            &["2:44: `session` is there twice"],
        ),
        (
            File,
            "/// A.\nroutine MoveThing = 1 on session, -> none;",
            &["2:35: expected `service`, `session` or `connection`, found `->`"],
        ),
        (
            File,
            "/// A.\nroutine MoveThing = 1 on session -> nothing;",
            &["2:37: expected `status` or `none`, found `nothing`"],
        ),
        (
            File,
            "/// A.\nroutine MoveThing = 1 on session -> #[binary] status;",
            &["2:37: `status` has no attributes"],
        ),
        (
            File,
            "/// A.\nroutine MoveThing = 1 on session -> #[binary, hex] none;",
            &["2:47: `none` has no `hex`"],
        ),
        (
            File,
            "/// A.\nroutine MoveThing = 1 on session -> none",
            &["2:41: expected `{` or `;`, found the end of the file"],
        ),
        (
            File,
            "/// A.\nroutine MoveThing = 1 on session -> none {}",
            &["2:42: nothing is in these braces"],
        ),
        (
            File,
            "/// A.\nroutine MoveThing = 1 on session -> none {",
            &["2:43: expected `}`, found the end of the file"],
        ),
        (
            File,
            "/// A.\nroutine MoveThing = 1 on session -> none { request { #[binary] a: u32",
            &["2:70: expected `,` or `}`, found the end of the file"],
        ),
        (
            File,
            "/// A.\n#[binary, hex]\nroutine MoveThing = 1 on session -> none;",
            &["2:11: a routine has no `hex`"],
        ),
        (
            Routine,
            r#"layout "A" { #[binary] a: u32 }"#,
            &["3:5: a routine has no `layout`"],
        ),
        (
            Routine,
            "#[binary] request { #[binary] a: u32 }",
            &["3:5: `request` has no attributes"],
        ),
        (
            Routine,
            "/// A.\nrequest { #[binary] a: u32 }",
            &["3:5: `request` has no `///` text"],
        ),
        (Routine, "request {}", &["3:13: nothing is in these braces"]),
        (
            Routine,
            "request { #[binary] a: u32 },",
            &["3:33: a block has no comma behind it"],
        ),
        (
            Routine,
            "request #[binary] a: u32",
            &["3:13: expected `{`, found `#[`"],
        ),
        (
            Routine,
            "requests { #[binary] a: u32 }",
            &[
                "3:5: expected `request`, `reply`, `errors`, `facts`, `rules` or `unknowns`, found `requests`",
            ],
        ),
        (
            Routine,
            "request { #[binary] a: u32, } request { #[binary] a: u32 }",
            &["3:35: `request` is there twice"],
        ),
        (
            Errors,
            "1000,",
            &["4:9: no text: an error starts with a `///` text"],
        ),
        (
            Errors,
            "#[binary] 1000,",
            &["4:19: no text: an error starts with a `///` text"],
        ),
        (
            Errors,
            "/// A.\n#[binary] x,",
            &["5:19: expected the number of an error, found `x`"],
        ),
        (
            Errors,
            "/// A.\n#[binary, hex] 1000,",
            &["5:19: an error has no `hex`"],
        ),
        (
            Errors,
            "/// A.\n#[binary, seen = \"x\"] 1000,",
            &["5:19: an error has no `seen`"],
        ),
    ]);
}

#[test]
fn what_only_the_whole_file_shows() {
    check(&[
        (
            File,
            "/// A.\nroutine MoveThing = 1 on session;",
            &["2:9: say what comes back in one way: a `reply` block, `-> status` or `-> none`"],
        ),
        (
            File,
            "/// A.\nroutine MoveThing = 1 on session -> status { reply { #[binary] a: u32 } }",
            &["2:9: say what comes back in one way: a `reply` block, `-> status` or `-> none`"],
        ),
        (
            Request,
            "#[binary] a: u32, #[binary] a: u32, #[binary] a: SizeOf<a>, #[binary] b: CountOf<b>,",
            &[
                "4:37: `a` is there twice",
                "4:55: `a` is there twice",
                "4:65: no other field `a` in this `request`",
                "4:90: no other field `b` in this `request`",
            ],
        ),
    ]);
}

#[test]
fn commas_and_ends() {
    check(&[
        (
            Request,
            "#[binary] a: u32; #[binary] b: u32,",
            &["4:25: expected `,` or `}`, found `;`"],
        ),
        (
            Request,
            "#[binary] a: u32 // no comma\n#[binary] b: u32,",
            &["5:9: expected `,` or `}`, found `#[`"],
        ),
        (
            Request,
            "#[binary] a: u32 // no comma\n, #[binary] b: u32,",
            &["5:9: the comma comes before the comment behind it"],
        ),
        (
            Facts,
            r#"#[binary] "A \n B","#,
            &[r#"4:22: a backslash is only for `\"` and `\\`"#],
        ),
        (
            Facts,
            r#"#[binary] "A."#,
            &[r#"4:19: this text has no closing `"`"#],
        ),
        (Request, "#[binary] a: u32, @", &["4:27: unexpected `@`"]),
    ]);
}

#[test]
fn a3_the_function_that_sends_it() {
    let with = |attribute: &str| {
        format!("/// A.\n#[{attribute}] routine MoveThing = 1 on session -> none;")
    };
    check(&[
        (File, &with("client = \"SLSMoveThing\""), &[]),
        (File, &with("binary, client = \"SLSMoveThing\""), &[]),
        (
            File,
            &with("client = SLSMoveThing"),
            &["2:12: expected a text for `client` in quotation marks, found `SLSMoveThing`"],
        ),
        (
            Request,
            "#[binary, client = \"SLSMoveThing\"] a: u32,",
            &["4:19: a message field has no `client`"],
        ),
    ]);
}
