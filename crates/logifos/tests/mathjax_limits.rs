//! The `mathjax` profile's script-versus-limits placement at the wire
//! (rs#313): an `<munderover>`/`<munder>`/`<mover>` over an integral or a
//! sum/product becomes its limits construct, a `<msubsup>` its scripts
//! construct, and the default profile's conversion is unchanged. The
//! geometry checks draw on the fetched grading face and skip when it is
//! absent (the reference harness's skip convention).

use base64::{engine::general_purpose::STANDARD, Engine};
use logifos::request_json;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn parse_with(source: &str, profile: Option<&str>) -> Value {
    let options = match profile {
        Some(profile) => json!({"design": {"version": 1, "profile": profile}}),
        None => json!({}),
    };
    let request = json!({
        "abi_version": 1, "schema_version": 1, "op": "parse",
        "options": options, "format": "mathml", "source": source,
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "parse failed: {reply}");
    reply["result"]["model"].clone()
}

const INTEGRAL_LIMITS: &str =
    "<math display=\"block\"><munderover><mo>&#x222b;</mo><mn>0</mn><mi>1</mi></munderover><mi>x</mi></math>";
const INTEGRAL_SCRIPTS: &str =
    "<math display=\"block\"><msubsup><mo>&#x222b;</mo><mn>0</mn><mi>1</mi></msubsup><mi>x</mi></math>";
const SUM_LIMITS: &str =
    "<math display=\"block\"><munderover><mo>&#x2211;</mo><mn>0</mn><mi>1</mi></munderover><mi>x</mi></math>";
const SUM_SCRIPTS: &str =
    "<math display=\"block\"><msubsup><mo>&#x2211;</mo><mn>0</mn><mi>1</mi></msubsup><mi>x</mi></math>";

fn sign(class: &str) -> Value {
    json!({"class": class, "fields": {"value": null}})
}

#[test]
fn an_underover_integral_decodes_to_limits_only_under_the_mathjax_profile() {
    // The default profile keeps the conversion's Int node (scripts on decode).
    let default = parse_with(INTEGRAL_LIMITS, None);
    assert_eq!(
        default["fields"]["value"][0]["class"],
        json!("Math::Function::Int")
    );

    let mathjax = parse_with(INTEGRAL_LIMITS, Some("mathjax"));
    let node = &mathjax["fields"]["value"][0];
    assert_eq!(node["class"], json!("Math::Function::Underover"));
    assert_eq!(node["fields"]["parameter_one"], sign("Math::Symbols::Int"));
    assert_eq!(
        node["fields"]["parameter_two"]["fields"]["value"],
        json!("0")
    );
    assert_eq!(
        node["fields"]["parameter_three"]["fields"]["value"],
        json!("1")
    );
    // The integrand follows the limits as its own sibling.
    assert_eq!(
        mathjax["fields"]["value"][1]["class"],
        json!("Math::Symbols::Symbol")
    );
}

#[test]
fn a_script_form_integral_keeps_its_scripts_under_the_mathjax_profile() {
    let mathjax = parse_with(INTEGRAL_SCRIPTS, Some("mathjax"));
    let node = &mathjax["fields"]["value"][0];
    assert_eq!(node["class"], json!("Math::Function::PowerBase"));
    assert_eq!(node["fields"]["parameter_one"], sign("Math::Symbols::Int"));
    assert_eq!(
        node["fields"]["parameter_two"]["fields"]["value"],
        json!("0")
    );
    assert_eq!(
        node["fields"]["parameter_three"]["fields"]["value"],
        json!("1")
    );
    // The default profile keeps the Int node the decode already spells as
    // scripts.
    assert_eq!(
        parse_with(INTEGRAL_SCRIPTS, None)["fields"]["value"][0]["class"],
        json!("Math::Function::Int")
    );
}

#[test]
fn a_script_form_sum_decodes_to_scripts_under_the_mathjax_profile() {
    // The conversion gives an munderover and an msubsup sum the same Sum
    // node, which the default decode lays out as limits.
    assert_eq!(
        parse_with(SUM_LIMITS, None)["fields"]["value"][0]["class"],
        json!("Math::Function::Sum")
    );
    assert_eq!(
        parse_with(SUM_SCRIPTS, None)["fields"]["value"][0]["class"],
        json!("Math::Function::Sum")
    );
    let scripts = parse_with(SUM_SCRIPTS, Some("mathjax"));
    assert_eq!(
        scripts["fields"]["value"][0]["class"],
        json!("Math::Function::PowerBase")
    );
    assert_eq!(
        scripts["fields"]["value"][0]["fields"]["parameter_one"],
        sign("Math::Symbols::Sum")
    );
    let limits = parse_with(SUM_LIMITS, Some("mathjax"));
    assert_eq!(
        limits["fields"]["value"][0]["class"],
        json!("Math::Function::Underover")
    );
}

#[test]
fn a_munder_integral_decodes_to_an_underset() {
    let source = "<math><munder><mo>&#x222b;</mo><mn>0</mn></munder><mi>x</mi></math>";
    let mathjax = parse_with(source, Some("mathjax"));
    let node = &mathjax["fields"]["value"][0];
    assert_eq!(node["class"], json!("Math::Function::Underset"));
    assert_eq!(
        node["fields"]["parameter_one"]["fields"]["value"],
        json!("0")
    );
    assert_eq!(node["fields"]["parameter_two"], sign("Math::Symbols::Int"));
}

#[test]
fn a_mover_integral_decodes_to_an_overset() {
    let source = "<math><mover><mo>&#x222e;</mo><mi>b</mi></mover><mi>x</mi></math>";
    let mathjax = parse_with(source, Some("mathjax"));
    let node = &mathjax["fields"]["value"][0];
    assert_eq!(node["class"], json!("Math::Function::Overset"));
    assert_eq!(
        node["fields"]["parameter_one"]["fields"]["value"],
        json!("b")
    );
    assert_eq!(node["fields"]["parameter_two"], sign("Math::Symbols::Oint"));
}

#[test]
fn an_absorbed_body_keeps_its_place_in_the_row() {
    // In an mrow the conversion absorbs the following sibling into the
    // collapsed operator's parameter_three (here the '='); the rewrite
    // restores the flat row: construct, '=', construct.
    let source = "<math display=\"block\"><mrow><munderover><mo>&#x2211;</mo><mi>x</mi><mn>0</mn></munderover><mo>=</mo><munderover><mo>&#x2211;</mo><mi>y</mi><mn>1</mn></munderover></mrow></math>";
    let mathjax = parse_with(source, Some("mathjax"));
    let row = &mathjax["fields"]["value"][0];
    assert_eq!(row["class"], json!("Math::Formula"));
    let children = row["fields"]["value"].as_array().expect("row children");
    assert_eq!(children.len(), 3, "{row}");
    assert_eq!(children[0]["class"], json!("Math::Function::Underover"));
    assert_eq!(children[1]["class"], json!("Math::Symbols::Equal"));
    assert_eq!(children[2]["class"], json!("Math::Function::Underover"));
}

#[test]
fn an_authored_movablelimits_reaches_the_model_as_a_base_hint() {
    let source = "<math><munderover><mo movablelimits=\"false\">&#x2211;</mo><mn>0</mn><mi>1</mi></munderover></math>";
    let mathjax = parse_with(source, Some("mathjax"));
    let base = &mathjax["fields"]["value"][0]["fields"]["parameter_one"];
    assert_eq!(base["class"], json!("Math::Formula::Styled"));
    assert_eq!(base["fields"]["hints"], json!({"movablelimits": false}));
    assert_eq!(base["fields"]["value"][0], sign("Math::Symbols::Sum"));
}

fn stix() -> Option<(Vec<u8>, String)> {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../corpus/fonts/stix-two-math/STIXTwoMath-Regular.ttf"
    ))
    .ok()?;
    let digest = format!("{:x}", Sha256::digest(&bytes));
    Some((bytes, digest))
}

