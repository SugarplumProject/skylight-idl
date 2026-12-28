//! Shows a diagnostic as the Rust compiler shows one (E1).

use annotate_snippets::{Annotation, AnnotationKind, Group, Level, Origin, Renderer, Snippet};

use super::{Diagnostic, Label, Severity};
use crate::source::{Source, Span};

/// Whether the text has colors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    /// With the escape codes of a terminal.
    On,
    /// Only the text.
    Off,
}

impl Diagnostic {
    /// Shows it with the lines of the file, and a line break at the end.
    #[must_use]
    pub fn render(&self, source: &Source, color: Color) -> String {
        let shown = |label: &Label| {
            // A place that goes over several lines is marked where it starts.
            let line = source.whole_lines(Span::new(label.span.start, label.span.start));
            Span::new(label.span.start, label.span.end.min(line.end))
        };
        let primary = shown(&self.primary);
        // Only the lines between the places. All of them are read and drawn for each error, so an error in a long line costs as
        // much as that line is long. That is why the tool shows only the first errors of a file (E4).
        let all = self.secondary.iter().map(shown).fold(primary, |all, span| {
            Span::new(all.start.min(span.start), all.end.max(span.end))
        });
        let lines = source.whole_lines(all);
        let mark = |kind: AnnotationKind, label: &Label| -> Annotation<'_> {
            let span = shown(label);
            kind.span(span.start - lines.start..span.end - lines.start)
                .label(label.text.clone())
        };
        let snippet = Snippet::source(&source.text()[lines.range()])
            .path(source.name())
            .line_start(source.position(lines.start).line)
            .annotation(mark(AnnotationKind::Primary, &self.primary))
            .annotations(
                self.secondary
                    .iter()
                    .map(|label| mark(AnnotationKind::Context, label)),
            );
        let level = match self.severity {
            Severity::Error => Level::ERROR,
            Severity::Warning => Level::WARNING,
        };
        let title = level.primary_title(self.message.as_str());
        finish(title.element(snippet), self.help.as_deref(), color)
    }
}

/// Shows an error that has no place in a file, such as a missing one. `path` is where it was looked for.
#[must_use]
pub fn render_without_place(
    message: &str,
    path: Option<&str>,
    help: Option<&str>,
    color: Color,
) -> String {
    let title = Level::ERROR.primary_title(message);
    finish(title.elements(path.map(Origin::path)), help, color)
}

fn finish<'a>(error: Group<'a>, help: Option<&'a str>, color: Color) -> String {
    let help = help.map(|text| Group::with_title(Level::HELP.secondary_title(text)));
    let groups: Vec<_> = std::iter::once(error).chain(help).collect();
    let renderer = match color {
        Color::On => Renderer::styled(),
        Color::Off => Renderer::plain(),
    };
    let mut text = renderer.render(&groups);
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line and the column in the `-->` line of what is shown.
    fn shown_place(source: &Source, span: Span) -> String {
        let text = Diagnostic::error(span, "x").render(source, Color::Off);
        let line = text.lines().find(|line| line.contains("-->")).unwrap();
        line.split_once("--> f:").unwrap().1.to_owned()
    }

    #[test]
    fn e2_the_place_that_is_shown_is_the_position() {
        // Tabs, wide characters, one of two code points, one without a width, and both line breaks.
        let source = Source::new("f", "\t\ta\r\n漢字 b\te\u{301} c\u{200b}d\n\r\n\tlast");
        for (at, character) in source.text().char_indices() {
            if matches!(character, '\r' | '\n') {
                continue;
            }
            let place = source.position(at);
            assert_eq!(
                shown_place(&source, Span::new(at, at + character.len_utf8())),
                format!("{}:{}", place.line, place.column)
            );
        }
        let end = source.text().len();
        assert_eq!(shown_place(&source, Span::new(end, end)), "4:6");
    }

    #[test]
    fn the_mark_is_under_the_word_behind_a_tab_and_wide_characters() {
        let source = Source::new("f", "\t漢 word\r\nnext");
        let start = source.text().find("word").unwrap();
        let text =
            Diagnostic::error(Span::new(start, start + 4), "wrong").render(&source, Color::Off);
        assert_eq!(
            text,
            "error: wrong\n --> f:1:4\n  |\n1 |     漢 word\n  |        ^^^^\n"
        );
    }

    #[test]
    fn an_empty_file_can_have_an_error() {
        let source = Source::new("f", "");
        assert_eq!(shown_place(&source, Span::new(0, 0)), "1:1");
    }

    #[test]
    fn colors_only_when_asked_for() {
        let source = Source::new("f", "word");
        let error = Diagnostic::error(Span::new(0, 4), "wrong").help("right");
        assert!(!error.render(&source, Color::Off).contains('\u{1b}'));
        assert!(error.render(&source, Color::On).contains('\u{1b}'));
    }
}
