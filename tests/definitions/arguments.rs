//! Types with an argument, units, and what a field says about its number (rules T5 to T7, A7, A8, Y8 to Y10 and K3).

use skylight_idl::layout::{ItemType, Items, Members};
use skylight_idl::value::Value;
use skylight_idl::words::NumberType;

use crate::support::{Set, list, values, with_layouts};

const GET_POINTS: &str = "routines/things/GetPoints.sky";
const DRAW_AREA: &str = "routines/drawing/DrawArea.sky";
const SET_AREA: &str = "routines/drawing/SetArea.sky";
const REGION: &str = "types/Region.sky";
const FROM: &str = "from: Point";

/// The definitions with units, a number of its own size, and structs with a parameter, one of which has the other two in it.
fn set() -> Set {
    let unit = |name: &str| format!("/// A length.\n#[binary]\nunit {name};\n");
    let fields =
        |name: &str, fields: &str| format!("/// A.\n#[binary]\nstruct {name}<T> {{ {fields} }}\n");
    Set::new()
        .with("types/Points.sky", &unit("Points"))
        .with("types/Pixels.sky", &unit("Pixels"))
        .with("types/Pid.sky", "/// A.\n#[binary]\nid Pid: i32;\n")
        .with("types/Uuid.sky", "/// A.\n#[binary]\nid Uuid: [u8; 16];\n")
        .with(
            "types/Area.sky",
            "/// A.\n#[binary]\nblob Area<U>: [i32];\n",
        )
        .with(
            "types/Place.sky",
            &fields("Place", "#[binary] x: T, #[binary] y: T"),
        )
        .with(
            "types/Size.sky",
            &fields("Size", "#[binary] width: T, #[binary] height: T"),
        )
        .with(
            "types/Rect.sky",
            &fields(
                "Rect",
                "#[binary] origin: Place<T>, #[binary] size: Size<T>",
            ),
        )
}

/// What is wrong with `GetPoints` if its first field is this one. That the message has another size than in the table and in its
/// vector is left out.
fn with_field(field: &str) -> Vec<String> {
    let set = set().replace(GET_POINTS, "#[recorded] from: Point", field);
    let problems = set.problems().into_iter();
    problems
        .filter_map(|problem| {
            problem
                .strip_prefix(&format!("{GET_POINTS}: "))
                .map(str::to_owned)
        })
        .filter(|problem| !problem.contains("and the table has"))
        .collect()
}

#[test]
fn what_can_be_an_argument() {
    for ty in [
        "Points<f32>",
        "Points<u8>",
        "Pid<u32>",
        "Mode<u32>",
        "Tags<u32>",
        "Place<Points<f32>>",
        "Place<Pid>",
        "Place<Pid<u32>>",
        "Place<Uuid>",
        "Place<Bool<u8>>",
        "Place<Point>",
        "Rect<Points<f32>>",
        "Rect<Place<Pixels<i32>>>",
        "[Rect<Points<f32>>; 2]",
        "Uuid",
    ] {
        assert_eq!(
            with_field(&format!("#[recorded] from: {ty}")),
            [""; 0],
            "{ty}"
        );
    }
    for (ty, wanted) in [
        (
            "Points",
            "`Points` is a `unit`, and needs a number: `Points<f32>`",
        ),
        ("Points<Pid>", "`Points` needs a number, and not `Pid`"),
        (
            "Points<Bool<u8>>",
            "`Points` needs a number, and not `Bool<u8>`",
        ),
        ("Pid<i32>", "that is its own size: write `Pid`"),
        (
            "Pid<Points<i32>>",
            "`Pid` needs a number, and not `Points<i32>`",
        ),
        (
            "Uuid<u32>",
            "`Uuid` is not one number, so it can't have another size",
        ),
        (
            "Place",
            "`Place` needs a type for its fields, such as `Place<f32>`",
        ),
        (
            "Place<Points>",
            "`Points` is a `unit`, and needs a number: `Points<f32>`",
        ),
        (
            "Place<Size>",
            "`Size` needs a type for its fields, such as `Size<f32>`",
        ),
        ("Place<Mood>", "no type `Mood`"),
        ("Mood<u32>", "no type `Mood`"),
        ("Mood<Moods>", "no type `Mood`"),
        (
            "Place<Region>",
            "the size of `Region` varies, and the fields of `Place` need a fixed one",
        ),
        (
            "Point<f32>",
            "`Point` has no parameter, so nothing in `<…>` can stand behind it",
        ),
        ("Rect<Place<Pid<i32>>>", "that is its own size: write `Pid`"),
    ] {
        assert_eq!(
            with_field(&format!("#[recorded] from: {ty}")),
            [wanted],
            "{ty}"
        );
    }
}

