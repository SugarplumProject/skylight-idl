//! The one form of a file (section 11). The examples and the code in the document are tested in `document`, and comments in
//! `comments`.

use crate::support::Place::{self, *};
use crate::support::formatted;

/// Checks the form of pieces in their place.
#[track_caller]
fn check(cases: &[(Place, &str, &str)]) {
    for (place, piece, wanted) in cases {
        let found = formatted(&place.file(piece));
        let wanted = place.file(wanted);
        assert!(found == wanted, "found:\n{found}\nwanted:\n{wanted}");
    }
}

/// So many characters without a space.
fn long(length: usize) -> String {
    "x".repeat(length)
}

#[test]
fn f1_spaces_and_lines() {
    let text = "\u{9}/// A.\r\n#[ binary ,]\r\nid\nThingId:[u8;16]{#[binary]A=\"1\",}";
    assert_eq!(
        formatted(text),
        "/// A.\n#[binary]\nid ThingId: [u8; 16] {\n    #[binary] A = \"1\",\n}\n"
    );
    assert_eq!(formatted("syntax\n2\n;"), "syntax 2;\n");
}

#[test]
fn f1_types_with_an_argument() {
    check(&[
        (
            Request,
            "#[binary] a : Rect < Points\n< f32 > > , #[binary] b: Memory<[ Pid <u32>]>, #[binary] c: [Bool < u8 >;2],",
            "#[binary] a: Rect<Points<f32>>,\n#[binary] b: Memory<[Pid<u32>]>,\n#[binary] c: [Bool<u8>; 2],",
        ),
        (
            File,
            "/// A.\n#[binary] struct Point < T > { #[binary] x : T }",
            "/// A.\n#[binary]\nstruct Point<T> {\n    #[binary] x: T,\n}",
        ),
        (
            File,
            "/// A.\n#[binary] blob Region < U > : [ i32 ] ;",
            "/// A.\n#[binary]\nblob Region<U>: [i32];",
        ),
        (
            File,
            "/// A.\n#[binary] unit Points ;",
            "/// A.\n#[binary]\nunit Points;",
        ),
    ]);
}

#[test]
fn f3_commas() {
    check(&[
        (
            Request,
            "#[binary] a: u32, #[binary] b: u32",
            "#[binary] a: u32,\n#[binary] b: u32,",
        ),
        (
            Facts,
            "#[binary,] \"A.\" holds { { a: 1, } => { b: 2, } count 3 }",
            "#[binary] \"A.\" holds {\n    { a: 1 } => { b: 2 } count 3,\n},",
        ),
        (
            Shmem,
            "#[binary] page { port: GetThing.page, }",
            "#[binary]\npage { port: GetThing.page }",
        ),
    ]);
}

