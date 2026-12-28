//! Facts and rules, which routines, types and formats have (C5).

use super::Checker;
use crate::ast::{Common, Level, Rule};
use crate::diagnostic::Diagnostic;
use crate::words::{Evidence, Strength};

/// What a rule that rests only on recordings has to have in its reason if it is a `should`.
const NOT_KNOWN: &str = "not known";

impl Checker<'_> {
    pub(super) fn rules(&self, definition: &impl Common, found: &mut Vec<Diagnostic>) {
        /// Why the evidence of a rule can't carry its level, if that is so.
        fn weak_evidence(rule: &Rule) -> Option<String> {
            let evidence = rule.front.evidence()?;
            let is_too_weak = match rule.level {
                Level::Must | Level::MustNot => {
                    matches!(evidence, Evidence::Recorded | Evidence::Inferred)
                }
                Level::May => evidence == Evidence::Inferred,
                Level::Should | Level::ShouldNot => {
                    let reason = rule.front.text.as_ref().map_or("", |text| &text.value);
                    return (evidence == Evidence::Recorded && !reason.contains(NOT_KNOWN)).then(|| {
                    format!(
                        "a `{}` that rests on `{evidence}` has to say in its reason what is not known",
                        Strength::Should
                    )
                });
                }
            };
            let strength = match rule.level {
                Level::May => Strength::May,
                _ => Strength::Must,
            };
            is_too_weak.then(|| format!("a `{strength}` can't rest on `{evidence}`"))
        }

        for rule in definition.rules() {
            if rule.text.value.ends_with('.') {
                let message = "the text of a rule has no period at its end";
                found.push(Diagnostic::error(rule.text.span, message));
            }
            if let Some(message) = weak_evidence(rule) {
                let attributes = &rule.front.attributes;
                let place = attributes.evidence.map_or(rule.id.span, |each| each.span);
                found.push(Diagnostic::error(place, message));
            }
        }
    }
}
