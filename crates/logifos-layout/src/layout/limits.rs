//! Underscripts and overscripts, per MathML Core sections 3.4.2.3 to 3.4.2.5
//! with the OpenType MATH limit constants. Scripts are centred on the base.

use super::baseline::{ink_ascent, ink_descent};
use super::fraction::centered;
use super::{operator, LayoutError, Node, PlacedGlyph, ResolvedStyle};
use crate::font::math::MathConstant;
use crate::font::FontProvider;
use crate::{BoxKind, BoxTree, Kern, Point, PositionedBox, StackItem};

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
        min_size_em: None,
        symmetric: None,
        operator_token: false,
        trailing_break: false,
        fence: false,
        trailing_class: None,
        left_space: None,
        stretchy_fixed: false,
        movable_limits: None,
    })
}

/// One over or under script entering the mathjax profile's limits layout:
/// the built node, its accent decision and the `mathaccent` property in
/// effect.
pub(super) struct LimitSide<'a> {
    pub node: Node<'a>,
    pub decision: super::mathjax_accent::Decision,
    pub property: Option<bool>,
}

/// MathJax's CommonMover/CommonMunderover accent raise mutates the base
/// wrapper's outer bbox (`e.h = max(e.h, x_height)`), and the base's SVG
/// wrapper paints its `mathbackground` panel over that bbox, so a raised
/// base's panel covers the accent-raised height. Rebuilds the root panel
/// the base's own mathbackground wraps its content in so it reaches
/// `raised` above the baseline with its bottom unmoved.
fn raise_base_background(base: &mut Node<'_>, raised: f64) -> Result<(), LayoutError> {
    let metrics = base.tree.metrics();
    if raised <= metrics.height() || base.tree.kind() != BoxKind::HBox {
        return Ok(());
    }
    let children = base.tree.children();
    if children.len() != 2 {
        return Ok(());
    }
    let panel = children[0].node();
    let BoxKind::Background(color) = panel.kind() else {
        return Ok(());
    };
    if panel.metrics() != metrics {
        return Ok(());
    }
    let grown = crate::Metrics::new(metrics.width(), raised, metrics.depth())?;
    let new_panel = BoxTree::background(grown, color)?;
    let offset = Point::new(children[0].offset().x(), metrics.height() - raised)?;
    let content = PositionedBox::place(children[1].offset(), children[1].node().clone());
    base.tree = BoxTree::composed(
        BoxKind::HBox,
        metrics,
        vec![PositionedBox::place(offset, new_panel), content],
    )?;
    Ok(())
}