#[test]
fn y10_an_area_names_its_unit() {
    let problems = |ty: &str| {
        let set = set().replace(SET_AREA, "Memory<Region>", &format!("Memory<{ty}>"));
        set.problems()
    };
    assert_eq!(problems("Area<Points>"), [""; 0]);
    for (ty, wanted) in [
        ("Area", "`Area` needs a `unit` in `<…>` behind it"),
        (
            "Area<f32>",
            "`Area` needs a `unit` without a number, and not `f32`",
        ),
        (
            "Area<Points<f32>>",
            "`Area` needs a `unit` without a number, and not `Points<f32>`",
        ),
        (
            "Area<Pid>",
            "`Area` needs a `unit` without a number, and not `Pid`",
        ),
        ("Area<Mood>", "no type `Mood`"),
        (
            "Region<Points>",
            "`Region` has no parameter, so nothing in `<…>` can stand behind it",
        ),
        (
            "Points<f32>",
            "memory has `bytes`, a `blob` or a list `[…]` in it, and no single value",
        ),
    ] {
        assert_eq!(problems(ty), [format!("{SET_AREA}: {wanted}")], "{ty}");
    }
}

#[test]
fn a_region_with_a_unit_is_read_as_one_without() {
    let set = set()
        .replace(REGION, "blob Region:", "blob Region<U>:")
        .replace(SET_AREA, "Memory<Region>", "Memory<Region<Points>>")
        .replace(DRAW_AREA, "shape: Region", "shape: Region<Pixels>");
    assert_eq!(set.problems(), [""; 0]);
    assert_eq!(
        values(&set, "SetArea", 0)["area"],
        Value::Text("1270×24 at (10, 0)".to_owned())
    );
    assert_eq!(
        values(&set, "DrawArea", 0)["shape"],
        Value::Text("empty".to_owned())
    );
}

#[test]
fn y9_the_parameter_of_a_struct_is_no_other_type() {
    let around = |fields: &str| format!("/// A.\n#[binary]\nstruct Other<T> {{ {fields} }}\n");
    let problems = |fields: &str| set().with("types/Other.sky", &around(fields)).problems();
    assert_eq!(
        problems("#[binary] a: Rect<T>, #[binary] b: [T; 3], #[binary] c: Pid"),
        [""; 0]
    );
    for (fields, wanted) in [
        (
            "#[binary] a: Points<T>",
            "`Points` needs a number, and not `T`",
        ),
        (
            "#[binary] a: T, #[binary] b: Points",
            "`Points` is a `unit`, and needs a number: `Points<f32>`",
        ),
        (
            "#[binary] a: T, #[binary] b: Size",
            "`Size` needs a type for its fields, such as `Size<f32>`",
        ),
        (
            "#[binary] a: T, #[binary] b: Region",
            "`Region` is a `blob`, whose size varies",
        ),
        (
            "#[binary] a: [T; 4294967296]",
            "this is larger than 4294967295 bytes",
        ),
    ] {
        let wanted = format!("types/Other.sky: {wanted}");
        assert!(
            problems(fields).contains(&wanted),
            "{fields}: {:?}",
            problems(fields)
        );
    }
    let taken = set().with("types/T.sky", "/// A.\n#[binary]\nid T: u32;\n");
    let wanted = "a type has the same name, so the parameter needs another one";
    let paths = ["Place", "Rect", "Size"].map(|name| format!("types/{name}.sky: {wanted}"));
    assert_eq!(taken.problems(), paths);
}

