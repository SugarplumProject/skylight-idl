//! Types of fields, and the fields of a layout (rules T1 to T7, A7, A8, M3 to M5 and the numbers of C2).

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
        (Request, "#[binary] _: Pid,", &[]),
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
            "#[binary] a: Pid { /// A.\n#[binary] 1, /// B.\n#[binary] 0x1 },",
            &["5:19: `0x1` is there twice"],
        ),
    ]);
}

#[test]
fn t5_a_type_can_have_an_argument() {
    let deep = |levels: usize| {
        format!(
            "#[binary] a: {}f32{},",
            "A<".repeat(levels),
            ">".repeat(levels)
        )
    };
    check(&[
        (
            Request,
            "#[binary] a: Pid<u32>, #[binary] b: Rect<Points<f32>>, #[binary] c: Rect<Size>, #[binary] d: Rect<Bool<u8>>,",
            &[],
        ),
        (
            Request,
            "#[binary] a: Memory<Region<Points>>, #[binary] b: Memory<[Pid<u32>]>, #[binary] c: [Points<f32>],
             #[binary] d: [Points<f32>; 2],",
            &[],
        ),
        (Struct, "#[binary] a: Points<f32>, #[binary] b: [Pid<u32>; 2],", &[]),
        (Layout, "#[binary] a: Be<Points<f32>> = 1, #[binary] b: [Be<Points<f32>>; 2],", &[]),
        (Request, &deep(7), &[]),
        (Request, &deep(8), &["4:38: more than 8 types are in each other"]),
        (Request, "#[binary] a: Pid<>,", &["4:26: expected a type, found `>`"]),
        (Request, "#[binary] a: Pid<u32,", &["4:29: expected `>`, found `,`"]),
        (Request, "#[binary] a: Pid<u32, u32>,", &["4:29: expected `>`, found `,`"]),
        (
            Request,
            "#[binary] a: Pid<[u32]>,",
            &["4:26: expected a type, found `[`"],
        ),
        (
            Request,
            "#[binary] a: Pid<bytes>,",
            &["4:26: the argument of a type is a number or a name, and no `bytes`"],
        ),
        (
            Request,
            "#[binary] a: Pid<Be<u32>>,",
            &["4:26: `Be<…>` can't stand in another type"],
        ),
        (
            Request,
            "#[binary] a: Pid<pid>,",
            &["4:26: no type `pid`: the name of a type starts with a capital letter"],
        ),
    ]);
}

#[test]
fn t6_a_yes_or_no_has_its_number() {
    let number = "expected `u8` or `u32`, found";
    check(&[
        (
            Request,
            "#[binary] a: Bool<u8>, #[binary] b: [Bool<u32>; 2], #[binary] c: Memory<[Bool<u8>]>,",
            &[],
        ),
        (Struct, "#[binary] a: Bool<u8>,", &[]),
        (Layout, "#[binary] a: Be<Bool<u32>> = 1,", &[]),
        (
            Request,
            "#[binary] a: Bool,",
            &["4:22: `Bool` needs a `<…>` behind it"],
        ),
        (
            Request,
            "#[binary] a: Pid<Bool>,",
            &["4:26: `Bool` needs a `<…>` behind it"],
        ),
        (
            Request,
            "#[binary] a: Bool<u16>,",
            &[&format!("4:27: {number} `u16`")],
        ),
        (
            Request,
            "#[binary] a: Bool<Pid>,",
            &[&format!("4:27: {number} `Pid`")],
        ),
        (
            File,
            "/// A.\n#[binary] id Bool: u8;",
            &["2:14: no definition can have the name `Bool`"],
        ),
    ]);
}

#[test]
fn a7_plain_is_for_a_number_without_a_type() {
    let only = "only a number without a type is `plain`";
    check(&[
        (
            Request,
            "#[binary, plain] a: u32, #[binary, plain] b: [u32; 6], #[binary, plain] c: Memory<[u32]>, #[binary, plain] d: [f32],",
            &[],
        ),
        // Whether `Size` is a struct is in another file.
        (Request, "#[binary, plain] a: Size<f32>,", &[]),
        (Struct, "#[binary, plain] a: u32,", &[]),
        (Layout, "#[binary, plain] a: Be<u32> = 1,", &[]),
        (
            Request,
            "#[binary, plain] a: Pid,",
            &[&format!("4:19: {only}")],
        ),
        (
            Request,
            "#[binary, plain] a: Size<Pid>,",
            &[&format!("4:19: {only}")],
        ),
        (
            Request,
            "#[binary, plain] a: Bool<u8>,",
            &[&format!("4:19: {only}")],
        ),
        (
            Request,
            "#[binary, plain] a: bytes,",
            &[&format!("4:19: {only}")],
        ),
        (
            Request,
            "#[binary, plain] a: Port<MOVE_SEND>,",
            &[&format!("4:19: {only}")],
        ),
        (
            Request,
            "#[binary, plain] a: SizeOf<b>, #[binary] b: Memory<Pid>,",
            &[&format!("4:19: {only}")],
        ),
        (
            Layout,
            "#[binary, plain] a = 1,",
            &[&format!("3:19: {only}")],
        ),
        (
            Layout,
            "#[binary, plain, bits(0..=1)] a,",
            &[&format!("3:19: {only}")],
        ),
        (
            Request,
            "#[binary, unknown, plain] a: u32,",
            &["4:28: `unknown` and `plain` exclude each other"],
        ),
        (
            Request,
            "#[binary, plain, ignored] a: u32,",
            &["4:26: `plain` and `ignored` exclude each other"],
        ),
        (
            Request,
            "#[binary, plain = false] a: u32,",
            &["4:27: leave `plain` out"],
        ),
    ]);
}

