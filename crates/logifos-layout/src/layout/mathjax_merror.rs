//! MathJax 4's `merror` under the `mathjax` profile (rs#315).
//!
//! MathJax's `SvgMerror.toSVG` paints a background rectangle over the error
//! box's own bounding box behind its children (`merror > rect[data-background]`
//! is yellow in MathJax's stylesheet) and paints the children red
//! (`merror > g { fill: red; stroke: red }`). The box is the `merror`
//! wrapper's bbox: the children's row for an authored `<merror>`, and the
//! placeholder text for the error MathJax synthesizes from a malformed
//! element (the rs#315 source pass rewrites the element to
//! `<merror><mtext>KIND</mtext></merror>`).
//!
//! An `mtext` inside a `merror` is MathJax's explicit-font text
//! (`merrorFont: serif`, `merrorInheritFont` off): `SvgWrap.measureTextNode`
//! measures it as the unknown-font placeholder — 0.6 em wide per character,
//! 0.75 em above the baseline, 0.2 em below — and `unknownText` draws it at
//! `x_height / ex * em` (0.958 em: the headless canon's `ex = 0.5 em`
//! `exFactor`), the `font-size` of the SVG `<text>` element. The label is
//! drawn here from the engine's own face at that size, on the box baseline
//! and left-aligned; the conversion's `Text` token never reaches the
//! ordinary token layout inside a merror.

use super::{
    build_with, child_path, node_path, Budget, LayoutError, Node, PlacedGlyph, ResolvedStyle,
    TexClass,
};
use crate::font::FontProvider;
use crate::mathjax::X_HEIGHT;
use crate::{BoxTree, Metrics, Point};
use logifos_model::{Formula, MathColor};

/// MathJax's unknown-font text placeholder, in em: 0.6 wide per character,
/// 0.75 above the baseline, 0.2 below it.
const PLACEHOLDER_WIDTH: f64 = 0.6;
const PLACEHOLDER_HEIGHT: f64 = 0.75;
const PLACEHOLDER_DEPTH: f64 = 0.2;

/// MathJax's explicit-font `<text>` size in em: `x_height / ex * em` with
/// the canon page's `ex = 0.5 em` (0.958 em for the STIX Two Math
/// `x_height`). It is the `font-size` of the SVG `<text>` MathJax writes
/// for an explicit-font `mtext`.
const TEXT_SIZE: f64 = 2.0 * X_HEIGHT;

/// MathJax's merror paint: the `rect[data-background]` fill behind the box
/// and the red ink of the children.
const BACKGROUND: MathColor = MathColor::Hex(0xffff00);
const INK: MathColor = MathColor::Red;

/// MathJax's `merror` wrapper around its children (an authored `<merror>`,
/// or the error box the recovery pass writes): a row painted red over a
/// yellow panel spanning the box. A direct `mtext` child is the explicit-font
/// error text (`placeholder_text`).
#[allow(clippy::too_many_arguments)]
pub(super) fn error_group<'a>(
    children: &'a [Formula],
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    budget: &mut Budget,
    depth_index: usize,
    path: &str,
    lookahead: Option<TexClass>,
    before: Option<TexClass>,
) -> Result<Node<'a>, LayoutError> {
    let ink = ResolvedStyle {
        color: Some(INK),
        ..style
    };
    let child_lookaheads = super::mathjax_tex::lookaheads(children, lookahead, style);
    let child_before = super::mathjax_tex::precedings(children, before, style);
    let mut nodes = Vec::with_capacity(children.len());
    for (index, child) in children.iter().enumerate() {
        let slot_path = child_path(path, index);
        match explicit_text(child, &ink, fonts, budget, &slot_path)? {
            Some(node) => nodes.push(node),
            None => nodes.push(build_with(
                child,
                fonts,
                ink,
                budget,
                depth_index + 1,
                &slot_path,
                child_lookaheads[index],
                child_before[index],
            )?),
        }
    }
    // The merror wrapper is not an mrow (MathJax's `markMrows` never marks
    // it), so its children take no fenced-row Inner class.
    let mut node = super::rows::row(nodes, fonts, style, lookahead, false, before, before)?;
    // The merror wrapper's bbox is its children's; the panel spans it.
    node.italic = 0.0;
    super::backgrounded(node, BACKGROUND, true)
}

/// The explicit-font text of a direct `mtext` child of a merror, with its
/// enclosing style hints resolved; `None` for any other child.
fn explicit_text<'a>(
    child: &'a Formula,
    style: &ResolvedStyle,
    fonts: &mut FontProvider,
    budget: &mut Budget,
    path: &str,
) -> Result<Option<Node<'a>>, LayoutError> {
    match child {
        Formula::Text(text) => Ok(Some(placeholder_text(text, fonts, *style, budget, path)?)),
        Formula::Styled {
            style: hints,
            content,
        } => {
            if !hints.valid_for(content, false, false) {
                return Err(LayoutError::InvalidOptions);
            }
            let inner = style.presentation(*hints, fonts)?;
            match content.as_ref() {
                Formula::Text(text) => {
                    Ok(Some(placeholder_text(text, fonts, inner, budget, path)?))
                }
                _ => Ok(None),
            }
        }
        _ => Ok(None),
    }
}

/// MathJax's explicit-font `mtext` inside a merror: the unknown-font
/// placeholder box (0.6 em per character wide, 0.75 em high, 0.2 em deep)
/// with the label drawn at `TEXT_SIZE` on the box baseline from the left
/// edge. An empty label is the zero box MathJax lays out for an empty
/// `mtext`.
fn placeholder_text<'a>(
    text: &str,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    budget: &mut Budget,
    path: &str,
) -> Result<Node<'a>, LayoutError> {
    let display = logifos_model::collapse_token_text(text);
    let size = style.font_size_px;
    let text_size = TEXT_SIZE * size;
    let baseline = PLACEHOLDER_HEIGHT * size;
    let mut glyphs = Vec::new();
    let mut count = 0usize;
    let mut cursor = 0.0f64;
    for character in display
        .chars()
        .filter(|character| !super::token::is_invisible_format(*character))
    {
        count += 1;
        budget.glyph()?;
        let measured = fonts.measure(character, text_size)?;
        glyphs.push(PlacedGlyph {
            character,
            glyph: measured.glyph,
            origin: Point::new(cursor, baseline)?,
            font_size_px: text_size,
            color: style.color,
            node: node_path(path),
        });
        cursor += measured.metrics.width();
    }
    let (width, height, depth) = if count == 0 {
        (0.0, 0.0, 0.0)
    } else {
        (
            PLACEHOLDER_WIDTH * size * count as f64,
            PLACEHOLDER_HEIGHT * size,
            PLACEHOLDER_DEPTH * size,
        )
    };
    let tree = BoxTree::leaf(Metrics::new(width, height, depth)?, None);
    Ok(Node {
        tree,
        glyphs,
        operator: None,
        operator_font_size_px: None,
        tex_class: TexClass::Ord,
        auto_op: false,
        italic: 0.0,
        empty: false,
        right_space: None,
        left_space: None,
        stretchy_fixed: false,
        movable_limits: None,
        max_size_percent: None,
        min_size_em: None,
        symmetric: None,
        operator_token: false,
        trailing_break: false,
        fence: false,
        trailing_class: None,
    })
}