/// Each has two of the one before, so the last one has 2^40 of them. Without a limit this takes hours.
#[test]
fn a_type_has_at_most_4096_structs_in_it() {
    let mut chain = set().with(
        "types/A0.sky",
        "/// A.\n#[binary]\nstruct A0<T> { #[binary] a: T, #[binary] b: T }\n",
    );
    for number in 1..=40 {
        let before = format!("A{}<Size<T>>", number - 1);
        let fields = format!("#[binary] a: {before}, #[binary] b: {before}");
        chain = chain.with(
            &format!("types/A{number}.sky"),
            &format!("/// A.\n#[binary]\nstruct A{number}<T> {{ {fields} }}\n"),
        );
    }
    let problems = chain.problems();
    let too_many = "types/A40.sky: this has more than 4096 structs in it";
    assert!(problems.contains(&too_many.to_owned()), "{problems:?}");
    let is_small = |problem: &String| problem.starts_with("types/A5.sky");
    assert!(!problems.iter().any(is_small), "{problems:?}");
}

#[test]
fn a_type_can_not_be_a_part_of_itself_by_its_argument() {
    let around = |name: &str, inner: &str| {
        format!("/// A.\n#[binary]\nstruct {name} {{ #[binary] a: {inner} }}\n")
    };
    let problems = set()
        .with("types/One.sky", &around("One", "Place<Two>"))
        .with("types/Two.sky", &around("Two", "Size<One>"))
        .problems();
    assert_eq!(
        problems,
        [
            "types/One.sky: `One` is a part of itself",
            "types/Two.sky: `One` is a part of itself",
        ]
    );
    let own = set().with("types/Own.sky", &around("Own<T>", "Own<T>"));
    assert_eq!(own.problems(), ["types/Own.sky: `Own` is a part of itself"]);
}

#[test]
fn a7_plain_needs_a_bare_number() {
    let with = |ty: &str| with_field(&format!("#[recorded, plain] from: {ty}"));
    for ty in ["u32", "Place<f32>", "Rect<Size<f32>>"] {
        assert_eq!(with(ty), [""; 0], "{ty}");
    }
    for ty in [
        "Point",
        "Points<f32>",
        "Pid<u32>",
        "Place<Points<f32>>",
        "Place<Bool<u8>>",
    ] {
        assert_eq!(
            with(ty),
            ["only a number without a type is `plain`"],
            "{ty}"
        );
    }
}

#[test]
fn c6_the_number_in_a_struct_needs_a_type() {
    let needs = "a number needs a type that says what it is";
    for ty in ["Place<f32>", "Rect<Size<f32>>", "[Place<u8>; 2]"] {
        assert_eq!(
            with_field(&format!("#[recorded] from: {ty}")),
            [needs],
            "{ty}"
        );
        for word in ["plain", "unknown", "ignored"] {
            let field = format!("#[recorded, {word}] from: {ty}");
            assert_eq!(with_field(&field), [""; 0], "{field}");
        }
    }
    // In a struct too, and in a layout.
    let other = |ty: &str| {
        let text =
            format!("/// A.\n#[binary]\nstruct Other<T> {{ #[binary] a: T, #[binary] b: {ty} }}\n");
        set().with("types/Other.sky", &text).problems()
    };
    assert_eq!(other("Size<T>"), [""; 0]);
    assert_eq!(other("Size<f32>"), [format!("types/Other.sky: {needs}")]);
    let event = |ty: &str| {
        let field = format!("#[recorded, unknown] _ = 53,\n/// A.\n#[recorded] other: {ty} = 12");
        let set = set().replace(
            "formats/ThingEvents.sky",
            "#[recorded, unknown] _ = 53",
            &field,
        );
        set.problems()
    };
    assert_eq!(event("Size<Points<f32>>"), [""; 0]);
    assert_eq!(
        event("Size<f32>"),
        [format!("formats/ThingEvents.sky: {needs}")]
    );
}

