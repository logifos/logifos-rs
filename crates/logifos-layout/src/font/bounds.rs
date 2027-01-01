//! Default-instance TrueType bounds, independent of drawable path decoding.

use super::error::Result;
use super::reader::Reader;
use super::{FontError, FontErrorKind, FontFace, FontProvider, ResolvedGlyph};
use crate::{Bounds, Metrics};
use fontisan::sfnt::{OutlineKind, Outlines};

/// Control-point bounds in design units, with font coordinates increasing up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlyphBounds {
    pub x_min: i16,
    pub y_min: i16,
    pub x_max: i16,
    pub y_max: i16,
}

pub(super) fn read(outlines: &Outlines<'_>) -> Result<Option<Vec<Option<GlyphBounds>>>> {
    if outlines.kind == OutlineKind::Glyf {
        outlines
            .glyphs
            .iter()
            .map(|bytes| {
                if bytes.is_empty() {
                    return Ok(None);
                }
                let r = Reader::new(bytes, "glyf");
                r.range(0, 10, 1)?;
                let contours = r.i16(0)?;
                if contours < -1 {
                    return Err(r.err(0));
                }
                if contours == 0 {
                    return Ok(None);
                }
                let bounds = GlyphBounds {
                    x_min: r.i16(2)?,
                    y_min: r.i16(4)?,
                    x_max: r.i16(6)?,
                    y_max: r.i16(8)?,
                };
                if bounds.x_min > bounds.x_max || bounds.y_min > bounds.y_max {
                    return Err(r.err(2));
                }
                Ok(Some(bounds))
            })
            .collect::<Result<Vec<_>>>()
            .map(Some)
    } else if outlines.kind == OutlineKind::Cff {
        // CFF carries no per-glyph bounds; control-point bounds over the
        // interpreted charstring match the glyf header's point-inclusive
        // definition. A decode failure here is a corrupt table.
        let mut out = Vec::with_capacity(outlines.count());
        for i in 0..outlines.count() {
            let points = outlines
                .decode_points(i)
                .map_err(|_| FontError::new(FontErrorKind::InvalidFont))?;
            out.push(match points {
                Some(points) => control_bounds(&points)?,
                None => None,
            });
        }
        Ok(Some(out))
    } else {
        Ok(None)
    }
}

fn control_bounds(points: &fontisan::sfnt::GlyphOutline) -> Result<Option<GlyphBounds>> {
    let mut it = points.contours.iter().flat_map(|c| c.points.iter());
    let Some(first) = it.next() else {
        return Ok(None);
    };
    let (mut x_min, mut y_min, mut x_max, mut y_max) = (first.x, first.y, first.x, first.y);
    for p in it {
        x_min = x_min.min(p.x);
        y_min = y_min.min(p.y);
        x_max = x_max.max(p.x);
        y_max = y_max.max(p.y);
    }
    let cast = |v: i32| i16::try_from(v).map_err(|_| FontError::new(FontErrorKind::InvalidFont));
    Ok(Some(GlyphBounds {
        x_min: cast(x_min)?,
        y_min: cast(y_min)?,
        x_max: cast(x_max)?,
        y_max: cast(y_max)?,
    }))
}

impl FontFace {
    /// `None` means a valid contourless glyph; unavailable CFF2 bounds refuse.
    pub fn glyph_bounds(&self, glyph: u16) -> Result<Option<GlyphBounds>> {
        self.glyph_metrics(glyph)?;
        self.bounds
            .as_ref()
            .ok_or_else(|| FontError::new(FontErrorKind::MetricsUnavailable))?
            .get(usize::from(glyph))
            .copied()
            .ok_or_else(|| FontError::new(FontErrorKind::MissingGlyph))
    }
}

/// A glyph's logical metrics and enclosing ink rectangle in top-left coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct MeasuredGlyph {
    pub glyph: ResolvedGlyph,
    pub metrics: Metrics,
    pub ink_bounds: Option<Bounds>,
}

