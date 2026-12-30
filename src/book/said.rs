//! What a routine, a type and a format can all have: requirements, facts and what is not known.

use super::PageError;
use super::html::{classed, fold, tag, with};
use super::marks::mark_in_text;
use super::show::{Entries, Names, evidence_of, text_of};
use crate::ast::{Common, Level};
use crate::words::Word;

/// The words of RFC 2119.
const fn key_word(level: Level) -> &'static str {
    match level {
        Level::Must => "MUST",
        Level::MustNot => "MUST NOT",
        Level::Should => "SHOULD",
        Level::ShouldNot => "SHOULD NOT",
        Level::May => "MAY",
    }
}

impl Entries<'_> {
    /// The end of an entry. `owner` is what has the definition.
    pub(super) fn said(
        &self,
        owner: &str,
        definition: &impl Common,
        names: &Names,
    ) -> Result<[String; 3], PageError> {
        let facts = definition.facts();
        let facts = facts.map(|fact| self.fact(&fact.text.value, evidence_of(&fact.front)?, names));
        let unknowns = definition.unknowns();
        let unknowns = unknowns.map(|text| self.text(&text.value, names));
        Ok([
            self.requirements(owner, definition, names)?,
            fold("What Big Sur does", &facts.collect::<Result<Vec<_>, _>>()?),
            fold("Not known", &unknowns.collect::<Result<Vec<_>, _>>()?),
        ])
    }

    fn requirements(
        &self,
        owner: &str,
        definition: &impl Common,
        names: &Names,
    ) -> Result<String, PageError> {
        let mut items = String::new();
        for rule in definition.rules() {
            let name = format!(
                "{}-{}",
                owner.to_lowercase(),
                rule.id.value.replace('_', "-")
            );
            let anchor = [
                ("class", "anchor"),
                ("href", &format!("#{name}")),
                ("aria-label", "Link to this requirement"),
            ];
            let text = format!(
                "A {} {} {}. {}&nbsp;{} {}",
                rule.who.word(),
                tag("strong", key_word(rule.level)),
                self.text(&rule.text.value, names)?,
                self.text(text_of(&rule.front), names)?,
                mark_in_text(evidence_of(&rule.front)?),
                with("a", &anchor, "#"),
            );
            items += &with("li", &[("id", &name)], text);
        }
        if items.is_empty() {
            return Ok(items);
        }
        let title = classed("p", "label", "Requirements");
        Ok(classed("div", "rules", title + &tag("ul", items)))
    }
}
