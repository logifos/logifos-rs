//! MathJax's recovery from malformed MathML on the wire (rs#315): under the
//! `mathjax` design profile the source's arity violations and other
//! malformed elements become the `merror` error box MathJax renders — an
//! `mtext` label carrying the element's kind name — and the render paints
//! it with MathJax's geometry and paint.

#[allow(dead_code)]
mod support;

use base64::{engine::general_purpose::STANDARD, Engine};
use logifos::request_json;
use logifos_model::FORMULA_CONTRACT;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const PROFILE: &str = r#"{"version": 1, "profile": "mathjax"}"#;
const DEFAULT: &str = "{}";

/// The request's `options.design` block: absent for the default profile.
fn design_option(profile: &str) -> Value {
    let parsed: Value = serde_json::from_str(profile).expect("design json");
    if parsed.as_object().is_some_and(|map| !map.is_empty()) {
        json!({ "design": parsed })
    } else {
        json!({})
    }
}

/// The letters the error labels need, so the geometry tests run without the
/// fetched grading face.
fn font() -> Vec<u8> {
    support::FontBuilder::new(
        &[
            ('m', 1),
            ('r', 2),
            ('o', 3),
            ('t', 4),
            ('x', 1),
            ('\u{1d465}', 1),
            ('\u{221A}', 2),
            ('a', 1),
            ('b', 1),
            ('c', 1),
            ('d', 1),
            ('e', 1),
            ('f', 1),
            ('i', 1),
            ('l', 1),
            ('n', 1),
            ('p', 1),
            ('s', 1),
            ('u', 1),
        ],
        250,
        true,
    )
    .finish()
}

fn options(profile: &str) -> Value {
    let font = font();
    let mut options = json!({
        "fonts": [{"id": "main", "sha256": format!("{:x}", Sha256::digest(&font)),
                   "bytes_base64": STANDARD.encode(&font), "face_index": 0}],
        "fallback_order": ["main"],
        "font_size_px": 18,
    });
    for (key, value) in design_option(profile).as_object().expect("object").clone() {
        options[key] = value;
    }
    options
}

fn parse(source: &str, profile: &str) -> Value {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml", "source": source,
        "options": design_option(profile),
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "parse failed: {reply}");
    reply["result"]["model"].clone()
}

fn render(source: &str, profile: &str) -> String {
    let parsed = parse(source, profile);
    let contract = json!({
        "origin": FORMULA_CONTRACT.origin,
        "revision": FORMULA_CONTRACT.revision,
        "schema_path": FORMULA_CONTRACT.definition_path,
        "sha256": FORMULA_CONTRACT.sha256,
    });
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "render",
        "formula_contract": contract,
        "formula": parsed,
        "output": "svg",
        "options": options(profile),
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "render failed: {reply}");
    reply["result"]["svg"].as_str().expect("svg").to_owned()
}

/// The `merror` labels in a model, in document order.
fn error_labels(value: &Value, labels: &mut Vec<String>) {
    match value {
        Value::Array(items) => {
            for item in items {
                error_labels(item, labels);
            }
        }
        Value::Object(map) => {
            if map.get("class").and_then(Value::as_str) == Some("Math::Function::Merror") {
                if let Some(text) = map
                    .get("fields")
                    .and_then(|fields| fields.get("parameter_one"))
                    .and_then(|content| content.get("fields"))
                    .and_then(|fields| fields.get("parameter_one"))
                    .and_then(Value::as_str)
                {
                    labels.push(text.to_owned());
                }
            }
            for child in map.values() {
                if child.is_object() || child.is_array() {
                    error_labels(child, labels);
                }
            }
        }
        _ => {}
    }
}

fn labels(model: &Value) -> Vec<String> {
    let mut labels = Vec::new();
    error_labels(model, &mut labels);
    labels
}

fn has_merror(model: &Value) -> bool {
    model.to_string().contains("Math::Function::Merror")
}

fn view_box(svg: &str) -> [f64; 4] {
    let at = svg.find("viewBox=\"").expect("viewBox") + 9;
    let rest = &svg[at..];
    let end = rest.find('"').expect("closed viewBox");
    rest[..end]
        .split(' ')
        .map(|n| n.parse().expect("viewBox number"))
        .collect::<Vec<_>>()
        .try_into()
        .expect("four viewBox numbers")
}

