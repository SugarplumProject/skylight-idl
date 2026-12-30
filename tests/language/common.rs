//! Facts, rules and unknowns (rules K1 to K5).

use crate::support::Place::*;
use crate::support::check;

#[test]
fn facts_and_conditions() {
    check(&[
        (
            Facts,
            r#""A.","#,
            &[
                "4:9: no evidence: a fact starts with `#[recorded]`, `#[binary]`, `#[tested]`, `#[inferred]` or `#[header]`",
            ],
        ),
        (
            Facts,
            "/// A.\n#[binary] \"A.\",",
            &["4:9: a fact has no `///` text"],
        ),
        (
            Facts,
            "#[binary] x,",
            &["4:19: expected a fact in quotation marks, found `x`"],
        ),
        (
            Facts,
            r#"#[binary, hex] "A.","#,
            &["4:19: a fact has no `hex`"],
        ),
        (
            Facts,
            r#"#[binary] "A." holds { { a: 1 } => { b: 2 } count 3 },"#,
            &[],
        ),
        // Fields of a struct (K3).
        (
            Facts,
            r#"#[binary] "A." holds { { size.width: 1, reply.frame.at.x: 2 } => { size.height: 2 } count 3 },"#,
            &[],
        ),
        (
            Facts,
            r#"#[binary] "A." holds { { size.: 1 } => { b: 2 } count 3 },"#,
            &["4:39: expected a name, found `:`"],
        ),
        (
            Facts,
            r#"#[binary] "A." holds { a: 1 => { b: 2 } count 3 },"#,
            &["4:32: expected `{`, found `a`"],
        ),
        (
            Facts,
            r#"#[binary] "A." holds { { } => { b: 2 } count 3 },"#,
            &["4:32: nothing is in these braces"],
        ),
        (
            Facts,
            r#"#[binary] "A." holds { { a: 1 } { b: 2 } count 3 },"#,
            &["4:41: expected `=>`, found `{`"],
        ),
        (
            Facts,
            r#"#[binary] "A." holds { { a: 1 } => { b: 2 } },"#,
            &["4:53: expected `count`, found `}`"],
        ),
        (
            Facts,
            r#"#[binary] "A." holds { { a: 1 } => { b: 2 } in 3 },"#,
            &["4:53: expected `count`, found `in`"],
        ),
        (
            Facts,
            r#"#[binary] "A." holds { { a: 1 } => { b: 2 } count 3 in dock },"#,
            &["4:64: expected the name of a recording in quotation marks, found `dock`"],
        ),
        (
            Facts,
            r#"#[binary] "A." holds { { a: x } => { b: 2 } count 3 },"#,
            &["4:37: expected a number or a text in quotation marks, found `x`"],
        ),
        (
            Facts,
            r#"#[binary] "A." holds { { a: 1, a: 2 } => { b: 2 } count 3 },"#,
            &["4:40: `a` is there twice"],
        ),
        (
            Facts,
            r#"#[binary] "A." holds { { a: 1 b: 2 } => { b: 2 } count 3 },"#,
            &["4:39: expected `,` or `}`, found `b`"],
        ),
        (
            Facts,
            r#"#[binary] "A." holds { { a 1 } => { b: 2 } count 3 },"#,
            &["4:36: expected `:`, found `1`"],
        ),
        (
            Facts,
            r#"#[binary] "A." holds { { a: 1.5, reply.b: "x" } => { b: 2 } count 3 in "dock" },"#,
            &[],
        ),
        (
            Enum,
            r#"facts { #[binary] "A." holds { { a: 1 } => { b: 2 } count 3 } }"#,
            &["4:28: only a fact of a routine has `holds`"],
        ),
    ]);
}

#[test]
fn rules_and_unknowns() {
    check(&[
        (
            Rules,
            r#"#[binary] server must do_it { "A." }"#,
            &["4:19: no text: a rule starts with a `///` text"],
        ),
        (
            Rules,
            "/// A.\nserver must do_it { \"A.\" }",
            &[
                "5:9: no evidence: a rule starts with `#[recorded]`, `#[binary]`, `#[tested]`, `#[inferred]` or `#[header]`",
            ],
        ),
        (
            Rules,
            "/// A.\n#[binary] kernel must do_it { \"A.\" }",
            &["5:19: expected `server` or `client`, found `kernel`"],
        ),
        (
            Rules,
            "/// A.\n#[binary] server shall do_it { \"A.\" }",
            &["5:26: expected `must`, `should` or `may`, found `shall`"],
        ),
        (
            Rules,
            "/// A.\n#[binary] server may not do_it { \"A.\" }",
            &["5:30: no rule says `may not`: write `must not`"],
        ),
        (
            Rules,
            "/// A.\n#[binary] server must do-it { \"A.\" }",
            &["5:33: a name has no hyphen"],
        ),
        (
            Rules,
            "/// A.\n#[binary] server must not { \"A.\" }",
            &["5:35: expected the id of a rule, found `{`"],
        ),
        (
            Rules,
            "/// A.\n#[binary] server must not not { \"A.\" }",
            &["5:35: no rule can have the id `not`"],
        ),
        (
            Rules,
            "/// A.\n#[binary] server must DoIt { \"A.\" }",
            &[
                "5:31: `DoIt` can't be the id of a rule: it starts with a small letter, and has only small letters, digits and `_`",
            ],
        ),
        (
            Rules,
            "/// A.\n#[binary] server must do_it { }",
            &["5:39: expected what to do, in quotation marks, found `}`"],
        ),
        (
            Rules,
            "/// A.\n#[binary] server must do_it { \"A.\", }",
            &["5:43: expected `}`, found `,`"],
        ),
        (
            Rules,
            "/// A.\n#[binary] server must do_it { \"A.\" },",
            &["5:45: a block has no comma behind it"],
        ),
        (
            Rules,
            "/// A.\n#[binary] server must do_it { \"A.\" } /// A.\n#[binary] client may do_it { \"A.\" }",
            &["6:30: `do_it` is there twice"],
        ),
        (
            Routine,
            r#"unknowns { #[binary] "A." }"#,
            &["3:16: an unknown has no attributes"],
        ),
        (Routine, r#"unknowns { "A.", "A." }"#, &[]),
    ]);
}
