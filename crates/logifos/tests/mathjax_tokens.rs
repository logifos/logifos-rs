//! The `mathjax` profile's token identity, variant and spacing rules at the
//! wire (rs#359): `<mo>` tokens are operators spaced by the dictionary
//! (upright, with explicit lspace/rspace), `<mi>` tokens stay identifiers
//! (their single-character italic default, with MathJax's Greek symbol
//! slots), `<mn>` tokens are upright with the hyphen-to-minus remap, and the
//! `<ms>` default quotes are the curly ones. The geometry checks draw on the
//! fetched grading face and skip when it is absent.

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

fn first_token(model: &Value) -> &Value {
    &model["fields"]["value"][0]
}

#[test]
fn a_plain_mo_token_takes_the_operator_marker_and_its_spacing() {
    let model = parse_with("<math><mo>a</mo></math>", Some("mathjax"));
    let token = first_token(&model);
    assert_eq!(token["class"], json!("Math::Symbols::Symbol"));
    assert_eq!(token["fields"]["value"], json!("a"));
    assert_eq!(token["fields"]["options"], json!({"operator": true}));

    let spaced = parse_with(
        "<math><mo lspace=\"1em\" rspace=\"thinmathspace\">XXX</mo></math>",
        Some("mathjax"),
    );
    let token = first_token(&spaced);
    assert_eq!(token["class"], json!("Math::Symbols::Symbol"));
    assert_eq!(token["fields"]["value"], json!("XXX"));
    assert_eq!(
        token["fields"]["options"],
        json!({
            "operator": true,
            "lspace": "1em",
            "rspace": "0.16666666666666666em",
        })
    );

    // The default profile keeps the conversion's plain symbol.
    let default = parse_with("<math><mo>a</mo></math>", None);
    assert_eq!(
        first_token(&default)["class"],
        json!("Math::Symbols::Symbol")
    );
    assert!(first_token(&default)["fields"].get("options").is_none());
}

#[test]
fn an_mi_token_given_a_symbol_class_becomes_a_plain_symbol() {
    let model = parse_with("<math><mi>∂</mi></math>", Some("mathjax"));
    let token = first_token(&model);
    assert_eq!(token["class"], json!("Math::Symbols::Symbol"));
    assert_eq!(token["fields"]["value"], json!("&#x2202;"));
    assert!(token["fields"].get("options").is_none());

    // `<mi>∫</mi>` and `<mo>∫</mo>` share the conversion's bare Int node;
    // the source tag splits them: the mi becomes an identifier Symbol with
    // the explicit symbol marker (the wire decode would otherwise promote a
    // large-operator spelling to an operator token), the mo an
    // operator-marked Symbol.
    let mi = parse_with("<math><mi>∫</mi></math>", Some("mathjax"));
    assert_eq!(first_token(&mi)["class"], json!("Math::Symbols::Symbol"));
    assert_eq!(
        first_token(&mi)["fields"]["options"],
        json!({"symbol": true})
    );
    let mo = parse_with("<math><mo>∫</mo></math>", Some("mathjax"));
    assert_eq!(first_token(&mo)["class"], json!("Math::Symbols::Symbol"));
    assert_eq!(
        first_token(&mo)["fields"]["options"],
        json!({"operator": true})
    );
}

#[test]
fn an_mn_token_is_upright_and_takes_mathjaxs_hyphen_remap() {
    let model = parse_with("<math><mn>-1</mn></math>", Some("mathjax"));
    let token = first_token(&model);
    assert_eq!(token["class"], json!("Math::Number"));
    assert_eq!(token["fields"]["value"], json!("&#x2212;1"));

    let model = parse_with("<math><mn>b</mn></math>", Some("mathjax"));
    let token = first_token(&model);
    assert_eq!(token["class"], json!("Math::Formula::Styled"));
    assert_eq!(token["fields"]["hints"], json!({"mathvariant": "normal"}));
    assert_eq!(token["fields"]["value"][0]["class"], json!("Math::Number"));
    assert_eq!(token["fields"]["value"][0]["fields"]["value"], json!("b"));

    // A digit takes neither change.
    let model = parse_with("<math><mn>1</mn></math>", Some("mathjax"));
    assert_eq!(first_token(&model)["class"], json!("Math::Number"));
    assert_eq!(first_token(&model)["fields"]["value"], json!("1"));
}

