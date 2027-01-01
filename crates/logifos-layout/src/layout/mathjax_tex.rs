//! MathJax's TeX-class traversal for the `mathjax` profile (rs#357).
//!
//! MathJax settles TeX atom classes in one left-to-right walk
//! (`MmlMrow.setTeXclass`): a row returns its trailing node to its parent,
//! and the next operator in the parent adjusts that node's class
//! (`MmlMo.adjustTeXclass`) — an operator name (`autoOP`) before a Bin or
//! Rel becomes Ord, and a Bin before a Rel, Close or Punct becomes Ord.
//! The layout builds rows bottom-up, so a nested row's trailing token only
//! learns the class of the atom that follows the row through the lookahead
//! the enclosing row passes down: this module derives that lookahead from
//! the Formula children alone.

use super::{auto_op, operator, ResolvedStyle, TexClass};
use logifos_model::operator::OperatorForm as Form;
use logifos_model::Formula;

/// Whether a formula renders no atom, the layout's `Node::empty`: an empty
/// text, an invisible operator or a group of nothing else. The token rules
/// mirror `token::token`: the text is collapsed and the invisible format
/// characters dropped; no character left means no child.
pub(super) fn is_empty(formula: &Formula, style: ResolvedStyle) -> bool {
    match formula {
        Formula::Styled { content, .. } => is_empty(content, style),
        Formula::Sequence(children)
        | Formula::Style(children)
        | Formula::ErrorGroup(children)
        | Formula::Padded(children)
        | Formula::Phantom(children) => children.iter().all(|child| is_empty(child, style)),
        Formula::Operator(text) | Formula::Symbol(text) | Formula::Text(text) => text_empty(text),
        Formula::StringLiteral {
            text,
            left_quote,
            right_quote,
        } => {
            let left = left_quote.as_deref().unwrap_or("\"");
            let right = right_quote.as_deref().unwrap_or("\"");
            text_empty(&format!("{left}{text}{right}"))
        }
        // A break outside a row stacks nothing.
        Formula::LineBreak { .. } => true,
        Formula::MathChoice {
            display,
            text,
            script,
            script_script,
        } => is_empty(
            mathchoice_branch(display, text, script, script_script, style),
            style,
        ),
        // Constructs with ink or extent of their own (rules, stretchy signs,
        // spaces, boxes).
        _ => false,
    }
}

/// The branch a `\mathchoice` renders at this style, as `build` selects it.
fn mathchoice_branch<'a>(
    display: &'a Formula,
    text: &'a Formula,
    script: &'a Formula,
    script_script: &'a Formula,
    style: ResolvedStyle,
) -> &'a Formula {
    if style.script_level >= 2 {
        script_script
    } else if style.script_level == 1 {
        script
    } else if style.display {
        display
    } else {
        text
    }
}

/// An empty token carrying explicit lspace/rspace: its `setTeXclass`
/// returns null like any operator with spacing attributes, breaking the
/// class chain between the live atoms around it.
fn spacing_break(formula: &Formula, style: ResolvedStyle) -> bool {
    match formula {
        Formula::Styled {
            style: hints,
            content,
        } => {
            (hints.left_space.is_some() || hints.right_space.is_some()) && is_empty(content, style)
        }
        _ => false,
    }
}

fn text_empty(text: &str) -> bool {
    let collapsed = logifos_model::collapse_token_text(text);
    !collapsed
        .chars()
        .any(|character| !super::token::is_invisible_format(character))
}

/// Whether a token's text is MathJax's pseudo-script class (quotes, `*`,
/// degree and script figures, primes): the wire cannot tell a generic
/// `<mo>`'s Symbol from a `<mi>`'s, and MathJax's class of every
/// pseudo-script character is the operator's (it only appears as an
/// operator in the corpus).
pub(super) fn pseudoscript_token(text: &str) -> bool {
    operator::mathjax_pseudoscript(text)
}

/// MathJax's `markMrows`: a row of at least two children whose first and
/// last children are stretchy fence operators (the dictionary's `fence`
/// and `stretchy` flags on the first's prefix form and the last's postfix
/// form, unless authored `stretchy="false"`) is an Inner atom (rs#359).
pub(super) fn fenced_row(children: &[Formula], style: ResolvedStyle) -> bool {
    if children.len() < 2 {
        return false;
    }
    fenced_end(&children[0], Form::Prefix, style)
        && fenced_end(&children[children.len() - 1], Form::Postfix, style)
}

