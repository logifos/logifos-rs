//! Radicals: a stretched surd, an overbar rule and the radicand, per
//! MathML Core section 3.3.3 with the OpenType MATH constants.

use super::baseline::{ink_ascent, ink_descent, raised};
use super::{node_path, LayoutError, Node, PlacedGlyph, ResolvedStyle};
use crate::font::math::{Direction, MathConstant};
use crate::font::{FontProvider, StretchShape, StretchedGlyph};
use crate::geometry::{add, subtract};
use crate::mathjax;
use crate::{BoxTree, Kern, Metrics, Point, StackItem};

/// The share of a percent constant applied per unit.
const PERCENT: f64 = 0.01;

pub(super) fn sqrt<'a>(
    radicand: Node<'a>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    path: &str,
) -> Result<Node<'a>, LayoutError> {
    if fonts.design().mathjax() {
        return mathjax_sqrt(radicand, fonts, style, path);
    }
    surd_row(radicand, fonts, style, path).map(|(row, _, _)| row)
}

pub(super) fn root<'a>(
    radicand: Node<'a>,
    index: Node<'a>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    path: &str,
) -> Result<Node<'a>, LayoutError> {
    if fonts.design().mathjax() {
        return mathjax_root(radicand, index, fonts, style, path);
    }
    let (b, _, _) = surd_row(radicand, fonts, style, path)?;
    let Node {
        tree: index_tree,
        glyphs: index_glyphs,
        ..
    } = index;
    let (b_height, b_depth) = (b.tree.metrics().height(), b.tree.metrics().depth());
    let (index_width, index_height) = (index_tree.metrics().width(), index_tree.metrics().height());
    let percent = f64::from(
        fonts
            .primary()
            .math
            .constants
            .radical_degree_bottom_raise_percent,
    ) * PERCENT;
    let kern_before =
        fonts.math_constant_px(MathConstant::RadicalKernBeforeDegree, style.font_size_px)?;
    let kern_after =
        fonts.math_constant_px(MathConstant::RadicalKernAfterDegree, style.font_size_px)?;
    let adjusted_before = kern_before.max(0.0);
    let adjusted_after = kern_after.max(-index_width);
    // The index top contributes -B.depth + percent * B.block + its own
    // height above the baseline; its baseline sits one height below that.
    let index_top = add(add(-b_depth, percent * (b_height + b_depth))?, index_height)?;
    let shift = subtract(index_top, index_height)?;
    let (index_wrapper, index_inner) = raised(index_tree, shift)?;
    let row = BoxTree::hbox(vec![
        StackItem::Kern(Kern::new(adjusted_before)?),
        StackItem::Box(index_wrapper),
        StackItem::Kern(Kern::new(adjusted_after)?),
        StackItem::Box(b.tree),
    ])?;
    // The spec's descent formula can exceed the children's geometric extent;
    // a trailing kern carries the difference without moving any ink.
    let geometric_depth = row.metrics().depth();
    let baseline = row.metrics().baseline();
    let descent = (b_depth - percent * (b_height + b_depth) + index_height)
        .max(b_depth)
        .max(geometric_depth);
    let (tree, wrapped) = if descent > geometric_depth {
        (
            BoxTree::vbox(
                vec![
                    StackItem::Box(row),
                    StackItem::Kern(Kern::new(descent - geometric_depth)?),
                ],
                baseline,
            )?,
            true,
        )
    } else {
        (row, false)
    };
    let row = if wrapped {
        tree.children()[0].node()
    } else {
        &tree
    };

    let index_offset = row.children()[0].offset();
    let mut glyphs = index_glyphs;
    for glyph in &mut glyphs {
        glyph.origin = glyph.origin.translated(Point::new(
            index_offset.x(),
            add(index_offset.y(), index_inner)?,
        )?)?;
    }
    let b_offset = row.children()[1].offset();
    for mut glyph in b.glyphs {
        glyph.origin = glyph.origin.translated(b_offset)?;
        glyphs.push(glyph);
    }
    Ok(Node {
        tree,
        glyphs,
        operator: None,
        operator_font_size_px: None,
        tex_class: crate::layout::TexClass::Ord,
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

/// Lays out the surd, its overbar rule and the radicand on one baseline row,
/// returning the row with the rule thickness and extra ascender used.
fn surd_row<'a>(
    radicand: Node<'a>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    path: &str,
) -> Result<(Node<'a>, f64, f64), LayoutError> {
    let gap = fonts.math_constant_px(
        if style.display {
            MathConstant::RadicalDisplayStyleVerticalGap
        } else {
            MathConstant::RadicalVerticalGap
        },
        style.font_size_px,
    )?;
    let rule = fonts.math_constant_px(MathConstant::RadicalRuleThickness, style.font_size_px)?;
    let extra = fonts.math_constant_px(MathConstant::RadicalExtraAscender, style.font_size_px)?;
    let ink_height = add(ink_ascent(&radicand.tree), ink_descent(&radicand.tree))?;
    let target = add(add(rule, gap)?, ink_height)?;
    let surd = fonts.expand_stretch('√', Direction::Vertical, target, style.font_size_px)?;
    let ascent = radicand.tree.metrics().height().max(add(
        add(ink_ascent(&radicand.tree), gap)?,
        add(rule, extra)?,
    )?);
    // The surd leaf spans the whole content ascent; its pieces hang below the
    // extra ascender, and a too-short surd keeps a nonnegative leaf depth.
    let leaf_depth = subtract(add(surd.extent_px, extra)?, ascent)?.max(0.0);
    let leaf = BoxTree::leaf(Metrics::new(surd.advance_px, ascent, leaf_depth)?, None);
    // The overbar spans the radicand with zero advance: its wrapper carries
    // the rule, and a negative kern hands the borrowed width straight back.
    let radicand_width = radicand.tree.metrics().width();
    let bar_baseline = subtract(ascent, extra)?;
    let overbar = match style.color {
        Some(color) => BoxTree::colored_rule(Metrics::new(radicand_width, rule, 0.0)?, color)?,
        None => BoxTree::rule(radicand_width, rule, 0.0)?,
    };
    let pad = subtract(bar_baseline, rule)?.max(0.0);
    // The stack's own sum lands one ulp under `bar_baseline` when the rule
    // and the pad round that way; the baseline never exceeds the stack.
    let wrapper_baseline = bar_baseline.min(add(overbar.metrics().height(), pad)?);
    let wrapper = BoxTree::vbox(
        vec![StackItem::Box(overbar), StackItem::Kern(Kern::new(pad)?)],
        wrapper_baseline,
    )?;
    let tree = BoxTree::hbox(vec![
        StackItem::Box(leaf),
        StackItem::Box(wrapper),
        StackItem::Kern(Kern::new(-radicand_width)?),
        StackItem::Box(radicand.tree),
    ])?;

    let mut glyphs = stretched_pieces(
        &surd,
        '√',
        extra,
        style.font_size_px,
        style.color,
        node_path(path).as_deref(),
    )?;
    let leaf_offset = tree.children()[0].offset();
    for glyph in &mut glyphs {
        glyph.origin = glyph.origin.translated(leaf_offset)?;
    }
    let radicand_offset = tree.children()[2].offset();
    for mut glyph in radicand.glyphs {
        glyph.origin = glyph.origin.translated(radicand_offset)?;
        glyphs.push(glyph);
    }
    Ok((
        Node {
            tree,
            glyphs,
            operator: None,
            operator_font_size_px: None,
            tex_class: crate::layout::TexClass::Ord,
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
        },
        rule,
        extra,
    ))
}

/// Places the stretched pieces in the leaf's coordinates: piece baselines
/// sit at their slot bottoms below `extra`, shared with fence stretching.
pub(super) fn stretched_pieces(
    surd: &StretchedGlyph,
    character: char,
    extra: f64,
    font_size_px: f64,
    color: Option<logifos_model::MathColor>,
    node: Option<&str>,
) -> Result<Vec<PlacedGlyph>, LayoutError> {
    let mut glyphs = Vec::with_capacity(surd.pieces.len());
    let mut slot = 0.0;
    for (piece, extent) in surd.pieces.iter().zip(&surd.extents) {
        let y = add(add(extra, slot)?, *extent)?;
        glyphs.push(PlacedGlyph {
            character,
            glyph: piece.glyph.clone(),
            origin: Point::new(0.0, y)?,
            font_size_px,
            color,
            node: node.map(str::to_owned),
        });
        slot = add(add(slot, *extent)?, -surd.overlap_px)?;
    }
    Ok(glyphs)
}

// ---------------------------------------------------------------------------
// The mathjax profile (rs#297): MathJax 4's radical geometry, ported from
// CommonMsqrt/CommonMroot (getPQ, getStretchedSurd, getRootDimens,
// rootHeight) and the SVG wrappers' placement. Lengths in em are
// `crate::mathjax` parameters; box coordinates stay in CSS pixels.

/// One MathJax surd stretch: the stretched surd's box metrics and its own
/// glyphs, positioned relative to the box's top-left corner.
struct MathjaxSurd {
    w: f64,
    h: f64,
    d: f64,
    /// `H = radicand height + q + t`, the rule's top above the baseline.
    big_h: f64,
    s: f64,
    assembled: bool,
    tree: BoxTree,
    glyphs: Vec<PlacedGlyph>,
}

/// A stretched surd before the radical's clearance is applied: its box
/// metrics, whether it came from an assembly, and the surd's own box and
/// glyphs relative to the box's top-left corner.
struct SurdShape {
    w: f64,
    h: f64,
    d: f64,
    assembled: bool,
    tree: BoxTree,
    glyphs: Vec<PlacedGlyph>,
}

fn mathjax_surd(
    radicand: &Node<'_>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    path: &str,
) -> Result<MathjaxSurd, LayoutError> {
    let fs = style.font_size_px;
    let t = mathjax::RULE_THICKNESS * fs;
    let s = mathjax::SURD_HEIGHT * fs;
    let p = if style.display {
        mathjax::X_HEIGHT * fs
    } else {
        t
    };
    let base_h = radicand.tree.metrics().height();
    let base_d = radicand.tree.metrics().depth();
    let surd_h = add(add(add(base_h, base_d)?, t)?, add(s, p / 4.0)?)?;
    let node = node_path(path);
    let stretch = fonts.resolve_stretch('√', Direction::Vertical, surd_h, fs)?;
    let shape = match &stretch.shape {
        // MathJax's assembled stretch: the STIX Two font data's `fullExt`
        // rounding and `HDW` bounding box (see `mathjax_assembled_surd`).
        StretchShape::Assembly(assembly)
            if assembly.parts.len() == 3
                && assembly.parts[1].extender
                && !assembly.parts[0].extender
                && !assembly.parts[2].extender =>
        {
            mathjax_assembled_surd(&stretch, assembly, fonts, style, surd_h, node)?
        }
        // A fixed variant (or an assembly this build expands its own way).
        _ => {
            let stretched = fonts.expand_stretch('√', Direction::Vertical, surd_h, fs)?;
            let surd_ic = crate::italic_width_em('√') * fs;
            if let [piece] = stretched.pieces.as_slice() {
                let w = add(piece.glyph.advance_px, surd_ic)?;
                let (h, d) = (piece.metrics.height(), piece.metrics.depth());
                let tree = BoxTree::leaf(Metrics::new(w, h, d)?, piece.ink_bounds);
                let glyphs = vec![PlacedGlyph {
                    character: '√',
                    glyph: piece.glyph.clone(),
                    origin: Point::new(0.0, h)?,
                    font_size_px: fs,
                    color: style.color,
                    node,
                }];
                SurdShape {
                    w,
                    h,
                    d,
                    assembled: false,
                    tree,
                    glyphs,
                }
            } else {
                let (w, h, d) =
                    mathjax_own_assembly(&stretched, fonts, fs, surd_ic, base_d, surd_h)?;
                let tree = BoxTree::leaf(Metrics::new(w, h, d)?, None);
                let glyphs =
                    stretched_pieces(&stretched, '√', 0.0, fs, style.color, node.as_deref())?;
                SurdShape {
                    w,
                    h,
                    d,
                    assembled: true,
                    tree,
                    glyphs,
                }
            }
        }
    };
    // getPQ: the clearance between the radicand and the rule.
    let q = if add(shape.h, shape.d)? > surd_h {
        subtract(
            add(shape.h, shape.d)?,
            subtract(subtract(subtract(surd_h, t)?, s)?, p / 2.0)?,
        )? / 2.0
    } else {
        add(s, p / 4.0)?
    };
    let big_h = add(add(base_h, q)?, t)?;
    Ok(MathjaxSurd {
        w: shape.w,
        h: shape.h,
        d: shape.d,
        big_h,
        s,
        assembled: shape.assembled,
        tree: shape.tree,
        glyphs: shape.glyphs,
    })
}

/// MathJax's own expansion of a stretch whose pieces are not the radical's
/// three-part construction: an assembly anchored at the requested extent
/// (the radicand's depth when the height is exact) or at the surd glyph's
/// own depth ratio once extenders lengthen it.
fn mathjax_own_assembly(
    stretched: &StretchedGlyph,
    fonts: &mut FontProvider,
    fs: f64,
    surd_ic: f64,
    base_d: f64,
    surd_h: f64,
) -> Result<(f64, f64, f64), LayoutError> {
    let total = stretched.extent_px;
    let (h, d) = if (total - surd_h).abs() < 1e-9 {
        (subtract(total, base_d)?, base_d)
    } else {
        let normal = fonts.measure('√', fs)?;
        let ch = normal.metrics.height();
        let cd = normal.metrics.depth();
        let d = cd * (total / add(ch, cd)?);
        (subtract(total, d)?, d)
    };
    Ok((add(stretched.advance_px, surd_ic)?, h, d))
}

/// MathJax's assembled surd, from the STIX Two font data's U+221A
/// delimiters entry (`fullExt: [0.65, 2.2]`, `HDW: [0.922, 0.265, 1.212]`):
/// a required height above the base rounds up to the next
/// `2.2 + k * 0.65` em (`checkExtendedHeight`); the stretched box takes the
/// normal surd's depth share of that height (`getBaseline`); the top and
/// bottom pieces hug the box's top and bottom (`addTop`, `addBot`); the
/// extender glyph is scaled vertically to fill the space left between them
/// after `VFUZZ` on each side (`addExtV`), centred on the stretched width.
fn mathjax_assembled_surd(
    stretch: &crate::font::ResolvedStretch,
    assembly: &crate::font::math::GlyphAssembly,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    surd_h: f64,
    node: Option<String>,
) -> Result<SurdShape, LayoutError> {
    let fs = style.font_size_px;
    let mut pieces = Vec::with_capacity(3);
    for part in &assembly.parts {
        pieces.push(fonts.measure_stretch_part(stretch, part.glyph_id, fs)?);
    }
    // checkExtendedHeight: the required height rounds up in whole steps.
    let requested = surd_h / fs;
    let base = mathjax::RADICAL_FULL_EXT_BASE;
    let step = mathjax::RADICAL_FULL_EXT_STEP;
    let extended = (base + ((requested - base).max(0.0) / step).ceil() * step) * fs;
    // getBaseline: the stretched box's depth is the normal surd's share.
    let normal = fonts.measure('√', fs)?;
    let (normal_h, normal_d) = (normal.metrics.height(), normal.metrics.depth());
    let d = normal_d * (extended / add(normal_h, normal_d)?);
    let h = subtract(extended, d)?;
    let w = pieces
        .iter()
        .map(|piece| piece.glyph.advance_px)
        .fold(0.0_f64, f64::max);
    let centre_x =
        |piece: &crate::font::MeasuredGlyph| subtract(w, piece.glyph.advance_px).map(|x| x / 2.0);
    let (bottom, extender, top) = (&pieces[0], &pieces[1], &pieces[2]);
    let mut glyphs = Vec::with_capacity(3);
    // The top piece hangs from the box top; the bottom piece stands on the
    // box bottom.
    glyphs.push(PlacedGlyph {
        character: '√',
        glyph: top.glyph.clone(),
        origin: Point::new(centre_x(top)?, top.metrics.height())?,
        font_size_px: fs,
        color: style.color,
        node: node.clone(),
    });
    glyphs.push(PlacedGlyph {
        character: '√',
        glyph: bottom.glyph.clone(),
        origin: Point::new(
            centre_x(bottom)?,
            subtract(add(h, d)?, bottom.metrics.depth())?,
        )?,
        font_size_px: fs,
        color: style.color,
        node: node.clone(),
    });
    // addExtV: the extender is scaled to the gap the corner pieces leave,
    // after VFUZZ on each end, and placed with its unscaled baseline where
    // that gap starts.
    let fuzz = mathjax::VFUZZ * fs;
    let top_total = add(top.metrics.height(), top.metrics.depth())?;
    let bottom_total = add(bottom.metrics.height(), bottom.metrics.depth())?;
    let top_adjusted = subtract(top_total, fuzz)?.max(0.0);
    let bottom_adjusted = subtract(bottom_total, fuzz)?.max(0.0);
    let gap = subtract(subtract(extended, top_adjusted)?, bottom_adjusted)?;
    if gap > 0.0 {
        let (a, l) = (extender.metrics.height(), extender.metrics.depth());
        let scale = 1.5 * gap / add(a, l)?;
        let offset = (scale * subtract(a, l)? - gap) / 2.0;
        let baseline_up = subtract(subtract(bottom_adjusted, d)?, offset)?;
        let mut glyph = extender.glyph.clone();
        if let Some(outline) = &mut glyph.outline_px {
            for contour in &mut outline.contours {
                for point in &mut contour.points {
                    point.y *= scale;
                }
            }
        }
        glyphs.push(PlacedGlyph {
            character: '√',
            glyph,
            origin: Point::new(centre_x(extender)?, subtract(h, baseline_up)?)?,
            font_size_px: fs,
            color: style.color,
            node,
        });
    }
    let tree = BoxTree::leaf(Metrics::new(w, h, d)?, None);
    Ok(SurdShape {
        w,
        h,
        d,
        assembled: true,
        tree,
        glyphs,
    })
}

/// Composes the radical's parts at absolute offsets and returns the node.
fn mathjax_radical<'a>(
    ascent: f64,
    descent: f64,
    width: f64,
    children: Vec<(Point, BoxTree)>,
    glyphs: Vec<PlacedGlyph>,
) -> Result<Node<'a>, LayoutError> {
    let tree = BoxTree::composed(
        crate::BoxKind::HBox,
        Metrics::new(width, ascent, descent)?,
        children
            .into_iter()
            .map(|(offset, child)| crate::PositionedBox::place(offset, child))
            .collect(),
    )?;
    Ok(Node {
        tree,
        glyphs,
        operator: None,
        operator_font_size_px: None,
        tex_class: crate::layout::TexClass::Ord,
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

fn translate_glyphs(
    glyphs: Vec<PlacedGlyph>,
    dx: f64,
    dy: f64,
) -> Result<Vec<PlacedGlyph>, LayoutError> {
    let mut out = Vec::with_capacity(glyphs.len());
    for mut glyph in glyphs {
        glyph.origin = glyph.origin.translated(Point::new(dx, dy)?)?;
        out.push(glyph);
    }
    Ok(out)
}

fn mathjax_sqrt<'a>(
    radicand: Node<'a>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    path: &str,
) -> Result<Node<'a>, LayoutError> {
    let surd = mathjax_surd(&radicand, fonts, style, path)?;
    let base_metrics = radicand.tree.metrics();
    // MathJax's radicand bbox width carries the trailing token's italic
    // correction (rs#361).
    let (base_w, base_h, base_d) = (
        add(base_metrics.width(), radicand.italic)?,
        base_metrics.height(),
        base_metrics.depth(),
    );
    let t = mathjax::RULE_THICKNESS * style.font_size_px;
    let ascent = add(surd.big_h, surd.s)?;
    let surd_total = add(surd.h, surd.d)?;
    let descent = base_d.max(subtract(surd_total, surd.big_h)?);
    let width = add(surd.w, base_w)?;
    let surd_top = subtract(ascent, surd.big_h)?;
    let base_top = subtract(ascent, base_h)?;
    let rule = match style.color {
        Some(color) => BoxTree::colored_rule(Metrics::new(base_w, t, 0.0)?, color)?,
        None => BoxTree::rule(base_w, t, 0.0)?,
    };
    let mut glyphs = translate_glyphs(surd.glyphs, 0.0, surd_top)?;
    glyphs.extend(translate_glyphs(radicand.glyphs, surd.w, base_top)?);
    mathjax_radical(
        ascent,
        descent,
        width,
        vec![
            (Point::new(0.0, surd_top)?, surd.tree),
            (Point::new(surd.w, base_top)?, radicand.tree),
            (Point::new(surd.w, surd_top)?, rule),
        ],
        glyphs,
    )
}

