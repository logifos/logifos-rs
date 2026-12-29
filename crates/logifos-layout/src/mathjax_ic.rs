//! MathJax 4.1.3's per-glyph italic corrections for the STIX Two Math
//! face (rs#294): the `ic` values of the MathJax STIX2 font data
//! (`@mathjax/mathjax-stix2-font`, `cjs/svg/normal.js`, whose char entries
//! cover the variant-mapped math alphanumerics and the standard Unicode
//! set), in em. A character absent here has no italic correction in
//! MathJax; the `mathjax` profile uses these values in place of the face's
//! MATH-table corrections.

/// Sorted by code point.
static IC: &[(u32, f64)] = &[
    (0x52, 0.005),
    (0x56, 0.007),
    (0x59, 0.005),
    (0x66, 0.072),
    (0x76, 0.017),
    (0x77, 0.013),
    (0x78, 0.003),
    (0x79, 0.01),
    (0xB5, 0.002),
    (0x3A5, 0.005),
    (0x3B6, 0.03),
    (0x3B9, 0.005),
    (0x3BA, 0.002),
    (0x3BB, 0.015),
    (0x3BC, 0.005),
    (0x3BE, 0.009),
    (0x3C2, 0.002),
    (0x3C4, 0.005),
    (0x3C7, 0.025),
    (0x3D2, 0.001),
    (0x3D6, 0.001),
    (0x3F0, 0.017),
    (0x2044, 0.138),
    (0x221A, 0.035),
    (0x222B, 0.125),
    (0x222C, 0.125),
    (0x222D, 0.125),
    (0x222E, 0.05),
    (0x222F, 0.05),
    (0x2230, 0.05),
    (0x2231, 0.02),
    (0x2232, 0.02),
    (0x2233, 0.02),
    (0x2A0C, 0.125),
    (0x2A0D, 0.05),
    (0x2A0E, 0.02),
    (0x2A0F, 0.05),
    (0x2A10, 0.05),
    (0x2A11, 0.02),
    (0x2A13, 0.02),
    (0x2A15, 0.05),
    (0x2A1B, 0.125),
    (0x1D411, 0.01),
    (0x1D415, 0.019),
    (0x1D417, 0.001),
    (0x1D418, 0.01),
    (0x1D41A, 0.007),
    (0x1D41F, 0.094),
    (0x1D424, 0.009),
    (0x1D42B, 0.01),
    (0x1D42D, 0.002),
    (0x1D42F, 0.005),
    (0x1D430, 0.001),
    (0x1D432, 0.006),
    (0x1D436, 0.018),
    (0x1D438, 0.016),
    (0x1D439, 0.051),
    (0x1D43B, 0.048),
    (0x1D43C, 0.052),
    (0x1D43D, 0.063),
    (0x1D43E, 0.062),
    (0x1D440, 0.045),
    (0x1D441, 0.069),
    (0x1D443, 0.012),
    (0x1D446, 0.005),
    (0x1D447, 0.048),
    (0x1D448, 0.071),
    (0x1D449, 0.099),
    (0x1D44A, 0.097),
    (0x1D44B, 0.08),
    (0x1D44C, 0.108),
    (0x1D44D, 0.033),
    (0x1D46A, 0.019),
    (0x1D46C, 0.021),
    (0x1D46D, 0.056),
    (0x1D46F, 0.057),
    (0x1D470, 0.056),
    (0x1D471, 0.071),
    (0x1D472, 0.067),
    (0x1D474, 0.05),
    (0x1D475, 0.073),
    (0x1D477, 0.017),
    (0x1D47A, 0.008),
    (0x1D47B, 0.051),
    (0x1D47C, 0.077),
    (0x1D47D, 0.104),
    (0x1D47E, 0.097),
    (0x1D47F, 0.083),
    (0x1D480, 0.101),
    (0x1D481, 0.038),
    (0x1D5D4, 0.005),
    (0x1D5DE, 0.004),
    (0x1D5E9, 0.006),
    (0x1D5EC, 0.006),
    (0x1D5F3, 0.029),
    (0x1D6BC, 0.01),
    (0x1D6BE, 0.001),
    (0x1D6C2, 0.01),
    (0x1D6C7, 0.029),
    (0x1D6CA, 0.019),
    (0x1D6CB, 0.002),
    (0x1D6CC, 0.03),
    (0x1D6CD, 0.023),
    (0x1D6CF, 0.002),
    (0x1D6D3, 0.002),
    (0x1D6D8, 0.023),
    (0x1D6DE, 0.007),
    (0x1D6E4, 0.058),
    (0x1D6E6, 0.016),
    (0x1D6E7, 0.033),
    (0x1D6E8, 0.048),
    (0x1D6EA, 0.052),
    (0x1D6EB, 0.062),
    (0x1D6ED, 0.045),
    (0x1D6EE, 0.069),
    (0x1D6EF, 0.012),
    (0x1D6F1, 0.055),
    (0x1D6F2, 0.012),
    (0x1D6F4, 0.013),
    (0x1D6F5, 0.048),
    (0x1D6F6, 0.069),
    (0x1D6F8, 0.08),
    (0x1D6F9, 0.079),
    (0x1D6FB, 0.065),
    (0x1D70F, 0.001),
    (0x1D71E, 0.063),
    (0x1D720, 0.021),
    (0x1D721, 0.038),
    (0x1D722, 0.057),
    (0x1D724, 0.056),
    (0x1D725, 0.067),
    (0x1D727, 0.05),
    (0x1D728, 0.073),
    (0x1D729, 0.021),
    (0x1D72B, 0.059),
    (0x1D72C, 0.017),
    (0x1D72E, 0.018),
    (0x1D72F, 0.051),
    (0x1D730, 0.074),
    (0x1D732, 0.083),
    (0x1D733, 0.082),
    (0x1D735, 0.065),
    (0x1D736, 0.012),
    (0x1D738, 0.026),
    (0x1D739, 0.027),
    (0x1D73B, 0.045),
    (0x1D742, 0.009),
    (0x1D743, 0.022),
    (0x1D745, 0.01),
    (0x1D748, 0.012),
    (0x1D74C, 0.033),
    (0x1D750, 0.01),
    (0x1D751, 0.022),
    (0x1D752, 0.025),
    (0x1D755, 0.03),
    (0x1D756, 0.005),
    (0x1D75F, 0.004),
    (0x1D760, 0.006),
    (0x1D76A, 0.006),
    (0x1D779, 0.005),
    (0x1D786, 0.02),
    (0x1D792, 0.052),
    (0x1D794, 0.016),
    (0x1D795, 0.026),
    (0x1D799, 0.034),
    (0x1D79D, 0.021),
    (0x1D7A0, 0.002),
    (0x1D7A2, 0.012),
    (0x1D7A3, 0.051),
    (0x1D7A4, 0.085),
    (0x1D7A6, 0.048),
    (0x1D7A7, 0.027),
    (0x1D7A9, 0.059),
    (0x1D7AC, 0.02),
    (0x1D7AD, 0.027),
    (0x1D7AF, 0.072),
    (0x1D7B3, 0.006),
    (0x1D7B6, 0.02),
    (0x1D7B7, 0.066),
    (0x1D7B9, 0.017),
    (0x1D7BC, 0.029),
    (0x1D7BD, 0.018),
    (0x1D7C0, 0.039),
    (0x1D7C6, 0.009),
    (0x1D7C9, 0.016),
];