fn fenced_end(formula: &Formula, form: Form, _style: ResolvedStyle) -> bool {
    match formula {
        // A `<mfenced>` delimiter (`rs#393`): MathJax's `MmlMfenced` is an
        // Inner atom whenever both delimiters exist, whatever their
        // dictionary stretchiness.
        Formula::Styled {
            style: hints,
            content,
        } => {
            hints.fence == Some(true)
                || (hints.stretchy != Some(false) && fenced_end(content, form, _style))
        }
        Formula::Operator(text) => {
            !operator::is_symbol_text(text) && operator::mathjax_fence_stretchy(text, form)
        }
        _ => false,
    }
}

/// MathJax's `MmlMo.setTeXclass` fence rule (`rs#393`): a dictionary Rel
/// operator carrying the `fence` attribute becomes Open in the prefix form
/// or Close in the postfix form. The `<mfenced>` fake delimiters fall back
/// to the RANGES default Rel for letters such as `a`, `O` and `C`; the
/// rule makes them the open and close fences MathJax spaces them as.
pub(super) fn fence_class(class: TexClass, fence: bool, pos: usize, total: usize) -> TexClass {
    if fence && class == TexClass::Rel {
        match operator::form(pos, total) {
            Form::Prefix => TexClass::Open,
            Form::Postfix => TexClass::Close,
            Form::Infix => class,
        }
    } else {
        class
    }
}

/// The TeX class a row's child presents as an atom, from its Formula
/// alone, before MathJax's class adjustments. Only the Bin, Rel, Close and
/// Punct classes steer the lookahead adjustment; every other input reads as
/// Ord. An operator with explicit lspace/rspace does not adjust its
/// previous sibling (`MmlMo.setTeXclass` returns null), and a stretchy
/// fenced row is the Inner atom MathJax's `markMrows` tags it.
pub(super) fn atom_class(
    formula: &Formula,
    pos: usize,
    total: usize,
    style: ResolvedStyle,
) -> TexClass {
    match formula {
        Formula::Styled {
            style: hints,
            content,
        } => {
            // Explicit lspace/rspace on an operator breaks the class chain:
            // it never adjusts the previous atom and wraps no class.
            if hints.left_space.is_some() || hints.right_space.is_some() {
                return TexClass::None;
            }
            let class = atom_class(content, pos, total, style);
            fence_class(class, hints.fence == Some(true), pos, total)
        }
        Formula::Operator(text) => {
            if operator::mathjax_pseudoscript(text) {
                // Inherited zero lspace/rspace: setTeXclass returns null.
                TexClass::None
            } else if operator::is_symbol_text(text) {
                TexClass::Ord
            } else {
                operator::tex_class(text, operator::form(pos, total))
            }
        }
        Formula::Symbol(text) => {
            if operator::mathjax_pseudoscript(text) {
                // Pseudo-script inherited zero lspace/rspace: setTeXclass
                // returns null and no previous atom is adjusted.
                TexClass::None
            } else if auto_op(text, style) {
                TexClass::Op
            } else {
                TexClass::Ord
            }
        }
        Formula::Sequence(children)
        | Formula::Style(children)
        | Formula::ErrorGroup(children)
        | Formula::Padded(children)
        | Formula::Phantom(children) => {
            if fenced_row(children, style) {
                TexClass::Inner
            } else {
                row_atom_class(children, pos, total, style)
            }
        }
        Formula::PaddedBox { content, .. } => {
            if fenced_row(content, style) {
                TexClass::Inner
            } else {
                row_atom_class(content, pos, total, style)
            }
        }
        Formula::MathChoice {
            display,
            text,
            script,
            script_script,
        } => {
            let chosen = mathchoice_branch(display, text, script, script_script, style);
            atom_class(chosen, pos, total, style)
        }
        // A scripted wrapper takes its base core's class
        // (`MmlMsubsup.setTeXclass`): a scripted `mi`, `mn` or `mo` copies
        // the base wrapper's class and autoOP flag, so a scripted operator
        // carries its dictionary class and a scripted function name is an
        // operator atom; any other base stays Ord.
        Formula::Superscript(base, _)
        | Formula::Subscript(base, _)
        | Formula::Under(base, _)
        | Formula::Over(base, _)
        | Formula::SubSup(base, _, _)
        | Formula::UnderOver(base, _, _)
        | Formula::MultiScripts { base, .. } => scripted_atom_class(base, pos, total, style),
        // A MathJax `mspace` has texClass NONE and its `setTeXclass` returns
        // the previous node: it carries no class of its own and the class
        // chain passes over it (rs#393).
        Formula::Space(..) => TexClass::None,
        _ => TexClass::Ord,
    }
}

