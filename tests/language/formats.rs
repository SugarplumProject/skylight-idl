//! Formats and their blocks (rules M1, M2, M6 and M7).

use crate::support::Place::*;
use crate::support::check;

#[test]
fn formats() {
    check(&[
        (
            Record,
            r#"#[binary] layout "A" { #[binary] a: Pid }"#,
            &["2:5: a layout has no evidence"],
        ),
        (
            Record,
            r#"#[hex] layout "A" { #[binary] a: Pid }"#,
            &["2:7: a layout has no `hex`"],
        ),
        (
            Record,
            "layout A { #[binary] a: Pid }",
            &["2:12: expected the title of the layout in quotation marks, found `A`"],
        ),
        (
            Record,
            r#"layout "A" { #[binary] a: Pid } layout "A" { #[binary] a: Pid }"#,
            &[r#"2:44: "A" is there twice"#],
        ),
        (
            Record,
            "page { port: GetThing.page }",
            &["2:5: a `record` has no `page`"],
        ),
        (
            Record,
            "examples { example }",
            &["2:16: expected an example in quotation marks, found `example`"],
        ),
        (
            Record,
            r#"examples { #[binary] "example" }"#,
            &["2:16: an example has no attributes"],
        ),
        (
            Record,
            r#"#[binary] examples { "example" }"#,
            &["2:5: `examples` has no attributes"],
        ),
        (
            Shmem,
            r#"facts { #[binary] "A." }"#,
            &["1:7: a `shmem` has a `page`"],
        ),
        (
            Shmem,
            "#[binary] page { size: 3 }",
            &["2:15: a page needs `port`"],
        ),
        (
            Shmem,
            "page { port: GetThing.page }",
            &[
                "2:5: no evidence: a page starts with `#[recorded]`, `#[binary]`, `#[tested]`, `#[inferred]` or `#[header]`",
            ],
        ),
        (
            Shmem,
            r#"#[binary] page { port: "GetThing.page" }"#,
            &[
                "2:28: expected a routine and its field, such as `GetThing.port`, found a text in quotation marks",
            ],
        ),
        (
            Shmem,
            "#[binary] page { port: GetThing }",
            &["2:28: `GetThing` is not a routine and its field, such as `GetThing.port`"],
        ),
        (
            Shmem,
            "#[binary] page { port: getThing.page }",
            &["2:28: `getThing.page` is not a routine and its field, such as `GetThing.port`"],
        ),
        (
            Shmem,
            "#[binary] page { port: GetThing.a.b }",
            &["2:28: `GetThing.a.b` is not a routine and its field, such as `GetThing.port`"],
        ),
        (
            Shmem,
            "#[binary, our_size] page { port: GetThing.page }",
            &["2:15: `our_size` needs a `size`"],
        ),
        (
            Shmem,
            "#[binary] page { port: GetThing.page, port: GetThing.page }",
            &["2:43: `port` is there twice"],
        ),
        (
            Shmem,
            "#[binary] page { port: GetThing.page, offset: 3 }",
            &["2:43: a page has no `offset`: it can have `port`, `size`, `mapped` or `access`"],
        ),
        (
            Shmem,
            "#[binary] page { port: GetThing.page, access: write }",
            &["2:51: expected `read` or `read_write`, found `write`"],
        ),
        (
            Shmem,
            "#[binary] page { port: GetThing.page, size: big }",
            &["2:49: expected an integer for `size`, found `big`"],
        ),
        (
            Shmem,
            "#[binary] page { }",
            &["2:20: nothing is in these braces"],
        ),
        (
            Shmem,
            "#[binary] page { port: GetThing.page } #[binary] page { port: GetThing.page }",
            &["2:54: `page` is there twice"],
        ),
        (File, "record Thing;", &["1:13: expected `from`, found `;`"]),
        (
            File,
            "record Thing from other;",
            &["1:19: expected `server` or `client`, found `other`"],
        ),
        (
            File,
            "record Thing from client, server;",
            &["1:19: both sides are written `server, client`"],
        ),
        (
            File,
            "record Thing from server, server;",
            &["1:19: both sides are written `server, client`"],
        ),
        (File, "record Thing from server, client;", &[]),
    ]);
}