#[test]
fn f4_empty_lines_of_the_author() {
    check(&[
        // Several become one, and those next to a brace go.
        (
            Request,
            "\n\n#[binary] a: u32,\n\n\n\n#[binary] b: u32,\n#[binary] c: u32,\n\n",
            "#[binary] a: u32,\n\n#[binary] b: u32,\n#[binary] c: u32,",
        ),
        // Around comments.
        (
            Request,
            "\n// A.\n\n#[binary] a: u32,\n\n// B.\n\n\n// C.\n#[binary] b: u32,\n\n// The end.\n\n// The end.\n\n",
            "// A.\n\n#[binary] a: u32,\n\n// B.\n\n// C.\n#[binary] b: u32,\n\n// The end.\n\n// The end.",
        ),
        // Behind a block, a declaration and a comment, at the end of the braces. Nothing is added there.
        (
            Struct,
            "#[binary] a: u32, // A.\n\n// The end.\n",
            "#[binary] a: u32, // A.\n\n// The end.",
        ),
        (
            Routine,
            "unknowns { \"A.\" }\n\n\n// The end.\n\n",
            "unknowns {\n    \"A.\",\n}\n\n// The end.",
        ),
        (
            Routine,
            "unknowns {\n\"A.\"\n// The end.\n}\n// The end.",
            "unknowns {\n    \"A.\",\n    // The end.\n}\n// The end.",
        ),
        // At the end of the file.
        (
            File,
            "/// A.\nroutine MoveThing = 1 on session -> none; // A.\n\n\n// The end.\n\n",
            "/// A.\nroutine MoveThing = 1 on session -> none; // A.\n\n// The end.",
        ),
        (
            File,
            "/// A.\nroutine MoveThing = 1 on session -> none;\n\n// The end.\n// The end.",
            "/// A.\nroutine MoveThing = 1 on session -> none;\n\n// The end.\n// The end.",
        ),
        (
            File,
            "/// A.\nroutine MoveThing = 1 on session -> none;\n// The end.",
            "/// A.\nroutine MoveThing = 1 on session -> none;\n// The end.",
        ),
        // It moves with the block behind it, and is gone if that is the first one then.
        (
            Routine,
            "unknowns { \"A.\" }\n\n// B.\n\nfacts { #[binary] \"B.\" }\n\n// The end.",
            "// B.\n\nfacts {\n    #[binary] \"B.\",\n}\n\nunknowns {\n    \"A.\",\n}\n\n// The end.",
        ),
        // None in a declaration.
        (
            Request,
            "/// A.\n\n#[binary]\n\n#[max = 3]\n\na\n\n: u32,",
            "/// A.\n#[binary, max = 3] a: u32,",
        ),
        // One between blocks, and between the declarations and the blocks of a type.
        (
            Struct,
            "#[binary] a: u32,\n#[binary] b: u32,\nfacts { #[binary] \"A.\" }\n\n\nunknowns { \"B.\" }",
            "#[binary] a: u32,\n#[binary] b: u32,\n\nfacts {\n    #[binary] \"A.\",\n}\n\nunknowns {\n    \"B.\",\n}",
        ),
        // One between rules, and it is above the comment.
        (
            Rules,
            "/// A.\n#[binary] server may a { \"A.\" }\n// B.\n/// B.\n#[binary] server may b { \"B.\" }",
            "/// A.\n#[binary]\nserver may a { \"A.\" }\n\n// B.\n/// B.\n#[binary]\nserver may b { \"B.\" }",
        ),
    ]);
}

#[test]
fn f5_the_order_of_blocks_and_properties() {
    check(&[
        (
            Routine,
            "unknowns { \"U.\" } facts { #[binary] \"F.\" } errors { /// E.\n#[binary] 1 } request { #[binary] a: u32 }",
            "request {\n    #[binary] a: u32,\n}\n\nerrors {\n    /// E.\n    #[binary] 1,\n}\n\nfacts {\n    \
             #[binary] \"F.\",\n}\n\nunknowns {\n    \"U.\",\n}",
        ),
        (
            Enum,
            "facts { #[binary] \"F.\" }\n/// O.\n#[binary] others,\n#[binary] lifetime { after_end: \"C.\", made_by: \"A.\" }\n\
             #[binary] B = 2, #[binary] A = 1",
            "#[binary] B = 2,\n#[binary] A = 1,\n/// O.\n#[binary] others,\n\n#[binary]\nlifetime { made_by: \"A.\", \
             after_end: \"C.\" }\n\nfacts {\n    #[binary] \"F.\",\n}",
        ),
        (
            Shmem,
            "examples { \"E\" } layout \"B\" { #[binary] a: u32 } layout \"A\" { #[binary] a: u32 }\n\
             #[binary]\n#[our_size]\npage { access: read, size: 0x1, port: GetThing.page }",
            "#[binary, our_size]\npage { port: GetThing.page, size: 0x1, access: read }\n\nlayout \"B\" {\n    \
             #[binary] a: u32,\n}\n\nlayout \"A\" {\n    #[binary] a: u32,\n}\n\nexamples {\n    \"E\",\n}",
        ),
        (
            Request,
            "#[binary, note = \"N.\", max = 1, tally, hex, unknown] a: u32",
            "#[binary, unknown, hex, tally, max = 1, note = \"N.\"] a: u32,",
        ),
    ]);
}

