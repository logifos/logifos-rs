// The MISSING_GLYPH coverage audit (#107): replays every fetched reference
// corpus through one verified grading font at a time, and for each case the
// engine refuses at the glyph gate, re-drives parse/transform/layout to name
// the exact character the face lacks. Run with:
//   cargo test -p logifos-corpus --test coverage_audit -- --ignored --nocapture

use logifos_corpus::{extract, grade_with_captures, listed_corpora, report_json};
use logifos_layout::{
    font::FontProvider,
    layout::{layout, LayoutOptions},
};
use logifos_model::Formula;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

/// The ISO 80000-2 symbol set the profile's formulas rely on (CC-10/CC-12):
/// the finite-part integral U+2A0D, the other integral signs and the
/// double-struck number sets. The audit checks each against the grading
/// faces by name, so a face that drops one is reported.
const ISO_80000_2_SYMBOLS: &[char] = &[
    '\u{222B}', '\u{222C}', '\u{222D}', '\u{222E}', '\u{222F}', '\u{2230}', '\u{2A0B}', '\u{2A0C}',
    '\u{2A0D}', '\u{2A0E}', '\u{2A0F}', '\u{2102}', '\u{2115}', '\u{211A}', '\u{211D}', '\u{2124}',
    '\u{210F}', '\u{2113}', '\u{2111}',
];

fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus")
}

struct AuditFont {
    id: String,
    sha: String,
    bytes: Vec<u8>,
    face_index: u16,
}

fn audit_provider(font: &AuditFont) -> FontProvider {
    FontProvider::new(
        &[logifos_layout::font::FontResource {
            id: &font.id,
            sha256: &font.sha,
            bytes: &font.bytes,
            face_index: font.face_index,
        }],
        &[&font.id],
    )
    .expect("a hash-verified font always builds a provider")
}

fn audit_fonts() -> Vec<AuditFont> {
    let root = corpus_root();
    let listing = std::fs::read_to_string(root.join("fonts.json")).expect("corpus/fonts.json");
    let listing = logifos_json::decode(listing.as_bytes()).expect("valid fonts.json");
    let mut fonts = Vec::new();
    for font in listing["fonts"].as_array().expect("fonts array") {
        let id = font["id"].as_str().expect("font id").to_owned();
        let sha = font["sha256"].as_str().expect("pinned sha256").to_owned();
        let face_index =
            u16::try_from(font["face_index"].as_u64().unwrap_or(0)).expect("valid face_index");
        let file = font["path"]
            .as_str()
            .and_then(|p| Path::new(p).file_name())
            .expect("font file name")
            .to_string_lossy()
            .into_owned();
        let dir = root.join("fonts").join(&id);
        if let Some(revision) = font["revision"].as_str() {
            let recorded =
                std::fs::read_to_string(dir.join(".fetched")).expect("fetched grading font");
            assert_eq!(
                recorded.trim(),
                revision,
                "{id} is not at the pinned revision"
            );
        }
        let bytes = std::fs::read(dir.join(&file)).expect("readable grading font");
        assert_eq!(
            format!("{:x}", Sha256::digest(&bytes)),
            sha,
            "{id} bytes do not match the pinned hash"
        );
        fonts.push(AuditFont {
            id,
            sha,
            bytes,
            face_index,
        });
    }
    fonts.sort_by(|a, b| a.id.cmp(&b.id));
    fonts
}

/// What happens to a refused case when the other grading face is supplied
/// beside the first in fallback order.
enum TwoFace {
    Rendered,
    StillMissing(Option<char>),
    Other,
}

fn two_face_outcome(bytes: &[u8], provider: &mut FontProvider) -> TwoFace {
    let Some(text) = std::str::from_utf8(bytes).ok() else {
        return TwoFace::Other;
    };
    let Ok(model) = plurimath_facade::parse(text, "mathml") else {
        return TwoFace::Other;
    };
    let Some(formula) = model
        .as_object()
        .and_then(|object| Formula::from_wire(object).ok())
    else {
        return TwoFace::Other;
    };
    match layout(
        &formula,
        provider,
        LayoutOptions {
            font_size_px: 18.0,
            script_level: 0,
            display: false,
        },
    ) {
        Ok(_) => TwoFace::Rendered,
        Err(logifos_layout::layout::LayoutError::Font(error)) => {
            TwoFace::StillMissing(error.missing_char)
        }
        Err(_) => TwoFace::Other,
    }
}

