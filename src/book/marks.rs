//! The marks that say how we know something.

use super::html::{classed, link, with};
use super::links::View;
use super::{PageError, html};
use crate::words::Evidence;

/// In the order of the legend.
const ALL: [Evidence; 5] = [
    Evidence::Recorded,
    Evidence::Binary,
    Evidence::Tested,
    Evidence::Inferred,
    Evidence::Header,
];

/// The word for it in the pages, such as `mac` in `[mac]`.
const fn word(evidence: Evidence) -> &'static str {
    match evidence {
        Evidence::Recorded => "mac",
        Evidence::Binary => "binary",
        Evidence::Tested => "run",
        Evidence::Inferred => "inferred",
        Evidence::Header => "public",
    }
}

const fn symbol(evidence: Evidence) -> &'static str {
    match evidence {
        Evidence::Recorded => "🍎",
        Evidence::Binary => "🔍",
        Evidence::Tested => "🧪",
        Evidence::Inferred => "💭",
        Evidence::Header => "📖",
    }
}

const fn meaning(evidence: Evidence) -> &'static str {
    match evidence {
        Evidence::Recorded => "seen on real macOS",
        Evidence::Binary => "read from Apple's binary",
        Evidence::Tested => "seen in our runs",
        Evidence::Inferred => "our conclusion, not checked",
        Evidence::Header => "from Apple's public headers",
    }
}

/// What it says of a routine as a whole, in the list of all routines, where a header says nothing.
const fn meaning_of_routine(evidence: Evidence) -> Option<&'static str> {
    match evidence {
        Evidence::Recorded => Some("in a recording"),
        Evidence::Binary => Some("its message was read, at least in part, from Apple's binary"),
        Evidence::Tested => Some("seen in our runs, but in no recording"),
        Evidence::Inferred => Some("what it does is a guess"),
        Evidence::Header => None,
    }
}

/// In the order of that list.
const OF_ROUTINE: [Evidence; 4] = [
    Evidence::Recorded,
    Evidence::Tested,
    Evidence::Binary,
    Evidence::Inferred,
];

/// The evidence with this word in the pages.
pub(super) fn from_word(name: &str) -> Option<Evidence> {
    ALL.into_iter().find(|evidence| word(*evidence) == name)
}

fn shown(evidence: Evidence, meaning: &str) -> String {
    let says = format!("{}: {meaning}", word(evidence));
    let attributes = [
        ("class", "ev"),
        ("role", "img"),
        ("aria-label", &says),
        ("title", &says),
    ];
    with("span", &attributes, symbol(evidence))
}

/// The mark in a place of its own.
pub(super) fn mark(evidence: Evidence) -> String {
    shown(evidence, meaning(evidence))
}

/// The mark in running text, where an inferred fact also says so in a word. A `&nbsp;` before it keeps it on the line of the text.
pub(super) fn mark_in_text(evidence: Evidence) -> String {
    let word = if evidence == Evidence::Inferred {
        "&nbsp;inferred"
    } else {
        ""
    };
    mark(evidence) + word
}

/// The marks of a routine as a whole.
pub(super) fn marks_of_routine(known: &[Evidence]) -> String {
    let all = OF_ROUTINE.into_iter().filter(|each| known.contains(each));
    all.filter_map(|each| Some(shown(each, meaning_of_routine(each)?)))
        .collect()
}

pub(super) fn legend(view: &View<'_>) -> Result<String, PageError> {
    let marks = ALL.map(|evidence| {
        let says = format!("{} {}", mark(evidence), meaning(evidence));
        html::tag("span", says)
    });
    let more = link(&view.link("page:marks")?, "More");
    let text = format!("{}. {more}", marks.join(" · "));
    Ok(classed("p", "legend", text))
}

/// The legend of the list of all routines.
pub(super) fn legend_of_routines() -> String {
    let marks = OF_ROUTINE.into_iter().filter_map(|evidence| {
        let says = meaning_of_routine(evidence)?;
        Some(format!("{}&nbsp;{says}", shown(evidence, says)))
    });
    let marks: Vec<_> = marks.collect();
    let text = format!(
        "Here a mark is about the routine as a whole: {}.",
        marks.join(" · ")
    );
    classed("p", "legend", text)
}

