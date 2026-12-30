//! What the texts of the definitions are made of: text, code, links and the names of types and routines.

/// A piece of a text.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Piece<'t> {
    /// Text without any marks.
    Text(&'t str),
    /// `code`, which is often the name of a field.
    Code(&'t str),
    /// The words of a link, and the place that it goes to.
    Link(&'t str, &'t str),
    /// `[Name]`: a type or a routine.
    Name(&'t str),
}

/// Code, a link or a name at the start of a text, and what follows it.
fn marked(text: &str) -> Option<(Piece<'_>, &str)> {
    if let Some(rest) = text.strip_prefix('`') {
        let (code, rest) = rest.split_once('`')?;
        return (!code.is_empty()).then_some((Piece::Code(code), rest));
    }
    let inside = text.strip_prefix('[')?;
    let (label, rest) = inside.split_at_checked(inside.find([']', '`'])?)?;
    let rest = rest.strip_prefix(']')?;
    if !label.is_empty()
        && let Some(target) = rest.strip_prefix('(')
        && let Some((target, rest)) = target.split_once(')')
    {
        return Some((Piece::Link(label, target), rest));
    }
    let is_name = label.starts_with(|first: char| first.is_ascii_uppercase())
        && label.chars().all(is_word_character);
    is_name.then_some((Piece::Name(label), rest))
}

/// All of a text in its pieces.
pub(crate) fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    // `start` is where the text begins that is no piece yet.
    let (mut start, mut at) = (0, 0);
    while let Some(next) = text[at..].find(['`', '[']) {
        at += next;
        let Some((piece, rest)) = marked(&text[at..]) else {
            at += 1;
            continue;
        };
        if at > start {
            pieces.push(Piece::Text(&text[start..at]));
        }
        pieces.push(piece);
        at = text.len() - rest.len();
        start = at;
    }
    if start < text.len() {
        pieces.push(Piece::Text(&text[start..]));
    }
    pieces
}

/// Whether this can be a part of a word.
pub(crate) fn is_word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_has_code_links_and_names() {
        assert_eq!(
            pieces("See [Mode], `a [b]` and [the list](format:lists)."),
            [
                Piece::Text("See "),
                Piece::Name("Mode"),
                Piece::Text(", "),
                Piece::Code("a [b]"),
                Piece::Text(" and "),
                Piece::Link("the list", "format:lists"),
                Piece::Text("."),
            ]
        );
        for plain in [
            "[lower]", "[a `b", "``", "[]", "[](x)", "a [b](c", "`a", "[A b]",
        ] {
            assert_eq!(pieces(plain), [Piece::Text(plain)], "{plain}");
        }
        assert_eq!(pieces("[[Mode]"), [Piece::Text("["), Piece::Name("Mode")]);
        assert_eq!(pieces("``a`"), [Piece::Text("`"), Piece::Code("a")]);
    }
}