#[test]
fn f6_a_text_is_filled_again() {
    // The line has 8 spaces, `/// ` and so 88 characters more.
    let full = format!("/// {} {}", long(80), long(7));
    let text = |text: &str| Request.file(&format!("{text}\n#[binary] a: u32,"));
    assert_eq!(formatted(&text(&full)), text(&full));
    assert_eq!(
        formatted(&text(&format!("{full}x\n/// y"))),
        text(&format!("/// {}\n/// {}x y", long(80), long(7)))
    );
    // Characters count, not bytes.
    let wide = full.replace('x', "漢");
    assert_eq!(formatted(&text(&wide)), text(&wide));
    // A link and code stay in one piece, with what touches them.
    let (link, code) = ("([a link](to it)),", "`some code`.");
    assert_eq!(
        formatted(&text(&format!(
            "/// {} {link}\n/// {} {code}",
            long(75),
            long(66)
        ))),
        text(&format!(
            "/// {}\n/// {link} {}\n/// {code}",
            long(75),
            long(66)
        ))
    );
    // A word longer than a line has one of its own.
    assert_eq!(
        formatted(&text(&format!("/// a {} b", long(120)))),
        text(&format!("/// a\n/// {}\n/// b", long(120)))
    );
}

#[test]
fn f7_a_text_in_quotation_marks_is_filled_again() {
    let (a, b) = (long(70), long(20));
    check(&[(
        Facts,
        &format!("#[binary] \"{a}\n   {b} \\\"c\\\" \\\\\""),
        &format!("#[binary]\n\"{a} {}\n \\\"c\\\" \\\\\",", long(20)),
    )]);
    let text = format!("{} end", long(84));
    // With the comma this has 100 characters, and with one more it does not fit.
    check(&[
        (
            Facts,
            &format!("#[binary] \"{text}\","),
            &format!("#[binary]\n\"{text}\","),
        ),
        (
            Facts,
            &format!("#[binary] \"x{text}\","),
            &format!("#[binary]\n\"x{text}\","),
        ),
        (
            Facts,
            &format!("#[binary] \"xx{text}\","),
            &format!("#[binary]\n\"{}\n end\",", long(86)),
        ),
    ]);
}

#[test]
fn f8_attributes_that_do_not_fit() {
    let fits = format!("#[binary, unknown, note = \"{}\"] a: u32,", long(55));
    let note = long(56);
    check(&[
        (Layout, &fits, &fits),
        (
            Layout,
            &format!("#[binary, unknown, seen = \"0\", note = \"{note}\"] a: u32,"),
            &format!("#[binary, unknown]\n#[seen = \"0\"]\n#[note = \"{note}\"]\na: u32,"),
        ),
        (
            Request,
            "#[binary, note = \"0\", none = 0xFFFF, max = 3, plain] a: u32,",
            "#[binary, plain, max = 3, none = 0xffff, note = \"0\"] a: u32,",
        ),
        // The brace counts too.
        (
            Layout,
            &format!(
                "#[binary, note = \"{}\"] a: u32 {{ /// A.\n#[binary] 1 }}",
                long(63)
            ),
            &format!(
                "#[binary, note = \"{}\"] a: u32 {{\n    /// A.\n    #[binary] 1,\n}},",
                long(63)
            ),
        ),
        (
            Layout,
            &format!(
                "#[binary, note = \"{}\"] a: u32 {{ /// A.\n#[binary] 1 }}",
                long(64)
            ),
            &format!(
                "#[binary]\n#[note = \"{}\"]\na: u32 {{\n    /// A.\n    #[binary] 1,\n}},",
                long(64)
            ),
        ),
    ]);
}

#[test]
fn f9_attributes_of_items_and_blocks_are_above() {
    check(&[
        (
            File,
            "/// A. #[hex, x]\n#[binary, apple = \"T\", found_in = \"T.h\", hex, source = header] id ThingId: u32;",
            "/// A. #[hex, x]\n#[binary, hex]\n#[apple = \"T\", source = header, found_in = \"T.h\"]\nid ThingId: u32;",
        ),
        (
            File,
            "/// A.\n#[inferred] routine MoveThing = 0xAB on service, session -> #[binary] none;",
            "/// A.\n#[inferred]\nroutine MoveThing = 0xab on service, session -> #[binary] none;",
        ),
        (
            File,
            "/// A.\n#[inferred] #[client = \"SLSMoveThing\"] routine MoveThing = 1 on session -> none;",
            "/// A.\n#[inferred]\n#[client = \"SLSMoveThing\"]\nroutine MoveThing = 1 on session -> none;",
        ),
        (
            Record,
            "#[events = \"keys\", folded] layout \"A\" { #[binary] a: u32 }",
            "#[folded]\n#[events = \"keys\"]\nlayout \"A\" {\n    #[binary] a: u32,\n}",
        ),
        (
            Record,
            "/// A.\n#[folded] layout \"A\" { #[binary] a: u32 }",
            "/// A.\n#[folded]\nlayout \"A\" {\n    #[binary] a: u32,\n}",
        ),
    ]);
}

