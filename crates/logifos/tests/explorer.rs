//! The explorer's node groups (rs#266): with `design.explorer` true the
//! emitted glyphs are grouped per Formula node path — the scheme the speech
//! marks use (root `n`, a child is `{path}/{index}`) — so a subtree's glyphs
//! are one `<g data-logifos-node="...">` element to address. With the flag
//! off or absent the emission is byte-identical to the default.

#[allow(dead_code)]
mod support;

use base64::{engine::general_purpose::STANDARD, Engine};
use logifos::request_json;
use logifos_model::FORMULA_CONTRACT;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn font() -> Vec<u8> {
    support::FontBuilder::new(
        &[
            ('x', 1),
            ('y', 1),
            ('\u{1d465}', 1),
            ('\u{1d44e}', 1),
            ('\u{1d44f}', 1),
            ('1', 3),
            ('2', 3),
            ('+', 2),
            ('√', 2),
            ('(', 2),
            (')', 2),
        ],
        250,
        true,
    )
    .finish()
}

fn parse_model(source: &str) -> Value {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml", "source": source,
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "parse failed: {reply}");
    reply["result"]["model"].clone()
}

fn render_with_options(formula: Value, design: Option<Value>) -> Value {
    let font = font();
    let contract = json!({
        "origin": FORMULA_CONTRACT.origin,
        "revision": FORMULA_CONTRACT.revision,
        "schema_path": FORMULA_CONTRACT.definition_path,
        "sha256": FORMULA_CONTRACT.sha256,
    });
    let mut options = json!({
        "fonts": [{"id": "main", "sha256": format!("{:x}", Sha256::digest(&font)),
                   "bytes_base64": STANDARD.encode(&font), "face_index": 0}],
        "fallback_order": ["main"],
    });
    if let Some(design) = design {
        options["design"] = design;
    }
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "render",
        "formula_contract": contract,
        "formula": formula,
        "output": "svg",
        "options": options,
    });
    request_json(request.to_string().as_bytes())
}

fn svg_of(reply: &Value) -> &str {
    assert_eq!(reply["ok"], true, "render failed: {reply}");
    reply["result"]["svg"].as_str().expect("svg string")
}

fn explorer(explorer: bool) -> Value {
    json!({"version": 1, "explorer": explorer})
}

/// The glyph layer's content, after its opening `<g id="glyphs">` through
/// its own closing `</g>` (the root `<g fill>` closes after it).
fn glyph_layer(svg: &str) -> &str {
    const OPEN: &str = "<g id=\"glyphs\">";
    let start = svg.find(OPEN).expect("glyph layer") + OPEN.len();
    svg.strip_suffix("</g></svg>")
        .expect("root closes")
        .split_at(start)
        .1
}

#[test]
fn explorer_groups_glyphs_under_their_node_paths() {
    let model = parse_model("<math><mi>x</mi><mo>+</mo><mn>1</mn></math>");
    let reply = render_with_options(model, Some(explorer(true)));
    let svg = svg_of(&reply);
    let layer = glyph_layer(svg);
    // The root group wraps the row; the three children are its groups, in
    // reading order: x (n/0), + (n/1), 1 (n/2).
    assert!(
        layer.starts_with("<g data-logifos-node=\"n\"><g data-logifos-node=\"n/0\">"),
        "layer = {layer}"
    );
    for path in ["n/0", "n/1", "n/2"] {
        assert!(
            layer.contains(&format!("<g data-logifos-node=\"{path}\">")),
            "missing node group {path}: {layer}"
        );
    }
    assert!(
        layer.ends_with("</g></g></g>"),
        "the groups close after the last glyph: {layer}"
    );
    // Every glyph path sits inside the groups: three glyphs and the root
    // group's close plus the glyph layer's.
    assert_eq!(layer.matches("<path").count(), 3, "layer = {layer}");
    assert_eq!(layer.matches("</g>").count(), 5, "layer = {layer}");
}

#[test]
fn explorer_groups_a_fractions_numerator_and_denominator() {
    let model = parse_model("<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>");
    let reply = render_with_options(model, Some(explorer(true)));
    let svg = svg_of(&reply);
    let layer = glyph_layer(svg);
    // The fraction is the root node (n): its numerator is n/0 and its
    // denominator n/1.
    assert!(
        layer.starts_with("<g data-logifos-node=\"n\"><g data-logifos-node=\"n/0\">"),
        "layer = {layer}"
    );
    assert!(
        layer.contains("<g data-logifos-node=\"n/1\">"),
        "layer = {layer}"
    );
    assert_eq!(layer.matches("<path").count(), 2, "layer = {layer}");
}

#[test]
fn explorer_groups_the_stretched_surd_under_its_own_node() {
    let model = parse_model("<math><msqrt><mi>x</mi></msqrt></math>");
    let reply = render_with_options(model, Some(explorer(true)));
    let svg = svg_of(&reply);
    let layer = glyph_layer(svg);
    // The square root is the root node (n): the stretched surd glyph belongs
    // to it, and the radicand is its child (n/0).
    assert!(
        layer.starts_with("<g data-logifos-node=\"n\"><path"),
        "the surd's node group: {layer}"
    );
    assert!(
        layer.contains("<g data-logifos-node=\"n/0\">"),
        "the radicand's node group: {layer}"
    );
}

#[test]
fn explorer_off_is_byte_identical() {
    let model = parse_model("<math><mi>x</mi><mo>+</mo><mn>1</mn></math>");
    let default_svg = svg_of(&render_with_options(model.clone(), None)).to_owned();
    let off_svg = svg_of(&render_with_options(model.clone(), Some(explorer(false)))).to_owned();
    assert_eq!(default_svg, off_svg, "explorer: false must change nothing");
    assert!(!default_svg.contains("data-logifos-node"));
    assert!(!off_svg.contains("data-logifos-node"));
}

#[test]
fn explorer_flag_must_be_a_boolean() {
    let model = parse_model("<math><mi>x</mi></math>");
    let reply = render_with_options(model, Some(json!({"version": 1, "explorer": "yes"})));
    assert_eq!(reply["ok"], false, "expected refusal: {reply}");
    assert_eq!(reply["error"]["code"], "INVALID_REQUEST");
    assert_eq!(reply["error"]["path"], "/options/design/explorer");
}
