//! MathJax 4's stretchy fence geometry for the `mathjax` profile (rs#298):
//! MmlMo.getWH / getStretchedVariant (the delimiterfactor/delimitershortfall
//! target), the fixed size variant centred on the math axis (computeBBox's
//! centre offset), and the assembled stretch (getStretchBBox, getBaseline,
//! addTop/addBot/addMidV/addExtV) over the OpenType MATH table's variants
//! and assembly parts. Pixels throughout; the target rule is evaluated in em
//! of the fence's own size, the way MathJax evaluates it.

use super::{LayoutError, PlacedGlyph};
use crate::font::math::{AssemblyPart, Direction, GlyphVariant};
use crate::font::{FontProvider, MeasuredGlyph, ResolvedGlyph, StretchConstruction};
use crate::geometry::{add, subtract};
use crate::mathjax;
use crate::{BoxTree, Metrics, Point};

/// One MathJax stretchy fence: the leaf box and the glyphs placed relative
/// to the box's top-left corner.
pub(super) struct MathjaxFence {
    pub tree: BoxTree,
    pub glyphs: Vec<PlacedGlyph>,
}

/// The inputs of one fence stretch.
pub(super) struct FenceSpec<'a> {
    pub character: char,
    pub font_size_px: f64,
    /// `axis_height` in CSS pixels (`0.25 em` under the profile).
    pub axis_px: f64,
    /// The row's target extent above and below the baseline, in CSS pixels:
    /// the box extents of the row's non-fence children (MathJax's
    /// `stretchChildren`).
    pub content_h: f64,
    pub content_d: f64,
    /// MathJax's `symmetric` attribute: the dictionary default for fences.
    pub symmetric: bool,
    /// The authored `maxsize` in em (a percentage resolves to its share of
    /// one em, MathJax's `length2em(v, 1, 1)`), clamping the raw target
    /// before the delimiterfactor rule.
    pub max_size_em: Option<f64>,
    /// The authored `minsize` in em: the stretch target floor
    /// (`s = max(minsize, min(maxsize, s))`); when nonzero, the variant must
    /// reach the target itself rather than `max(C*factor, C-shortfall)`.
    pub min_size_em: Option<f64>,
    pub color: Option<logifos_model::MathColor>,
    pub node: Option<&'a str>,
}

/// The assembly parts by MathJax's role names: the font orders them bottom
/// to top, and the extender splits the pieces around it.
struct FenceRoles {
    top: Option<u16>,
    ext: u16,
    bottom: Option<u16>,
    mid: Option<u16>,
}

/// Stretches a fence per MathJax: `None` when the face defines no vertical
/// construction for the character (the caller keeps the natural glyph).
pub(super) fn stretch(
    spec: &FenceSpec<'_>,
    fonts: &mut FontProvider,
) -> Result<Option<MathjaxFence>, LayoutError> {
    let Some(construction) = fonts.stretch_construction(spec.character, Direction::Vertical) else {
        return Ok(None);
    };
    let upem = f64::from(construction.units_per_em);
    let em_target = spec.content_h / spec.font_size_px;
    let em_depth = spec.content_d / spec.font_size_px;
    let axis_em = spec.axis_px / spec.font_size_px;
    // getWH: symmetric fences take twice the larger extent about the axis.
    let mut c_em = if spec.symmetric {
        2.0 * (em_target - axis_em).max(em_depth + axis_em)
    } else {
        add(em_target, em_depth)?
    };
    if let Some(max) = spec.max_size_em {
        c_em = c_em.min(max);
    }
    if let Some(min) = spec.min_size_em {
        c_em = c_em.max(min);
    }
    c_em = c_em.max(0.0);
    // getStretchedVariant: the variant must reach max(C * delimiterfactor,
    // C - delimitershortfall), or C itself when an authored minsize is
    // nonzero (`i || e ? s : ...`).
    let a_em = if spec.min_size_em.is_some_and(|min| min != 0.0) {
        c_em
    } else {
        (c_em * mathjax::DELIMITER_FACTOR).max(c_em - mathjax::DELIMITER_SHORTFALL)
    };
    if let Some(variant) = construction
        .variants
        .iter()
        .find(|variant| f64::from(variant.advance) / upem >= a_em)
    {
        return variant_fence(spec, fonts, &construction, *variant).map(Some);
    }
    if let Some(assembly) = &construction.assembly {
        if let Some(fence) = assembly_fence(
            spec,
            fonts,
            &construction,
            assembly,
            c_em,
            em_target,
            em_depth,
        )? {
            return Ok(Some(fence));
        }
    }
    // No fixed variant reaches the target and no assembly applies: the
    // largest fixed variant, as MathJax's setDelimSize(h, L - 1) does.
    match construction.variants.last() {
        Some(&variant) => variant_fence(spec, fonts, &construction, variant).map(Some),
        None => Ok(None),
    }
}