#[test]
fn a8_none_is_in_the_range_of_the_number() {
    let with = |none: &str, ty: &str| with_field(&format!("#[recorded, none = {none}] from: {ty}"));
    for (none, ty) in [
        ("-1", "Pid"),
        ("4294967295", "Pid<u32>"),
        ("0", "Mode"),
        ("min", "Points<f32>"),
        ("max", "Tags"),
    ] {
        assert_eq!(with(none, ty), [""; 0], "{none} {ty}");
    }
    let one = "only a field with one number has `none`";
    for (none, ty, wanted) in [
        ("-1", "Pid<u32>", "a `u32` is from 0 to 4294967295"),
        (
            "4294967295",
            "Pid",
            "a `i32` is from -2147483648 to 2147483647",
        ),
        ("256", "Mode", "a `u8` is from 0 to 255"),
        ("0", "Uuid", one),
        ("0", "Point", one),
        ("0", "Place<Points<f32>>", one),
    ] {
        assert_eq!(with(none, ty), [wanted], "{none} {ty}");
    }
    // A field with only a key has the number of the event's field.
    let key = |none: &str| {
        let field = format!("#[recorded, none = {none}] _ = 55");
        let set = set().replace("formats/ThingEvents.sky", "#[recorded] _ = 55", &field);
        set.problems()
    };
    assert_eq!(key("0"), [""; 0]);
    assert_eq!(
        key("-1"),
        ["formats/ThingEvents.sky: a `u32` is from 0 to 4294967295"]
    );
}

#[test]
fn k3_a_condition_names_a_field_of_a_struct() {
    let with = |ty: &str, path: &str| {
        let fact = format!(
            "\n    facts {{ #[recorded] \"A.\" holds {{ {{ {path}: 1 }} => {{ count: 2 }} count 3 }} }}\n}}\n"
        );
        let text = set().text(GET_POINTS).replace(FROM, &format!("from: {ty}"));
        let text = format!("{}{fact}", text.trim_end().trim_end_matches('}'));
        let problems = set().with(GET_POINTS, &text).problems().into_iter();
        problems
            .filter(|problem| problem.contains("names no field"))
            .map(|problem| problem.rsplit_once(".sky: ").expect("a path").1.to_owned())
            .collect::<Vec<_>>()
    };
    for (ty, path) in [
        ("Point", "from"),
        ("Point", "from.x"),
        ("Point", "request.from.x"),
        ("Rect<Points<f32>>", "from.size.width"),
        ("Rect<Points<f32>>", "request.from.origin"),
    ] {
        assert_eq!(with(ty, path), [""; 0], "{ty} {path}");
    }
    for (ty, path) in [
        ("Point", "from.width"),
        ("Point", "from.x.y"),
        ("Point", "reply.from.x"),
        ("Point", "answer.x"),
        ("Pid", "from.x"),
        ("Rect<Points<f32>>", "from.width"),
        // A list has several points, and none of them is named.
        ("Point", "points.x"),
        ("[Point; 2]", "from.x"),
    ] {
        assert_eq!(
            with(ty, path),
            [format!("`{path}` names no field")],
            "{ty} {path}"
        );
    }
}

#[test]
fn a_type_with_an_argument_in_words() {
    with_layouts(&set(), |layouts| {
        let types = &layouts.types;
        let of = |name, argument| ItemType::With(name, Box::new(argument));
        let float = ItemType::Number(NumberType::F32);
        let points = of("Points", float.clone());
        let rect = of("Rect", points.clone());
        assert_eq!(rect.to_string(), "Rect<Points<f32>>");
        assert_eq!(types.item_size(&rect).expect("a size"), 16);
        for (ty, words) in [
            (&points, "f32"),
            (&rect, "f32[4]"),
            (&ItemType::Bool(NumberType::U8), "u8"),
            (&of("Pid", ItemType::Number(NumberType::U32)), "u32"),
            // Each field starts at a multiple of 4.
            (&of("Place", ItemType::Bool(NumberType::U8)), "u8[8]"),
            (&of("Place", ItemType::Named("Tags")), "u64[2]"),
        ] {
            assert_eq!(types.on_wire(ty).expect("words").to_string(), words, "{ty}");
        }

        // The fields have the argument in place of the parameter.
        let Members::Fields(fields) = types.members(&rect).expect("its fields") else {
            panic!("no fields");
        };
        let fields: Vec<_> = fields
            .iter()
            .map(|field| (field.items.ty.to_string(), field.at))
            .collect();
        assert_eq!(
            fields,
            [
                ("Place<Points<f32>>".to_owned(), 0),
                ("Size<Points<f32>>".to_owned(), 8)
            ]
        );
        let items = Items {
            ty: rect,
            ..Items::one(NumberType::U8)
        };
        let size = types.field_of(&items, "size").expect("a field");
        assert_eq!(types.field_of(&size, "width").expect("a field").ty, points);

        for (ty, error) in [
            (
                ItemType::Named("Points"),
                "`Points` needs a `<…>` behind it",
            ),
            (ItemType::Named("Place"), "`Place` needs a `<…>` behind it"),
            (of("Point", float.clone()), "`Point` has no parameter"),
            (of("Uuid", float.clone()), "`Uuid` is not one number"),
            (
                of("Pid", ItemType::Named("Pid")),
                "the argument of `Pid` is a number",
            ),
        ] {
            assert_eq!(types.members(&ty).expect_err("an error").to_string(), error);
        }
    });
}