/// The operator text a scripted wrapper's base carries into `rows::row`,
/// mirroring how `build` yields a node's `operator`: a direct operator
/// token, a Styled wrapper's content, or a row whose single live child is
/// one (which MathJax's `MmlMrow` returns as its core).
fn base_operator(formula: &Formula, style: ResolvedStyle) -> Option<&str> {
    match formula {
        Formula::Styled { content, .. } => base_operator(content, style),
        Formula::Operator(text) if !operator::is_symbol_text(text) => Some(text.as_str()),
        Formula::Sequence(children)
        | Formula::Style(children)
        | Formula::ErrorGroup(children)
        | Formula::Padded(children)
        | Formula::Phantom(children) => {
            let mut live = children.iter().filter(|child| !is_empty(child, style));
            match (live.next(), live.next()) {
                (Some(only), None) => base_operator(only, style),
                _ => None,
            }
        }
        Formula::PaddedBox { content, .. } => {
            let mut live = content.iter().filter(|child| !is_empty(child, style));
            match (live.next(), live.next()) {
                (Some(only), None) => base_operator(only, style),
                _ => None,
            }
        }
        _ => None,
    }
}

fn scripted_atom_class(base: &Formula, pos: usize, total: usize, style: ResolvedStyle) -> TexClass {
    if let Some(text) = base_operator(base, style) {
        return operator::tex_class(text, operator::form(pos, total));
    }
    // Only a direct `mi` token's class is copied into the script wrapper
    // (`Ws.setTeXclass`); a row or mstyle around the `mi` stays Ord. A
    // multi-character alphanumeric identifier is an operator atom (autoOP).
    if let Formula::Symbol(text) = base {
        return if auto_op(text, style) {
            TexClass::Op
        } else {
            TexClass::Ord
        };
    }
    TexClass::Ord
}

/// A row used as an atom: a row of one live child presents that child (its
/// operator is the row's core, taking the enclosing row's form), otherwise
/// the class of its first live child.
fn row_atom_class(
    children: &[Formula],
    pos: usize,
    total: usize,
    style: ResolvedStyle,
) -> TexClass {
    let live: Vec<&Formula> = children
        .iter()
        .filter(|child| !is_empty(child, style))
        .collect();
    match live.as_slice() {
        [] => TexClass::Ord,
        [only] => atom_class(only, pos, total, style),
        [first, ..] => atom_class(first, 0, live.len(), style),
    }
}

/// For each child of a row, the TeX class of the next live sibling atom —
/// the node MathJax's `setTeXclass` threads into the child — or the row's
/// own lookahead for its last live child. Empty children get none.
pub(super) fn lookaheads(
    children: &[Formula],
    own: Option<TexClass>,
    style: ResolvedStyle,
) -> Vec<Option<TexClass>> {
    let mut out = vec![None; children.len()];
    let live: Vec<usize> = children
        .iter()
        .enumerate()
        .filter(|(_, child)| !is_empty(child, style))
        .map(|(index, _)| index)
        .collect();
    let total = live.len();
    for (pos, &index) in live.iter().enumerate() {
        out[index] = match live.get(pos + 1) {
            Some(&next) => {
                if children[index + 1..next]
                    .iter()
                    .any(|child| spacing_break(child, style))
                {
                    None
                } else {
                    Some(atom_class(&children[next], pos + 1, total, style))
                }
            }
            None => {
                if children[index + 1..]
                    .iter()
                    .any(|child| spacing_break(child, style))
                {
                    None
                } else {
                    own
                }
            }
        };
    }
    out
}