impl FontProvider {
    /// Uses the first covering resource; missing bounds never silently select
    /// another font or substitute font-wide ascent/descent for glyph bounds.
    pub fn measure(&mut self, character: char, font_size_px: f64) -> Result<MeasuredGlyph> {
        let glyph = self.resolve(character, font_size_px)?;
        let font = &self
            .faces
            .iter()
            .find(|(id, _)| *id == glyph.resource_id)
            .ok_or_else(|| FontError::new(FontErrorKind::InvalidResources))?
            .1;
        measured_glyph(font, glyph, font_size_px)
    }

    /// Measures a character's MathJax `-tex-variant` glyph (rs#360): the
    /// variant companion of the face's normal glyph by name, when the face
    /// that supplies the character carries one; otherwise the character's own
    /// glyph, exactly as `measure`.
    pub fn measure_tex_variant(
        &mut self,
        character: char,
        font_size_px: f64,
    ) -> Result<MeasuredGlyph> {
        super::check_size(font_size_px)?;
        let located = self.faces.iter().enumerate().find_map(|(i, (id, font))| {
            let glyph_id = font.glyph_id(character)?;
            let variant = font
                .glyph_name(glyph_id)
                .and_then(|name| crate::mathjax_variants::variant_glyph_name(character, name))
                .and_then(|name| font.glyph_id_by_name(&name))?;
            Some((i, id.clone(), font.identity.clone(), variant))
        });
        let Some((index, resource_id, identity, glyph_id)) = located else {
            return self.measure(character, font_size_px);
        };
        let font = &self.faces[index].1;
        let metrics = font.glyph_metrics(glyph_id)?;
        let outline_px = match font.outline(glyph_id) {
            Ok(outline) => outline.map(|outline| {
                super::scale_outline(outline, font_size_px / f64::from(font.metrics.units_per_em))
            }),
            Err(e) if e.kind == FontErrorKind::OutlinesUnavailable => None,
            Err(e) => return Err(e),
        };
        let ic_em = crate::mathjax_variants::tex_variant_ic_em(character)
            .unwrap_or_else(|| crate::italic_width_em(character));
        let resolved = ResolvedGlyph {
            resource_id,
            identity,
            glyph_id,
            advance_px: font.scale(f64::from(metrics.advance), font_size_px)?,
            left_side_bearing_px: font.scale(f64::from(metrics.left_side_bearing), font_size_px)?,
            italics_correction_px: ic_em * font_size_px,
            top_accent_px: font.scale(
                font.math
                    .top_accent(glyph_id)
                    .map(f64::from)
                    .unwrap_or(f64::from(metrics.advance) / 2.0),
                font_size_px,
            )?,
            outline_px,
        };
        let measured = measured_glyph(font, resolved, font_size_px)?;
        self.mark_used(index);
        Ok(measured)
    }
}

/// Derives a glyph's logical metrics and ink rectangle from its face bounds.
pub(super) fn measured_glyph(
    font: &FontFace,
    glyph: ResolvedGlyph,
    font_size_px: f64,
) -> Result<MeasuredGlyph> {
    let bounds = font.glyph_bounds(glyph.glyph_id)?;
    let mut height = 0.0;
    let mut depth = 0.0;
    let ink_bounds = if let Some(b) = bounds {
        let top = font.scale(f64::from(b.y_max), font_size_px)?;
        let bottom = font.scale(f64::from(b.y_min), font_size_px)?;
        height = top.max(0.0);
        depth = (-bottom).max(0.0);
        Some(
            Bounds::new(
                glyph.left_side_bearing_px,
                height - top,
                font.scale(f64::from(b.x_max) - f64::from(b.x_min), font_size_px)?,
                top - bottom,
            )
            .map_err(|_| FontError::new(FontErrorKind::MetricsUnavailable))?,
        )
    } else {
        None
    };
    let metrics = Metrics::new(glyph.advance_px, height, depth)
        .map_err(|_| FontError::new(FontErrorKind::MetricsUnavailable))?;
    Ok(MeasuredGlyph {
        glyph,
        metrics,
        ink_bounds,
    })
}
