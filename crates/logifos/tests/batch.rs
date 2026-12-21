//! The batch op (rs#235): many parse/render items in one request under one
//! shared options block. The font set is decoded and hashed once, each item
//! answers with the result or the typed refusal the single-op request would
//! return for the same fields, and one refused item never stops the rest.

#[allow(dead_code)]
mod support;

use base64::{engine::general_purpose::STANDARD, Engine};
use logifos::request_json;
use logifos_model::FORMULA_CONTRACT;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const MATHML: &str = "<math><mi>x</mi><mo>+</mo><mn>1</mn></math>";

fn request(value: Value) -> Value {
    request_json(value.to_string().as_bytes())
}

fn contract() -> Value {
    json!({
        "origin": FORMULA_CONTRACT.origin,
        "revision": FORMULA_CONTRACT.revision,
        "schema_path": FORMULA_CONTRACT.definition_path,
        "sha256": FORMULA_CONTRACT.sha256,
    })
}

fn font() -> Vec<u8> {
    // A bare variable resolves to the plane-1 italic x (U+1D465), the same
    // glyph the MathML path uses; it rides the same glyph as the upright x.
    support::FontBuilder::new(&[('x', 1), ('\u{1d465}', 1), ('+', 2), ('1', 3)], 250, true).finish()
}

fn render_options(font: &[u8]) -> Value {
    json!({
        "fonts": [{
            "id": "main",
            "sha256": format!("{:x}", Sha256::digest(font)),
            "bytes_base64": STANDARD.encode(font),
            "face_index": 0,
        }],
        "fallback_order": ["main"],
    })
}

fn parse_item(format: &str, source: &str) -> Value {
    json!({"op": "parse", "format": format, "source": source})
}

fn render_item(formula: &Value) -> Value {
    json!({
        "op": "render", "formula": formula, "formula_contract": contract(), "output": "svg",
    })
}

fn batch(items: Value, options: Option<Value>) -> Value {
    let mut envelope = json!({
        "abi_version": 1, "schema_version": 1, "op": "batch", "items": items,
    });
    if let Some(options) = options {
        envelope["options"] = options;
    }
    request(envelope)
}

#[test]
fn negotiate_advertises_batch_and_its_limit() {
    let reply = request(json!({"abi_version": 1, "schema_version": 1, "op": "negotiate"}));
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(
        reply["result"]["implemented_operations"],
        json!(["negotiate", "parse", "render", "batch"])
    );
    assert_eq!(reply["result"]["limits"]["batch_items"], 1024);
    assert_eq!(reply["result"]["limits"]["response_bytes"], 8_388_608);
}

#[test]
fn batch_parse_answers_each_item_like_its_single_request() {
    let single_mathml = request(json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml", "source": MATHML,
    }));
    let single_latex = request(json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "latex", "source": "x + 1",
    }));
    assert_eq!(single_mathml["ok"], true, "{single_mathml}");
    assert_eq!(single_latex["ok"], true, "{single_latex}");
    let reply = batch(
        json!([parse_item("mathml", MATHML), parse_item("latex", "x + 1")]),
        None,
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let items = reply["result"]["items"].as_array().expect("items array");
    assert_eq!(items.len(), 2);
    assert_eq!(
        items[0],
        json!({"ok": true, "result": single_mathml["result"]})
    );
    assert_eq!(
        items[1],
        json!({"ok": true, "result": single_latex["result"]})
    );
}

#[test]
fn a_refused_item_is_typed_and_the_batch_continues() {
    let reply = batch(
        json!([
            parse_item("latex", "x + 1"),
            parse_item("latex", r"\frac{a}{"),
            parse_item("asciimath", "x"),
            {"op": "reveal"},
            {"op": "render", "formula": {}, "formula_contract": contract(), "output": "png"},
            parse_item("mathml", MATHML),
        ]),
        None,
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let items = reply["result"]["items"].as_array().expect("items");
    assert_eq!(items.len(), 6);
    assert_eq!(items[0]["ok"], true, "{reply}");
    assert_eq!(items[5]["ok"], true, "{reply}");

    assert_eq!(items[1]["ok"], false);
    assert_eq!(items[1]["error"]["code"], "INVALID_SOURCE");
    assert_eq!(items[1]["error"]["path"], "/source");
    assert_eq!(items[1]["error"]["stage"], "contract");
    let message = items[1]["error"]["message"].as_str().unwrap_or_default();
    assert!(message.starts_with("parse failed: "), "{message}");
    assert!(
        message.encode_utf16().count() <= 1024,
        "{} units",
        message.encode_utf16().count()
    );
    assert_eq!(
        ObjectKeys::of(&items[1]["error"]),
        vec!["code", "message", "path", "stage"]
    );

    assert_eq!(items[2]["error"]["code"], "INVALID_REQUEST");
    assert_eq!(items[2]["error"]["path"], "/format");
    assert_eq!(items[3]["error"]["code"], "INVALID_REQUEST");
    assert_eq!(items[3]["error"]["path"], "/op");
    assert_eq!(items[4]["error"]["code"], "UNSUPPORTED_OUTPUT");
    assert_eq!(items[4]["error"]["path"], "/output");
}

struct ObjectKeys;
impl ObjectKeys {
    fn of(value: &Value) -> Vec<String> {
        let mut keys: Vec<String> = value
            .as_object()
            .expect("an object")
            .keys()
            .cloned()
            .collect();
        keys.sort();
        keys
    }
}

#[test]
fn batch_render_draws_every_item_from_one_font_set() {
    let font = font();
    let parsed = request(json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml", "source": MATHML,
    }));
    assert_eq!(parsed["ok"], true, "{parsed}");
    let model = parsed["result"]["model"].clone();
    let single = request(json!({
        "abi_version": 1, "schema_version": 1, "op": "render",
        "formula": model, "formula_contract": contract(), "output": "svg",
        "options": render_options(&font),
    }));
    assert_eq!(single["ok"], true, "{single}");
    let reply = batch(
        json!([render_item(&model), render_item(&model)]),
        Some(render_options(&font)),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let items = reply["result"]["items"].as_array().expect("items");
    assert_eq!(items.len(), 2);
    for item in items {
        assert_eq!(item["ok"], true, "{item}");
        assert_eq!(item["result"], single["result"]);
    }
}