fn mathjax_root<'a>(
    radicand: Node<'a>,
    index: Node<'a>,
    fonts: &mut FontProvider,
    style: ResolvedStyle,
    path: &str,
) -> Result<Node<'a>, LayoutError> {
    let fs = style.font_size_px;
    let surd = mathjax_surd(&radicand, fonts, style, path)?;
    let base_metrics = radicand.tree.metrics();
    // MathJax's radicand bbox width carries the trailing token's italic
    // correction (rs#361).
    let (base_w, base_h, base_d) = (
        add(base_metrics.width(), radicand.italic)?,
        base_metrics.height(),
        base_metrics.depth(),
    );
    let t = mathjax::RULE_THICKNESS * fs;
    let ascent0 = add(surd.big_h, surd.s)?;
    let surd_total = add(surd.h, surd.d)?;
    let descent0 = base_d.max(subtract(surd_total, surd.big_h)?);
    // The root child runs at scriptlevel + 2 (Core 3.3.3).
    let index_style = style.raise(fonts, 2, true)?;
    let rscale = index_style.font_size_px / fs;
    let index_metrics = index.tree.metrics();
    let (index_w, index_h, index_d) = (
        index_metrics.width(),
        index_metrics.height(),
        index_metrics.depth(),
    );
    // getRootDimens/rootHeight in MathJax's parent-em units.
    let w_design = index_w / index_style.font_size_px;
    let offset = (if surd.assembled { 0.5 } else { 0.6 }) * (surd.w / fs);
    let big_w = w_design.max(offset / rscale);
    let dx = (big_w - w_design).max(0.0);
    let x = big_w * rscale - offset;
    let h_sb = surd_total / fs;
    let h = ((if surd.assembled { 1.9 } else { 0.55 * h_sb }) - (h_sb - surd.big_h / fs))
        + (index_d / fs).max(0.0);
    let x_px = x * fs;
    let root_x = dx * rscale * fs;
    let ascent = ascent0.max(h * fs + index_h);
    let descent = descent0.max(index_d - h * fs);
    let width = add(x_px, add(surd.w, base_w)?)?.max(add(root_x, index_w)?);
    let surd_top = subtract(ascent, surd.big_h)?;
    let base_top = subtract(ascent, base_h)?;
    let root_top = subtract(subtract(ascent, h * fs)?, index_h)?;
    let rule = match style.color {
        Some(color) => BoxTree::colored_rule(Metrics::new(base_w, t, 0.0)?, color)?,
        None => BoxTree::rule(base_w, t, 0.0)?,
    };
    let mut glyphs = translate_glyphs(surd.glyphs, x_px, surd_top)?;
    glyphs.extend(translate_glyphs(
        radicand.glyphs,
        add(x_px, surd.w)?,
        base_top,
    )?);
    glyphs.extend(translate_glyphs(index.glyphs, root_x, root_top)?);
    mathjax_radical(
        ascent,
        descent,
        width,
        vec![
            (Point::new(x_px, surd_top)?, surd.tree),
            (Point::new(add(x_px, surd.w)?, base_top)?, radicand.tree),
            (Point::new(add(x_px, surd.w)?, surd_top)?, rule),
            (Point::new(root_x, root_top)?, index.tree),
        ],
        glyphs,
    )
}
