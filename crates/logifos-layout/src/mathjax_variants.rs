//! MathJax 4.1.3's `-tex-variant` glyph set for the `mathjax` profile
//! (rs#360): the variant a pseudo-script `mo` (a prime, quote, `*`, degree
//! or script figure) takes inside a script wrapper whose parent is an
//! `msup`, `msubsup` or `mmultiscripts` — every other `mo` takes the normal
//! variant, and a large operator takes `-smallop`/`-largeop`. The variants
//! are the STIX Two Math font package's `tex-variant.js` glyph data
//! (`@mathjax/mathjax-stix2-font`); the variant differs from the normal
//! glyph for 89 of its 91 entries (the two zero-width joiners are the normal
//! glyph). In the STIX Two Math face each variant glyph is the character's
//! normal glyph's `.var` companion, except the quotes that share the prime
//! glyphs and the Planck constant's upright glyph, listed below.

/// The characters MathJax's `-tex-variant` variant carries, sorted by code
/// point. A character absent here resolves through the variant's fallback
/// to the normal glyph.
static VARIANT_CHARS: &[u32] = &[
    0x2018, 0x2019, 0x201A, 0x201B, 0x201C, 0x201D, 0x201E, 0x201F, 0x2032, 0x2033, 0x2034, 0x2035,
    0x2036, 0x2037, 0x2057, 0x210F, 0x2205, 0x2208, 0x2209, 0x220B, 0x220C, 0x220F, 0x2210, 0x2211,
    0x2216, 0x221A, 0x221B, 0x221C, 0x221D, 0x2223, 0x2224, 0x2225, 0x2226, 0x2229, 0x222A, 0x223C,
    0x223E, 0x223F, 0x2241, 0x2244, 0x2246, 0x2247, 0x2249, 0x224C, 0x2260, 0x2262, 0x2268, 0x2269,
    0x226D, 0x226E, 0x226F, 0x2270, 0x2271, 0x2272, 0x2273, 0x2274, 0x2275, 0x2278, 0x2279, 0x2280,
    0x2281, 0x2284, 0x2285, 0x2288, 0x2289, 0x228A, 0x228B, 0x2293, 0x2294, 0x2295, 0x2297, 0x229C,
    0x22DA, 0x22DB, 0x22E0, 0x22E1, 0x22EC, 0x22ED, 0x2322, 0x2323, 0x2A3C, 0x2A3D, 0x2A9D, 0x2A9E,
    0x2AAC, 0x2AAD, 0x2ACB, 0x2ACC, 0x2AEE,
];

/// The variant glyph's STIX glyph name where it does not follow the
/// `<normal glyph name>.var` companion naming: the quotes and the reversed
/// primes that share the prime glyphs, and the Planck constant (its variant
/// is the upright h).
static OVERRIDES: &[(u32, &str)] = &[
    (0x2018, "primereversed.var"),
    (0x2019, "minute.var"),
    (0x201A, "minute.var"),
    (0x201B, "primereversed.var"),
    (0x201C, "primedblreversed.var"),
    (0x201D, "second.var"),
    (0x201E, "second.var"),
    (0x201F, "primedblreversed.var"),
    (0x2032, "minute.var"),
    (0x2033, "second.var"),
    (0x2034, "primetriple.var"),
    (0x2035, "primereversed.var"),
    (0x2036, "primedblreversed.var"),
    (0x2037, "primetriplereversed.var"),
    (0x2057, "primequad.var"),
    (0x210F, "uni210E"),
];

/// The italic correction the `-tex-variant` glyph data declares, in em: the
/// radical variants and the vertical ellipsis carry one; every other
/// variant takes the normal character's.
static VARIANT_IC: &[(u32, f64)] = &[
    (0x221A, 0.03),
    (0x221B, 0.03),
    (0x221C, 0.03),
    (0x223F, 0.068),
];

/// Whether MathJax's `-tex-variant` variant carries `character`.
pub(crate) fn has_tex_variant(character: char) -> bool {
    VARIANT_CHARS.binary_search(&(character as u32)).is_ok()
}

/// The STIX glyph name of `character`'s `-tex-variant` glyph, given the
/// face's name for the character's normal glyph; `None` when the character
/// has no variant.
pub(crate) fn variant_glyph_name(character: char, normal_name: &str) -> Option<String> {
    let code = character as u32;
    if let Ok(i) = OVERRIDES.binary_search_by_key(&code, |&(cp, _)| cp) {
        return Some(OVERRIDES[i].1.to_owned());
    }
    has_tex_variant(character).then(|| format!("{normal_name}.var"))
}

/// The `-tex-variant` glyph data's italic correction, in em.
pub(crate) fn tex_variant_ic_em(character: char) -> Option<f64> {
    let code = character as u32;
    VARIANT_IC
        .binary_search_by_key(&code, |&(cp, _)| cp)
        .ok()
        .map(|i| VARIANT_IC[i].1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variant_chars_are_sorted_and_cover_the_primes() {
        assert!(VARIANT_CHARS.windows(2).all(|pair| pair[0] < pair[1]));
        for prime in [
            '\u{2032}', '\u{2033}', '\u{2034}', '\u{2035}', '\u{2036}', '\u{2037}', '\u{2057}',
        ] {
            assert!(has_tex_variant(prime));
        }
        assert!(!has_tex_variant('='));
        assert!(!has_tex_variant('\u{2212}'));
    }

    #[test]
    fn quotes_and_primes_resolve_to_the_prime_glyphs() {
        assert_eq!(
            variant_glyph_name('\u{2032}', "minute").as_deref(),
            Some("minute.var")
        );
        assert_eq!(variant_glyph_name('\'', "quotesingle").as_deref(), None);
        assert_eq!(
            variant_glyph_name('\u{2018}', "quoteleft").as_deref(),
            Some("primereversed.var")
        );
        assert_eq!(
            variant_glyph_name('\u{2036}', "uni2036").as_deref(),
            Some("primedblreversed.var")
        );
        assert_eq!(
            variant_glyph_name('\u{2260}', "uni2260").as_deref(),
            Some("uni2260.var")
        );
        assert_eq!(
            variant_glyph_name('\u{210F}', "uni210F").as_deref(),
            Some("uni210E")
        );
    }

    #[test]
    fn radical_variants_carry_their_own_italic_correction() {
        assert_eq!(tex_variant_ic_em('\u{221A}'), Some(0.03));
        assert_eq!(tex_variant_ic_em('\u{2032}'), None);
    }
}