/// The TeX class MathJax's `setTeXclass` returns for a row atom: a
/// `<mfenced>` row (both delimiters fence-marked) returns its close
/// delimiter node, whose class the following atom uses as its previous
/// class (`rs#393`); every other row presents its atom class.
fn returned_class(formula: &Formula, pos: usize, total: usize, style: ResolvedStyle) -> TexClass {
    let Formula::Sequence(children) = formula else {
        return atom_class(formula, pos, total, style);
    };
    if !fenced_row(children, style) {
        return atom_class(formula, pos, total, style);
    }
    let live: Vec<usize> = children
        .iter()
        .enumerate()
        .filter(|(_, child)| !is_empty(child, style))
        .map(|(index, _)| index)
        .collect();
    let fence_marked = |index: usize| matches!(&children[index], Formula::Styled { style: hints, .. } if hints.fence == Some(true));
    if live.len() >= 2 && fence_marked(live[0]) && fence_marked(live[live.len() - 1]) {
        let last = live[live.len() - 1];
        return atom_class(&children[last], live.len() - 1, live.len(), style);
    }
    atom_class(formula, pos, total, style)
}

/// For each child of a row, the TeX class MathJax's `setTeXclass` threads
/// into it from the row's previous atom: the row's own incoming class for
/// the first live child and the previous live sibling's returned class after
/// that (`rs#393`, the `<mfenced>` open delimiter's spacing). Empty children
/// get none; an explicit-spacing token between two atoms breaks the chain.
pub(super) fn precedings(
    children: &[Formula],
    own: Option<TexClass>,
    style: ResolvedStyle,
) -> Vec<Option<TexClass>> {
    let mut out = vec![None; children.len()];
    let live: Vec<usize> = children
        .iter()
        .enumerate()
        .filter(|(_, child)| !is_empty(child, style))
        .map(|(index, _)| index)
        .collect();
    let total = live.len();
    for (pos, &index) in live.iter().enumerate() {
        out[index] = if pos == 0 {
            own
        } else {
            let previous = live[pos - 1];
            if children[previous + 1..index]
                .iter()
                .any(|child| spacing_break(child, style))
            {
                None
            } else {
                Some(returned_class(&children[previous], pos - 1, total, style))
            }
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(display: bool) -> ResolvedStyle {
        ResolvedStyle {
            font_size_px: 18.0,
            base_font_size_px: 18.0,
            script_level: 0,
            display,
            cramped: false,
            prime: false,
            color: None,
            script_min_size_px: None,
            script_size_multiplier: None,
            variant: None,
            hidden: false,
            mo_tex_variant: false,
        }
    }

    fn symbol(text: &str) -> Formula {
        Formula::Symbol(text.to_owned())
    }

    fn operator(text: &str) -> Formula {
        Formula::Operator(text.to_owned())
    }

    #[test]
    fn empty_tokens_and_rows_are_not_live() {
        assert!(is_empty(&symbol(""), style(false)));
        assert!(is_empty(&symbol(" \t"), style(false)));
        assert!(is_empty(&operator("\u{2061}"), style(false)));
        assert!(is_empty(&Formula::Sequence(Vec::new()), style(false)));
        assert!(is_empty(
            &Formula::Sequence(vec![symbol(""), operator("\u{2062}")]),
            style(false)
        ));
        assert!(!is_empty(&symbol("x"), style(false)));
        assert!(!is_empty(&operator("="), style(false)));
        assert!(!is_empty(&Formula::Space(None, None, None), style(false)));
    }

    #[test]
    fn a_rows_lookahead_is_the_next_live_siblings_class() {
        // [row(∫ sin), =, cos]: the inner row's trailing sin sees the Rel
        // `=`; `=` sees cos; cos, last, inherits the row's own lookahead.
        let inner = Formula::Sequence(vec![operator("\u{222b}"), symbol("sin")]);
        let children = vec![inner, operator("="), symbol("cos")];
        let heads = lookaheads(&children, None, style(false));
        assert_eq!(heads, vec![Some(TexClass::Rel), Some(TexClass::Op), None]);

        // An operator name followed by a Bin: the lookahead is that Bin.
        let heads = lookaheads(
            &[symbol("sin"), operator("+"), symbol("x")],
            None,
            style(false),
        );
        assert_eq!(heads, vec![Some(TexClass::Bin), Some(TexClass::Ord), None]);
    }
}