#[test]
fn batch_render_without_fonts_refuses_each_item() {
    let reply = batch(json!([render_item(&json!({}))]), None);
    assert_eq!(reply["ok"], true, "{reply}");
    let item = &reply["result"]["items"][0];
    assert_eq!(item["ok"], false);
    assert_eq!(item["error"]["code"], "MISSING_FONT");
    assert_eq!(item["error"]["path"], "/options/fonts");
}

#[test]
fn batch_render_item_checks_the_contract_and_the_model() {
    let font = font();
    let unpinned = json!({
        "op": "render", "formula": {}, "output": "svg",
        "formula_contract": {
            "origin": FORMULA_CONTRACT.origin,
            "revision": FORMULA_CONTRACT.revision,
            "schema_path": FORMULA_CONTRACT.definition_path,
            "sha256": "0".repeat(64),
        },
    });
    let unknown_model = json!({
        "op": "render", "formula": {"class": "Not::A::Class"},
        "formula_contract": contract(), "output": "svg",
    });
    let reply = batch(
        json!([unpinned, unknown_model]),
        Some(render_options(&font)),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let items = reply["result"]["items"].as_array().expect("items");
    assert_eq!(items[0]["error"]["code"], "UNSUPPORTED_CONTRACT");
    assert_eq!(items[0]["error"]["path"], "/formula_contract");
    assert_eq!(items[1]["error"]["code"], "INVALID_FORMULA");
    assert_eq!(items[1]["error"]["path"], "/formula");
}

#[test]
fn the_batch_envelope_itself_refuses_typed() {
    let not_array =
        request(json!({"abi_version": 1, "schema_version": 1, "op": "batch", "items": "x"}));
    assert_eq!(not_array["error"]["code"], "INVALID_REQUEST");
    assert_eq!(not_array["error"]["path"], "/items");
    let missing = request(json!({"abi_version": 1, "schema_version": 1, "op": "batch"}));
    assert_eq!(missing["error"]["code"], "INVALID_REQUEST");
    assert_eq!(missing["error"]["path"], "/items");
    let extra = request(json!({
        "abi_version": 1, "schema_version": 1, "op": "batch", "items": [], "source": "x",
    }));
    assert_eq!(extra["error"]["code"], "INVALID_REQUEST");
    let empty = batch(json!([]), None);
    assert_eq!(empty["ok"], true, "{empty}");
    assert_eq!(empty["result"]["items"], json!([]));
}

#[test]
fn the_batch_items_limit_is_lowered_by_the_caller() {
    let items = json!([parse_item("latex", "x"), parse_item("latex", "y")]);
    let refused = batch(items.clone(), Some(json!({"limits": {"batch_items": 1}})));
    assert_eq!(refused["ok"], false);
    assert_eq!(refused["error"]["code"], "RESOURCE_LIMIT");
    assert_eq!(refused["error"]["path"], "/items");
    let raised = batch(
        items.clone(),
        Some(json!({"limits": {"batch_items": 1025}})),
    );
    assert_eq!(raised["error"]["code"], "INVALID_REQUEST");
    let exact = batch(items, Some(json!({"limits": {"batch_items": 2}})));
    assert_eq!(exact["ok"], true, "{exact}");
}

#[test]
fn a_batch_item_answers_with_its_own_source_limit() {
    let reply = batch(
        json!([parse_item("latex", "x"), parse_item("latex", "x + 1")]),
        Some(json!({"limits": {"source_bytes": 1}})),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let items = reply["result"]["items"].as_array().expect("items");
    assert_eq!(items[0]["ok"], true, "{reply}");
    assert_eq!(items[1]["error"]["code"], "RESOURCE_LIMIT");
    assert_eq!(items[1]["error"]["path"], "/source");
}

#[test]
fn a_batch_options_font_error_refuses_the_whole_request() {
    let font = font();
    let mut options = render_options(&font);
    options["fonts"][0]["sha256"] = json!("0".repeat(64));
    let reply = batch(json!([render_item(&json!({}))]), Some(options));
    assert_eq!(reply["ok"], false);
    assert_eq!(reply["error"]["code"], "FONT_HASH_MISMATCH");
    assert_eq!(reply["error"]["path"], "/options/fonts/0/sha256");
}
