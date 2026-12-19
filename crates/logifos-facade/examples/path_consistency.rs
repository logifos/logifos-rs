//! Compares the two render paths of every MathML case of the fetched corpora.
//!
//! The native stages (parse, transform, layout, emit: the path `logifos-corpus`
//! grades and the testsuite pins) against the facade (a `parse` request, then
//! a `render` request: the path every runtime takes), with the fetched STIX Two
//! Math face at 24 px. One line per corpus gives the documents both paths
//! render with the same SVG, with different SVGs (those differing only in how
//! the boxes are grouped, with the same extents and glyphs, counted apart),
//! and those only one path renders. The tokens the wire changes are then
//! ranked by the documents they sit in, split by whether the drawing changed
//! with them: a wire refusal of an `mo` spelling is found by sending
//! `Formula::Operator` through the wire on its own. The first documents of
//! each disagreement are listed last.
//!
//! ```sh
//! cargo run -p logifos-facade --example path_consistency
//! ```
use base64::{engine::general_purpose::STANDARD, Engine};
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_model::Formula;
use logifos_svg::{emit, SvgOptions};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

/// The plurimath conversion boundary (rs#211): the source converts to the
/// Formula on plurimath's side.
fn convert(bytes: &[u8]) -> Result<Formula, String> {
    let source = std::str::from_utf8(bytes).map_err(|_| "parse: invalid utf8".to_owned())?;
    let model = plurimath_facade::parse(source, "mathml").map_err(|e| format!("parse: {e:?}"))?;
    let object = model
        .as_object()
        .ok_or_else(|| "parse: invalid model".to_owned())?;
    Formula::from_wire(object).map_err(|e| format!("transform: {e:?}"))
}

fn native(bytes: &[u8], fonts: &mut FontProvider) -> Result<(Formula, String), String> {
    let formula = convert(bytes)?;
    let laid = layout(
        &formula,
        fonts,
        LayoutOptions {
            font_size_px: 24.0,
            script_level: 0,
            display: false,
        },
    )
    .map_err(|e| format!("layout: {}", e.code()))?;
    let svg = emit(&laid.tree, &laid.glyphs, &SvgOptions::default())
        .map_err(|e| format!("emit: {e:?}"))?;
    Ok((formula, svg.as_str().to_owned()))
}

fn facade(source: &str, hash: &str, font: &str) -> Result<String, String> {
    let request = |value: &Value| -> Value {
        serde_json::from_slice(&logifos_facade::request_bytes(value.to_string().as_bytes()))
            .expect("a JSON envelope")
    };
    let parsed = request(&json!({
        "abi_version": 1, "schema_version": 1, "op": "parse",
        "format": "mathml", "source": source,
    }));
    if parsed["ok"] != true {
        return Err(format!(
            "parse: {} {}",
            parsed["error"]["code"], parsed["error"]["path"]
        ));
    }
    let rendered = request(&json!({
        "abi_version": 1, "schema_version": 1, "op": "render", "output": "svg",
        "formula": parsed["result"]["model"],
        "formula_contract": parsed["result"]["formula_contract"],
        "options": {
            "fonts": [{"id": "s", "sha256": hash, "bytes_base64": font, "face_index": 0}],
            "fallback_order": ["s"],
        },
    }));
    if rendered["ok"] != true {
        return Err(format!(
            "render: {} {}",
            rendered["error"]["code"], rendered["error"]["path"]
        ));
    }
    Ok(rendered["result"]["svg"]
        .as_str()
        .unwrap_or_default()
        .to_owned())
}

/// The contents of the `mo` elements of a written formula, unescaped.
fn operators(written: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = written;
    while let Some(at) = rest.find("<mo") {
        // `<mo>` or `<mo …>`: not `<mover>`.
        if !rest[at + 3..].starts_with(['>', ' ']) {
            rest = &rest[at + 3..];
            continue;
        }
        let Some(open) = rest[at..].find('>') else {
            break;
        };
        let Some(close) = rest[at + open..].find("</mo>") else {
            break;
        };
        found.insert(
            rest[at + open + 1..at + open + close]
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&amp;", "&"),
        );
        rest = &rest[at + open + close..];
    }
    found
}

/// How the wire hands an `mo` spelling back: the same operator, another
/// spelling, a symbol, or a refusal.
fn crossing(text: &str) -> Option<String> {
    let wire = Formula::Operator(text.to_owned()).to_wire().ok()?;
    Some(format!(
        "{:?}",
        Formula::try_from(&wire).expect("what to_wire wrote, from_wire reads")
    ))
}

