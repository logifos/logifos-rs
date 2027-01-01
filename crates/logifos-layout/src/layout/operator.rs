//! Small rules for the operators in the accepted Formula wire contract.
//! MathML Core 3.2.4.2 and appendix B.1 define form, category and em spacing.

use super::{LayoutError, TexClass};
use logifos_model::operator::{self, OperatorForm as Form};

/// The vertical fence delimiters: stretchy along the block axis with no
/// spacing on either side (Core's operator dictionary, category F).
pub(super) const FENCES: &[char] = &[
    '(', ')', '[', ']', '{', '}', '|', '\u{2016}', '\u{2308}', '\u{2309}', '\u{230a}', '\u{230b}',
    '\u{27e8}', '\u{27e9}',
];

pub(super) fn is_fence(text: &str) -> bool {
    let mut chars = text.chars();
    matches!((chars.next(), chars.next()), (Some(c), None) if FENCES.contains(&c))
}

/// An `mo` spelling with whitespace inside: the old word operators such as
/// `there exists`. The wire carries such a spelling as plurimath's generic
/// Symbol with the words, so it lays out as symbol text, not as an operator.
pub(super) fn is_symbol_text(text: &str) -> bool {
    text.chars()
        .any(|character| character.is_ascii_whitespace())
}

pub(super) fn validate(text: &str) -> Result<(), LayoutError> {
    // A control character is never token content.
    if text.chars().any(char::is_control) {
        return Err(LayoutError::UnsupportedOperator(text.to_owned()));
    }
    // Large operators stretch into display variants, which is bounded work;
    // a spelling that is symbol text has no variants to choose from.
    if text.len() > 16 && !is_symbol_text(text) {
        return Err(LayoutError::ResourceLimit);
    }
    Ok(())
}

pub(super) fn large(text: &str) -> bool {
    [Form::Prefix, Form::Infix, Form::Postfix]
        .into_iter()
        .any(|form| operator::category(text, form).is_large())
}

/// Core 3.4.2.1: the `movablelimits` dictionary property.
pub(super) fn movable_limits(text: &str) -> bool {
    [Form::Prefix, Form::Infix, Form::Postfix]
        .into_iter()
        .any(|form| operator::category(text, form).is_movable_limits())
}

/// The form of an operator from its place among the non-empty row children.
pub(super) fn form(index: usize, count: usize) -> Form {
    match (index, count) {
        (_, 0 | 1) => Form::Infix,
        (0, _) => Form::Prefix,
        (i, n) if i + 1 == n => Form::Postfix,
        _ => Form::Infix,
    }
}

/// The spacing in pixels; an explicit rspace replaces the trailing space.
/// The design's spacing settings apply to the dictionary's values only: a
/// named class width replaces the dictionary's unit count, the scale then
/// multiplies the result, and an authored space is the formula's own intent
/// and receives neither.
pub(super) fn space(
    text: &str,
    form: Form,
    size: f64,
    spacing: crate::design::Spacing,
    right: Option<f64>,
) -> (f64, f64) {
    let (lead, trail) = dictionary_space(text, form, size, spacing);
    (lead, right.unwrap_or(trail))
}

fn dictionary_space(
    text: &str,
    form: Form,
    size: f64,
    spacing: crate::design::Spacing,
) -> (f64, f64) {
    // Core 3.2.4.2: the dictionary category supplies the leading space in
    // 1/18 em on each side. Fences are category F or G: no space on either side.
    if is_fence(text) {
        return (0.0, 0.0);
    }
    // A named class width replaces the dictionary's unit count: the 3-unit
    // classes are the thin space, 4 the medium, 5 the thick.
    let substitute = |units: f64| -> f64 {
        match units {
            u if u == 3.0 => spacing.thin_mu.unwrap_or(u),
            u if u == 4.0 => spacing.medium_mu.unwrap_or(u),
            u if u == 5.0 => spacing.thick_mu.unwrap_or(u),
            u => u,
        }
    };
    let (lead, trail) = operator::resolve(text, form).spacing_units();
    (
        size * (substitute(lead) / 18.0) * spacing.scale,
        size * (substitute(trail) / 18.0) * spacing.scale,
    )
}

/// The MathJax operator definition of an `mo` for the mathjax profile
/// (rs#359): MathJax 4.1.3's operator dictionary entry for the operator's
/// positional role, its `^[a-zA-Z]{2,}$` operator-name rule and its
/// Unicode range defaults.
pub(super) fn resolved(text: &str, form: Form) -> crate::mathjax_operator::Resolved {
    crate::mathjax_operator::resolve(text, form)
}

/// The TeX atom class of an `mo` for the mathjax profile's spacing table
/// (MathJax's operator dictionary classes, not the MathML Core categories
/// the default profile spaces with).
pub(super) fn tex_class(text: &str, form: Form) -> TexClass {
    resolved(text, form).class.tex_class()
}

/// Whether MathJax's `checkPseudoScripts` gives the operator inherited
/// zero lspace/rspace (quote marks, `*`, degree and script figures,
/// primes): its class chain breaks and its spacing is MathML zero.
pub(super) fn mathjax_pseudoscript(text: &str) -> bool {
    crate::mathjax_operator::pseudoscript(text)
}

/// Whether MathJax's dictionary marks the operator a stretchy fence
/// (`fence` and `stretchy` properties): the test its MathML parser's
/// `markMrows` applies to a row's first and last operator.
pub(super) fn mathjax_fence_stretchy(text: &str, form: Form) -> bool {
    use crate::mathjax_operator::{F_FENCE, F_STRETCHY};
    let flags = resolved(text, form).flags;
    flags & F_FENCE != 0 && flags & F_STRETCHY != 0
}