#[test]
fn f11_properties_of_a_block() {
    let (fits, too_long) = (long(72), long(73));
    check(&[
        (
            Enum,
            &format!("#[binary] lifetime {{ made_by: \"{fits}\" }}"),
            &format!("#[binary]\nlifetime {{ made_by: \"{fits}\" }}"),
        ),
        (
            Enum,
            &format!("#[binary] lifetime {{ made_by: \"{too_long} {fits}\", ends_with: \"B.\" }}"),
            &format!(
                "#[binary]\nlifetime {{\n    made_by: \"{too_long}\n              {fits}\",\n    ends_with: \"B.\",\n}}"
            ),
        ),
    ]);
}

#[test]
fn f12_rules() {
    let text = long(64);
    check(&[
        (
            Rules,
            &format!("/// A.\n#[binary] server must not do_it {{\"{text}\"}}"),
            &format!("/// A.\n#[binary]\nserver must not do_it {{ \"{text}\" }}"),
        ),
        (
            Rules,
            &format!("/// A.\n#[binary] server must not do_it {{ \"x{text}\" }}"),
            &format!("/// A.\n#[binary]\nserver must not do_it {{\n    \"x{text}\"\n}}"),
        ),
        (
            Rules,
            "/// A.\n#[binary] client may do_it { \"A.\"\n\n// The end.\n}",
            "/// A.\n#[binary]\nclient may do_it {\n    \"A.\"\n\n    // The end.\n}",
        ),
    ]);
}

#[test]
fn f13_facts() {
    let text = long(70);
    check(&[
        (
            Facts,
            &format!("#[binary] \"{text}\" holds {{ {{ a: 1 }} => {{ b: 2 }} count 3 }}"),
            &format!("#[binary] \"{text}\" holds {{\n    {{ a: 1 }} => {{ b: 2 }} count 3,\n}},"),
        ),
        (
            Facts,
            &format!("#[binary] \"{text}{text}\" holds {{ {{ a: 1 }} => {{ b: 2 }} count 3 }}"),
            &format!(
                "#[binary]\n\"{text}{text}\"\nholds {{\n    {{ a: 1 }} => {{ b: 2 }} count 3,\n}},"
            ),
        ),
    ]);
}

#[test]
fn f14_conditions() {
    let (a, b) = (long(40), long(90));
    let facts = |condition: &str| format!("#[binary] \"A.\" holds {{\n    {condition}\n}},");
    check(&[
        (
            Facts,
            &facts(&format!(
                "{{ {a}: 1, reply.c: 2.50 }} => {{ {a}: \"b\" }} count 0xA in \"dock\""
            )),
            &facts(&format!(
                "{{ {a}: 1, reply.c: 2.50 }} => {{\n        {a}: \"b\",\n    }} count 0xa in \"dock\","
            )),
        ),
        (
            Facts,
            &facts(&format!("{{ {b}: 1, c: 2 }} => {{ d: 3 }} count 4")),
            &facts(&format!(
                "{{\n        {b}: 1,\n        c: 2,\n    }} => {{\n        d: 3,\n    }} count 4,"
            )),
        ),
    ]);
}

#[test]
fn f16_numbers() {
    check(&[
        (
            Layout,
            "#[binary, offset = 0x1AF] a: [Be<u32>; 0xA]",
            "#[binary, offset = 0x1af] a: [Be<u32>; 0xa],",
        ),
        (
            Layout,
            "#[binary, bits(0..=0xB)] a",
            "#[binary, bits(0..=0xb)] a,",
        ),
        (Flags, "#[binary] A = 1 << 0xB", "#[binary] A = 1 << 0xb,"),
        (
            Enum,
            "#[binary] A = -50, #[binary] B = 0x00FF",
            "#[binary] A = -50,\n#[binary] B = 0x00ff,",
        ),
    ]);
}
