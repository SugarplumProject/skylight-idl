//! Numbers that make no sense in their place (rule C1).

use crate::support::Place::*;
use crate::support::check;

#[test]
fn c1_how_many_there_are_is_at_least_one() {
    let wanted = |place: &'static str| [place.to_owned() + ": this number can't be less than 1"];
    for number in ["0", "-1", "0x0"] {
        let cases = [
            (Request, format!("#[binary] a: [u32; {number}],"), "4:28"),
            (
                File,
                format!("/// A.\n#[binary]\nid ThingId: [u8; {number}];"),
                "3:18",
            ),
        ];
        for (place, piece, at) in cases {
            check(&[(place, &piece, &[&wanted(at)[0]])]);
        }
    }
    check(&[
        (Request, "#[binary] a: [Pid; 1],", &[]),
        (File, "/// A.\n#[binary]\nid ThingId: [u8; 1];", &[]),
    ]);
}

#[test]
fn c1_these_numbers_are_not_negative() {
    const WANTED: &str = "this number can't be less than 0";
    let cases = [
        (Request, "#[binary, max = N] a: Pid,", "4:25"),
        (Layout, "#[binary, offset = N] a: Pid,", "3:28"),
        (Layout, "#[binary, bits(N..=3)] a,", "3:24"),
        (Layout, "#[binary, bits(0..=N)] a,", "3:28"),
        (
            Facts,
            "#[binary] \"A.\" holds { { a: 1 } => { b: 2 } count N },",
            "4:59",
        ),
        (
            Shmem,
            "#[binary] page { port: MoveThing.a, size: N }",
            "2:47",
        ),
        (
            Shmem,
            "#[binary] page { port: MoveThing.a, size: 1, mapped: N }",
            "2:58",
        ),
        (
            File,
            "/// A.\nroutine MoveThing = N on session -> none;",
            "2:21",
        ),
    ];
    for (place, piece, at) in cases {
        check(&[
            (
                place,
                &piece.replace('N', "-1"),
                &[&format!("{at}: {WANTED}")],
            ),
            (place, &piece.replace('N', "0"), &[]),
        ]);
    }
}

/// All other numbers can be negative.
#[test]
fn negative_numbers() {
    check(&[
        (Errors, "/// A.\n#[binary] -50,", &[]),
        (Enum, "#[binary] A = -1,", &[]),
        (Layout, "#[binary] a = -1 { /// A.\n#[binary] -2 },", &[]),
        (
            Facts,
            "#[binary] \"A.\" holds { { a: -1 } => { b: -2.0 } count 3 },",
            &[],
        ),
    ]);
}