#[derive(Default)]
struct Tally {
    both: usize,
    differ: usize,
    /// Of the differing, those whose drawing is the same: only the grouping
    /// of the boxes differs.
    grouping_only: usize,
    facade_only: usize,
    native_only: usize,
    /// Documents whose laid-out formula neither encodes nor writes back
    /// through plurimath's writer (the hint carrier is a logifos extension
    /// class plurimath's writer does not know).
    unwritten: usize,
    /// The unwritten documents by cause: the wire encode refused, the
    /// logifos hint carrier reached the writer, or plurimath's writer
    /// refused the plurimath shape.
    unwritten_kinds: BTreeMap<&'static str, usize>,
    /// The hint keys of the hint-carrier nodes among the unwritten
    /// documents: which presentation hints still ride the extension class.
    unwritten_hints: BTreeMap<String, usize>,
    /// (`mo` spelling, how the wire hands it back) -> documents, indexed by
    /// `usize::from(the drawing changed)`: the same drawing, then a changed one.
    changed: [BTreeMap<(String, String), usize>; 2],
    examples: [Vec<String>; 4],
    /// The documents the wire encode refused, with its error and path.
    encode_examples: Vec<String>,
}

/// Whether two SVGs differ only in how their boxes are grouped: the same
/// root extents and the same glyph outlines.
fn same_drawing(theirs: &str, ours: &str) -> bool {
    fn parts(svg: &str) -> (&str, &str) {
        let head = svg.find("<g ").unwrap_or(svg.len());
        let glyphs = svg.find("<g id=\"glyphs\">").unwrap_or(svg.len());
        (&svg[..head], &svg[glyphs..])
    }
    parts(theirs) == parts(ours)
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let font = std::fs::read(root.join("fonts/stix-two-math/STIXTwoMath-Regular.ttf"))
        .expect("the fetched STIX Two Math face (corpus/fonts.json)");
    let hash = format!("{:x}", Sha256::digest(&font));
    let encoded = STANDARD.encode(&font);
    let sources: Value = serde_json::from_slice(
        &std::fs::read(root.join("reference/sources.json")).expect("corpus/reference/sources.json"),
    )
    .expect("a JSON manifest");
    let Ok(mut fonts) = FontProvider::new(
        &[FontResource {
            id: "s",
            sha256: &hash,
            bytes: &font,
            face_index: 0,
        }],
        &["s"],
    ) else {
        panic!("the fetched face does not build a provider");
    };

    let mut total = Tally::default();
    for source in sources["sources"].as_array().expect("a sources list") {
        let id = source["id"].as_str().unwrap_or_default();
        let Ok(manifest) = std::fs::read(root.join("reference").join(id).join("manifest.json"))
        else {
            continue; // not fetched
        };
        let manifest: Value =
            serde_json::from_slice(&manifest).expect("the corpus tool writes JSON");
        let mut corpus = Tally::default();
        for case in manifest["cases"].as_array().unwrap_or(&Vec::new()) {
            if case["input_kind"] != "mathml" {
                continue;
            }
            let bytes = std::fs::read(
                root.join("reference")
                    .join(id)
                    .join(case["path"].as_str().unwrap_or_default()),
            )
            .expect("a manifest case is a readable file");
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let through_facade = facade(&text, &hash, &encoded);
            let through_native = native(&bytes, &mut fonts);
            let case_id = format!("{id}/{}", case["id"].as_str().unwrap_or_default());
            match (&through_facade, &through_native) {
                (Ok(theirs), Ok((formula, ours))) => {
                    corpus.both += 1;
                    let differs = theirs != ours;
                    let drawing_differs = differs && !same_drawing(theirs, ours);
                    let encoded = formula.to_wire();
                    let written = encoded
                        .as_ref()
                        .map_err(|error| format!("encode: {error}"))
                        .and_then(|wire| {
                            plurimath_facade::writer::write(wire, "mathml", &json!({}))
                                .map_err(|error| format!("write: {error}"))
                        });
                    match written {
                        Ok(written) => {
                            for text in operators(&written) {
                                let operator = format!("Operator({text:?})");
                                if let Some(back) = crossing(&text) {
                                    if back != operator {
                                        *corpus.changed[usize::from(drawing_differs)]
                                            .entry((text, back))
                                            .or_default() += 1;
                                    }
                                }
                            }
                        }
                        Err(error) => {
                            corpus.unwritten += 1;
                            let kind = if error.starts_with("encode:") {
                                "encode refused"
                            } else if error.contains("Math::Formula::Styled") {
                                "hint carrier"
                            } else {
                                "writer refused"
                            };
                            *corpus.unwritten_kinds.entry(kind).or_default() += 1;
                            if kind == "hint carrier" {
                                if let Ok(wire) = &encoded {
                                    hint_keys(wire, &mut corpus.unwritten_hints);
                                }
                            }
                            if kind == "encode refused" {
                                push(&mut corpus.encode_examples, format!("{case_id}: {error}"));
                            } else {
                                push(&mut corpus.examples[3], format!("{case_id}: {error}"));
                            }
                        }
                    }
                    if differs {
                        corpus.differ += 1;
                        if !drawing_differs {
                            corpus.grouping_only += 1;
                        }
                        let at = theirs
                            .bytes()
                            .zip(ours.bytes())
                            .position(|(a, b)| a != b)
                            .unwrap_or(theirs.len().min(ours.len()));
                        push(&mut corpus.examples[0], format!("{case_id} at byte {at}"));
                    }
                }
                (Ok(_), Err(error)) => {
                    corpus.facade_only += 1;
                    push(&mut corpus.examples[1], format!("{case_id}: {error}"));
                }
                (Err(error), Ok(_)) => {
                    corpus.native_only += 1;
                    push(&mut corpus.examples[2], format!("{case_id}: {error}"));
                }
                (Err(_), Err(_)) => {}
            }
        }
        println!(
            "{id}: both {}, differ {} ({} in box grouping only), facade only {}, native only {}, unwritten {}",
            corpus.both,
            corpus.differ,
            corpus.grouping_only,
            corpus.facade_only,
            corpus.native_only,
            corpus.unwritten
        );
        total.both += corpus.both;
        total.differ += corpus.differ;
        total.grouping_only += corpus.grouping_only;
        total.facade_only += corpus.facade_only;
        total.native_only += corpus.native_only;
        total.unwritten += corpus.unwritten;
        for (kind, count) in &corpus.unwritten_kinds {
            *total.unwritten_kinds.entry(kind).or_default() += count;
        }
        for (key, count) in &corpus.unwritten_hints {
            *total.unwritten_hints.entry(key.clone()).or_default() += count;
        }
        for side in 0..2 {
            for (key, count) in &corpus.changed[side] {
                *total.changed[side].entry(key.clone()).or_default() += count;
            }
        }
        for kind in 0..4 {
            total.examples[kind].append(&mut corpus.examples[kind]);
        }
        total.encode_examples.append(&mut corpus.encode_examples);
    }
    println!(
        "TOTAL: both {}, differ {} ({} in box grouping only), facade only {}, native only {}, unwritten {}",
        total.both,
        total.differ,
        total.grouping_only,
        total.facade_only,
        total.native_only,
        total.unwritten
    );
    const DIFFERS: usize = 1;
    const SAME: usize = 0;
    for (side, label) in [(DIFFERS, "drawing differs"), (SAME, "drawing same")] {
        let mut rows: Vec<_> = total.changed[side].iter().collect();
        rows.sort_by(|a, b| (b.1, &a.0 .0).cmp(&(a.1, &b.0 .0)));
        for ((text, back), count) in rows {
            println!("{label}: Operator({text:?}) -> {back}: {count}");
        }
    }
    for (kind, count) in &total.unwritten_kinds {
        println!("unwritten kind: {kind}: {count}");
    }
    for (key, count) in &total.unwritten_hints {
        println!("hint carrier key: {key}: {count}");
    }
    for (kind, label) in ["differ", "facade only", "native only", "unwritten"]
        .into_iter()
        .enumerate()
    {
        for example in total.examples[kind].iter().take(12) {
            println!("{label}: {example}");
        }
    }
    for example in total.encode_examples.iter().take(12) {
        println!("encode refused: {example}");
    }
}

fn push(list: &mut Vec<String>, example: String) {
    if list.len() < 12 {
        list.push(example);
    }
}

/// The hint keys of every hint-carrier node in an encoded wire model.
fn hint_keys(value: &Value, out: &mut BTreeMap<String, usize>) {
    match value {
        Value::Object(map) => {
            if map.get("class").and_then(Value::as_str) == Some("Math::Formula::Styled") {
                if let Some(hints) = map
                    .get("fields")
                    .and_then(|fields| fields.get("hints"))
                    .and_then(Value::as_object)
                {
                    for key in hints.keys() {
                        *out.entry(key.clone()).or_default() += 1;
                    }
                }
            }
            for child in map.values() {
                hint_keys(child, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                hint_keys(item, out);
            }
        }
        _ => {}
    }
}