/// The italic correction MathJax records for a rendered character, in em.
pub(crate) fn italic_correction_em(character: char) -> f64 {
    let code = character as u32;
    IC.binary_search_by_key(&code, |&(cp, _)| cp)
        .map(|i| IC[i].1)
        .unwrap_or(0.0)
}

/// Characters whose face advance already contains MathJax's italic
/// correction: MathJax's nominal width is the advance minus the ic (the
/// integral family, the 2A0C-2A1B series, and a few Greek and bold
/// letters). Sorted by code point.
static INCLUDED: &[u32] = &[
    0x3D2, 0x3D6, 0x222B, 0x222C, 0x222D, 0x222E, 0x222F, 0x2230, 0x2231, 0x2232, 0x2233, 0x2A0C,
    0x2A0D, 0x2A0E, 0x2A0F, 0x2A10, 0x2A11, 0x2A13, 0x2A15, 0x2A1B, 0x1D417, 0x1D430, 0x1D6BE,
    0x1D70F,
];

fn included(code: u32) -> bool {
    INCLUDED.binary_search_by_key(&code, |&c| c).is_ok()
}

/// The width MathJax adds on top of the face's advance for a character, in
/// em: its ic where the ic is extra, zero where the face advance already
/// carries it.
pub(crate) fn italic_width_em(character: char) -> f64 {
    if included(character as u32) {
        0.0
    } else {
        italic_correction_em(character)
    }
}

