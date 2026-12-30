//! Pieces of HTML and of English.
//!
//! The HTML has no empty line, because Markdown would end it there. It uses `<samp>` for bytes and code, because mdBook puts its own
//! style on every `<code>`.

use std::fmt::Display;

use super::PageError;

/// A text with everything that HTML would read as its own.
pub(super) fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#x27;"),
            other => escaped.push(other),
        }
    }
    escaped
}

/// An element with these attributes. `inner` is HTML.
pub(super) fn with(name: &str, attributes: &[(&str, &str)], inner: impl Display) -> String {
    let attributes = attributes.iter();
    let attributes: String = attributes
        .map(|(key, value)| format!(" {key}=\"{}\"", escape(value)))
        .collect();
    format!("<{name}{attributes}>{inner}</{name}>")
}

/// An element without attributes.
pub(super) fn tag(name: &str, inner: impl Display) -> String {
    with(name, &[], inner)
}

/// An element with a class, or with several.
pub(super) fn classed(name: &str, class: &str, inner: impl Display) -> String {
    with(name, &[("class", class)], inner)
}

pub(super) fn link(address: &str, inner: impl Display) -> String {
    with("a", &[("href", address)], inner)
}

/// A closed list with its length, or nothing if it is empty.
pub(super) fn fold(title: &str, items: &[String]) -> String {
    if items.is_empty() {
        return String::new();
    }
    let count = classed("span", "count", items.len());
    let summary = tag("summary", format!("{title} {count}"));
    classed("details", "fold", summary + &tag("ul", list_items(items)))
}

pub(super) fn list_items(items: &[String]) -> String {
    items.iter().map(|item| tag("li", item)).collect()
}

/// All parts of an entry that are not empty.
pub(super) fn block(parts: &[String]) -> Result<String, PageError> {
    let parts: Vec<_> = parts.iter().filter(|part| !part.is_empty()).collect();
    let mut text = String::from("\n");
    for part in parts {
        text += part;
        text.push('\n');
    }
    let mut lines = text[1..text.len() - 1].split('\n');
    if lines.any(|line| line.trim().is_empty()) {
        return Err(PageError::new("an empty line would end the HTML"));
    }
    Ok(classed("div", "entry", text))
}

/// The name of a field for a reader: `shape_size` is "Shape size".
pub(super) fn human(name: &str) -> String {
    upper_first(&name.replace('_', " ").to_lowercase())
}

pub(super) fn upper_first(text: &str) -> String {
    let mut characters = text.chars();
    let first = characters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(characters).collect()
}

/// "1 byte" or "2 bytes".
pub(super) fn count(number: u64, one: &str) -> String {
    let end = if number == 1 { "" } else { "s" };
    format!("{number} {one}{end}")
}

/// "a, b and c".
pub(super) fn listing(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// The bytes with a space between each two.
pub(super) fn hex(bytes: &[u8]) -> String {
    let bytes: Vec<_> = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    bytes.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_element_has_its_attributes() {
        let shown = with("a", &[("class", "b"), ("title", "\"it's\" <&>")], "<i>");
        assert_eq!(
            shown,
            "<a class=\"b\" title=\"&quot;it&#x27;s&quot; &lt;&amp;&gt;\"><i></a>"
        );
    }

    #[test]
    fn a_list_reads_as_a_sentence() {
        let items = |items: &[&str]| {
            listing(
                &items
                    .iter()
                    .map(|item| (*item).to_owned())
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(items(&["a"]), "a");
        assert_eq!(items(&["a", "b"]), "a and b");
        assert_eq!(items(&["a", "b", "c"]), "a, b and c");
        assert_eq!(
            (count(1, "bit"), count(0, "bit")),
            ("1 bit".to_owned(), "0 bits".to_owned())
        );
        assert_eq!(human("CGS_window_id"), "Cgs window id");
    }

    #[test]
    fn an_empty_line_would_end_the_html() {
        assert!(block(&["a".to_owned(), String::new(), "b".to_owned()]).is_ok());
        for bad in ["a\n\nb", "a\n \nb", "\na"] {
            assert!(block(&[bad.to_owned()]).is_err(), "{bad:?}");
        }
    }
}
