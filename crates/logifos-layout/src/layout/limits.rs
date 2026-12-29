//! Underscripts and overscripts, per MathML Core sections 3.4.2.3 to 3.4.2.5
//! with the OpenType MATH limit constants. Scripts are centred on the base.

use super::baseline::{ink_ascent, ink_descent};
use super::fraction::centered;
use super::{operator, LayoutError, Node, PlacedGlyph, ResolvedStyle};
use crate::font::math::MathConstant;
use crate::font::FontProvider;
use crate::{BoxTree, Kern, Point, StackItem};

/// Lays out a base with an underscript, an overscript or both. `accent` is
/// the overscript's `accent` attribute. Stretching along the inline axis is
/// not applied: an operator base keeps its natural width.
pub(super) fn limits<'a>(
    base: Node<'a>,
    under: Option<Node<'a>>,
    over: Option<Node<'a>>,
    accent: bool,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
) -> Result<Node<'a>, LayoutError> {
    if fonts.design().mathjax() && !accent {
        return mathjax_limits(base, under, over, style);
    }
    let size = style.font_size_px;
    let largeop = base.operator.is_some_and(operator::large);
    // The design's tight placement drops the minimum gaps so the labels
    // hug the base's ink.
    let tight = fonts.design().stack_tight_layout() == Some(true);
    let gap = |value: f64| if tight { 0.0 } else { value };
    let base_ascent = ink_ascent(&base.tree);
    let base_descent = ink_descent(&base.tree);
    let mut constant = |c: MathConstant| fonts.math_constant_px(c, size);

    // How far the overscript baseline rises above the base baseline.
    let mut rise = 0.0;
    let mut extra_ascender = 0.0;
    if let Some(over) = &over {
        let descent = ink_descent(&over.tree);
        rise = if largeop {
            constant(MathConstant::UpperLimitBaselineRiseMin)?
                .max(base_ascent + gap(constant(MathConstant::UpperLimitGapMin)?) + descent)
        } else if accent {
            base_ascent
                + (constant(MathConstant::AccentBaseHeight)? - base.tree.metrics().height())
                    .max(0.0)
        } else {
            base_ascent + gap(constant(MathConstant::OverbarVerticalGap)?) + descent
        };
        if !largeop {
            extra_ascender = gap(constant(MathConstant::OverbarExtraAscender)?);
        }
    }
    // How far the underscript baseline drops below the base baseline.
    let mut drop = 0.0;
    let mut extra_descender = 0.0;
    if let Some(under) = &under {
        let ascent = ink_ascent(&under.tree);
        drop = if largeop {
            constant(MathConstant::LowerLimitBaselineDropMin)?
                .max(base_descent + gap(constant(MathConstant::LowerLimitGapMin)?) + ascent)
        } else {
            base_descent + gap(constant(MathConstant::UnderbarVerticalGap)?) + ascent
        };
        if !largeop {
            extra_descender = gap(constant(MathConstant::UnderbarExtraDescender)?);
        }
    }

    let metrics = |tree: &BoxTree| tree.metrics();
    let mut line_ascent = metrics(&base.tree).height();
    let mut line_descent = metrics(&base.tree).depth();
    if let Some(over) = &over {
        line_ascent = line_ascent.max(metrics(&over.tree).height() + rise + extra_ascender);
    }
    if let Some(under) = &under {
        line_descent = line_descent.max(metrics(&under.tree).depth() + drop + extra_descender);
    }
    let mut width = metrics(&base.tree).width();
    for node in [&under, &over].into_iter().flatten() {
        width = width.max(metrics(&node.tree).width());
    }

    // Parts in top-to-bottom order, each with its top edge below the box top.
    struct Part {
        tree: BoxTree,
        glyphs: Vec<PlacedGlyph>,
        top: f64,
        key: usize,
    }
    let mut parts = Vec::new();
    let empty = base.empty
        && under.as_ref().is_none_or(|n| n.empty)
        && over.as_ref().is_none_or(|n| n.empty);
    let operator = base.operator.filter(|text| !operator::is_fence(text));
    let (operator_font_size_px, right_space) = (
        operator.and(base.operator_font_size_px),
        operator.and(base.right_space),
    );
    if let Some(over) = over {
        let top = line_ascent - rise - metrics(&over.tree).height();
        parts.push(Part {
            tree: over.tree,
            glyphs: over.glyphs,
            top,
            key: 2,
        });
    }
    let base_top = line_ascent - metrics(&base.tree).height();
    parts.push(Part {
        tree: base.tree,
        glyphs: base.glyphs,
        top: base_top,
        key: 0,
    });
    if let Some(under) = under {
        let top = line_ascent + drop - metrics(&under.tree).height();
        parts.push(Part {
            tree: under.tree,
            glyphs: under.glyphs,
            top,
            key: 1,
        });
    }

    let mut items = Vec::new();
    let mut cursor = 0.0;
    let mut widths = Vec::new();
    let mut keyed = Vec::new();
    for part in parts {
        items.push(StackItem::Kern(Kern::new(part.top - cursor)?));
        cursor = part.top + part.tree.metrics().total_height();
        widths.push(part.tree.metrics().width());
        keyed.push((part.key, part.glyphs));
        items.push(StackItem::Box(centered(part.tree, width)?));
    }
    items.push(StackItem::Kern(Kern::new(
        line_ascent + line_descent - cursor,
    )?));
    let tree = BoxTree::vbox(items, line_ascent)?;

    let mut placed = Vec::new();
    for (((key, mut glyphs), own_width), child) in
        keyed.into_iter().zip(widths).zip(tree.children())
    {
        let offset = Point::new(
            child.offset().x() + (width - own_width) / 2.0,
            child.offset().y(),
        )?;
        for glyph in &mut glyphs {
            glyph.origin = glyph.origin.translated(offset)?;
        }
        placed.push((key, glyphs));
    }
    placed.sort_by_key(|(key, _)| *key);
    Ok(Node {
        tree,
        glyphs: placed.into_iter().flat_map(|(_, glyphs)| glyphs).collect(),
        operator,
        operator_font_size_px,
        tex_class: crate::layout::TexClass::Ord,
        auto_op: false,
        italic: 0.0,
        empty,
        right_space,
        max_size_percent: None,
        symmetric: None,
        left_space: None,
        stretchy_fixed: false,
        movable_limits: None,
    })
}

