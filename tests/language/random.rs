//! Texts that nobody would write: nothing panics, and what is read is formatted in one way. The numbers are the same in each run.

use skylight_idl::diagnostic::Color;
use skylight_idl::source::Source;

use crate::support::{Random, diagnostics, errors, examples, formatted, pieces, said};

/// Reads a text and shows its errors. If it has none, it also goes through the formatter.
fn survives(text: &str) -> bool {
    let found = diagnostics(text);
    let source = Source::new("test.sky", text);
    for error in &found {
        assert!(
            error
                .render(&source, Color::On)
                .contains(&error.message.replace('\t', "    ")),
            "{text}"
        );
    }
    if found.is_empty() {
        formatted(text);
    }
    found.is_empty()
}

/// The same pieces with other spaces and line breaks, also in the texts.
fn messy(text: &str, random: &mut Random) -> String {
    let mut messy = String::new();
    for piece in pieces(text) {
        if let Some(line) = piece.strip_prefix("///") {
            for (index, word) in line.split_whitespace().enumerate() {
                if index == 0 {
                    messy.push_str(random.one_of(&["/// ", "///\t"]));
                } else {
                    messy.push_str(random.one_of(&[" ", " ", " ", "\n/// ", "\t\n\t ///  "]));
                }
                messy.push_str(word);
            }
            messy.push_str(random.one_of(&["\n", "  \n"]));
            continue;
        }
        if piece.starts_with('"') {
            for (index, word) in piece.split_whitespace().enumerate() {
                if index > 0 {
                    messy.push_str(random.one_of(&[" ", " ", "\n", "  \n\t  "]));
                }
                messy.push_str(word);
            }
        } else {
            messy.push_str(piece);
        }
        messy.push_str(random.one_of(&[" ", "  ", "\t", "\n", "\n    "]));
    }
    if random.below(2) == 0 {
        messy
    } else {
        messy.replace('\n', "\r\n")
    }
}

#[test]
fn spaces_do_not_matter() {
    let mut random = Random::new(1);
    for (name, text) in examples() {
        // Without the empty lines of the author, which would be lost.
        let text = formatted(&text.replace("\n\n", "\n"));
        for _ in 0..8 {
            let messy = messy(&text, &mut random);
            assert!(formatted(&messy) == text, "{name}:\n{messy}");
        }
    }
}

#[test]
fn a_file_can_stop_anywhere() {
    for (_, text) in examples() {
        for (end, _) in text.char_indices().step_by(17) {
            let cut = &text[..end];
            assert!(
                !survives(cut) || end + 2 > text.trim_end().len() || cut.is_empty(),
                "{cut}"
            );
        }
    }
}

#[test]
fn any_change_of_the_pieces_is_read_or_refused() {
    let mut random = Random::new(2);
    let examples = examples();
    let mut read = 0;
    for _ in 0..4000 {
        let (_, text) = &examples[random.below(examples.len())];
        let mut pieces = pieces(text);
        let at = random.below(pieces.len());
        match random.below(4) {
            0 => drop(pieces.remove(at)),
            1 => pieces.insert(at, pieces[at]),
            2 => pieces.swap(at, random.below(at + 1)),
            _ => pieces[at] = pieces[random.below(pieces.len())],
        }
        read += usize::from(survives(&pieces.join("\n")));
    }
    assert!((200..3000).contains(&read), "{read}");
}

#[test]
fn any_characters_are_read_or_refused() {
    const CHARACTERS: [&str; 24] = [
        "\"",
        "\\",
        "/",
        "//",
        "///",
        "#",
        "[",
        "]",
        "{",
        "}",
        "<",
        ">",
        ".",
        "=",
        "-",
        "0x",
        "\n\n",
        "\r",
        "\t",
        "\0",
        "\u{feff}",
        "é",
        "漢",
        "👩‍💻",
    ];
    let mut random = Random::new(3);
    let examples = examples();
    for _ in 0..4000 {
        let (_, text) = &examples[random.below(examples.len())];
        let mut text = text.clone();
        for _ in 0..=random.below(3) {
            let mut at = random.below(text.len());
            while !text.is_char_boundary(at) {
                at -= 1;
            }
            text.insert_str(at, random.one_of(&CHARACTERS));
        }
        survives(&text);
    }
    for _ in 0..4000 {
        let text: String = (0..random.below(12))
            .map(|_| random.one_of(&CHARACTERS))
            .collect();
        survives(&text);
    }
}

/// Comments in many places at once. That each place is right by itself is tested in `comments`.
#[test]
fn comments_survive() {
    let mut random = Random::new(4);
    for (name, text) in examples() {
        for _ in 0..5 {
            let mut count = 0;
            let mut with_comments = String::new();
            for line in text.lines() {
                with_comments.push_str(line);
                // Only where a block or a declaration ends or begins, and not in a condition.
                let is_free = !line.starts_with("            ")
                    && !line.ends_with("=> {")
                    && !line.trim_start().starts_with("///");
                let ends = ["},", "}", ";"].iter().any(|end| line.trim_start() == *end)
                    || line.ends_with(" {");
                if is_free && ends && random.below(2) == 0 {
                    let gap = random.one_of(&[" ", "\n", "\n\n", "\n// c\n\n"]);
                    count += 1 + gap.matches("// c").count();
                    with_comments.push_str(gap);
                    with_comments.push_str("// c \"x\" {");
                }
                with_comments.push('\n');
            }
            if !errors(&with_comments).is_empty() {
                // It was behind the brace of a rule or of properties, where none can stand.
                continue;
            }
            let formatted = formatted(&with_comments);
            assert_eq!(
                formatted.matches("// c").count(),
                count,
                "{name}:\n{with_comments}"
            );
            assert!(said(&formatted) == said(&text), "{name}:\n{with_comments}");
        }
    }
}

/// A large file and a brace in a brace are no problem. That only some of many errors are shown is tested with the program.
#[test]
fn large_files() {
    let fields: String = (0..5_000)
        .map(|index| format!("#[binary] a{index}: u32,\n"))
        .collect();
    let text = crate::support::Place::Request.file(&fields);
    assert!(survives(&text));
    for (open, count) in [
        ("{ ", 50_000),
        ("[", 50_000),
        ("#[", 50_000),
        ("Be<", 50_000),
        ("A<", 50_000),
        ("[ ` ", 10_000),
    ] {
        assert!(!survives(&format!(
            "/// A.\nroutine MoveThing = 1 on session {}",
            open.repeat(count)
        )));
        survives(&format!(
            "/// {}\n#[binary]\nid ThingId: u32;",
            open.repeat(count).trim_end()
        ));
    }
    let deep = format!("#[binary] a: {}", "A<".repeat(50_000));
    assert!(!survives(&crate::support::Place::Request.file(&deep)));
    let same = "#[binary] a: u32,".repeat(5_000);
    let errors = diagnostics(&crate::support::Place::Request.file(&same));
    assert_eq!(errors.len(), 4_999);
}