/// A struct with a parameter has the same values as one without, and a struct in it is a list of its own.
#[test]
fn a_struct_with_a_parameter_is_read() {
    let point = |x, y| list([Value::Integer(x), Value::Integer(y)]);
    let same = set()
        .replace(GET_POINTS, FROM, "from: Place<Points<i32>>")
        .replace(
            GET_POINTS,
            "Memory<[Point]>",
            "Memory<[Place<Points<i32>>]>",
        );
    assert_eq!(same.problems(), [""; 0]);
    let found = values(&same, "GetPoints", 0);
    assert_eq!(found, values(&Set::new(), "GetPoints", 0));
    assert_eq!(found["points"], list([point(1, 2), point(3, -1)]));

    let nested = set().replace(GET_POINTS, "[Point]", "[Rect<Points<i32>>]");
    let found = values(&nested, "GetPoints", 0);
    assert_eq!(found["points"], list([list([point(1, 2), point(3, -1)])]));
}

#[test]
fn a_type_with_an_argument_is_counted_as_its_number() {
    let counted = |ty: &str, values: &str| {
        set()
            .replace(GET_POINTS, FROM, &format!("from: {ty}"))
            .replace(GET_POINTS, "[u32; 2]", "u32")
            .replace(
                "counts/one.toml",
                "[GetPoints]\nsamples = 0",
                &format!(
                    "[GetPoints]\nsamples = 2\n[GetPoints.request]\nfrom = {{ values = {values} }}"
                ),
            )
            .problems()
            .into_iter()
            .filter(|problem| problem.starts_with("counts/"))
            .collect::<Vec<_>>()
    };
    assert_eq!(counted("Points<f32>", "[[0.5, 2]]"), [""; 0]);
    assert_eq!(counted("Bool<u32>", "[[0, 1], [1, 1]]"), [""; 0]);
    assert_eq!(counted("Mode<u32>", "[[1, 2]]"), [""; 0]);
    assert_eq!(
        counted("Mode<u32>", "[[3, 2]]"),
        ["counts/one.toml: GetPoints, request `from`: 3 was seen, and Mode<u32> does not list it"]
    );
    let struct_of = counted("Place<f32>", "[[[0.5, 1.0], 2]]");
    assert_eq!(struct_of.len(), 1, "{struct_of:?}");
    assert!(
        struct_of[0].contains("not to be written down"),
        "{struct_of:?}"
    );
}

#[test]
fn t5_an_event_can_have_fields_with_an_argument() {
    let event = "formats/Event.sky";
    let set = set()
        .replace(event, ", plain, events", ", events")
        .replace(event, "[Be<f32>; 2] = 56", "Be<Points<f32>> = 56")
        .replace(event, "#[folded]", "#[folded, events = \"all\"]");
    // The example has two of them.
    let problems = set.problems();
    assert_eq!(problems.len(), 2, "{problems:?}");
    let set = set.replace(event, "Be<Points<f32>> = 56", "[Be<Points<f32>>; 2] = 56");
    assert_eq!(set.problems(), [""; 0]);
}
