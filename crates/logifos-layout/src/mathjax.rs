//! MathJax 4.1.3's font parameters for the `mathjax` profile, in em: the
//! defaults of `FontData.defaultParams` with the STIX Two Math font
//! package's overrides (`x_height`, `rule_thickness`, `surd_height`,
//! `separation_factor`). These are MathJax's TeX-spacing parameters, not
//! OpenType MATH-table constants.

/// `x_height` (STIX Two Math package override).
pub(crate) const X_HEIGHT: f64 = 0.479;

/// `rule_thickness` (STIX Two Math package override).
pub(crate) const RULE_THICKNESS: f64 = 0.068;

/// `surd_height` (STIX Two Math package override).
pub(crate) const SURD_HEIGHT: f64 = 0.068;

pub(crate) const SUP1: f64 = 0.413;
pub(crate) const SUP2: f64 = 0.363;
pub(crate) const SUP3: f64 = 0.289;
pub(crate) const SUB1: f64 = 0.15;
pub(crate) const SUB2: f64 = 0.247;
pub(crate) const SUP_DROP: f64 = 0.386;
pub(crate) const SUB_DROP: f64 = 0.05;

/// The extra width MathJax adds to a scripted base's advance.
pub(crate) const EXTRA_IC: f64 = 0.033;

/// `scriptsizemultiplier`: MathJax's default is 1/sqrt(2).
pub(crate) const SCRIPTSIZE_MULTIPLIER: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// `scriptminsize`, in em of the root size.
pub(crate) const SCRIPT_MINSIZE: f64 = 0.4;

/// MathJax's MathML `ex` length parameter, in em: the fixed RELUNITS value
/// (`length2em`), not the face's x-height.
pub(crate) const MATHML_EX: f64 = 0.431;

/// MathJax's mtable rule thickness (row lines, column lines, frame), in em:
/// 0.07, hard-coded (not the face's fraction rule thickness).
pub(crate) const TABLE_RULE: f64 = 0.07;

/// MathJax's mtable defaults, in em: rowspacing "1ex", columnspacing
/// ".8em", framespacing "0.4em 0.5ex", and the strut every cell's measured
/// height and depth reach.
pub(crate) const ROWSPACING: f64 = MATHML_EX;
pub(crate) const COLUMNSPACING: f64 = 0.8;
pub(crate) const FRAMESPACING_X: f64 = 0.4;
pub(crate) const FRAMESPACING_Y: f64 = 0.5 * MATHML_EX;
pub(crate) const STRUT_H: f64 = 0.75;
pub(crate) const STRUT_D: f64 = 0.25;

/// MathJax's `minlabelspacing` default for `mlabeledtr` labels, in em.
pub(crate) const MINLABELSPACING: f64 = 0.8;

/// MathJax's `length2em` in em for a model length: `em`, `ex` (0.431 em),
/// `pt` (0.1 em, TeX point), `pc` (1.2 em), `px`/`in`/`cm`/`mm`/`q` at the
/// canon page's 16.7015 px/em (16 px em, ex factor 0.5, x_height 0.479), and
/// a percentage or unitless share of `base_em`.
pub(crate) fn length_em(length: &logifos_model::Length, base_em: f64) -> f64 {
    use logifos_model::LengthUnit;
    // 1 px in em: 1 / (8 / x_height).
    const PX_EM: f64 = X_HEIGHT / 8.0;
    let v = length.value;
    match length.unit {
        LengthUnit::Em => v,
        LengthUnit::Ex => v * MATHML_EX,
        LengthUnit::Pt => v * 0.1,
        LengthUnit::Pc => v * 1.2,
        LengthUnit::Px => v * PX_EM,
        LengthUnit::In => v * 96.0 * PX_EM,
        LengthUnit::Cm => v * (96.0 / 2.54) * PX_EM,
        LengthUnit::Mm => v * (96.0 / 25.4) * PX_EM,
        LengthUnit::Q => v * (96.0 / 101.6) * PX_EM,
        LengthUnit::Percent => v / 100.0 * base_em,
        LengthUnit::Width | LengthUnit::Height | LengthUnit::Depth => 0.0,
    }
}

/// MathJax's vertical stretch fuzz (`VFUZZ`), in em: the corner pieces of an
/// assembled stretch overlap the extender by this much on each end.
pub(crate) const VFUZZ: f64 = 0.07;

/// The STIX Two Math font data's `fullExt` for the radical surd
/// (`@mathjax/mathjax-stix2-font` delimiters, U+221A): a height above
/// `RADICAL_FULL_EXT_BASE` rounds up to the next
/// `base + k * step` (em) so the extender scales in even steps.
pub(crate) const RADICAL_FULL_EXT_STEP: f64 = 0.65;
pub(crate) const RADICAL_FULL_EXT_BASE: f64 = 2.2;

/// `delimiterfactor` / 1000: the smallest share of the content extent a
/// stretched fence may take (MmlMo.getStretchedVariant's target).
pub(crate) const DELIMITER_FACTOR: f64 = 0.901;

/// `delimitershortfall`, in em: the most a stretched fence may fall short of
/// the content extent.
pub(crate) const DELIMITER_SHORTFALL: f64 = 0.3;

/// MathJax's `linebreaks.lineleading` default, in em: the vertical gap
/// between stacked line boxes in its line-breaking layout.
pub(crate) const LINE_LEADING: f64 = 0.2;

/// MathJax's minimum line-box ascender and descender, in em: a stacked line
/// box is at least 0.75 em above and 0.25 em below its baseline
/// (`computeLinebreakBBox`: `max(.25, d)` and `max(.75, h)`).
pub(crate) const LINE_MIN_HEIGHT: f64 = 0.75;
pub(crate) const LINE_MIN_DEPTH: f64 = 0.25;

/// The extender's stretch factor in MathJax's `addExtV`: the scaled
/// extender glyph's ink is `EXTENDER_STRETCH` times the gap it fills,
/// centred (the excess is clipped by the inner SVG viewport).
pub(crate) const EXTENDER_STRETCH: f64 = 1.5;
