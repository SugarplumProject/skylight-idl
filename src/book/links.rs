//! Where everything is in the book.

use indexmap::IndexMap;

use super::PageError;

/// The places of all headings, types and topics.
#[derive(Clone, Debug, Default)]
pub(super) struct Places {
    /// The headings by their texts, and the types. A place is a page with its anchor.
    pub(super) named: IndexMap<String, String>,
    /// The places of `flow:drawing` and others, which can also be whole addresses.
    pub(super) topics: IndexMap<String, String>,
}

/// The places as seen from one page.
#[derive(Clone, Copy, Debug)]
pub(super) struct View<'a> {
    /// All of them.
    pub(super) places: &'a Places,
    /// The path of the page.
    pub(super) page: &'a str,
}

impl View<'_> {
    /// The address of a routine, a type or a topic.
    pub(super) fn link(&self, target: &str) -> Result<String, PageError> {
        let Places { named, topics } = self.places;
        let place = named.get(target).or_else(|| topics.get(target));
        let error = || PageError::new(format!("a link to {target}, which no page has"));
        place
            .map(|place| address(self.page, place))
            .ok_or_else(error)
    }
}

/// How a page links to a place.
pub(super) fn address(page: &str, place: &str) -> String {
    if place.contains("://") {
        return place.to_owned();
    }
    let (path, anchor) = split(place);
    if path == page && anchor.len() > 1 {
        return anchor.to_owned();
    }
    relative(path, folder(page)) + anchor
}

/// The path of a place, and its anchor with the `#`, which can be missing.
pub(super) fn split(place: &str) -> (&str, &str) {
    place.split_at(place.find('#').unwrap_or(place.len()))
}

/// The folder of a page, which is empty for one at the top.
pub(super) fn folder(page: &str) -> &str {
    page.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// The way from a folder to a file.
fn relative(path: &str, folder: &str) -> String {
    let names = |path: &'_ str| -> Vec<String> {
        let names = path.split('/').filter(|name| !name.is_empty());
        names.map(str::to_owned).collect()
    };
    let (path, folder) = (names(path), names(folder));
    let same = path.iter().zip(&folder);
    let same = same.take_while(|(one, other)| one == other).count();
    let up = std::iter::repeat_n("..", folder.len() - same);
    let down = path[same..].iter().map(String::as_str);
    let way: Vec<_> = up.chain(down).collect();
    if way.is_empty() {
        ".".to_owned()
    } else {
        way.join("/")
    }
}

/// The file that a path in a page goes to.
pub(super) fn join(folder: &str, path: &str) -> String {
    let mut names: Vec<&str> = Vec::new();
    for name in folder.split('/').chain(path.split('/')) {
        match name {
            "" | "." => {}
            ".." if names.last().is_some_and(|last| *last != "..") => {
                names.pop();
            }
            name => names.push(name),
        }
    }
    names.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_starts_at_the_page() {
        for (page, place, wanted) in [
            ("a.md", "b.md#x", "b.md#x"),
            ("a.md", "a.md#x", "#x"),
            ("a.md", "a.md", "a.md"),
            ("r/w/a.md", "r/types.md#x", "../types.md#x"),
            ("r/w/a.md", "r/w/b.md", "b.md"),
            ("a.md", "https://example.org/b#x", "https://example.org/b#x"),
        ] {
            assert_eq!(address(page, place), wanted);
        }
        assert_eq!(join("r/w", "../types.md"), "r/types.md");
        assert_eq!(join("", "a/./b.md"), "a/b.md");
    }
}
