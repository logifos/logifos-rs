use super::LayoutError;
use crate::font::FontProvider;
use logifos_model::{
    LengthUnit, MathColor, MathDisplay, MathVariant, PresentationStyle, ScriptLevel, Visibility,
};

/// Inherited options for this call, before explicit Formula hints.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutOptions {
    /// CSS pixel size at script level zero, in (0, 4096].
    pub font_size_px: f64,
    /// Absolute nonnegative level relative to the supplied level-zero size.
    pub script_level: u8,
    /// MathML display style (display="block"); selects the display variants
    /// of the MATH table's fraction, script and radical constants.
    pub display: bool,
}

/// Effective size and flags for one construct, raised by scripted children.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedStyle {
    pub font_size_px: f64,
    /// The call's level-zero size, retained for callers inspecting the style.
    /// Explicit depth changes scale from the inherited size per Core 4.5.
    pub base_font_size_px: f64,
    pub script_level: i16,
    pub display: bool,
    /// MathML math-shift compact; selects the cramped superscript constant.
    pub cramped: bool,
    /// MathJax's `texprimestyle`: a subscript child of msub, msubsup or
    /// mmultiscripts, whose nested superscripts take MathJax's `sup3` shift.
    pub prime: bool,
    /// The inherited mathcolor; glyphs carry it to the painter.
    pub color: Option<MathColor>,
    /// The mstyle floor the script-size scaling never drops below.
    pub script_min_size_px: Option<f64>,
    /// The mstyle script-size multiplier (Core 3.1.4), replacing the face's
    /// MATH constants for scriptlevel steps.
    pub script_size_multiplier: Option<f64>,
    /// The inherited mathvariant, applied to symbol text.
    pub variant: Option<MathVariant>,
    /// The inherited CSS visibility: a hidden subtree keeps its layout
    /// space and removes its painted output.
    pub hidden: bool,
    /// MathJax's `-tex-variant` scope for a pseudo-script `mo` (rs#360): the
    /// node sits in a script position whose parent wrapper is an `msup`,
    /// `msubsup` or `mmultiscripts` (not `msub`), reached through
    /// single-child wrappers, so a pseudo-script character (primes, quotes,
    /// degree and script figures) takes the variant glyph set.
    pub mo_tex_variant: bool,
}

impl LayoutOptions {
    /// MathML Core section 4.5, from depth zero to the requested depth.
    /// OpenType MATH percentages apply at levels one and two. Each further
    /// level uses Core's factor 0.71; level two is relative to level zero.
    pub fn resolve(self, fonts: &mut FontProvider) -> Result<ResolvedStyle, LayoutError> {
        if !self.font_size_px.is_finite() || self.font_size_px <= 0.0 || self.font_size_px > 4096.0
        {
            return Err(LayoutError::InvalidOptions);
        }
        let font_size_px = self.font_size_px * schedule(fonts, self.script_level)?;
        if font_size_px <= 0.0 || !font_size_px.is_finite() {
            return Err(LayoutError::InvalidOptions);
        }
        Ok(ResolvedStyle {
            font_size_px,
            base_font_size_px: self.font_size_px,
            script_level: i16::from(self.script_level),
            display: self.display,
            cramped: false,
            prime: false,
            color: None,
            variant: None,
            hidden: false,
            mo_tex_variant: false,
            script_min_size_px: None,
            script_size_multiplier: None,
        })
    }
}

impl ResolvedStyle {
    pub(super) fn presentation(
        self,
        hints: PresentationStyle,
        fonts: &mut FontProvider,
    ) -> Result<Self, LayoutError> {
        // accent only changes over-script placement; Over and UnderOver read it
        // from the hints themselves.
        let mut style = self;
        if hints.math_variant.is_some() {
            style.variant = hints.math_variant;
        }
        if hints.math_color.is_some() {
            style.color = hints.math_color;
        }
        if let Some(display) = hints.display {
            style.display = display == MathDisplay::Block;
        }
        if let Some(displaystyle) = hints.displaystyle {
            style.display = displaystyle;
        }
        if let Some(multiplier) = hints.script_size_multiplier {
            style.script_size_multiplier = Some(multiplier);
        }
        if let Some(size) = hints.math_size {
            // Core 3.1.4: mathsize sets the size the subtree inherits; a
            // percentage resolves against the inherited size. Under the
            // mathjax profile the length takes MathJax's `length2em`
            // grammar: its ex (0.431 em), its point (0.1 em), its px per em,
            // and a bare number as that many times the inherited size.
            let px = if fonts.design().mathjax() {
                crate::mathjax::length_em(&size, 1.0) * style.font_size_px
            } else {
                let font = fonts.primary();
                let ex = match font.x_height {
                    Some(units) => {
                        f64::from(units) * style.font_size_px / f64::from(font.metrics.units_per_em)
                    }
                    None => style.font_size_px * 0.5,
                };
                match size.unit {
                    LengthUnit::Percent => style.font_size_px * size.value / 100.0,
                    _ => size.px(style.font_size_px, ex),
                }
            };
            if !px.is_finite() || px <= 0.0 || px > 4096.0 {
                return Err(LayoutError::InvalidOptions);
            }
            style.font_size_px = px;
        }
        if let Some(visibility) = hints.visibility {
            style.hidden = visibility == Visibility::Hidden;
        }
        if let Some(min) = hints.script_min_size {
            let font = fonts.primary();
            let ex = match font.x_height {
                Some(units) => {
                    f64::from(units) * style.font_size_px / f64::from(font.metrics.units_per_em)
                }
                None => style.font_size_px * 0.5,
            };
            style.script_min_size_px = Some(min.px(style.font_size_px, ex));
        }
        if let Some(level) = hints.script_level {
            let level = match level {
                ScriptLevel::Absolute(n) => i16::from(n),
                ScriptLevel::Add(n) => style.script_level + i16::from(n),
                ScriptLevel::Subtract(n) => style.script_level - i16::from(n),
            };
            style = style.at_level(fonts, level)?;
        }
        Ok(style)
    }