/// MathJax 4's munder/mover/munderover geometry (rs#296), from
/// CommonScriptbase.getOverKU/getUnderKV/getDelta/getDeltaW and the SVG
/// wrappers' placement: the limits sit `big_op_spacing1`..`4` clear of the
/// base, centred on the box and skewed by 0.75 of the base's italic
/// correction, with `big_op_spacing5` added to the extent above an over
/// script and below an under script.
fn mathjax_limits<'a>(
    base: Node<'a>,
    under: Option<Node<'a>>,
    over: Option<Node<'a>>,
    style: ResolvedStyle,
) -> Result<Node<'a>, LayoutError> {
    let fs = style.font_size_px;
    let base_metrics = base.tree.metrics();
    let (base_w, base_h, base_d) = (
        base_metrics.width(),
        base_metrics.height(),
        base_metrics.depth(),
    );
    let largeop = base.operator.is_some_and(operator::large);
    // getDelta: the limits carry the base's ic skew (0.75 of the core's
    // MathJax ic).
    let base_ic = base.glyphs.last().map_or(0.0, |glyph| {
        let em = if style.display && largeop {
            crate::italic_correction_em_largeop(glyph.character)
        } else {
            crate::italic_correction_em(glyph.character)
        };
        em * glyph.font_size_px
    });
    let skew = 0.75 * base_ic;
    let z = 0.1 * fs;
    let over_h = over.as_ref().map_or(0.0, |n| n.tree.metrics().height());
    let over_d = over.as_ref().map_or(0.0, |n| n.tree.metrics().depth());
    let over_w = over.as_ref().map_or(0.0, |n| n.tree.metrics().width());
    let under_h = under.as_ref().map_or(0.0, |n| n.tree.metrics().height());
    let under_d = under.as_ref().map_or(0.0, |n| n.tree.metrics().depth());
    let under_w = under.as_ref().map_or(0.0, |n| n.tree.metrics().width());
    // getOverKU / getUnderKV.
    let over_k = (0.111 * fs).max(0.2 * fs - over_d.max(0.0));
    let u = base_h + over_k + over_d;
    let under_k = (0.167 * fs).max(0.6 * fs - under_h);
    let v = -(base_d + under_k + under_h);
    // getDeltaW with the default center alignment and the skew deltas
    // [0, -skew (under), skew (over)].
    let width = base_w.max(under_w).max(over_w);
    let mut dx_base = (width - base_w) / 2.0;
    let mut dx_under = under.as_ref().map(|_| (width - under_w) / 2.0 - skew);
    let mut dx_over = over.as_ref().map(|_| (width - over_w) / 2.0 + skew);
    let mut min = 0.0f64;
    for d in [Some(dx_base), dx_under, dx_over].into_iter().flatten() {
        if d < min {
            min = -d;
        }
    }
    if min > 0.0 {
        dx_base += min;
        dx_under = dx_under.map(|d| d + min);
        dx_over = dx_over.map(|d| d + min);
    }
    let total_width = (dx_base + base_w)
        .max(dx_under.map_or(0.0, |d| d + under_w))
        .max(dx_over.map_or(0.0, |d| d + over_w));
    let ascent = base_h.max(if over.is_some() { u + over_h } else { 0.0 })
        + if over.is_some() { z } else { 0.0 };
    let descent = base_d.max(if under.is_some() { -v + under_d } else { 0.0 })
        + if under.is_some() { z } else { 0.0 };

    let empty = base.empty
        && under.as_ref().is_none_or(|n| n.empty)
        && over.as_ref().is_none_or(|n| n.empty);
    let operator = base.operator.filter(|text| !operator::is_fence(text));
    let (operator_font_size_px, right_space) = (
        operator.and(base.operator_font_size_px),
        operator.and(base.right_space),
    );
    // Parts in the SVG draw order: base, under, over.
    let mut children = Vec::new();
    let mut placed: Vec<(usize, Vec<PlacedGlyph>)> = Vec::new();
    let base_top = ascent - base_h;
    let translate = |glyphs: Vec<PlacedGlyph>, dx: f64, dy: f64| {
        let mut out = Vec::with_capacity(glyphs.len());
        for mut glyph in glyphs {
            glyph.origin = glyph.origin.translated(Point::new(dx, dy)?)?;
            out.push(glyph);
        }
        Ok::<_, LayoutError>(out)
    };
    let base_glyphs = translate(base.glyphs, dx_base, base_top)?;
    children.push(crate::PositionedBox::place(
        Point::new(dx_base, base_top)?,
        base.tree,
    ));
    placed.push((0, base_glyphs));
    if let Some(under) = under {
        let dx = dx_under.unwrap_or(0.0);
        let top = ascent - v - under_h;
        let glyphs = translate(under.glyphs, dx, top)?;
        children.push(crate::PositionedBox::place(
            Point::new(dx, top)?,
            under.tree,
        ));
        placed.push((1, glyphs));
    }
    if let Some(over) = over {
        let dx = dx_over.unwrap_or(0.0);
        let top = ascent - u - over_h;
        let glyphs = translate(over.glyphs, dx, top)?;
        children.push(crate::PositionedBox::place(Point::new(dx, top)?, over.tree));
        placed.push((2, glyphs));
    }
    let tree = BoxTree::composed(
        crate::BoxKind::HBox,
        crate::Metrics::new(total_width, ascent, descent)?,
        children,
    )?;
    placed.sort_by_key(|(key, _)| *key);
    Ok(Node {
        tree,
        glyphs: placed.into_iter().flat_map(|(_, glyphs)| glyphs).collect(),
        operator,
        operator_font_size_px,
        tex_class: crate::layout::TexClass::Ord,
        auto_op: false,
        italic: 0.0,
        empty,
        right_space,
        max_size_percent: None,
        symmetric: None,
        left_space: None,
        stretchy_fixed: false,
        movable_limits: None,
    })
}