/// A fixed size variant: the glyph's own box, centred on the math axis when
/// symmetric (`computeBBox`'s centre offset); the glyph keeps its own
/// ascent from the box top.
fn variant_fence(
    spec: &FenceSpec<'_>,
    fonts: &mut FontProvider,
    construction: &StretchConstruction,
    variant: GlyphVariant,
) -> Result<MathjaxFence, LayoutError> {
    let fs = spec.font_size_px;
    let piece = fonts.measure_construction_part(construction, variant.glyph_id, fs)?;
    let (glyph_h, glyph_d) = (piece.metrics.height(), piece.metrics.depth());
    let width = piece.glyph.advance_px;
    let total = add(glyph_h, glyph_d)?;
    let (height, depth) = if spec.symmetric {
        let depth = (total / 2.0 - spec.axis_px).max(0.0);
        (subtract(total, depth)?, depth)
    } else {
        (glyph_h, glyph_d)
    };
    let tree = BoxTree::leaf(Metrics::new(width, height, depth)?, piece.ink_bounds);
    let glyphs = vec![PlacedGlyph {
        character: spec.character,
        glyph: piece.glyph,
        origin: Point::new(0.0, glyph_h)?,
        font_size_px: fs,
        color: spec.color,
        node: spec.node.map(str::to_owned),
    }];
    Ok(MathjaxFence { tree, glyphs })
}

/// The assembly roles MathJax's delimiter data names `[top, ext, bottom,
/// mid]`, read from the MATH table's parts (bottom to top, extender flagged):
/// the extender is the flagged part; the last piece below it is the bottom,
/// the first above it the top, a piece between extenders the middle
/// (`{ }`); a top or bottom that is the extender glyph itself drops out
/// (`|`, `‖`).
fn fence_roles(parts: &[AssemblyPart]) -> Option<FenceRoles> {
    let first_ext = parts.iter().position(|part| part.extender)?;
    let last_ext = parts.iter().rposition(|part| part.extender)?;
    let ext = parts[first_ext].glyph_id;
    let mid = parts
        .get(first_ext + 1..last_ext)
        .and_then(|between| between.iter().find(|part| !part.extender))
        .map(|part| part.glyph_id);
    let bottom = parts[..first_ext]
        .iter()
        .rev()
        .find(|part| !part.extender)
        .map(|part| part.glyph_id)
        .filter(|&glyph| glyph != ext);
    let top = parts
        .get(last_ext + 1..)
        .and_then(|rest| rest.iter().find(|part| !part.extender))
        .map(|part| part.glyph_id)
        .filter(|&glyph| glyph != ext);
    Some(FenceRoles {
        top,
        ext,
        bottom,
        mid,
    })
}