#[test]
fn a_folded_fence_keeps_its_synthetic_delimiters() {
    // Plurimath folds `<mo>(</mo><mi>x</mi><mo>)</mo>` into a Fenced node;
    // the pass leaves the synthetic delimiter classes alone, so the decode
    // still accepts the fence (authored spacing on the delimiter itself is
    // not carried by the folded form).
    let source = "<math><mrow><mo lspace=\"thinmathspace\">(</mo><mi>x</mi><mo rspace=\"thinmathspace\">)</mo></mrow></math>";
    let model = parse_with(source, Some("mathjax"));
    let fenced = first_token(&model);
    assert_eq!(fenced["class"], json!("Math::Function::Fenced"));
    assert_eq!(
        fenced["fields"]["parameter_one"]["class"],
        json!("Math::Symbols::Paren::Lround")
    );
    if let Some(svg) = render(source) {
        assert!(svg.starts_with("<svg"));
    }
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

/// Renders `source` and compares the viewBox extent with MathJax's canon
/// (units / 1000 em at 18 px/em).
fn assert_geometry(cases: &[(&str, f64, f64)]) {
    for (source, width_px, height_px) in cases {
        let Some(svg) = render(source) else {
            println!("skipping: the grading font is not fetched");
            return;
        };
        let box_ = view_box(&svg);
        assert!(
            (box_[2] - width_px).abs() < 0.002,
            "{source}: width {} vs MathJax {width_px}",
            box_[2]
        );
        assert!(
            (box_[3] - height_px).abs() < 0.002,
            "{source}: height {} vs MathJax {height_px}",
            box_[3]
        );
    }
}

const EM: f64 = 0.018; // 18 px/em: MathJax 1000 units to CSS pixels

fn units(value: f64) -> f64 {
    value * EM
}

#[test]
fn single_character_mo_tokens_render_upright_with_dictionary_spacing() {
    assert_geometry(&[
        // `<mo>Δ</mo>` is MathJax's upright Delta (667 units), not the
        // italic U+1D6E5 (633 units).
        ("<math><mo>Δ</mo></math>", units(667.0), units(662.0)),
        // `<mo>a</mo>` upright Rel: 480 units, box 485 / 7.
        ("<math><mo>a</mo></math>", units(480.0), units(492.0)),
        // `a there exists b`: the word operator is Rel (thick on both
        // sides); MathJax width 6396.6 units, box 706 / 12.
        (
            "<math><mrow><mi>a</mi><mo>there exists</mo><mi>b</mi></mrow></math>",
            units(6396.6),
            units(718.0),
        ),
    ]);
}

#[test]
fn explicit_lspace_rspace_and_the_empty_mo_survive_the_conversion() {
    assert_geometry(&[
        // `x <mo lspace="1em" rspace="2em">XXX</mo> y`: the authored spaces
        // replace the TeX spacing (MathJax width 6061 units).
        (
            "<math><mrow><mi>x</mi><mo lspace=\"1em\" rspace=\"2em\">XXX</mo><mi>y</mi></mrow></math>",
            units(6061.0),
            units(877.0),
        ),
        // `f <mo lspace="0em" rspace="0em"></mo> (x)`: the empty operator
        // breaks the class chain, so the fenced row takes no Inner thin
        // space (MathJax width 1850 units).
        (
            "<math><mrow><mi>f</mi><mo lspace=\"0em\" rspace=\"0em\"></mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mrow></math>",
            units(1850.0),
            units(941.0),
        ),
    ]);
}

#[test]
fn variant_script_quotes_prime_and_minus_rules_match_mathjax() {
    assert_geometry(&[
        // `<mi>∂</mi>` takes MathJax's italic partial-differential slot
        // U+1D715 (495 units wide, box 711 / 14).
        ("<math><mi>∂</mi></math>", units(495.0), units(725.0)),
        // `<mn>-1</mn>` draws the minus sign (720 units) upright: 1215
        // units wide, box 639 / 40.
        ("<math><mn>-1</mn></math>", units(1215.0), units(679.0)),
        // `<mn>b</mn>` is upright: b 522 units, box 706 / 10.
        ("<math><mn>b</mn></math>", units(522.0), units(716.0)),
        // `<ms>string</ms>` uses the curly default quotes: 3304 units.
        ("<math><ms>string</ms></math>", units(3304.0), units(945.0)),
        // `f '' x`: the two quotes draw as primes (296 units each): width
        // 1728 units.
        (
            "<math><mrow><mi>f</mi><mo>''</mo><mi>x</mi></mrow></math>",
            units(1728.0),
            units(936.0),
        ),
        // `x − y`: the minus declares MathJax's 0.558 / 0.04 em box, so
        // the row's viewBox height is 778 units.
        (
            "<math><mrow><mi>x</mi><mo>−</mo><mi>y</mi></mrow></math>",
            units(2233.4),
            units(778.0),
        ),
        // `a + ' c`: the pseudo-script prime takes no spacing: 2207.2
        // units.
        (
            "<math><mrow><mi>a</mi><mo>+</mo><mo>'</mo><mi>c</mi></mrow></math>",
            units(2207.2),
            units(743.0),
        ),
    ]);
}

#[test]
fn operator_forms_and_the_mod_function_order_match_mathjax() {
    assert_geometry(&[
        // `<mo>|</mo>` in a row is the dictionary's infix Ord (no fence
        // stretch, no space): 555 + 267 + 518 = 1340 units.
        (
            "<math><mrow><mi>a</mi><mo>|</mo><mi>b</mi></mrow></math>",
            units(1340.0),
            units(926.0),
        ),
        // `<mo>∫</mo>` is the operator token: thin space each side
        // (MathJax width 2086.3 units), centred on the axis (953 units tall).
        (
            "<math><mrow><mi>x</mi><mo>∫</mo><mi>y</mi></mrow></math>",
            units(2086.3),
            units(953.0),
        ),
        // `a mod b`: the conversion's `Math::Function::Mod` keeps the
        // source order (left operand, operator word, right operand);
        // MathJax width 3311.3 units.
        (
            "<math><mrow><mi>a</mi><mo>mod</mo><mi>b</mi></mrow></math>",
            units(3311.3),
            units(718.0),
        ),
        // `x → y`: the bare arrow token is MathJax's Rel operator, not an
        // accent over an empty base; MathJax width 2572.6 units.
        (
            "<math><mrow><mi>x</mi><mo>→</mo><mi>y</mi></mrow></math>",
            units(2572.6),
            units(702.0),
        ),
        // `sin <mo lspace="0em" rspace="0em"></mo> x`: the empty operator
        // breaks the autoOP chain: no thin space (1815 units).
        (
            "<math><mrow><mi>sin</mi><mo lspace=\"0em\" rspace=\"0em\"></mo><mi>x</mi></mrow></math>",
            units(1815.0),
            units(684.0),
        ),
    ]);
}

#[test]
fn long_mo_spellings_render_as_symbol_text_without_the_budget_gate() {
    // rs#408: the layout's operator gate refuses a spelling over 16 bytes
    // without whitespace with RESOURCE_LIMIT. The source pass leaves such
    // an `<mo>` as the conversion's plain Symbol, so it renders as symbol
    // text as it did before the token pass (0.1.23's viewBox; the `|` fence
    // is centred on the axis under the mathjax profile).
    let double_bar = "<math><mo stretchy=\"true\">&DoubleVerticalBar;</mo></math>";
    let model = parse_with(double_bar, Some("mathjax"));
    let token = first_token(&model);
    assert_eq!(token["class"], json!("Math::Symbols::Symbol"));
    assert!(token["fields"].get("options").is_none());

    let overflow = "<math> <mo style=\"overflow: auto\">|</mo> <mo style=\"overflow: auto\">RenderMathMLOperator</mo> </math>";
    let model = parse_with(overflow, Some("mathjax"));
    let token = &model["fields"]["value"][1];
    assert_eq!(token["class"], json!("Math::Symbols::Symbol"));
    assert_eq!(token["fields"]["value"], json!("RenderMathMLOperator"));
    assert!(token["fields"].get("options").is_none());

    // The model assertions above hold without the grading face; the
    // geometry checks draw on it and skip when it is not fetched.
    let Some(svg) = render(double_bar) else {
        println!("skipping: the grading font is not fetched");
        return;
    };
    let box_ = view_box(&svg);
    assert!((box_[2] - 159.75).abs() < 0.002, "width {}", box_[2]);
    assert!((box_[3] - 15.084).abs() < 0.002, "height {}", box_[3]);

    let svg = render(overflow).expect("the overflow-crash row renders");
    let box_ = view_box(&svg);
    assert!((box_[2] - 196.272).abs() < 0.002, "width {}", box_[2]);
    assert!((box_[3] - 16.794).abs() < 0.002, "height {}", box_[3]);
}
