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

/// The extender's stretch factor in MathJax's `addExtV`: the scaled
/// extender glyph's ink is `EXTENDER_STRETCH` times the gap it fills,
/// centred (the excess is clipped by the inner SVG viewport).
pub(crate) const EXTENDER_STRETCH: f64 = 1.5;