/// MathJax's assembled stretch: box from `HDW` and `getBaseline`, the corner
/// and middle pieces placed by their own ink extents, and one scaled
/// extender glyph filling each gap the `VFUZZ` overlaps leave.
fn assembly_fence(
    spec: &FenceSpec<'_>,
    fonts: &mut FontProvider,
    construction: &StretchConstruction,
    assembly: &crate::font::math::GlyphAssembly,
    c_em: f64,
    em_h: f64,
    em_d: f64,
) -> Result<Option<MathjaxFence>, LayoutError> {
    let fs = spec.font_size_px;
    let Some(roles) = fence_roles(&assembly.parts) else {
        return Ok(None);
    };
    // HDW: the base glyph's ink ascent and descent, and the extender piece's
    // advance (the assembled box's width).
    let base = fonts.measure_construction_part(construction, construction.glyph_id, fs)?;
    let hdw_h = base.metrics.height() / fs;
    let hdw_d = base.metrics.depth() / fs;
    let mut measure = |glyph: Option<u16>| -> Result<Option<MeasuredGlyph>, LayoutError> {
        glyph
            .map(|id| fonts.measure_construction_part(construction, id, fs))
            .transpose()
            .map_err(LayoutError::from)
    };
    let top_piece = measure(roles.top)?;
    let bottom_piece = measure(roles.bottom)?;
    let mid_piece = measure(roles.mid)?;
    let ext_piece = measure(Some(roles.ext))?;
    let Some(ext_piece) = ext_piece else {
        return Ok(None);
    };
    let hdw_w = ext_piece.glyph.advance_px / fs;

    // checkExtendedHeight: only the radical's `fullExt` rounds the target.
    let e_em = if spec.character == '\u{221a}' {
        let base_ext = mathjax::RADICAL_FULL_EXT_BASE;
        let step = mathjax::RADICAL_FULL_EXT_STEP;
        base_ext + ((c_em - base_ext).max(0.0) / step).ceil() * step
    } else {
        c_em
    };
    // getBaseline: a symmetric box centres the target extent on the axis; an
    // asymmetric box keeps the content's own extents when they are the
    // target, else splits the target by the base glyph's depth share.
    let axis_em = spec.axis_px / fs;
    let (h_em, d_em) = if spec.symmetric {
        let d = e_em / 2.0 - axis_em;
        (e_em - d, d)
    } else if (em_h + em_d - e_em).abs() < 1e-12 {
        (em_h, em_d)
    } else if hdw_h + hdw_d > 0.0 {
        let d = hdw_d * (e_em / (hdw_h + hdw_d));
        (e_em - d, d)
    } else {
        (e_em, 0.0)
    };
    let (height, depth, width) = (h_em * fs, d_em * fs, hdw_w * fs);
    let axis = spec.axis_px;
    let mut glyphs = Vec::with_capacity(4);

    // addTop: the top piece hangs from the box top, centred across the
    // stretched width; its ink total overlaps the extender.
    let mut top_total = 0.0;
    if let Some(piece) = &top_piece {
        let (piece_h, piece_d) = (piece.metrics.height(), piece.metrics.depth());
        let x = (width - piece.glyph.advance_px) / 2.0;
        glyphs.push(place(spec, piece, height, x, subtract(height, piece_h)?)?);
        top_total = add(piece_h, piece_d)?;
    }
    // addBot: the bottom piece stands on the box bottom.
    let mut bottom_total = 0.0;
    if let Some(piece) = &bottom_piece {
        let (piece_h, piece_d) = (piece.metrics.height(), piece.metrics.depth());
        let x = (width - piece.glyph.advance_px) / 2.0;
        glyphs.push(place(spec, piece, height, x, subtract(piece_d, depth)?)?);
        bottom_total = add(piece_h, piece_d)?;
    }
    // addMidV: a brace's middle piece rides the math axis; its position
    // leaves an extent above (`mid_top`) and below (`mid_bottom`) the
    // baseline for the two extenders.
    let mid = match &mid_piece {
        Some(piece) => {
            let (piece_h, piece_d) = (piece.metrics.height(), piece.metrics.depth());
            let y = subtract(piece_d, piece_h)? / 2.0 + axis;
            let x = (width - piece.glyph.advance_px) / 2.0;
            glyphs.push(place(spec, piece, height, x, y)?);
            Some((add(piece_h, y)?, subtract(piece_d, y)?))
        }
        None => None,
    };
    let ext_x = (width - ext_piece.glyph.advance_px) / 2.0;
    match mid {
        Some((mid_top, mid_bottom)) => {
            // The two extenders fill top-to-middle and middle-to-bottom
            // (addExtV's parameters: upper extent, lower extent, the ink
            // totals at each end).
            add_extender(
                spec,
                &ext_piece,
                height,
                ext_x,
                height,
                -mid_top,
                top_total,
                0.0,
                &mut glyphs,
            )?;
            add_extender(
                spec,
                &ext_piece,
                height,
                ext_x,
                -mid_bottom,
                depth,
                0.0,
                bottom_total,
                &mut glyphs,
            )?;
        }
        None => {
            add_extender(
                spec,
                &ext_piece,
                height,
                ext_x,
                height,
                depth,
                top_total,
                bottom_total,
                &mut glyphs,
            )?;
        }
    }
    let tree = BoxTree::leaf(Metrics::new(width, height, depth)?, None);
    Ok(Some(MathjaxFence { tree, glyphs }))
}

