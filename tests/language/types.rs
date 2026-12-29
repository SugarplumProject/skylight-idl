//! Types, their values and their blocks (rules Y1 to Y10).

use crate::support::Place::*;
use crate::support::check;

#[test]
fn types() {
    check(&[
        (
            File,
            "/// A.\n#[binary] struct Frame;",
            &["2:18: a struct has fields"],
        ),
        (
            File,
            "/// A.\n#[binary] struct Frame: u32;",
            &["2:23: a struct has no type behind its name: it follows from the fields"],
        ),
        (
            File,
            "/// A.\n#[binary] enum Mode;",
            &["2:20: expected `:`, found `;`"],
        ),
        (
            File,
            "/// A.\n#[binary] enum Port: u32;",
            &["2:16: no definition can have the name `Port`"],
        ),
        (
            File,
            "/// A.\n#[binary] blob Data: [i32] { ON = 1 }",
            &["2:30: expected `lifetime`, `facts`, `rules` or `unknowns`, found `ON`"],
        ),
        (
            File,
            "/// A.\n#[binary] blob Data: [i32; x];",
            &["2:28: expected how many there are, found `x`"],
        ),
        (
            Struct,
            r#"facts { #[binary] "A." }"#,
            &["3:8: a struct has fields"],
        ),
        (
            Struct,
            r#"#[binary] facts: u32, facts { #[binary] "A." }"#,
            &[],
        ),
        (
            Struct,
            "facts: u32,",
            &[
                "4:5: no evidence: a struct field starts with `#[recorded]`, `#[binary]`, `#[tested]`, `#[inferred]` or `#[header]`",
            ],
        ),
        (
            Struct,
            r#"#[binary] a: u32 facts { #[binary] "A." }"#,
            &["4:22: expected `,` or `}`, found `facts`"],
        ),
        (
            Struct,
            "request { #[binary] a: u32 }",
            &["4:5: a `struct` has no `request`"],
        ),
        (
            Struct,
            "#[binary] ON = 1,",
            &[
                "4:15: `ON` can't be the name of a field: it starts with a small letter, and has only small letters, digits and `_`",
            ],
        ),
        (
            Enum,
            "#[binary] on = 1,",
            &[
                "4:15: `on` can't be the name of a value: it starts with a capital letter, and has only capital letters, digits and `_`",
            ],
        ),
        (Enum, "#[binary] ON,", &["4:17: expected `=`, found `,`"]),
        (
            Enum,
            "#[binary] ON = 1 << 3,",
            &["4:22: only `flags` have bits"],
        ),
        (
            Enum,
            "#[binary] ON = 1, #[binary] ON = 2, #[binary] _ = 0x1,",
            &["4:33: `ON` is there twice", "4:55: `0x1` is there twice"],
        ),
        (
            Enum,
            r#"#[binary] ON = "a", #[binary] OFF = "a","#,
            &[r#"4:41: "a" is there twice"#],
        ),
        (
            Enum,
            "/// A.\n#[binary] others, /// A.\n#[binary] others,",
            &["6:15: `others` is there twice"],
        ),
        (
            Enum,
            "#[binary] others,",
            &["4:15: no text: `others` starts with a `///` text"],
        ),
        (
            Enum,
            "/// A.\nothers,",
            &[
                "5:5: no evidence: `others` starts with `#[recorded]`, `#[binary]`, `#[tested]`, `#[inferred]` or `#[header]`",
            ],
        ),
        (
            Enum,
            "#[binary] a: u32,",
            &[
                "4:15: `a` can't be the name of a value: it starts with a capital letter, and has only capital letters, digits and `_`",
            ],
        ),
        (
            Enum,
            "ON = 1,",
            &[
                "4:5: no evidence: a value starts with `#[recorded]`, `#[binary]`, `#[tested]`, `#[inferred]` or `#[header]`",
            ],
        ),
        (
            Flags,
            r#"#[binary] ON = "a","#,
            &["4:20: a bit is written `1 << 0`, with the number of the bit"],
        ),
        (
            Flags,
            "#[binary] ON = 1 << 64,",
            &["4:25: a bit is from 0 to 63"],
        ),
        (
            Flags,
            "#[binary] ON = 2 << 3,",
            &["4:20: a bit is written `1 << 3`"],
        ),
        (
            Flags,
            "#[binary] ON = 0x1 << 3,",
            &["4:20: a bit is written `1 << 3`"],
        ),
        (
            Flags,
            "#[binary] ON = 1 << -1,",
            &["4:25: a bit is from 0 to 63"],
        ),
        (
            Flags,
            "#[binary] ON = 1 << 1, #[binary] OFF = 1 << 1,",
            &["4:49: `1` is there twice"],
        ),
        (
            Enum,
            r#"lifetime { made_by: "A." }"#,
            &[
                "4:5: no evidence: a lifetime starts with `#[recorded]`, `#[binary]`, `#[tested]`, `#[inferred]` or `#[header]`",
            ],
        ),
        (
            Enum,
            r#"#[binary] lifetime { ends_with: "A." }"#,
            &["4:15: a lifetime needs `made_by`"],
        ),
        (
            Enum,
            r#"#[binary] lifetime { made_by: "A.", after: "B." }"#,
            &["4:41: a lifetime has no `after`: it can have `made_by`, `ends_with` or `after_end`"],
        ),
        (
            Enum,
            r#"#[binary] lifetime { made_by: "A.", made_by: "B." }"#,
            &["4:41: `made_by` is there twice"],
        ),
        (
            Enum,
            "#[binary] lifetime { made_by: x }",
            &["4:35: expected a text in quotation marks, found `x`"],
        ),
        (
            Enum,
            "/// A.\n#[binary] lifetime { made_by: \"A.\" }",
            &["4:5: a lifetime has no `///` text"],
        ),
    ]);
}

#[test]
fn y8_a_unit_has_no_number() {
    check(&[
        (File, "/// A.\n#[binary] unit Points;", &[]),
        (
            File,
            "/// A.\n#[binary] unit Points { facts { #[binary] \"A.\" } }",
            &[],
        ),
        (
            File,
            "/// A.\n#[binary] unit Points: f32;",
            &[
                "2:22: a unit has no type behind its name: each use says its number, such as `Points<f32>`",
            ],
        ),
        (
            File,
            "/// A.\n#[binary] unit Points { #[binary] ON = 1 }",
            &["2:35: expected `facts`, `rules` or `unknowns`, found `ON`"],
        ),
        (
            File,
            "/// A.\n#[binary] unit Points { #[binary] lifetime { made_by: \"A.\" } }",
            &["2:35: a `unit` has no `lifetime`"],
        ),
        (
            File,
            "/// A.\n#[binary] unit Points<T>;",
            &["2:22: a `unit` has no parameter: only a `struct` and a `blob` can have one"],
        ),
    ]);
}

#[test]
fn y9_the_parameter_of_a_struct() {
    let of = |parameter: &str, fields: &str| {
        format!("/// A.\n#[binary] struct Point<{parameter}> {{ {fields} }}")
    };
    check(&[
        (File, &of("T", "#[binary] x: T, #[binary] y: [T; 2]"), &[]),
        (
            File,
            &of("Number", "#[binary] x: Size<Number>, #[binary] y: Pid"),
            &[],
        ),
        (
            File,
            &of("T", "#[binary] x: Pid"),
            &["2:24: no field has the type `T`"],
        ),
        (
            File,
            &of("T", "#[binary] x: T<Pid>"),
            &["2:42: `T` is the parameter, and has no argument"],
        ),
        (
            File,
            &of("T", "#[binary, none = 0] x: T"),
            &["2:39: only a field with one number has `none`"],
        ),
        (
            File,
            &of("T", "#[binary, plain] x: T"),
            &["2:39: only a number without a type is `plain`"],
        ),
        (
            File,
            &of("Point", "#[binary] x: Point"),
            &["2:24: the parameter has the name of its type"],
        ),
        (
            File,
            &of("Bool", "#[binary] x: Pid"),
            &["2:24: no parameter can have the name `Bool`"],
        ),
        (
            File,
            &of("t", "#[binary] x: Pid"),
            &[
                "2:24: `t` can't be the name of a parameter: it starts with a capital letter, and has only letters and digits",
            ],
        ),
        (
            File,
            &of("", "#[binary] x: Pid"),
            &["2:24: expected the name of a parameter, found `>`"],
        ),
        (
            File,
            &of("A, B", "#[binary] x: A"),
            &["2:25: expected `>`, found `,`"],
        ),
        (
            File,
            "/// A.\n#[binary] id Pid<T>: i32;",
            &["2:17: an `id` has no parameter: only a `struct` and a `blob` can have one"],
        ),
    ]);
}

#[test]
fn y10_the_parameter_of_a_blob() {
    check(&[
        (File, "/// A.\n#[binary] blob Region<U>: [i32];", &[]),
        (
            File,
            "/// A.\n#[binary] blob Region<U>;",
            &["2:25: expected `:`, found `;`"],
        ),
    ]);
}
