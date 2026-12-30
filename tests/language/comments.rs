//! Where a comment can stand (L4, L5), and what the formatter does with it (F15).

use crate::support::Place::*;
use crate::support::{check, errors, examples, formatted, parsed, pieces, said};

/// What a pair of braces holds.
#[derive(Clone, Copy, PartialEq)]
enum Braces {
    /// Things with a comma behind each, or blocks.
    Entries,
    /// Conditions, which start with a brace.
    Conditions,
    Properties,
    Rule,
}

/// The pieces of a text, and for each gap between them whether a comment on a line of its own can stand there. The first gap is
/// in front of the first piece, and the last one behind the last piece.
fn gaps(text: &str) -> (Vec<&str>, Vec<bool>) {
    let pieces = pieces(text);
    let mut can_stand = vec![true];
    let mut open = Vec::new();
    let mut brackets = 0;
    for (index, piece) in pieces.iter().enumerate() {
        let previous = |back: usize| index.checked_sub(back).map_or("", |at| pieces[at]);
        let is_list = |open: &[Braces]| {
            matches!(open.last(), Some(Braces::Entries | Braces::Conditions)) && brackets == 0
        };
        let is_free = match *piece {
            "#[" | "[" | "<" | "(" => {
                brackets += 1;
                false
            }
            "]" | ">" | ")" => {
                brackets -= 1;
                false
            }
            "{" => {
                let is_rule = matches!(previous(2), "must" | "should" | "may" | "not");
                open.push(match previous(1) {
                    "holds" => Braces::Conditions,
                    "lifetime" | "page" | "=>" => Braces::Properties,
                    _ if open.last() == Some(&Braces::Conditions) => Braces::Properties,
                    _ if is_rule => Braces::Rule,
                    _ => Braces::Entries,
                });
                is_list(&open)
            }
            "}" => {
                let closed = open.pop();
                let next = pieces.get(index + 1).copied().unwrap_or_default();
                let is_condition = open.last() == Some(&Braces::Conditions);
                closed.is_some() && !is_condition && next != ","
            }
            "," => is_list(&open),
            ";" => brackets == 0,
            // Before the closing brace of a rule.
            text if text.starts_with('"') => open.last() == Some(&Braces::Rule),
            _ => false,
        };
        can_stand.push(is_free);
    }
    (pieces, can_stand)
}

/// The text with each piece on a line of its own, and with something more in one of the gaps.
fn with(pieces: &[&str], gap: usize, more: &str) -> String {
    let (before, behind) = pieces.split_at(gap);
    format!("{}\n{more}\n{}\n", before.join("\n"), behind.join("\n"))
}

#[test]
fn l5_a_comment_can_stand_in_these_places_and_in_no_other() {
    let (mut allowed, mut refused) = (0, 0);
    for (name, text) in examples() {
        let (pieces, can_stand) = gaps(&text);
        // The words alone, as a comment changes the lines.
        let words = |text: &str| {
            text.replace("// A comment.", "")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        let wanted = words(&text);
        for (gap, can_stand) in can_stand.into_iter().enumerate() {
            let text = with(&pieces, gap, "// A comment.");
            if can_stand {
                allowed += 1;
                let formatted = formatted(&text);
                assert!(words(&formatted) == wanted, "{name}: {formatted}");
                assert_eq!(
                    formatted.matches("// A comment.").count(),
                    1,
                    "{name}: {formatted}"
                );
            } else {
                refused += 1;
                let errors = errors(&text);
                assert_eq!(errors.len(), 1, "{name}: {text}");
                let message = match pieces[gap] {
                    "," if errors[0].contains("comma") => {
                        "the comma comes before the comment behind it"
                    }
                    _ => "a comment can't stand here; put it above the declaration",
                };
                assert!(errors[0].contains(message), "{name}: {errors:?}");
            }
        }
    }
    assert!(allowed > 500 && refused > 2000, "{allowed} and {refused}");
}

/// Without its own check, each of these would seem to be a declaration that ends in front of the comment.
#[test]
fn l5_a_comment_in_the_middle_of_a_declaration() {
    let wanted =
        |at: &str| format!("{at}: a comment can't stand here; put it above the declaration");
    check(&[
        (
            Layout,
            "#[binary] a: Pid // A.\n{ /// A.\n#[binary] 1 },",
            &[wanted("3:26").as_str()],
        ),
        (
            Layout,
            "#[binary] a: Pid = 3 // A.\n// B.\n{ /// A.\n#[binary] 1 },",
            &[wanted("3:30").as_str()],
        ),
        (
            Flags,
            "#[binary] A = 1 // A.\n<< 2,",
            &[wanted("4:21").as_str()],
        ),
        (
            Enum,
            "#[binary] A = 1 // A.\n<< 2,",
            &[wanted("4:21").as_str()],
        ),
        // Here it is the comma that is missing.
        (
            Facts,
            "#[binary] \"A.\" holds { { a: 1 } => { b: 2 } count 3 // A.\n{ a: 2 } => { b: 2 } count 3 },",
            &["5:9: expected `,` or `}`, found `{`"],
        ),
    ]);
}

#[test]
fn f15_a_comment_moves_with_what_it_belongs_to() {
    let text = "\
// Of the file.
/// Moves.
routine MoveThing = 1 on session -> none { // Of the facts.
    facts { #[binary] \"A.\", // Of A.
        // The end of the facts.
        } // Of the facts too.
    // Of the request.
    request { // Of a.
      /// The first.
      #[binary] a: Pid, // Of a too.
      #[binary] b: Pid // Of b.
      // The end of the request.
    }

    // The end of the routine.
} // Of the routine.

//// The end of the file.   \t
";
    let wanted = "\
// Of the file.
/// Moves.
routine MoveThing = 1 on session -> none {
    // Of the request.
    request {
        // Of a.
        /// The first.
        #[binary] a: Pid, // Of a too.
        #[binary] b: Pid, // Of b.
        // The end of the request.
    }

    // Of the facts.
    facts {
        #[binary] \"A.\", // Of A.
        // The end of the facts.
    } // Of the facts too.

    // The end of the routine.
} // Of the routine.

//// The end of the file.
";
    assert_eq!(formatted(text), wanted);
}

#[test]
fn f15_a_comment_behind_a_long_declaration_is_behind_its_last_line() {
    let text = Facts.file(&format!(
        "#[binary] \"{}end.\", // Of it.",
        "word ".repeat(30)
    ));
    let formatted = formatted(&text);
    assert!(
        formatted.contains("word end.\", // Of it.\n"),
        "{formatted}"
    );
}

#[test]
fn f2_a_comment_is_never_broken_and_does_not_count() {
    let comment = format!("// {}", "word ".repeat(40).trim_end());
    let text = Request.file(&format!("{comment}\n#[binary] a: Pid, {comment}"));
    assert_eq!(formatted(&text), text);
}

#[test]
fn a_comment_can_be_anything() {
    let text = Request.file("// \" { #[ `[ /* é 漢 \\\n#[binary] a: Pid,\n//\n");
    assert_eq!(formatted(&text), text.replace("//\n\n", "//\n"));
    // A comment is no text, so this field has none.
    assert!(said(&text).contains("text: None"));
    parsed("//\n//\n/// A.\n#[binary]\nid ThingId: u32;//");
}