/// MathJax 4's munder/mover/munderover geometry under the `mathjax` profile
/// (rs#296, rs#300): CommonMover/CommonMunder/CommonMunderover's getOverKU,
/// getUnderKV, getDelta and getDeltaW over the shaped accent scripts, with
/// the accent gap, x-height raise, signed script extents, skew/italic
/// shift, `big_op_spacing1`..`5` and the base's accent-stack gap reset.
#[allow(clippy::too_many_arguments)]
pub(super) fn mathjax_limits<'a>(
    mut base: Node<'a>,
    under: Option<LimitSide<'a>>,
    over: Option<LimitSide<'a>>,
    base_accent_over: bool,
    base_accent_under: bool,
    base_info: super::scripts::MathjaxBase,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
) -> Result<Node<'a>, LayoutError> {
    use super::mathjax_accent as accent;
    use crate::mathjax_accents as tables;

    let fs = style.font_size_px;
    // The base's MathJax outer bbox: the tree's ascent/depth when positive
    // (the axis-centred large operator, a composite's padded extent), else
    // the signed ink extent (a glyph's char data h/d, whose depth may be
    // negative when all its ink sits above the baseline).
    let tree_h = base.tree.metrics().height();
    let tree_d = base.tree.metrics().depth();
    let base_h = if tree_h > 0.0 {
        tree_h
    } else {
        ink_ascent(&base.tree)
    };
    let base_d = if tree_d > 0.0 {
        tree_d
    } else {
        ink_descent(&base.tree)
    };
    let base_w = super::scripts::mj_width(&base);
    let base_ic = super::scripts::mj_base_ic(&base, base_info);
    let largeop = base.operator.is_some_and(operator::large);
    let base_sk = if base_info.is_char {
        base.glyphs.last().map_or(0.0, |glyph| {
            tables::skew_em(glyph.character) * glyph.font_size_px
        })
    } else {
        0.0
    };
    let accent_over = over.as_ref().is_some_and(|side| side.decision.accent);
    let accent_under = under.as_ref().is_some_and(|side| side.decision.accent);
    let line_over = over.as_ref().is_some_and(|side| side.decision.line);
    let line_under = under.as_ref().is_some_and(|side| side.decision.line);
    let property_defined = over.as_ref().is_some_and(|side| side.property.is_some())
        || under.as_ref().is_some_and(|side| side.property.is_some());
    // getBaseCore's baseRemoveIc: !isLineAbove && !isLineBelow && isMathAccent.
    let base_remove_ic = base_info.is_char && property_defined && !line_over && !line_under;

    let mut over_script = match over {
        Some(side) => {
            let side_fs = side
                .node
                .glyphs
                .first()
                .map_or(fs, |glyph| glyph.font_size_px);
            Some(accent::shape(
                side.node,
                side.decision,
                side.property,
                base_w,
                side_fs,
                fonts,
            )?)
        }
        None => None,
    };
    let mut under_script = match under {
        Some(side) => {
            let side_fs = side
                .node
                .glyphs
                .first()
                .map_or(fs, |glyph| glyph.font_size_px);
            Some(accent::shape(
                side.node,
                side.decision,
                side.property,
                base_w,
                side_fs,
                fonts,
            )?)
        }
        None => None,
    };

    let n = accent::ACCENT_GAP * fs;
    let z = accent::BIG_OP_SPACING5 * fs;
    // The accent over raises the base's bbox to the x-height (no raise for
    // accentunder).
    let base_h_acc = if accent_over {
        base_h.max(crate::mathjax::X_HEIGHT * fs)
    } else {
        base_h
    };
    if accent_over {
        raise_base_background(&mut base, base_h_acc)?;
    }
    // getOverKU / getUnderKV.
    let mut y_over = 0.0;
    if let Some(script) = &over_script {
        let r = if base_accent_over { n } else { 0.0 };
        let o = if line_over {
            3.0 * crate::mathjax::RULE_THICKNESS * fs
        } else {
            n
        };
        let a = if accent_over {
            o - r
        } else {
            (accent::BIG_OP_SPACING1 * fs).max(accent::BIG_OP_SPACING3 * fs - script.d.max(0.0)) - r
        };
        y_over = base_h_acc + a + script.d;
    }
    let mut y_under = 0.0;
    if let Some(script) = &under_script {
        let r = if base_accent_under { n } else { 0.0 };
        let o = if line_under {
            3.0 * crate::mathjax::RULE_THICKNESS * fs
        } else {
            n
        };
        let a = if accent_under {
            o - r
        } else {
            (accent::BIG_OP_SPACING2 * fs).max(accent::BIG_OP_SPACING4 * fs - script.h) - r
        };
        y_under = -(base_d + a + script.h);
    }
    // getDeltaW: centre each part in the widest, subtract the base's ic
    // from its own width when the script is a mathaccent, then add the
    // deltas (the skew/ic shift and the script's dx).
    let base_w_align = base_w
        - if base_remove_ic && !largeop {
            base_ic
        } else {
            0.0
        };
    let s = [
        base_w_align,
        under_script.as_ref().map_or(0.0, |script| script.w),
        over_script.as_ref().map_or(0.0, |script| script.w),
    ];
    let widest = s[0].max(s[1]).max(s[2]);
    let skew = accent::SKEW_IC_FACTOR * base_ic;
    let mut dx = [(widest - s[0]) / 2.0, 0.0, 0.0];
    if under_script.is_some() {
        dx[1] = (widest - s[1]) / 2.0 + if line_under { 0.0 } else { -skew };
    }
    if over_script.is_some() {
        let delta = if line_over {
            0.0
        } else {
            let sk = if accent_over {
                base_sk - over_script.as_ref().map_or(0.0, |script| script.sk)
            } else {
                0.0
            };
            sk + skew
        };
        dx[2] = (widest - s[2]) / 2.0 + delta;
    }
    if let Some(script) = &under_script {
        dx[1] += script.dx;
    }
    if let Some(script) = &over_script {
        dx[2] += script.dx;
    }
    let min = dx[0].min(dx[1]).min(dx[2]).min(0.0);
    if min < 0.0 {
        for value in &mut dx {
            *value -= min;
        }
    }
    let mut total_width = dx[0] + s[0];
    if under_script.is_some() {
        total_width = total_width.max(dx[1] + s[1]);
    }
    if over_script.is_some() {
        total_width = total_width.max(dx[2] + s[2]);
    }
    // combine: the base, then the under and over bboxes, then
    // big_op_spacing5 on the extent of each present script.
    let mut h = base_h_acc;
    let mut d = base_d;
    if let Some(script) = &over_script {
        h = h.max(y_over + script.h);
        d = d.max(script.d - y_over);
    }
    if let Some(script) = &under_script {
        h = h.max(y_under + script.h);
        d = d.max(script.d - y_under);
    }
    if over_script.is_some() {
        h += z;
    }
    if under_script.is_some() {
        d += z;
    }
    let ascent = h.max(0.0);
    let descent = d.max(0.0);

    let empty = base.empty
        && under_script.as_ref().is_none_or(|script| script.node.empty)
        && over_script.as_ref().is_none_or(|script| script.node.empty);
    let operator = base.operator.filter(|text| !operator::is_fence(text));
    let (operator_font_size_px, right_space) = (
        operator.and(base.operator_font_size_px),
        operator.and(base.right_space),
    );
    // Parts in the SVG draw order: base, under, over.
    let mut children = Vec::new();
    let mut placed: Vec<(usize, Vec<PlacedGlyph>)> = Vec::new();
    let translate = |glyphs: Vec<PlacedGlyph>, dx: f64, dy: f64| {
        let mut out = Vec::with_capacity(glyphs.len());
        for mut glyph in glyphs {
            glyph.origin = glyph.origin.translated(Point::new(dx, dy)?)?;
            out.push(glyph);
        }
        Ok::<_, LayoutError>(out)
    };
    let base_top = ascent - base.tree.metrics().baseline();
    let base_glyphs = translate(base.glyphs, dx[0], base_top)?;
    children.push(crate::PositionedBox::place(
        Point::new(dx[0], base_top)?,
        base.tree,
    ));
    placed.push((0, base_glyphs));
    if let Some(script) = &mut under_script {
        let baseline = script.node.tree.metrics().baseline();
        let top = ascent - y_under - baseline;
        let glyphs = translate(std::mem::take(&mut script.node.glyphs), dx[1], top)?;
        children.push(crate::PositionedBox::place(
            Point::new(dx[1], top)?,
            script.node.tree.clone(),
        ));
        placed.push((1, glyphs));
    }
    if let Some(script) = &mut over_script {
        let baseline = script.node.tree.metrics().baseline();
        let top = ascent - y_over - baseline;
        let glyphs = translate(std::mem::take(&mut script.node.glyphs), dx[2], top)?;
        children.push(crate::PositionedBox::place(
            Point::new(dx[2], top)?,
            script.node.tree.clone(),
        ));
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
        min_size_em: None,
        symmetric: None,
        operator_token: false,
        trailing_break: false,
        fence: false,
        trailing_class: None,
        left_space: None,
        stretchy_fixed: false,
        movable_limits: None,
    })
}