#[test]
fn a8_none_is_a_value_of_one_number() {
    let one = "only a field with one number has `none`";
    check(&[
        (
            Request,
            "#[binary, none = 0xffff, plain] a: u16, #[binary, none = -1, plain] b: i32, #[binary, none = min, plain] c: f32, #[binary, none = max, plain] d: u64,",
            &[],
        ),
        // The number of `Pid` is in another file, and so is that of field 1.
        (
            Request,
            "#[binary, none = -1] a: Pid, #[binary, none = 0] b: Points<f32>,",
            &[],
        ),
        (
            Layout,
            "#[binary, none = 0, plain] a: Be<u32>, #[binary, none = 300] b = 1,",
            &[],
        ),
        (Struct, "#[binary, none = 0] a: Bool<u8>,", &[]),
        (
            Request,
            "#[binary, none = 256, plain] a: u8,",
            &["4:26: a `u8` is from 0 to 255"],
        ),
        (
            Request,
            "#[binary, none = -1, plain] a: u32,",
            &["4:26: a `u32` is from 0 to 4294967295"],
        ),
        // A float has not every integer: 2^24 + 1 is the first that an `f32` leaves out.
        (
            Request,
            "#[binary, none = 16777216, plain] a: f32, #[binary, none = 16777218, plain] b: f32, #[binary, none = -16777217, plain] c: f64,",
            &[],
        ),
        (
            Request,
            "#[binary, none = -16777217, plain] a: f32,",
            &["4:26: no `f32` is exactly this number"],
        ),
        (
            Request,
            "#[binary, none = 256] a: Bool<u8>,",
            &["4:26: a `u8` is from 0 to 255"],
        ),
        (
            Request,
            "#[binary, none = -1] a: CountOf<b>, #[binary] b: [Pid],",
            &["4:26: a `u32` is from 0 to 4294967295"],
        ),
        (
            Request,
            "#[binary, none = 0, plain] a: [u32],",
            &[&format!("4:19: {one}")],
        ),
        (
            Request,
            "#[binary, none = 0, plain] a: [u32; 2],",
            &[&format!("4:19: {one}")],
        ),
        (
            Request,
            "#[binary, none = 0, plain] a: Memory<[u32]>,",
            &[&format!("4:19: {one}")],
        ),
        (
            Request,
            "#[binary, none = 0] a: bytes,",
            &[&format!("4:19: {one}")],
        ),
        (
            Request,
            "#[binary, none = 0] a: Port<MOVE_SEND>,",
            &[&format!("4:19: {one}")],
        ),
        (
            Layout,
            "#[binary, none = 0] a: [\"All\"],",
            &[&format!("3:19: {one}")],
        ),
        (
            Layout,
            "#[binary, none = 0, bits(0..=1)] a,",
            &[&format!("3:19: {one}")],
        ),
        (
            Request,
            "#[binary, none = 1.0, plain] a: f32,",
            &["4:26: expected an integer, `min` or `max`, found `1.0`"],
        ),
        (
            Request,
            "#[binary, none = least, plain] a: f32,",
            &["4:26: expected an integer, `min` or `max`, found `least`"],
        ),
        (
            Request,
            "#[binary, none] a: f32,",
            &["4:23: expected `=`, found `]`"],
        ),
    ]);
}

#[test]
fn c2_a_number_has_a_type() {
    let needs = |at: &str| format!("{at}: a number needs a type that says what it is");
    for (place, at) in [(Request, "4:19"), (Struct, "4:15"), (Layout, "3:19")] {
        let mut types = vec!["u32", "f64", "[u8; 6]"];
        if !matches!(place, Struct) {
            types.push("[u32]");
        }
        if matches!(place, Request) {
            types.push("Memory<[u32]>");
        }
        if matches!(place, Layout) {
            types.extend([
                "Be<u32>",
                "[Be<f32>; 2]",
                "u32 = 3",
                "u32 { /// B.\n#[binary] 1 }",
            ]);
        }
        for ty in types {
            check(&[
                (place, &format!("#[binary] a: {ty},"), &[&needs(at)]),
                (place, &format!("#[binary, plain] a: {ty},"), &[]),
            ]);
            // Such a field has a text or values, and not both.
            if !ty.contains('{') {
                check(&[(place, &format!("#[binary, unknown] a: {ty},"), &[])]);
            }
        }
    }
    check(&[
        (Request, "#[binary, ignored] a: u32,", &[]),
        // These have no number, or always the same kind of it.
        (
            Request,
            "#[binary] a: bytes, #[binary] b: str, #[binary] c: Port<MOVE_SEND>, #[binary] d: SizeOf<a>, #[binary] e: [Pid],
             #[binary] f: CountOf<e>,",
            &[],
        ),
        (
            Layout,
            "#[binary, bits(0..=3)] a, #[binary, bits(4..=5)] b { /// B.\n#[binary] 1 }, #[binary] c = 3, #[binary] d: [\"All\"],",
            &[],
        ),
        // Whether `Size` is a struct is in another file.
        (Request, "#[binary] a: Size<f32>,", &[]),
        (File, "/// A.\n#[binary] struct Size<T> { #[binary] width: T }", &[]),
        (File, "/// A.\n#[binary] quantity Time: u64;", &[]),
    ]);
}