#[test]
fn the_mathjax_profile_recovers_malformed_mathml_into_the_error_box() {
    // The issue's arity violations: each malformed element becomes MathJax's
    // merror carrying the element's kind name.
    for (source, kind) in [
        ("<math><mroot></mroot></math>", "mroot"),
        (
            "<math><mroot><mn>1</mn><mn>2</mn><mn>3</mn></mroot></math>",
            "mroot",
        ),
        ("<math><mfrac></mfrac></math>", "mfrac"),
        ("<math><msub><mn>1</mn></msub></math>", "msub"),
        ("<math><msup></msup></math>", "msup"),
        (
            "<math><msubsup><mn>1</mn><mn>2</mn></msubsup></math>",
            "msubsup",
        ),
        ("<math><munder></munder></math>", "munder"),
        ("<math><mover><mn>1</mn></mover></math>", "mover"),
        (
            "<math><munderover><mn>1</mn><mn>2</mn></munderover></math>",
            "munderover",
        ),
        ("<math><maction></maction></math>", "maction"),
        (
            "<math><mmultiscripts></mmultiscripts></math>",
            "mmultiscripts",
        ),
        (
            "<math><mtable><mlabeledtr></mlabeledtr></mtable></math>",
            "mlabeledtr",
        ),
        ("<math><mi mathvariant=\"initial\">x</mi></math>", "mi"),
        ("<math><mrow><math><mi>x</mi></math></mrow></math>", "math"),
        ("<math><mtr><mtd><mi>x</mi></mtd></mtr></math>", "mtr"),
        ("<math><mtd><mi>x</mi></mtd></math>", "mtd"),
        ("<math><mrow><mprescripts/></mrow></math>", "mprescripts"),
    ] {
        let model = parse(source, PROFILE);
        assert_eq!(labels(&model), vec![kind.to_owned()], "{source}: {model}");
        // The default profile is unchanged: no recovery, no error box.
        assert!(!has_merror(&parse(source, DEFAULT)), "{source}");
    }

    // MathJax's arity-0-accepted constructs stay as they are: an empty
    // msqrt is a radical with an empty radicand, an empty merror the empty
    // error box.
    for source in [
        "<math><msqrt></msqrt></math>",
        "<math><merror></merror></math>",
        "<math><mroot><mn>2</mn><mi>x</mi></mroot></math>",
        "<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>",
    ] {
        let model = parse(source, PROFILE);
        assert!(labels(&model).is_empty(), "{source}: {model}");
    }
}

#[test]
fn the_error_box_renders_with_mathjax_geometry_and_paint() {
    // `<math><mroot></mroot></math>`: the merror box is 0.6 em per character
    // of "mroot" wide, 0.95 em tall (0.75 above the baseline, 0.2 below):
    // 54 x 17.1 px at 18 px/em, matching MathJax 4.1.3's canon.
    let svg = render("<math><mroot></mroot></math>", PROFILE);
    let view = view_box(&svg);
    assert_eq!(view[0], 0.0);
    assert_eq!(view[1], 0.0);
    assert!((view[2] - 54.0).abs() < 1e-9, "{svg}");
    assert!((view[3] - 17.1).abs() < 1e-9, "{svg}");
    // The yellow error panel behind the box and the red label ink.
    assert!(svg.contains("fill=\"#ffff00\""), "{svg}");
    assert!(svg.contains("fill=\"#ff0000\""), "{svg}");

    // Two malformed roots side by side: two boxes.
    let two = render(
        "<math><mroot></mroot><mroot><mn>1</mn><mn>2</mn><mn>3</mn></mroot></math>",
        PROFILE,
    );
    assert!((view_box(&two)[2] - 108.0).abs() < 1e-9, "{two}");

    // An error box inside a table is a cell of a synthetic row: MathJax's
    // canon lays `<mtable><mlabeledtr></mlabeledtr></mtable>` out as
    // 6000 x 1000 units — 108 x 18 px, the row's strut giving the height.
    let cell = render(
        "<math><mtable><mlabeledtr></mlabeledtr></mtable></math>",
        PROFILE,
    );
    let view = view_box(&cell);
    assert!((view[2] - 108.0).abs() < 1e-9, "{cell}");
    assert!((view[3] - 18.0).abs() < 1e-9, "{cell}");
    assert!(cell.contains("fill=\"#ffff00\""), "{cell}");
    assert!(cell.contains("fill=\"#ff0000\""), "{cell}");

    // The default profile still lays out the empty radical, not an error
    // box: narrower, no error panel.
    let default = render("<math><mroot></mroot></math>", DEFAULT);
    assert!(!default.contains("fill=\"#ffff00\""), "{default}");
    assert!(
        view_box(&default)[2] < 54.0,
        "the default profile's empty radical: {default}"
    );
}

#[test]
fn an_authored_merror_renders_its_panel_and_red_content() {
    // `<merror><mi>x</mi></merror>`: the content keeps its box and is
    // painted red over a yellow panel.
    let svg = render("<math><merror><mi>x</mi></merror></math>", PROFILE);
    assert!(svg.contains("fill=\"#ffff00\""), "{svg}");
    assert!(svg.contains("fill=\"#ff0000\""), "{svg}");
    let plain = render("<math><mi>x</mi></math>", PROFILE);
    assert_eq!(view_box(&svg), view_box(&plain), "{svg}");
    // The default profile keeps the plain row: no panel, no red ink.
    let default = render("<math><merror><mi>x</mi></merror></math>", DEFAULT);
    assert!(!default.contains("fill=\"#ffff00\""), "{default}");
    assert!(!default.contains("fill=\"#ff0000\""), "{default}");
}
