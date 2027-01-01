//! The parse op accepts Typst math notation beside MathML and LaTeX at the
//! conversion boundary (rs#363): the format gate takes `typst`, and the
//! conversion is plurimath's (rs#211).
//!
//! The Typst reader landed in plurimath after the revision this crate pins
//! today (plurimath-rs#112), so until the pin moves to a plurimath release
//! carrying it, the pinned converter refuses a Typst source typed as
//! `INVALID_SOURCE` at `/source`. The tests below accept either outcome and
//! pin the conversion contract once the reader is available.

use base64::{engine::general_purpose::STANDARD, Engine};
use logifos::request_json;
use logifos_model::FORMULA_CONTRACT;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[allow(dead_code)]
mod support;

fn request(value: Value) -> Value {
    request_json(value.to_string().as_bytes())
}

fn parse(format: &str, source: &str) -> Value {
    request(json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": format, "source": source,
    }))
}

/// Assert the two outcomes a Typst parse may have until the plurimath pin
/// carries the reader: a converted Formula model under the pinned contract,
/// or the pinned converter's typed refusal of the notation.
fn typst_outcome(reply: &Value, context: &str) {
    match reply["ok"].as_bool() {
        Some(true) => {
            assert_eq!(
                reply["result"]["model"]["class"], "Math::Formula",
                "{context}: {reply}"
            );
            assert_eq!(
                reply["result"]["formula_contract"]["origin"], FORMULA_CONTRACT.origin,
                "{context}: {reply}"
            );
            assert_eq!(
                reply["result"]["formula_contract"]["sha256"], FORMULA_CONTRACT.sha256,
                "{context}: {reply}"
            );
        }
        Some(false) => {
            assert_eq!(
                reply["error"]["code"], "INVALID_SOURCE",
                "{context}: {reply}"
            );
            assert_eq!(reply["error"]["path"], "/source", "{context}: {reply}");
            let message = reply["error"]["message"].as_str().unwrap_or_default();
            assert!(
                message.starts_with("parse failed: "),
                "{context}: {message}"
            );
            // The pinned plurimath revision predates the Typst reader; its
            // refusal names the unported format.
            assert!(
                message.contains("typst"),
                "{context}: pending plurimath pin: {message}"
            );
        }
        None => panic!("{context}: ok is not a boolean: {reply}"),
    }
}

#[test]
fn parse_accepts_typst_at_the_format_gate() {
    let reply = parse("typst", "x^2");
    typst_outcome(&reply, "typst parse");
    if reply["ok"] == true {
        assert_eq!(
            reply["result"]["model"]["fields"]["value"][0]["class"], "Math::Function::Power",
            "converted Typst model: {reply}"
        );
    }
}

#[test]
fn batch_parse_item_accepts_typst() {
    let reply = request(json!({
        "abi_version": 1, "schema_version": 1, "op": "batch",
        "items": [{"op": "parse", "format": "typst", "source": "x^2"}],
    }));
    assert_eq!(reply["ok"], true, "batch envelope refused: {reply}");
    let item = &reply["result"]["items"][0];
    typst_outcome(item, "typst batch item");
}

#[test]
fn typst_is_the_only_new_format_spelling() {
    let near = parse("typst-math", "x^2");
    assert_eq!(near["ok"], false);
    assert_eq!(near["error"]["code"], "INVALID_REQUEST");
    assert_eq!(near["error"]["path"], "/format");
}

#[test]
fn a_typst_parse_renders_to_svg_once_the_reader_is_pinned() {
    let parsed = parse("typst", "x^2");
    if parsed["ok"] != true {
        typst_outcome(&parsed, "typst render preparation");
        eprintln!("pending: the pinned plurimath revision has no Typst reader yet");
        return;
    }
    // A bare variable resolves to the plane-1 italic x (U+1D465), the same
    // glyph the MathML path uses; the exponent uses the digit 2.
    let font =
        support::FontBuilder::new(&[('x', 1), ('\u{1d465}', 1), ('2', 2)], 250, true).finish();
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "render",
        "formula": parsed["result"]["model"],
        "formula_contract": parsed["result"]["formula_contract"],
        "output": "svg",
        "options": {
            "fonts": [{
                "id": "main",
                "sha256": format!("{:x}", Sha256::digest(&font)),
                "bytes_base64": STANDARD.encode(&font),
                "face_index": 0,
            }],
            "fallback_order": ["main"],
        },
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "typst render failed: {reply}");
    let svg = reply["result"]["svg"].as_str().expect("svg string");
    assert!(svg.starts_with("<svg"), "svg root missing: {svg}");
}

#[test]
fn transform_keeps_its_mathml_format_gate_for_typst() {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "transform", "format": "typst", "direction": "syntax_to_formula",
        "input": {}, "input_contract": {}, "output_contract": {},
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], false);
    assert_eq!(reply["error"]["code"], "INVALID_REQUEST");
    assert_eq!(reply["error"]["path"], "/format");
}
