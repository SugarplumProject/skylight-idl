//! Texts, evidence and the other attributes (rules A1 to A6).

use crate::support::Place::*;
use crate::support::check;

#[test]
fn attributes_and_texts() {
    check(&[
        (
            Request,
            "#[binary]\n/// A.\na: Pid,",
            &["5:9: the `///` text comes before the attributes"],
        ),
        (
            Request,
            "/// A.\n\n/// B.\n#[binary] a: Pid,",
            &["6:9: a text has no empty line"],
        ),
        (
            Request,
            "#[max = 3, binary] a: Pid,",
            &["4:20: the evidence comes first: write `#[binary, …]`"],
        ),
        (
            Request,
            "#[max = 3] #[binary] a: Pid,",
            &["4:22: the evidence comes first: write `#[binary, …]`"],
        ),
        (
            Request,
            "#[binary, recorded] a: Pid,",
            &["4:19: there is one evidence for each declaration"],
        ),
        (
            Request,
            "#[max = 3] a: Pid,",
            &[
                "4:20: no evidence: a message field starts with `#[recorded]`, `#[binary]`, `#[tested]`, `#[inferred]` or `#[header]`",
            ],
        ),
        (
            Request,
            "#[binary, max = 3, max = 4] a: Pid,",
            &["4:28: `max` is there twice"],
        ),
        (
            Request,
            "#[binary, unknown, ignored] a: Pid,",
            &["4:28: `unknown` and `ignored` exclude each other"],
        ),
        (
            Request,
            "#[binary, size = 3] a: Pid,",
            &["4:19: no attribute `size`"],
        ),
        (
            Request,
            "#[binary, at = 3] a: Pid,",
            &["4:19: no attribute `at`"],
        ),
        (
            Request,
            "#[binary, offset = 3] a: Pid,",
            &["4:19: a message field has no `offset`"],
        ),
        (
            Request,
            "#[binary, max] a: Pid,",
            &["4:22: expected `=`, found `]`"],
        ),
        (
            Request,
            r#"#[binary, max = "3"] a: Pid,"#,
            &["4:25: expected an integer for `max`, found a text in quotation marks"],
        ),
        (
            Request,
            "#[binary, hex = false, tally = false] a: Pid,",
            &[],
        ),
        (
            Request,
            "#[binary, hex = 1] a: Pid,",
            &["4:25: expected `false`, found `1`"],
        ),
        (
            Request,
            "#[binary, unknown = true] a: Pid,",
            &["4:29: write `unknown` alone"],
        ),
        (
            Request,
            "#[binary, unknown = false] a: Pid,",
            &["4:29: leave `unknown` out"],
        ),
        (
            Request,
            r#"#[binary, unknown = "x"] a: Pid,"#,
            &["4:29: `unknown` has no value"],
        ),
        (
            Request,
            "#[binary, note = x] a: Pid,",
            &["4:26: expected a text for `note` in quotation marks, found `x`"],
        ),
        (
            Request,
            "#[] a: Pid,",
            &["4:11: expected an attribute, found `]`"],
        ),
        (
            Request,
            "#[binary a: Pid,",
            &["4:18: expected `,` or `]`, found `a`"],
        ),
        (
            Request,
            "#[binary = 1] a: Pid,",
            &["4:18: expected `,` or `]`, found `=`"],
        ),
        (
            Struct,
            "#[binary, max = 3] a: Pid,",
            &["4:15: a struct field has no `max`"],
        ),
        (
            Layout,
            "#[binary, bits(3..=1)] a,",
            &["3:28: the last bit comes before the first one"],
        ),
        (
            Layout,
            "#[binary, bits(3..1)] a,",
            &["3:25: expected `..=`, found `.`"],
        ),
        (
            Layout,
            "#[binary, bits = 3] a,",
            &["3:24: expected `(`, found `=`"],
        ),
        (
            File,
            "/// A.\n#[binary, apple = \"A\"]\nid ThingId: u32;",
            &["3:1: no `source`: `apple`, `source` and `found_in` come together"],
        ),
        (
            File,
            "/// A.\n#[binary, source = header]\nid ThingId: u32;",
            &["3:1: no `apple`: `apple`, `source` and `found_in` come together"],
        ),
        (
            File,
            "/// A.\n#[binary, apple = \"A\", source = public, found_in = \"x\"]\nid ThingId: u32;",
            &["2:33: expected `header`, `binary` or `community`, found `public`"],
        ),
        (
            File,
            "/// A.\nid ThingId: u32;",
            &[
                "2:1: no evidence: a type starts with `#[recorded]`, `#[binary]`, `#[tested]`, `#[inferred]` or `#[header]`",
            ],
        ),
        (
            File,
            "#[binary]\nid ThingId: u32;",
            &["2:1: no text: a type starts with a `///` text"],
        ),
    ]);
}
