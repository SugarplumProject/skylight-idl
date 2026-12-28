//! Types of fields, and the fields of a layout (rules T1 to T4 and M3 to M5).

use crate::support::Place::*;
use crate::support::check;

#[test]
fn types_of_fields() {
    check(&[
        (Request, "#[binary] a: str,", &[]),
        (
            Request,
            "#[binary] a,",
            &["4:20: expected `:` and a type, found `,`"],
        ),
        (
            Request,
            "#[binary] A: u32,",
            &[
                "4:19: `A` can't be the name of a field: it starts with a small letter, and has only small letters, digits and `_`",
            ],
        ),
        (Request, "#[binary] _: u32,", &[]),
        (
            Request,
            "#[binary] a: U_x,",
            &["4:22: no type `U_x`: the name of a type has only letters and digits"],
        ),
        (
            Request,
            "#[binary] a: port,",
            &["4:22: no type `port`: the name of a type starts with a capital letter"],
        ),
        (
            Request,
            "#[binary] a: Port,",
            &["4:22: `Port` needs a `<…>` behind it"],
        ),
        (
            Request,
            "#[binary] a: Port<SEND>,",
            &["4:27: expected `MOVE_SEND`, `COPY_SEND` or `MAKE_SEND`, found `SEND`"],
        ),
        (
            Request,
            "#[binary] a: Port<MOVE_SEND,",
            &["4:36: expected `>`, found `,`"],
        ),
        (
            Request,
            "#[binary] a: Memory<str>,",
            &["4:29: `Memory` holds a number, a name, `bytes` or a list of numbers or names"],
        ),
        (
            Request,
            "#[binary] a: Memory<bytes>, #[binary] b: Memory<[Thing]>, #[binary] c: Memory<Thing>,",
            &[],
        ),
        (
            Request,
            "#[binary] a: Memory<[u32; 3]>,",
            &["4:29: `Memory` holds a number, a name, `bytes` or a list of numbers or names"],
        ),
        (
            Request,
            "#[binary] a: Memory<Port<MOVE_SEND>>,",
            &["4:29: `Port<…>` can't stand in another type"],
        ),
        (
            Request,
            "#[binary] a: Memory<Be<u32>>,",
            &["4:29: `Memory` holds a number, a name, `bytes` or a list of numbers or names"],
        ),
        (
            Request,
            r#"#[binary] a: Memory<["All"]>,"#,
            &["4:29: `Memory` holds a number, a name, `bytes` or a list of numbers or names"],
        ),
        (
            Request,
            "#[binary] a: [bytes],",
            &["4:23: a list has numbers or names in it, and no `bytes`"],
        ),
        (
            Request,
            "#[binary] a: [str; 2],",
            &["4:23: a list has numbers or names in it, and no `str`"],
        ),
        (
            Request,
            "#[binary] a: Be<u32>,",
            &["4:22: `Be<…>` can't stand in a message"],
        ),
        (
            Request,
            r#"#[binary] a: ["All"],"#,
            &[r#"4:22: `["…"]` can't stand in a message"#],
        ),
        (
            Request,
            "#[binary] a: SizeOf<Thing>,",
            &[
                "4:29: `Thing` can't be the name of a field: it starts with a small letter, and has only small letters, digits and `_`",
            ],
        ),
        (
            Request,
            "#[binary] a: SizeOf<b>,",
            &["4:29: no other field `b` in this `request`"],
        ),
        (
            Request,
            "#[binary] a: u32 = 3,",
            &["4:26: only the field of a layout has a key"],
        ),
        (
            Request,
            "#[binary] a: u32 { /// A.\n#[binary] 1 },",
            &["4:26: only the field of a layout has values"],
        ),
        (
            Request,
            "#[binary] a: u64<u32>,",
            &["4:25: expected `,` or `}`, found `<`"],
        ),
        (
            Request,
            "#[binary] a: [u32; x],",
            &["4:28: expected how many there are, found `x`"],
        ),
        (
            Struct,
            "#[binary] a: bytes,",
            &["4:18: `bytes` can't stand in a struct"],
        ),
        (
            Struct,
            "#[binary] a: [u32],",
            &["4:18: a list `[…]` can't stand in a struct"],
        ),
        (
            Struct,
            "#[binary] a: str,",
            &["4:18: `str` can't stand in a struct"],
        ),
        (
            Struct,
            "#[binary] a: SizeOf<b>, #[binary] b: u32,",
            &["4:18: `SizeOf<…>` can't stand in a struct"],
        ),
        (
            Layout,
            "#[binary] a: Be<bytes>,",
            &["3:25: `Be` holds a number, and no `bytes`"],
        ),
        (
            Layout,
            "#[binary] a: Be<Be<u32>>,",
            &["3:25: `Be<…>` can't stand in another type"],
        ),
        (
            Layout,
            "#[binary] a: str,",
            &["3:22: `str` can't stand in a layout"],
        ),
        (
            Layout,
            "#[binary] a: CountOf<b>,",
            &["3:22: `CountOf<…>` can't stand in a layout"],
        ),
        (
            Layout,
            "#[binary] a: Port<MOVE_SEND>,",
            &["3:22: a port can't stand in a layout"],
        ),
        (
            Layout,
            r#"#[binary] a: ["Other"],"#,
            &[r#"3:23: no layout "Other" in this file"#],
        ),
    ]);
}

#[test]
fn fields_of_a_layout() {
    check(&[
        (
            Layout,
            "#[binary] a,",
            &["3:19: a field needs a type, a key or `bits(…)`"],
        ),
        (
            Layout,
            "#[binary, bits(0..=1)] a: u32,",
            &["3:35: a field with `bits` has no type"],
        ),
        (
            Layout,
            "#[binary, bits(0..=1)] a = 3,",
            &["3:36: a field has only one of a key, `offset` and `bits`"],
        ),
        (
            Layout,
            "#[binary, offset = 1] a: u32 = 3,",
            &["3:40: a field has only one of a key, `offset` and `bits`"],
        ),
        (
            Layout,
            "/// A.\n#[binary] a: u32 { /// B.\n#[binary] 1 },",
            &["3:9: a field has a `///` text or `unknown`, or values, and not both"],
        ),
        (
            Layout,
            "#[binary, unknown] a: u32 { /// B.\n#[binary] 1 },",
            &["3:19: a field has a `///` text or `unknown`, or values, and not both"],
        ),
        (
            Layout,
            "#[binary] a: u32 { #[binary] 1 },",
            &["3:38: no text: a value of a field starts with a `///` text"],
        ),
        (
            Layout,
            "#[binary] a: u32 { /// A.\n1 },",
            &[
                "4:9: no evidence: a value of a field starts with `#[recorded]`, `#[binary]`, `#[tested]`, `#[inferred]` or `#[header]`",
            ],
        ),
        (
            Layout,
            "#[binary] a: u32 { },",
            &["3:26: nothing is in these braces"],
        ),
        (
            Layout,
            "#[binary] kind = 64, #[binary] _ = 67, #[binary] kind = 0x40,",
            &["3:58: `kind` is there twice", "3:65: `0x40` is there twice"],
        ),
        (
            Layout,
            "#[binary] a: u32 { /// A.\n#[binary] 1, /// B.\n#[binary] 0x1 },",
            &["5:19: `0x1` is there twice"],
        ),
    ]);
}