fn render(source: &str) -> Option<String> {
    let (bytes, digest) = stix()?;
    let options = json!({
        "font_size_px": 18,
        "fonts": [{
            "id": "stix",
            "face_index": 0,
            "sha256": digest,
            "bytes_base64": STANDARD.encode(&bytes),
        }],
        "fallback_order": ["stix"],
        "design": {"version": 1, "profile": "mathjax"},
    });
    let rendered =
        logifos::api::render_mathml(source, Some(&options)).expect("render under mathjax");
    Some(rendered.svg)
}

fn view_box(svg: &str) -> [f64; 4] {
    let at = svg.find("viewBox=\"").expect("viewBox present") + 9;
    let rest = &svg[at..];
    let end = rest.find('"').expect("viewBox closed");
    rest[..end]
        .split(' ')
        .map(|n| n.parse().expect("viewBox number"))
        .collect::<Vec<_>>()
        .try_into()
        .expect("four viewBox numbers")
}

#[test]
fn the_mathjax_profile_renders_integral_limits_under_the_sign() {
    let (Some(limits), Some(scripts)) = (render(INTEGRAL_LIMITS), render(INTEGRAL_SCRIPTS)) else {
        println!("skipping: the grading font is not fetched");
        return;
    };
    let limits = view_box(&limits);
    let scripts = view_box(&scripts);
    assert!(
        limits[3] > scripts[3] * 1.2,
        "limits rise and drop further than scripts: {} vs {}",
        limits[3],
        scripts[3]
    );
    assert!(
        limits[2] < scripts[2],
        "limits sit under the sign, scripts beside it: {} vs {}",
        limits[2],
        scripts[2]
    );
}

#[test]
fn the_mathjax_profile_renders_script_form_sums_beside_the_sign() {
    let (Some(limits), Some(scripts)) = (render(SUM_LIMITS), render(SUM_SCRIPTS)) else {
        println!("skipping: the grading font is not fetched");
        return;
    };
    let limits = view_box(&limits);
    let scripts = view_box(&scripts);
    assert!(
        limits[3] > scripts[3] * 1.2,
        "the munderover sum keeps its limits: {} vs {}",
        limits[3],
        scripts[3]
    );
    assert!(
        scripts[2] > limits[2],
        "the msubsup sum puts the scripts beside the sign: {} vs {}",
        scripts[2],
        limits[2]
    );
}

#[test]
fn an_authored_movablelimits_false_keeps_an_inline_sums_limits() {
    let (Some(movable), Some(fixed)) = (
        render("<math><munderover><mo>&#x2211;</mo><mn>0</mn><mi>1</mi></munderover><mi>x</mi></math>"),
        render("<math><munderover><mo movablelimits=\"false\">&#x2211;</mo><mn>0</mn><mi>1</mi></munderover><mi>x</mi></math>"),
    ) else {
        println!("skipping: the grading font is not fetched");
        return;
    };
    let movable = view_box(&movable);
    let fixed = view_box(&fixed);
    assert!(
        fixed[3] > movable[3] * 1.2,
        "movablelimits=false keeps the under/over limits inline: {} vs {}",
        fixed[3],
        movable[3]
    );
    assert!(
        movable[2] > fixed[2],
        "the dictionary movablelimits sum puts its scripts beside the sign: {} vs {}",
        movable[2],
        fixed[2]
    );
}
