//! The parse op accepts LaTeX beside MathML: both convert through plurimath's
//! facade into the same Formula wire model and contract (rs#211), and an
//! unknown notation still refuses at `/format`.

#[allow(dead_code)]
mod support;

use base64::{engine::general_purpose::STANDARD, Engine};
use logifos::request_json;
use logifos_model::FORMULA_CONTRACT;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn parse(format: &str, source: &str) -> Value {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": format, "source": source,
    });
    request_json(request.to_string().as_bytes())
}

#[test]
fn parse_converts_latex_through_the_same_contract_as_mathml() {
    let latex = parse("latex", "x + 1");
    assert_eq!(latex["ok"], true, "latex parse failed: {latex}");
    let mathml = parse("mathml", "<math><mi>x</mi><mo>+</mo><mn>1</mn></math>");
    assert_eq!(mathml["ok"], true, "mathml parse failed: {mathml}");
    let result = &latex["result"];
    assert_eq!(result["model"]["class"], "Math::Formula");
    assert!(
        result["model"]["fields"].is_object(),
        "model fields: {result}"
    );
    assert_eq!(
        result["formula_contract"],
        mathml["result"]["formula_contract"]
    );
    assert_eq!(
        result["formula_contract"]["origin"],
        FORMULA_CONTRACT.origin
    );
    assert_eq!(
        result["formula_contract"]["sha256"],
        FORMULA_CONTRACT.sha256
    );
}

#[test]
fn a_latex_parse_renders_to_svg() {
    let parsed = parse("latex", "x + 1");
    assert_eq!(parsed["ok"], true, "latex parse failed: {parsed}");
    // A bare variable resolves to the plane-1 italic x (U+1D465), the same
    // glyph the MathML path uses; it rides the same glyph as the upright x.
    let font =
        support::FontBuilder::new(&[('x', 1), ('\u{1d465}', 1), ('+', 2), ('1', 3)], 250, true)
            .finish();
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
    assert_eq!(reply["ok"], true, "render failed: {reply}");
    let svg = reply["result"]["svg"].as_str().expect("svg string");
    assert!(svg.starts_with("<svg"), "svg root missing: {svg}");
}

#[test]
fn parse_refuses_malformed_latex_as_invalid_source() {
    let reply = parse("latex", r"\frac{a}{");
    assert_eq!(reply["ok"], false, "malformed latex parsed: {reply}");
    assert_eq!(reply["error"]["code"], "INVALID_SOURCE");
    assert_eq!(reply["error"]["path"], "/source");
    let message = reply["error"]["message"].as_str().unwrap_or_default();
    assert!(message.starts_with("parse failed: "), "{message}");
    // plurimath's LaTeX refusal lists every expected token: the boundary
    // bounds the wire message to 1024 UTF-16 units.
    assert!(
        message.encode_utf16().count() <= 1024,
        "{} units",
        message.encode_utf16().count()
    );
}

#[test]
fn parse_refuses_an_unknown_format() {
    let reply = parse("asciimath", "x + 1");
    assert_eq!(reply["ok"], false);
    assert_eq!(reply["error"]["code"], "INVALID_REQUEST");
    assert_eq!(reply["error"]["path"], "/format");
}

#[test]
fn transform_keeps_its_mathml_format_gate() {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "transform", "format": "latex", "direction": "syntax_to_formula",
        "input": {}, "input_contract": {}, "output_contract": {},
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], false);
    assert_eq!(reply["error"]["code"], "INVALID_REQUEST");
    assert_eq!(reply["error"]["path"], "/format");
}
