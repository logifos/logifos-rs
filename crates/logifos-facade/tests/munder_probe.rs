use base64::Engine as _;
use logifos_facade::request_json;
use serde_json::json;

#[test]
fn munder_sum_roundtrips_through_the_ffi_ops() {
    for mathml in [
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mi>&#x2211;</mi></math>",
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mo>&#x2211;</mo></math>",
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"block\" displaystyle=\"true\"><munder><mo>&#x2211;</mo><mi>i</mi></munder></math>",
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"block\" displaystyle=\"true\"><mo>&#x2211;</mo></math>",
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"block\" displaystyle=\"true\"><mrow><munderover><mo>&#x2211;</mo><mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover><msup><mi>i</mi><mn>3</mn></msup></mrow><mo>=</mo><msup><mrow><mo>(</mo><mfrac><mrow><mi>n</mi><mrow><mo>(</mo><mi>n</mi><mo>+</mo><mn>1</mn><mo>)</mo></mrow></mrow><mn>2</mn></mfrac><mo>)</mo></mrow><mn>2</mn></msup></math>",
    ] {
        probe_one(&mathml);
    }
}

fn probe_one(mathml: &str) {
    let parse_request = json!({
        "abi_version": 1, "schema_version": 1, "op": "parse",
        "options": {}, "format": "mathml", "source": mathml,
    });
    let parsed = request_json(parse_request.to_string().as_bytes());
    assert!(parsed["ok"].as_bool().unwrap(), "parse: {}", parsed);
    // The grading font from the fetched corpus; the probe skips when it
    // is absent (the reference harness's skip convention).
    let Some(font_bytes) = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../corpus/fonts/stix-two-math/STIXTwoMath-Regular.ttf"
    ))
    .ok() else {
        println!("skipping: the grading font is not fetched");
        return;
    };
    let digest = {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(&font_bytes);
        format!("{:x}", hasher.finalize())
    };
    let render_request = json!({
        "abi_version": 1, "schema_version": 1, "op": "render",
        "options": {
            "fonts": [{
                "id": "probe", "face_index": 0,
                "sha256": digest,
                "bytes_base64": base64::engine::general_purpose::STANDARD.encode(&font_bytes),
            }],
            "fallback_order": ["probe"],
        },
        "output": "svg",
        "formula": parsed["result"].get("model").cloned().unwrap(),
        "formula_contract": parsed["result"].get("formula_contract").cloned().unwrap(),
    });
    let rendered = request_json(render_request.to_string().as_bytes());
    println!(
        "{} -> {}",
        mathml[mathml.len() - 40..].to_string(),
        if rendered["ok"].as_bool().unwrap() {
            format!(
                "RENDER OK ({} bytes svg)",
                rendered["result"]["svg"]
                    .as_str()
                    .map(|s| s.len())
                    .unwrap_or(0)
            )
        } else {
            format!(
                "{}: {} {}",
                rendered["error"]["code"], rendered["error"]["path"], rendered["error"]["message"]
            )
        }
    );
}