/// Puts the marks in place of `[mac]` and the others in the Markdown of a page. A tag can be in bold. What is in code stays as it
/// is, and so does a link with such a name.
pub(super) fn with_marks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(first) = text[at..].chars().next() {
        if let Some(length) = code(text, at) {
            out += &text[at..at + length];
            at += length;
        } else if let Some((length, mark)) = tagged(text, at) {
            out += &mark;
            at += length;
        } else {
            out.push(first);
            at += first.len_utf8();
        }
    }
    out
}

/// How long the code is that starts here: a block between two lines with a fence, or a piece in one line.
fn code(text: &str, at: usize) -> Option<usize> {
    let rest = &text[at..];
    let ticks = rest.len() - rest.trim_start_matches('`').len();
    if at == 0 || text[..at].ends_with('\n') {
        for fence in (3..=ticks).rev() {
            let end = format!("\n{}", &rest[..fence]);
            if let Some(found) = rest[fence..].find(&end) {
                return Some(fence + found + end.len());
            }
        }
    }
    let line = rest.split('\n').next().unwrap_or_default();
    for fence in (1..=ticks).rev() {
        // There is at least one character in it.
        let Some(inside) = line[fence..].chars().next() else {
            continue;
        };
        let start = fence + inside.len_utf8();
        if let Some(found) = line[start..].find(&line[..fence]) {
            return Some(start + found + fence);
        }
    }
    None
}

/// The mark for the tag that starts here, and how long the tag is. The space before one belongs to it, except at the start of a
/// line or of a cell.
fn tagged(text: &str, at: usize) -> Option<(usize, String)> {
    let whole = &text[at..];
    let mut rest = whole;
    let mut space = "";
    if let Some(behind) = rest.strip_prefix(' ') {
        let before = &text[..at];
        let line = before.rsplit('\n').next().unwrap_or_default();
        let is_number = matches!(line.as_bytes(), [digit, b'.'] if digit.is_ascii_digit());
        let last = before.chars().next_back()?;
        if last.is_whitespace() || ['|', '>', '-'].contains(&last) || is_number {
            return None;
        }
        (space, rest) = ("&nbsp;", behind);
    }
    let bold = rest.strip_prefix("**");
    rest = bold.unwrap_or(rest);
    let (name, behind) = rest.strip_prefix('[')?.split_once(']')?;
    let evidence = from_word(name)?;
    let behind = if bold.is_some() {
        behind.strip_prefix("**")?
    } else {
        behind
    };
    if behind.starts_with('(') {
        return None;
    }
    let length = whole.len() - behind.len();
    Some((length, format!("{space}{}", mark_in_text(evidence))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_becomes_a_mark() {
        let text = "Seen. [mac] Read. **[binary]** **Bold.** **[run]**\n\n| [mac] | a [public](b.md) |\n\n- [mac] `[mac]`\n\n```\n[mac]\n```\n";
        let [mac, binary, run] = [Evidence::Recorded, Evidence::Binary, Evidence::Tested].map(mark);
        assert_eq!(
            with_marks(text),
            format!(
                "Seen.&nbsp;{mac} Read.&nbsp;{binary} **Bold.**&nbsp;{run}\n\n| {mac} | a [public](b.md) |\n\n- {mac} `[mac]`\n\n```\n[mac]\n```\n"
            )
        );
    }

    #[test]
    fn code_and_other_words_stay() {
        for text in [
            "[other] [Mac]",
            "``a ` [mac]``",
            "````\n```\n[mac]\n````",
            "**[mac]*",
        ] {
            let expected = text.replace("**[mac]*", &format!("**{}*", mark(Evidence::Recorded)));
            assert_eq!(with_marks(text), expected);
        }
        // Without an end, it is no code.
        assert!(with_marks("` [mac]").contains("ev"));
        assert!(with_marks("1. [mac]").starts_with("1. <span"));
        assert!(with_marks("a [inferred]").ends_with("</span>&nbsp;inferred"));
    }
}