    fn at_level(self, fonts: &mut FontProvider, level: i16) -> Result<Self, LayoutError> {
        if !(-255..=255).contains(&level) {
            return Err(LayoutError::InvalidOptions);
        }
        let scaled = self.font_size_px
            * depth_scale(fonts, self.script_level, level, self.script_size_multiplier)?;
        // Core 3.1.4: the script-size scaling stops at scriptminsize. The
        // mathjax profile supplies MathJax's default 0.4 em floor.
        let font_size_px = match self.script_min_size_px {
            Some(min) => scaled.max(min),
            None if fonts.design().mathjax() && level != 0 => {
                scaled.max(crate::mathjax::SCRIPT_MINSIZE * self.base_font_size_px)
            }
            None => scaled,
        };
        if !font_size_px.is_finite() || font_size_px <= 0.0 || font_size_px > 4096.0 {
            return Err(LayoutError::InvalidOptions);
        }
        Ok(Self {
            font_size_px,
            script_level: level,
            ..self
        })
    }

    /// MathML Core section 3.4.4: a scripted child gains its depth's levels
    /// and compact displaystyle. `cramped` sets math-shift compact, which
    /// msub applies to its subscript; other scripts inherit the caller's
    /// shift.
    pub fn raise(
        &self,
        fonts: &mut FontProvider,
        levels: u8,
        cramped: bool,
    ) -> Result<Self, LayoutError> {
        let script_level = self.script_level + i16::from(levels);
        Ok(Self {
            display: false,
            cramped,
            // A derived script or fraction child leaves the script-position
            // scope; the script arms set it for their own children.
            mo_tex_variant: false,
            ..self.at_level(fonts, script_level)?
        })
    }
}

/// The two script-size percentages in effect: the design's override, else the
/// face's own MATH constants.
fn script_percents(fonts: &mut FontProvider) -> (i16, i16) {
    let (face_first, face_second) = {
        let c = &fonts.primary().math.constants;
        (
            c.script_percent_scale_down,
            c.script_script_percent_scale_down,
        )
    };
    let design = fonts.design();
    (
        design.script_percent_scale_down().unwrap_or(face_first),
        design
            .script_script_percent_scale_down()
            .unwrap_or(face_second),
    )
}

/// The level's size as a factor of the level-zero size.
fn schedule(fonts: &mut FontProvider, level: u8) -> Result<f64, LayoutError> {
    if level == 0 {
        return Ok(1.0);
    }
    if fonts.design().mathjax() {
        return Ok(mathjax_factor(i16::from(level), None));
    }
    let (first, second) = script_percents(fonts);
    if !(1..=100).contains(&first) {
        return Err(LayoutError::InvalidMathConstants);
    }
    let mut factor = f64::from(first) / 100.0;
    if level > 1 {
        if !(1..=first).contains(&second) {
            return Err(LayoutError::InvalidMathConstants);
        }
        factor = f64::from(second) / 100.0;
        for _ in 2..level {
            factor *= 0.71;
        }
    }
    Ok(factor)
}

/// MathJax's script scaling (its `getScale`): `scriptsizemultiplier`
/// (default 1/sqrt(2)) raised to the scriptlevel capped at 2, floored at
/// `scriptminsize`.
fn mathjax_factor(level: i16, multiplier: Option<f64>) -> f64 {
    let multiplier = multiplier.unwrap_or(crate::mathjax::SCRIPTSIZE_MULTIPLIER);
    let factor = multiplier.powi(i32::from(level.min(2)));
    if level != 0 && factor < crate::mathjax::SCRIPT_MINSIZE {
        crate::mathjax::SCRIPT_MINSIZE
    } else {
        factor
    }
}

/// Core 4.5 computes the scale between inherited and specified depths. Negative
/// depths grow the font; they are not clamped to zero or treated as absolutes.
fn depth_scale(
    fonts: &mut FontProvider,
    from: i16,
    to: i16,
    multiplier: Option<f64>,
) -> Result<f64, LayoutError> {
    if from == to {
        return Ok(1.0);
    }
    if let Some(multiplier) = multiplier {
        if !multiplier.is_finite() || multiplier <= 0.0 {
            return Err(LayoutError::InvalidOptions);
        }
    }
    if fonts.design().mathjax() {
        return Ok(mathjax_factor(to, multiplier) / mathjax_factor(from, multiplier));
    }
    // Core 3.1.4: an authored scriptsizemultiplier replaces the face's MATH
    // constants for every scriptlevel step.
    if let Some(multiplier) = multiplier {
        return Ok(multiplier.powi(i32::from(to) - i32::from(from)));
    }
    let (a, b) = (from.min(to), from.max(to));
    let mut exponent = b - a;
    let (first, second) = script_percents(fonts);
    if (a <= 1 && b >= 1 && !(1..=100).contains(&first))
        || (a <= 1 && b >= 2 && !(1..=first).contains(&second))
    {
        return Err(LayoutError::InvalidMathConstants);
    }
    let mut scale = 1.0;
    if a <= 0 && b >= 2 {
        scale *= f64::from(second) / 100.0;
        exponent -= 2;
    } else if a == 1 {
        scale *= f64::from(second) / f64::from(first);
        exponent -= 1;
    } else if b == 1 {
        scale *= f64::from(first) / 100.0;
        exponent -= 1;
    }
    scale *= 0.71_f64.powi(i32::from(exponent));
    Ok(if to < from { 1.0 / scale } else { scale })
}
