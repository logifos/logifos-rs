use logifos_layout::font::math::Direction;
use logifos_layout::font::StretchShape;
use logifos_layout::font::{FontProvider, FontResource};

// The grading font from the fetched corpus; both tests skip when absent
// (the reference harness's skip convention).
fn stix() -> Option<(Vec<u8>, String)> {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../corpus/fonts/stix-two-math/STIXTwoMath-Regular.ttf"
    ))
    .ok()?;
    let digest = {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        format!("{:x}", hasher.finalize())
    };
    Some((bytes, digest))
}

fn provider(bytes: &[u8], digest: &str) -> FontProvider {
    FontProvider::new(
        &[FontResource {
            id: "stix",
            bytes,
            sha256: digest,
            face_index: 0,
        }],
        &["stix"],
    )
    .unwrap()
}

#[test]
fn a_target_beyond_every_variant_resolves_the_largest_fixed_variant() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let mut fonts = provider(&bytes, &digest);
    // STIX Two Math ships two fixed vertical variants for U+2211 and no
    // assembly: the largest (1326u advance) is the display form, and a
    // request past it must render that variant rather than refuse.
    let resolved = fonts
        .resolve_stretch('\u{2211}', Direction::Vertical, 24.48, 18.0)
        .expect("the largest fixed variant satisfies an out-of-range target");
    let logifos_layout::font::StretchShape::Variant(variant) = resolved.shape else {
        panic!("expected a fixed variant");
    };
    assert_eq!(variant.glyph_id, 1647);
    assert_eq!(variant.advance, 1326);
    let expanded = fonts
        .expand_stretch('\u{2211}', Direction::Vertical, 24.48, 18.0)
        .expect("expand at the same target");
    assert_eq!(expanded.pieces.len(), 1);
}
