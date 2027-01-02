//! MathJax 4's mpadded under the `mathjax` profile (rs#301):
//! `CommonMpaddedMixin.dimen`'s extent resolution — MathJax's `length2em`
//! grammar over the content's own box, a percentage or unitless number
//! against the content dimension the spelling names (the attribute's own
//! dimension when it names none), a pseudo-unit word as a multiple of the
//! content dimension, the rule-thickness and named lengths, and a leading
//! sign adding the content dimension for an extent — the box reporting
//! exactly the resolved width, height and depth, and the content placed at
//! `lspace` and `voffset` inside it.

use super::{build_with, child_path, Budget, LayoutError, Node, ResolvedStyle, TexClass};
use crate::font::FontProvider;
use crate::mathjax::{MATHML_EX, RULE_THICKNESS, X_HEIGHT};
use crate::{BoxKind, BoxTree, Metrics, Point, PositionedBox};
use logifos_model::{Formula, PaddedDimension, PaddedExtent, PaddedUnit};

/// One pixel in em: `metrics.ex / x_height` = 8 / 0.479 (the canon page's
/// 16 px em and 8 px ex against the STIX Two Math `x_height`).
const PX_EM: f64 = X_HEIGHT / 8.0;

/// The content's own box in em (the authored extents resolve against it).
#[derive(Debug, Clone, Copy)]
struct ContentBox {
    width: f64,
    height: f64,
    depth: f64,
}

/// MathJax's `dimen(value, childBBox, axis, floor)`: the extent in em. An
/// extent (`axis` given) is floored at zero; `lspace` and `voffset` (no
/// axis) are signed and take no leading-sign addition. `root_scale` is the
/// call's root size over the node's own size: the absolute CSS units resolve
/// against the root em, so their local-em value is scaled by it (rs#360).
fn dimen(
    extent: &PaddedExtent,
    axis: Option<PaddedDimension>,
    content: ContentBox,
    root_scale: f64,
) -> f64 {
    let base = match extent.word.or(axis) {
        Some(PaddedDimension::Width) => content.width,
        Some(PaddedDimension::Height) => content.height,
        Some(PaddedDimension::Depth) => content.depth,
        None => 0.0,
    };
    let value = extent.value.unwrap_or(1.0);
    let mut resolved = match extent.unit {
        PaddedUnit::Unitless => value * base,
        PaddedUnit::Em => value,
        PaddedUnit::Ex => value * MATHML_EX,
        PaddedUnit::Pt => value * 0.1,
        PaddedUnit::Pc => value * 1.2,
        PaddedUnit::Px => value * PX_EM * root_scale,
        // MathJax's grammar has no `q`: the number reads unitless, a
        // multiple of the base dimension.
        PaddedUnit::Q => value * base,
        PaddedUnit::In => value * 96.0 * PX_EM * root_scale,
        PaddedUnit::Cm => value * (96.0 / 2.54) * PX_EM * root_scale,
        PaddedUnit::Mm => value * (96.0 / 25.4) * PX_EM * root_scale,
        PaddedUnit::Mu => value / 18.0,
        PaddedUnit::Percent => value / 100.0 * base,
        PaddedUnit::Width | PaddedUnit::Height | PaddedUnit::Depth => value * base,
        PaddedUnit::RuleThickness(kind) => kind.multiplier() * RULE_THICKNESS,
        PaddedUnit::Named(named) => named.em(),
    };
    if extent.relative && axis.is_some() {
        resolved += base;
    }
    if axis.is_some() {
        resolved = resolved.max(0.0);
    }
    resolved
}

#[allow(clippy::too_many_arguments)]
pub(super) fn padded_box<'a>(
    content: &'a [Formula],
    extents: &super::PaddedExtents<'a>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    budget: &mut Budget,
    depth_index: usize,
    path: &str,
    lookahead: Option<TexClass>,
    before: Option<TexClass>,
) -> Result<Node<'a>, LayoutError> {
    // mpadded is transparent for MathJax's TeX classes (MmlMpadded extends
    // the single-child base that threads the class through): its content
    // row inherits the lookahead and passes each child its own (rs#357).
    let child_lookaheads = super::mathjax_tex::lookaheads(content, lookahead, style);
    let child_before = super::mathjax_tex::precedings(content, before, style);
    let children = content
        .iter()
        .enumerate()
        .map(|(index, child)| {
            build_with(
                child,
                fonts,
                style,
                budget,
                depth_index + 1,
                &child_path(path, index),
                child_lookaheads[index],
                child_before[index],
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let fenced = super::mathjax_tex::fenced_row(content, style);
    let mut node = super::rows::row(children, fonts, style, lookahead, fenced, before, before)?;
    let fs = style.font_size_px;
    let root_scale = style.base_font_size_px / fs;
    let metrics = node.tree.metrics();
    // MathJax's child bbox width carries the trailing token's italic
    // correction: `width="2width"` over `<mi>f</mi>` doubles the mi
    // wrapper's outer width, italic included (rs#361).
    let content_box = ContentBox {
        width: (metrics.width() + node.italic) / fs,
        height: metrics.height() / fs,
        depth: metrics.depth() / fs,
    };
    let width = extents.width.as_ref().map_or(metrics.width(), |extent| {
        dimen(
            extent,
            Some(PaddedDimension::Width),
            content_box,
            root_scale,
        ) * fs
    });
    let height = extents.height.as_ref().map_or(metrics.height(), |extent| {
        dimen(
            extent,
            Some(PaddedDimension::Height),
            content_box,
            root_scale,
        ) * fs
    });
    let depth = extents.depth.as_ref().map_or(metrics.depth(), |extent| {
        dimen(
            extent,
            Some(PaddedDimension::Depth),
            content_box,
            root_scale,
        ) * fs
    });
    let lspace = extents.left_space.as_ref().map_or(0.0, |extent| {
        dimen(extent, None, content_box, root_scale) * fs
    });
    let voffset = extents.vertical_offset.as_ref().map_or(0.0, |extent| {
        dimen(extent, None, content_box, root_scale) * fs
    });
    // The content keeps its own baseline: the box's height sets where the
    // baseline sits from the top, and the vertical offset moves the content
    // up inside it.
    let shift_y = height - metrics.height() - voffset;
    node.tree = BoxTree::composed(
        BoxKind::HBox,
        Metrics::new(width, height, depth)?,
        vec![PositionedBox::place(
            Point::new(lspace, shift_y)?,
            node.tree,
        )],
    )?;
    for glyph in &mut node.glyphs {
        glyph.origin = glyph.origin.translated(Point::new(lspace, shift_y)?)?;
    }
    // The mpadded wrapper is not a token: its box width is the resolved
    // extent, so the content's italic correction does not advance the row
    // (MathJax's wrapper `ic` is zero; rs#361).
    node.italic = 0.0;
    Ok(node)
}