fn missing_char_for(bytes: &[u8], fonts: &mut FontProvider) -> Option<char> {
    let text = std::str::from_utf8(bytes).ok()?;
    let model = plurimath_facade::parse(text, "mathml").ok()?;
    let formula = Formula::from_wire(model.as_object()?).ok()?;
    match layout(
        &formula,
        fonts,
        LayoutOptions {
            font_size_px: 18.0,
            script_level: 0,
            display: false,
        },
    ) {
        Err(logifos_layout::layout::LayoutError::Font(error)) => error.missing_char,
        _ => None,
    }
}

#[test]
#[ignore = "the MISSING_GLYPH audit: run with --ignored --nocapture"]
fn missing_glyph_inventory() {
    let reference = corpus_root().join("reference");
    let corpora = listed_corpora(&reference).expect("listed corpora");
    let fonts = audit_fonts();
    assert!(!fonts.is_empty(), "fetch the grading fonts first");

    // corpus id -> font id -> char -> case count
    let mut inventory: BTreeMap<String, BTreeMap<String, BTreeMap<char, Vec<String>>>> =
        BTreeMap::new();
    let mut refused: usize = 0;
    let mut named: usize = 0;

    for font in &fonts {
        for (id, revision) in &corpora {
            let dir = reference.join(id);
            let recorded = std::fs::read_to_string(dir.join(".fetched")).expect("fetched corpus");
            assert_eq!(
                recorded.trim(),
                *revision,
                "{id} is not at the pinned revision"
            );
            // A derived corpus graded from its committed manifest (katex-wire)
            // carries wire models, not MathML text: its refusals cannot be
            // named by re-parsing the case input, so the audit skips it.
            let Ok(cases) = extract(id, &dir) else {
                continue;
            };
            let manifest = serde_json::json!({
                "format_version": 1,
                "cases": cases
                    .iter()
                    .map(|case| serde_json::json!({
                        "id": case.id,
                        "input_kind": case.kind,
                        "path": case.path,
                        "sha256": case.sha256,
                        "font_sha256": Value::Null,
                    }))
                    .collect::<Vec<_>>(),
            });
            // Grade resolves case inputs relative to the manifest's own
            // directory, so the manifest lives in the corpus dir (as the
            // replay pipeline writes it).
            let manifest_path = dir.join("manifest.json");
            std::fs::write(&manifest_path, report_json(&manifest)).expect("writable manifest");

            let mut captures = BTreeMap::new();
            let mut provider = audit_provider(font);
            let report = grade_with_captures(&manifest_path, Some(&mut provider), &mut captures)
                .expect("graceful grade");

            for case in report["cases"].as_array().expect("report cases") {
                let layout_refusal = case["stages"]
                    .as_array()
                    .map(|stages| {
                        stages.iter().any(|stage| {
                            stage["stage"] == "layout" && stage["category"] == "MISSING_GLYPH"
                        })
                    })
                    .unwrap_or(false);
                if !layout_refusal {
                    continue;
                }
                refused += 1;
                let case_id = case["id"].as_str().expect("case id");
                let extracted = cases.iter().find(|c| c.id == case_id).expect("known case");
                let bytes = std::fs::read(dir.join(&extracted.path)).expect("readable case input");
                let mut provider = audit_provider(font);
                if let Some(c) = missing_char_for(&bytes, &mut provider) {
                    named += 1;
                    inventory
                        .entry(id.to_owned())
                        .or_default()
                        .entry(font.id.clone())
                        .or_default()
                        .entry(c)
                        .or_default()
                        .push(case_id.to_owned());
                }
            }
        }
    }

    // The fixed ISO 80000-2 symbol set, independent of the fetched corpora.
    let mut iso_missing: Vec<(String, char)> = Vec::new();
    for font in &fonts {
        let mut provider = audit_provider(font);
        for &symbol in ISO_80000_2_SYMBOLS {
            if provider.measure(symbol, 18.0).is_err() {
                iso_missing.push((font.id.clone(), symbol));
            }
        }
    }
    assert!(
        iso_missing.is_empty(),
        "ISO 80000-2 symbols missing from the grading faces: {iso_missing:?}"
    );

    // The two-face fallback (rs#237): a supplied fallback set searches every
    // face in order, so a glyph one grading face lacks is closed when the
    // other grading face carries it. Re-drive every named refusal through a
    // provider holding both faces, the refused-from face first.
    let mut fallback_rendered = 0usize;
    let mut fallback_missing = 0usize;
    let mut fallback_other = 0usize;
    let mut fallback_lines: Vec<String> = Vec::new();
    for (corpus, per_font) in &inventory {
        let dir = reference.join(corpus);
        let Ok(cases) = extract(corpus, &dir) else {
            continue;
        };
        for (font_id, per_char) in per_font {
            let first = fonts
                .iter()
                .find(|font| &font.id == font_id)
                .expect("known grading font");
            let second = fonts
                .iter()
                .find(|font| &font.id != font_id)
                .expect("a second grading face");
            let resources = [
                logifos_layout::font::FontResource {
                    id: &first.id,
                    sha256: &first.sha,
                    bytes: &first.bytes,
                    face_index: first.face_index,
                },
                logifos_layout::font::FontResource {
                    id: &second.id,
                    sha256: &second.sha,
                    bytes: &second.bytes,
                    face_index: second.face_index,
                },
            ];
            let order = [first.id.as_str(), second.id.as_str()];
            let mut provider = FontProvider::new(&resources, &order)
                .expect("two hash-verified fonts always build a provider");
            for case_ids in per_char.values() {
                for case_id in case_ids {
                    let extracted = cases
                        .iter()
                        .find(|case| &case.id == case_id)
                        .expect("known case");
                    let bytes =
                        std::fs::read(dir.join(&extracted.path)).expect("readable case input");
                    match two_face_outcome(&bytes, &mut provider) {
                        TwoFace::Rendered => fallback_rendered += 1,
                        TwoFace::StillMissing(character) => {
                            fallback_missing += 1;
                            fallback_lines.push(format!(
                                "  {corpus} / {font_id}: {case_id}: still missing {}",
                                character.map_or("an unnamed character".to_owned(), |c| format!(
                                    "U+{:04X} {:?}",
                                    c as u32, c
                                ))
                            ));
                        }
                        TwoFace::Other => fallback_other += 1,
                    }
                }
            }
        }
    }

    let mut out = String::new();
    out.push_str(&format!(
        "\n=== MISSING_GLYPH audit: {named} of {refused} glyph refusals named a character\n\n"
    ));
    for (corpus, per_font) in &inventory {
        for (font, per_char) in per_font {
            let mass: usize = per_char.values().map(Vec::len).sum();
            out.push_str(&format!(
                "--- {corpus} / {font}: {mass} refusals across {} characters\n",
                per_char.len()
            ));
            for (c, case_ids) in per_char {
                out.push_str(&format!(
                    "  U+{:04X} {:?} x{}: {}\n",
                    *c as u32,
                    c,
                    case_ids.len(),
                    case_ids.join(", ")
                ));
            }
            out.push('\n');
        }
    }
    out.push_str(&format!(
        "=== Two-face fallback (the other grading face supplied beside the refused-from face): {fallback_rendered} of {named} named refusals render, {fallback_missing} still refuse MISSING_GLYPH, {fallback_other} refuse another way\n"
    ));
    for line in &fallback_lines {
        out.push_str(line);
        out.push('\n');
    }
    out.push('\n');
    out.push_str(&format!(
        "=== ISO 80000-2 symbols: {} of {} present in every grading face\n",
        ISO_80000_2_SYMBOLS.len() - iso_missing.len(),
        ISO_80000_2_SYMBOLS.len()
    ));
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/missing-glyph-audit.txt");
    std::fs::create_dir_all(path.parent().expect("target parent")).expect("target dir");
    std::fs::write(&path, &out).expect("writable audit report");
    println!("{out}");
}