/// The display large-operator variant's italic corrections (`largeop.js`
/// of the MathJax STIX2 font package): the display style of a large
/// operator uses this variant, and it overrides the normal values (the
/// integral family carries 0.35 em where the text-size forms carry 0.02 to
/// 0.125). Sorted by code point.
static LARGEOPS: &[(u32, f64)] = &[
    (0x221A, 0.035),
    (0x222B, 0.35),
    (0x222C, 0.35),
    (0x222D, 0.35),
    (0x222E, 0.35),
    (0x222F, 0.35),
    (0x2230, 0.35),
    (0x2231, 0.35),
    (0x2232, 0.35),
    (0x2233, 0.35),
    (0x2A0C, 0.35),
    (0x2A0D, 0.35),
    (0x2A0E, 0.35),
    (0x2A0F, 0.35),
    (0x2A10, 0.35),
    (0x2A11, 0.35),
    (0x2A12, 0.35),
    (0x2A13, 0.35),
    (0x2A14, 0.35),
    (0x2A15, 0.35),
    (0x2A16, 0.35),
    (0x2A17, 0.35),
    (0x2A18, 0.35),
    (0x2A19, 0.35),
    (0x2A1A, 0.35),
    (0x2A1B, 0.35),
];

/// The display large-operator variant's italic correction for a character,
/// in em: the large-operator table first, the shared table for characters
/// the large-operator variant does not override.
pub(crate) fn italic_correction_em_largeop(character: char) -> f64 {
    let code = character as u32;
    match LARGEOPS.binary_search_by_key(&code, |&(cp, _)| cp) {
        Ok(i) => LARGEOPS[i].1,
        Err(_) => italic_correction_em(character),
    }
}

/// The width MathJax adds on top of the display large-operator variant's
/// advance: zero for the large operators whose advance already carries the
/// ic (the integral family and the 2A0C-2A1B series), the ic otherwise.
pub(crate) fn italic_width_em_largeop(character: char) -> f64 {
    let code = character as u32;
    if code == 0x221A {
        // The square root's large-operator variant carries its ic outside
        // the advance; the other large-operator entries carry it inside.
        italic_correction_em_largeop(character)
    } else if LARGEOPS.binary_search_by_key(&code, |&(cp, _)| cp).is_ok() {
        0.0
    } else {
        italic_width_em(character)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        italic_correction_em, italic_correction_em_largeop, italic_width_em,
        italic_width_em_largeop,
    };

    #[test]
    fn matches_mathjax_stix2_italic_corrections() {
        // Upright letters carry MathJax's ic; the plane-1 italic forms do not.
        assert_eq!(italic_correction_em('f'), 0.072);
        assert_eq!(italic_correction_em('x'), 0.003);
        assert_eq!(italic_correction_em('\u{1d465}'), 0.0);
        assert_eq!(italic_correction_em('\u{1d453}'), 0.0);
        assert_eq!(italic_correction_em('\u{1d451}'), 0.0);
        // A character with no entry has no italic correction.
        assert_eq!(italic_correction_em('1'), 0.0);
        // The display large-operator variant overrides the integral family.
        assert_eq!(italic_correction_em_largeop('\u{222b}'), 0.35);
        assert_eq!(italic_correction_em('\u{222b}'), 0.125);
        assert_eq!(italic_correction_em_largeop('\u{221a}'), 0.035);
        assert_eq!(italic_correction_em_largeop('x'), 0.003);
        assert_eq!(italic_correction_em_largeop('\u{2211}'), 0.0);
        // The integral family carries its ic inside the face advance: no
        // width is added on top, while scripts still use the ic.
        assert_eq!(italic_width_em('\u{222b}'), 0.0);
        assert_eq!(italic_correction_em('\u{222b}'), 0.125);
        assert_eq!(italic_width_em('f'), 0.072);
        assert_eq!(italic_width_em_largeop('\u{222b}'), 0.0);
        assert_eq!(italic_width_em_largeop('\u{221a}'), 0.035);
    }
}