/// Places one unscaled piece: its baseline sits `baseline_up` above the math
/// baseline at `x` from the box's left (y-up units converted to the box's
/// top-left coordinates).
fn place(
    spec: &FenceSpec<'_>,
    piece: &MeasuredGlyph,
    height: f64,
    x: f64,
    baseline_up: f64,
) -> Result<PlacedGlyph, LayoutError> {
    place_glyph(spec, piece.glyph.clone(), height, x, baseline_up)
}

fn place_glyph(
    spec: &FenceSpec<'_>,
    glyph: ResolvedGlyph,
    height: f64,
    x: f64,
    baseline_up: f64,
) -> Result<PlacedGlyph, LayoutError> {
    Ok(PlacedGlyph {
        character: spec.character,
        glyph,
        origin: Point::new(x, subtract(height, baseline_up)?)?,
        font_size_px: spec.font_size_px,
        color: spec.color,
        node: spec.node.map(str::to_owned),
    })
}

/// addExtV: one extender glyph scaled about its centre to `EXTENDER_STRETCH`
/// times the gap left between the ends of the pieces around it.
///
/// MathJax's parameters: `c` and `s` bound the span the extender fills
/// (`c + s` its capacity), `i` and `n` the ink totals of the pieces that
/// overlap its ends by `VFUZZ`.
#[allow(clippy::too_many_arguments)]
fn add_extender(
    spec: &FenceSpec<'_>,
    piece: &MeasuredGlyph,
    height: f64,
    x: f64,
    c: f64,
    s: f64,
    i: f64,
    n: f64,
    glyphs: &mut Vec<PlacedGlyph>,
) -> Result<(), LayoutError> {
    let fs = spec.font_size_px;
    let fuzz = mathjax::VFUZZ * fs;
    let i_adjusted = (i - fuzz).max(0.0);
    let n_adjusted = (n - fuzz).max(0.0);
    let gap = subtract(subtract(add(c, s)?, i_adjusted)?, n_adjusted)?;
    if gap <= 0.0 {
        return Ok(());
    }
    let (a, l) = (piece.metrics.height(), piece.metrics.depth());
    let scale = mathjax::EXTENDER_STRETCH * gap / add(a, l)?;
    let offset = (scale * subtract(a, l)? - gap) / 2.0;
    let window_bottom = subtract(n_adjusted, s)?;
    let baseline_up = subtract(window_bottom, offset)?;
    let mut glyph = piece.glyph.clone();
    if let Some(outline) = &mut glyph.outline_px {
        for contour in &mut outline.contours {
            for point in &mut contour.points {
                point.y *= scale;
            }
        }
    }
    glyphs.push(place_glyph(spec, glyph, height, x, baseline_up)?);
    Ok(())
}
