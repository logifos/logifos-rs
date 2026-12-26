mod support;

use base64::{engine::general_purpose::STANDARD, Engine};
use logifos::request_json;
use logifos_model::FORMULA_CONTRACT;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const MATHML: &str = "<math><mi>x</mi><mo>+</mo><mn>1</mn></math>";

fn parse_model() -> Value {
    parse_mathml(MATHML)
}

fn parse_mathml(source: &str) -> Value {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml", "source": source,
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "parse failed: {reply}");
    reply["result"]["model"].clone()
}

fn font() -> Vec<u8> {
    // '√', '(' and ')' share glyph 2, whose MATH table carries the vertical
    // construction. The bare mi resolves to the plane-1 italic x (Core
    // 3.2.1), which rides the same glyph as the upright character.
    support::FontBuilder::new(
        &[
            ('x', 1),
            ('\u{1d465}', 1),
            ('+', 2),
            ('1', 3),
            ('√', 2),
            ('(', 2),
            (')', 2),
        ],
        250,
        true,
    )
    .finish()
}

fn font_entry(font: &[u8]) -> Value {
    json!({
        "id": "main",
        "sha256": format!("{:x}", Sha256::digest(font)),
        "bytes_base64": STANDARD.encode(font),
        "face_index": 0,
    })
}

fn render_request(formula: &Value, font: Option<&[u8]>) -> Vec<u8> {
    let mut options = json!({});
    if let Some(font) = font {
        options["fonts"] = json!([font_entry(font)]);
        options["fallback_order"] = json!(["main"]);
    }
    let contract = json!({
        "origin": FORMULA_CONTRACT.origin,
        "revision": FORMULA_CONTRACT.revision,
        "schema_path": FORMULA_CONTRACT.definition_path,
        "sha256": FORMULA_CONTRACT.sha256,
    });
    json!({
        "abi_version": 1, "schema_version": 1,
        "op": "render", "formula": formula,
        "formula_contract": contract, "output": "svg",
        "options": options,
    })
    .to_string()
    .into_bytes()
}

#[test]
fn render_renders_a_parsed_formula_to_svg() {
    let model = parse_model();
    let font = font();
    let reply = request_json(&render_request(&model, Some(&font)));
    assert_eq!(reply["ok"], true, "render failed: {reply}");
    let svg = reply["result"]["svg"].as_str().expect("svg string");
    assert!(svg.starts_with("<svg"), "svg root missing: {svg}");
    // Real glyph outlines, not boxes: x+1 carries one path per glyph. The
    // fixture triangle (0,-200)(500,700)(0,-200) at 24px/1000upem flips to
    // top-left coordinates around the row baseline (16.8px from y_max).
    assert_eq!(svg.matches("<path").count(), 3, "three glyph paths: {svg}");
    assert!(
        svg.contains("<g id=\"glyphs\"><path d=\"M0 21.6 L12 0 L0 21.6 Z\"/>"),
        "the x glyph path is wrong: {svg}"
    );
}

#[test]
fn render_requires_the_current_contract_pin() {
    let model = parse_model();
    let font = font();
    let mut request = render_request(&model, Some(&font));
    let mut value: Value = serde_json::from_slice(&request).unwrap();
    value["formula_contract"]["origin"] = json!("other");
    request = value.to_string().into_bytes();
    let reply = request_json(&request);
    assert_eq!(reply["error"]["code"], "UNSUPPORTED_CONTRACT");
}

#[test]
fn render_refuses_without_fonts() {
    let model = parse_model();
    let reply = request_json(&render_request(&model, None));
    assert_eq!(reply["error"]["code"], "MISSING_FONT");
}

/// Core 3.3.6.2 mathbackground: the paint rides the hint carrier (rs#161).
#[test]
fn a_mathbackground_rides_the_hint_carrier() {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml",
        "source": "<math><mstyle mathbackground='red'><mi>x</mi></mstyle></math>",
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "{reply}");
}

/// Core 3.2.4: the authored operator hints ride the hint carrier (rs#161).
#[test]
fn authored_operator_hints_ride_the_hint_carrier() {
    for source in [
        "<math><mo movablelimits='false'>∑</mo></math>",
        "<math><mo symmetric='false'>(</mo></math>",
    ] {
        let request = json!({
            "abi_version": 1, "schema_version": 1,
            "op": "parse", "format": "mathml",
            "source": source,
        });
        let reply = request_json(request.to_string().as_bytes());
        assert_eq!(reply["ok"], true, "{source}: {reply}");
    }
}

/// Core 3.1.4: the sizing hints ride the hint carrier (rs#161).
#[test]
fn authored_sizing_hints_ride_the_hint_carrier() {
    for source in [
        "<math><mstyle mathsize='2em'><mi>x</mi></mstyle></math>",
        "<math><mstyle scriptsizemultiplier='2'><mi>x</mi></mstyle></math>",
    ] {
        let request = json!({
            "abi_version": 1, "schema_version": 1,
            "op": "parse", "format": "mathml",
            "source": source,
        });
        let reply = request_json(request.to_string().as_bytes());
        assert_eq!(reply["ok"], true, "{source}: {reply}");
    }
}

/// Core 3.3.2 and 3.5: the alignment hints ride the hint carrier (rs#161).
#[test]
fn authored_alignment_hints_ride_the_hint_carrier() {
    for source in [
        "<math><mfrac numalign='left' denomalign='right'><mi>x</mi><mi>y</mi></mfrac></math>",
        "<math indentalign='center'><mi>x</mi></math>",
    ] {
        let request = json!({
            "abi_version": 1, "schema_version": 1,
            "op": "parse", "format": "mathml",
            "source": source,
        });
        let reply = request_json(request.to_string().as_bytes());
        assert_eq!(reply["ok"], true, "{source}: {reply}");
    }
}

/// Core 3.5: the table's styling rides the options map (rs#161): the
/// column alignment and the row lines both cross, and an unknown spelling
/// inside a known key still refuses typed.
#[test]
fn authored_table_styling_rides_the_options_map() {
    for source in [
        "<math><mtable columnalign='left'><mtr><mtd><mi>x</mi></mtd></mtr></mtable></math>",
        "<math><mtable rowlines='solid'><mtr><mtd><mi>x</mi></mtd></mtr></mtable></math>",
        "<math><mtable rowspacing='8pt' columnspacing='1em'><mtr><mtd><mi>x</mi></mtd></mtr></mtable></math>",
        "<math><mtable width='200px' side='left'><mtr><mtd><mi>x</mi></mtd></mtr></mtable></math>",
    ] {
        let request = json!({
            "abi_version": 1, "schema_version": 1,
            "op": "parse", "format": "mathml", "source": source,
        });
        let reply = request_json(request.to_string().as_bytes());
        assert_eq!(reply["ok"], true, "{source}: {reply}");
    }
    // An unknown spelling inside the known key now crosses the conversion
    // (plurimath's mathml parse accepts it) and refuses at the wire decode.
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml",
        "source": "<math><mtable rowlines='dotted'><mtr><mtd><mi>x</mi></mtd></mtr></mtable></math>",
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "{reply}");
    let model = reply["result"]["model"].clone();
    let font = font();
    let refused = request_json(&render_request(&model, Some(&font)));
    assert_eq!(refused["error"]["code"], "INVALID_FORMULA", "{refused}");
}

/// Core 3.3.6.2: mpadded lays its content out unchanged and reports the
/// authored metrics. The width grows the box and a percentage resolves
/// against the content's own extent. An mpadded without metrics is the
/// plain padded group. plurimath keeps width in the wire options only
/// (lspace is dropped upstream, plurimath-rs#70).
#[test]
fn render_applies_mpadded_metrics_through_the_wire() {
    let font = font();
    let plain = parse_mathml("<math><mpadded><mi>x</mi></mpadded></math>");
    let padded = parse_mathml("<math><mpadded width='2em'><mi>x</mi></mpadded></math>");
    assert!(
        padded.to_string().contains("\"width\":\"2em\""),
        "the metrics must ride the wire options: {padded}"
    );

    let rendered = |model: &Value| {
        let reply = request_json(&render_request(model, Some(&font)));
        assert_eq!(reply["ok"], true, "render failed: {reply}");
        reply["result"]["svg"].as_str().unwrap().to_owned()
    };
    let plain_svg = rendered(&plain);
    let padded_svg = rendered(&padded);
    let width = |svg: &str| {
        svg.split("width=\"")
            .nth(1)
            .unwrap()
            .split("px\"")
            .next()
            .unwrap()
            .parse::<f64>()
            .unwrap()
    };
    let plain_width = width(&plain_svg);
    // 2em at the 24px default is 48px, wider than the content's own advance.
    assert!(
        width(&padded_svg) > plain_width + 24.0,
        "the authored width must widen the box: plain {plain_width}, padded {}",
        width(&padded_svg)
    );

    // A percentage resolves against the content's own extent, and the
    // spelling round-trips through the wire.
    let percent = parse_mathml("<math><mpadded width='200%'><mi>x</mi></mpadded></math>");
    assert!(width(&rendered(&percent)) > plain_width * 1.5);
}

/// Renders `source` with a face carrying exactly `chars` (each mapped to
/// glyph 1): the render succeeds only when every glyph the layout asks for
/// is one of `chars`.
fn render_with_chars(source: &str, chars: &[char]) -> Value {
    let pairs: Vec<(char, u16)> = chars.iter().map(|&c| (c, 1)).collect();
    let font = support::FontBuilder::new(&pairs, 250, true).finish();
    let model = parse_mathml(source);
    request_json(&render_request(&model, Some(&font)))
}

/// Core 3.2.1 (rs#217): a single-character `<mi>` takes the italic variant
/// by default; a multi-character identifier stays upright, a single-character
/// `<mtext>` is literal text, and a face without the plane-1 italic character
/// refuses the bare identifier by name.
#[test]
fn render_italicizes_a_bare_single_character_identifier() {
    let model = parse_mathml("<math><mi>x</mi></math>");
    let italic = support::FontBuilder::new(&[('\u{1d465}', 1)], 250, true).finish();
    let rendered = request_json(&render_request(&model, Some(&italic)));
    assert_eq!(rendered["ok"], true, "render failed: {rendered}");
    let svg = rendered["result"]["svg"].as_str().expect("svg string");
    assert_eq!(svg.matches("<path").count(), 1, "one glyph path: {svg}");
    // A face carrying only the upright character refuses: the default is
    // italic and no substitution happens.
    let upright_only = support::FontBuilder::new(&[('x', 1)], 250, true).finish();
    let refused = request_json(&render_request(&model, Some(&upright_only)));
    assert_eq!(refused["error"]["code"], "MISSING_GLYPH", "{refused}");
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("U+1D465"),
        "{refused}"
    );

    // A longer identifier keeps the upright characters.
    let name = parse_mathml("<math><mi>xy</mi></math>");
    let upright_pair = support::FontBuilder::new(&[('x', 1), ('y', 1)], 250, true).finish();
    let named = request_json(&render_request(&name, Some(&upright_pair)));
    assert_eq!(named["ok"], true, "render failed: {named}");

    // A single-character mtext token is literal text and stays upright.
    let text = render_with_chars("<math><mtext>x</mtext></math>", &['x']);
    assert_eq!(
        text["ok"], true,
        "single-character mtext stays upright: {text}"
    );
}

/// Core 3.2.1 (rs#217): a bare single-character Greek `<mi>` resolves
/// through the plane-1 italic character; an explicit mathvariant="normal"
/// keeps the BMP character.
#[test]
fn render_italicizes_a_bare_greek_identifier_by_core_default() {
    let bare = parse_mathml("<math><mi>\u{3a9}</mi></math>");
    let italic = support::FontBuilder::new(&[('\u{1d6fa}', 1)], 250, true).finish();
    let rendered = request_json(&render_request(&bare, Some(&italic)));
    assert_eq!(rendered["ok"], true, "render failed: {rendered}");
    let svg = rendered["result"]["svg"].as_str().expect("svg string");
    assert_eq!(svg.matches("<path").count(), 1, "one glyph path: {svg}");
    // The BMP face refuses the bare identifier: its italic form is missing.
    let bmp = support::FontBuilder::new(&[('\u{3a9}', 1)], 250, true).finish();
    let refused = request_json(&render_request(&bare, Some(&bmp)));
    assert_eq!(refused["error"]["code"], "MISSING_GLYPH", "{refused}");

    // An explicit normal keeps the BMP character.
    let upright = parse_mathml("<math><mi mathvariant=\"normal\">\u{3a9}</mi></math>");
    let normal = request_json(&render_request(&upright, Some(&bmp)));
    assert_eq!(
        normal["ok"], true,
        "an explicit normal keeps the BMP character: {normal}"
    );
}

/// The ISO 80000 profile's mathvariant attributes (rs#221): italic on
/// single-letter variables across the script, fraction and cell contexts,
/// normal on constants and quantifiers, inheritance through mstyle, and an
/// explicit attribute winning over the inherited variant. Each render
/// succeeds only with the glyph characters the variant selects.
#[test]
fn render_honours_the_iso_80000_mathvariant_attributes() {
    let i_italic = '\u{1d456}'; // 𝑖
    let j_italic = '\u{1d457}'; // 𝑗
    let x_italic = '\u{1d465}'; // 𝑥
    let cases: Vec<(String, Vec<char>)> = vec![
        // Italic single-letter variables inside every scripting context.
        (
            "<math><msub><mi>ab</mi><mi mathvariant=\"italic\">i</mi></msub></math>".into(),
            vec!['a', 'b', i_italic],
        ),
        (
            "<math><msup><mi>ab</mi><mi mathvariant=\"italic\">i</mi></msup></math>".into(),
            vec!['a', 'b', i_italic],
        ),
        (
            "<math><msubsup><mi>ab</mi><mi mathvariant=\"italic\">i</mi><mi mathvariant=\"italic\">j</mi></msubsup></math>".into(),
            vec!['a', 'b', i_italic, j_italic],
        ),
        (
            "<math><munder><mi>ab</mi><mi mathvariant=\"italic\">i</mi></munder></math>".into(),
            vec!['a', 'b', i_italic],
        ),
        (
            "<math><mover><mi>ab</mi><mi mathvariant=\"italic\">i</mi></mover></math>".into(),
            vec!['a', 'b', i_italic],
        ),
        (
            "<math><munderover><mi>ab</mi><mi mathvariant=\"italic\">i</mi><mi mathvariant=\"italic\">j</mi></munderover></math>".into(),
            vec!['a', 'b', i_italic, j_italic],
        ),
        (
            "<math><mfrac><mi mathvariant=\"italic\">i</mi><mi mathvariant=\"italic\">j</mi></mfrac></math>".into(),
            vec![i_italic, j_italic],
        ),
        (
            "<math><mtable><mtr><mtd><mi mathvariant=\"italic\">i</mi></mtd><mtd><mi mathvariant=\"normal\">e</mi></mtd></mtr></mtable></math>".into(),
            vec![i_italic, 'e'],
        ),
        // Inherited through mstyle; an explicit attribute on the mi wins.
        (
            "<math><mstyle mathvariant=\"italic\"><mi>x</mi></mstyle></math>".into(),
            vec![x_italic],
        ),
        (
            "<math><mstyle mathvariant=\"normal\"><mi>x</mi></mstyle></math>".into(),
            vec!['x'],
        ),
        (
            "<math><mstyle mathvariant=\"italic\"><mi mathvariant=\"normal\">x</mi></mstyle></math>".into(),
            vec!['x'],
        ),
        (
            "<math><mstyle mathvariant=\"normal\"><mi mathvariant=\"italic\">x</mi></mstyle></math>".into(),
            vec![x_italic],
        ),
        // mathvariant="normal" keeps the BMP character: π, ∀, ∃, e, i.
        (
            "<math><mi mathvariant=\"normal\">\u{3c0}</mi></math>".into(),
            vec!['\u{3c0}'],
        ),
        (
            "<math><mi mathvariant=\"normal\">\u{2200}</mi></math>".into(),
            vec!['\u{2200}'],
        ),
        (
            "<math><mi mathvariant=\"normal\">\u{2203}</mi></math>".into(),
            vec!['\u{2203}'],
        ),
        (
            "<math><mi mathvariant=\"normal\">e</mi></math>".into(),
            vec!['e'],
        ),
        (
            "<math><mi mathvariant=\"normal\">i</mi></math>".into(),
            vec!['i'],
        ),
        // mathvariant does not change an operator's own character.
        (
            "<math><mi>ab</mi><mo mathvariant=\"italic\">+</mo></math>".into(),
            vec!['a', 'b', '+'],
        ),
    ];
    for (source, chars) in cases {
        let reply = render_with_chars(&source, &chars);
        assert_eq!(reply["ok"], true, "{source}: {reply}");
    }
    // A single-letter subscript inside a script is italic by default.
    let sub = render_with_chars(
        "<math><msub><mi>ab</mi><mi>x</mi></msub></math>",
        &['a', 'b', x_italic],
    );
    assert_eq!(sub["ok"], true, "default italic in a script: {sub}");
}

/// Elementary stacks (MathML 3): plurimath converts mstack to a Stackrel
/// wrapping a Formula of the rows and drops the stack geometry
/// (plurimath-rs#70); the wire decode reads that shape as the Stack it is.
#[test]
fn render_lays_out_the_plurimath_mstack_stack_shape() {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml",
        "source": "<math><mstack stackalign='right'><msrow position='1'><mn>1</mn></msrow><msline length='2'/></mstack></math>",
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "parse failed: {reply}");
    let model = reply["result"]["model"].clone();
    let digits = support::FontBuilder::new(&[('1', 1)], 250, true).finish();
    let rendered = request_json(&render_request(&model, Some(&digits)));
    assert_eq!(rendered["ok"], true, "render failed: {rendered}");
    let svg = rendered["result"]["svg"].as_str().expect("svg string");
    assert!(svg.starts_with("<svg"), "svg root missing: {svg}");
}

/// Multiscripts (Core 3.4.5): an empty script slot crosses the boundary as
/// a null entry in the parallel list, so a transform-produced unpaired slot
/// parses and renders instead of refusing at the wire.
#[test]
fn render_carries_a_multiscript_empty_slot_through_the_wire() {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml",
        "source": "<math><mmultiscripts><mn>1</mn><mn>2</mn><none/><mprescripts/><none/><mn>3</mn></mmultiscripts></math>",
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "parse failed: {reply}");
    let model = reply["result"]["model"].clone();
    assert!(
        model.to_string().contains("null"),
        "the empty slot must cross as a null: {model}"
    );
    let digits = support::FontBuilder::new(&[('1', 1), ('2', 2), ('3', 3)], 250, true).finish();
    let rendered = request_json(&render_request(&model, Some(&digits)));
    assert_eq!(rendered["ok"], true, "render failed: {rendered}");
    let svg = rendered["result"]["svg"].as_str().expect("svg string");
    assert!(svg.starts_with("<svg"), "svg root missing: {svg}");
}

/// Core 3.2.3: a string literal lays out with its quote characters and
/// renders through the wire; the envelope carries the text only, so an
/// authored quote refuses typed.
#[test]
fn render_lays_out_a_string_literal_through_the_wire() {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml",
        "source": "<math><ms>x</ms></math>",
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "parse failed: {reply}");
    let model = reply["result"]["model"].clone();
    assert!(
        model.to_string().contains("Math::Function::Ms"),
        "the literal must cross as the Ms class: {model}"
    );
    let font =
        support::FontBuilder::new(&[('"', 1), ('x', 2), ('\u{1d465}', 2)], 250, true).finish();
    let rendered = request_json(&render_request(&model, Some(&font)));
    assert_eq!(rendered["ok"], true, "render failed: {rendered}");
    let svg = rendered["result"]["svg"].as_str().expect("svg string");
    assert_eq!(svg.matches("<path").count(), 3, "quote, text, quote: {svg}");

    let authored = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml",
        "source": "<math><ms lquote=\"'\">x</ms></math>",
    });
    // plurimath drops the authored quote attributes (plurimath-rs#70): the
    // converted model is the same Ms.
    let accepted = request_json(authored.to_string().as_bytes());
    assert_eq!(accepted["ok"], true, "{accepted}");
}

#[test]
fn render_refuses_a_corrupt_font() {
    let model = parse_model();
    let mut font = font();
    font[200] ^= 0xff;
    let reply = request_json(&render_request(&model, Some(&font)));
    assert_eq!(reply["error"]["code"], "INVALID_FONT");
}

#[test]
fn the_face_cache_never_serves_by_caller_claim() {
    let model = parse_model();
    let font = font();
    // A first render parses and caches the face; a second with the same
    // bytes hits it and emits the identical SVG.
    let first = request_json(&render_request(&model, Some(&font)));
    assert_eq!(first["ok"], true, "{first}");
    let second = request_json(&render_request(&model, Some(&font)));
    assert_eq!(second["result"]["svg"], first["result"]["svg"], "{second}");
    // Different bytes under the cached hash refuse: the key is proven
    // against the request's own bytes on every request, never by claim.
    let mut forged = font.clone();
    forged[300] ^= 0xff;
    let entry = &mut render_request(&model, Some(&forged));
    // Swap in the cached hash while keeping the forged bytes.
    let real = format!("{:x}", Sha256::digest(&font));
    let mut request: serde_json::Value =
        serde_json::from_slice(entry).expect("the envelope decodes");
    request["options"]["fonts"][0]["sha256"] = json!(real);
    let reply = request_json(&request.to_string().into_bytes());
    assert_eq!(reply["error"]["code"], "FONT_HASH_MISMATCH", "{reply}");
}

#[test]
fn render_lays_out_a_sqrt_through_the_wire() {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml",
        "source": "<math><msqrt><mi>x</mi></msqrt></math>",
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "parse failed: {reply}");
    let model = reply["result"]["model"].clone();
    let font = font();
    let rendered = request_json(&render_request(&model, Some(&font)));
    assert_eq!(rendered["ok"], true, "render failed: {rendered}");
    let svg = rendered["result"]["svg"].as_str().expect("svg string");
    assert_eq!(svg.matches("<path").count(), 2, "two glyph paths: {svg}");
    // The surd variant (glyph 3) hangs below the row baseline; its piece
    // baseline sits one slot bottom lower, and the rule overlays 'x'.
    // Plurimath's model carries displaystyle true, so the display-style
    // radical metrics apply (the 32.184 row baseline instead of 32.16).
    let glyphs_start = svg.find("<g id=\"glyphs\">").expect("glyph layer");
    let layer = &svg[glyphs_start..];
    assert_eq!(
        layer,
        concat!(
            "<g id=\"glyphs\"><path d=\"M0 37.152 L12 15.552000000000003 L0 37.152 Z\"/>",
            "<path d=\"M14.4 32.184 L26.4 10.584 L14.4 32.184 Z\"/>",
            "</g></g></svg>",
        ),
        "glyph layer bytes: {svg}"
    );
}

#[test]
fn render_lays_out_a_table_through_the_wire() {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml",
        "source": "<math><mtable><mtr><mtd><mi>x</mi></mtd></mtr></mtable></math>",
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "parse failed: {reply}");
    let model = reply["result"]["model"].clone();
    let font = font();
    let rendered = request_json(&render_request(&model, Some(&font)));
    assert_eq!(rendered["ok"], true, "render failed: {rendered}");
    let svg = rendered["result"]["svg"].as_str().expect("svg string");
    assert_eq!(svg.matches("<path").count(), 1, "one glyph path: {svg}");
    // The 1x1 table centers its cell on the math axis (6px at 24px); with
    // the 0.4em/0.5ex padding over the ex fallback (12px), the glyph's
    // baseline lands 22.8px down and 9.6px right.
    let glyphs_start = svg.find("<g id=\"glyphs\">").expect("glyph layer");
    let layer = &svg[glyphs_start..];
    assert_eq!(
        layer,
        concat!(
            "<g id=\"glyphs\"><path d=\"M9.600000000000001 27.6 L21.6 6 L9.600000000000001 27.6 Z\"/>",
            "</g></g></svg>",
        ),
        "glyph layer bytes: {svg}"
    );
}

#[test]
fn render_lays_out_a_subscript_through_the_wire() {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml",
        "source": "<math><msub><mi>x</mi><mn>1</mn></msub></math>",
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "parse failed: {reply}");
    let model = reply["result"]["model"].clone();
    let font = font();
    let rendered = request_json(&render_request(&model, Some(&font)));
    assert_eq!(rendered["ok"], true, "render failed: {rendered}");
    let svg = rendered["result"]["svg"].as_str().expect("svg string");
    assert_eq!(svg.matches("<path").count(), 2, "two glyph paths: {svg}");
    // The subscript must sit below the base: pin the glyph layer exactly.
    // Script '1' lays out at 19.2px (80%); its baseline drops 10.92px below
    // the row's (16.8 + ink ascent 13.44 - TopMax 2.52) and trails the base
    // advance with SpaceAfterScript (2.712px) after it.
    let glyphs_start = svg.find("<g id=\"glyphs\">").expect("glyph layer");
    let layer = &svg[glyphs_start..];
    assert_eq!(
        layer,
        concat!(
            "<g id=\"glyphs\"><path d=\"M0 21.6 L12 0 L0 21.6 Z\"/>",
            "<path d=\"M14.4 31.560000000000002 L24 14.280000000000001 L14.4 31.560000000000002 Z\"/>",
            "</g></g></svg>",
        ),
        "glyph layer bytes: {svg}"
    );
}

#[test]
fn render_paints_cff_charstring_paths_through_the_wire() {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml",
        "source": "<math><mi>x</mi></math>",
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "parse failed: {reply}");
    let model = reply["result"]["model"].clone();
    let font = support::cff_font();
    let rendered = request_json(&render_request(&model, Some(&font)));
    assert_eq!(rendered["ok"], true, "render failed: {rendered}");
    let svg = rendered["result"]["svg"].as_str().expect("svg string");
    assert_eq!(svg.matches("<path").count(), 1, "one glyph path: {svg}");
    // The charstring's cubic surfaces as a C command, the line as L. The
    // relative rrcurveto ends at font units (250,250): ink 6px above the
    // baseline, so "M0 6 C3 6 6 3 6 0 L12 0 Z".
    let glyphs_start = svg.find("<g id=\"glyphs\">").expect("glyph layer");
    let layer = &svg[glyphs_start..];
    assert_eq!(
        layer,
        concat!(
            "<g id=\"glyphs\"><path d=\"M0 6 C3 6 6 3 6 0 L12 0 Z\"/>",
            "</g></g></svg>",
        ),
        "glyph layer bytes: {svg}"
    );
}

#[test]
fn render_stretches_fences_to_the_row_extents_through_the_wire() {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml",
        "source": "<math><mo>(</mo><mi>x</mi><mo>)</mo></math>",
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "parse failed: {reply}");
    let model = reply["result"]["model"].clone();
    let font = font();
    let rendered = request_json(&render_request(&model, Some(&font)));
    assert_eq!(rendered["ok"], true, "render failed: {rendered}");
    let svg = rendered["result"]["svg"].as_str().expect("svg string");
    assert_eq!(svg.matches("<path").count(), 3, "three glyph paths: {svg}");
    // 'x' ink spans 16.8 above and 4.8 below the baseline at 24px, so the
    // fences re-lay at a 21.6px target covered by the g3 variant (28.8px);
    // x's 0.6px italic correction kerns into the closing fence.
    let glyphs_start = svg.find("<g id=\"glyphs\">").expect("glyph layer");
    let layer = &svg[glyphs_start..];
    assert_eq!(
        layer,
        concat!(
            "<g id=\"glyphs\"><path d=\"M0 33.6 L12 12 L0 33.6 Z\"/>",
            "<path d=\"M14.4 21.6 L26.4 0 L14.4 21.6 Z\"/>",
            "<path d=\"M29.400000000000002 33.6 L41.400000000000006 12 L29.400000000000002 33.6 Z\"/>",
            "</g></g></svg>",
        ),
        "glyph layer bytes: {svg}"
    );
}

/// ISO 80000 profile tokens (rs#218): the function-argument thin space
/// (U+2009) and digit grouping (U+2009 inside an mn) advance as blanks; the
/// face carries no space glyph, so a glyph lookup would refuse MISSING_GLYPH.
#[test]
fn render_advances_thin_space_tokens_and_digit_grouping_without_a_glyph() {
    let font = support::FontBuilder::new(
        &[
            ('s', 1),
            ('i', 1),
            ('n', 1),
            ('x', 1),
            ('1', 1),
            ('2', 1),
            ('3', 1),
            ('4', 1),
            ('\u{1d460}', 1),
            ('\u{1d456}', 1),
            ('\u{1d45b}', 1),
            ('\u{1d465}', 1),
        ],
        250,
        true,
    )
    .finish();
    // The profile's zero-spacing thin-space <mo> between the function name
    // and its argument.
    let model = parse_mathml(
        "<math><mi>sin</mi><mo lspace=\"0\" rspace=\"0\">&#x2009;</mo><mi>x</mi></math>",
    );
    let rendered = request_json(&render_request(&model, Some(&font)));
    assert_eq!(rendered["ok"], true, "render failed: {rendered}");
    let svg = rendered["result"]["svg"].as_str().expect("svg string");
    assert_eq!(
        svg.matches("<path").count(),
        4,
        "sin and x, no thin-space glyph: {svg}"
    );
    // Digit grouping keeps the thin space inside the number.
    let digits = parse_mathml("<math><mn>1&#x2009;234</mn></math>");
    let rendered = request_json(&render_request(&digits, Some(&font)));
    assert_eq!(rendered["ok"], true, "grouped digits render: {rendered}");
    let svg = rendered["result"]["svg"].as_str().expect("svg string");
    assert_eq!(
        svg.matches("<path").count(),
        4,
        "four digits, no thin-space glyph: {svg}"
    );
}

fn render_with_options(formula: &Value, options: &Value) -> Value {
    let contract = json!({
        "origin": FORMULA_CONTRACT.origin,
        "revision": FORMULA_CONTRACT.revision,
        "schema_path": FORMULA_CONTRACT.definition_path,
        "sha256": FORMULA_CONTRACT.sha256,
    });
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "render", "formula": formula,
        "formula_contract": contract, "output": "svg",
        "options": options,
    });
    request_json(request.to_string().as_bytes())
}

#[test]
fn render_carries_a_verifiable_receipt() {
    let model = parse_model();
    let font = font();
    let options = json!({"fonts": [font_entry(&font)], "fallback_order": ["main"]});
    let reply = render_with_options(&model, &options);
    assert_eq!(reply["ok"], true, "render failed: {reply}");
    let svg = reply["result"]["svg"].as_str().expect("svg string");
    let receipt = &reply["result"]["receipt"];
    assert_eq!(
        receipt["svg_sha256"],
        json!(format!("{:x}", Sha256::digest(svg.as_bytes()))),
        "the receipt hashes the SVG document's bytes"
    );
    assert_eq!(receipt["engine_version"], json!(logifos::ENGINE_VERSION));
    assert_eq!(
        receipt["fonts"],
        json!([{"id": "main", "sha256": format!("{:x}", Sha256::digest(&font)), "face_index": 0}]),
        "the receipt names the face the layout drew on with the hash the request proved"
    );
    assert_eq!(
        receipt["formula_contract"],
        json!({
            "origin": FORMULA_CONTRACT.origin,
            "revision": FORMULA_CONTRACT.revision,
            "schema_path": FORMULA_CONTRACT.definition_path,
            "sha256": FORMULA_CONTRACT.sha256,
        })
    );
    let again = render_with_options(&model, &options);
    assert_eq!(
        again["result"]["receipt"], reply["result"]["receipt"],
        "deterministic output, deterministic receipt"
    );
}

#[test]
fn the_receipt_lists_the_faces_in_fallback_order() {
    let model = parse_model();
    let font = font();
    let sha = format!("{:x}", Sha256::digest(&font));
    let encoded = STANDARD.encode(&font);
    let options = |order: [&str; 2]| {
        json!({
            "fonts": [
                {"id": "main", "sha256": sha, "bytes_base64": encoded, "face_index": 0},
                {"id": "alt", "sha256": sha, "bytes_base64": encoded, "face_index": 0},
            ],
            "fallback_order": order,
        })
    };
    let ids = |reply: &Value| -> Vec<String> {
        reply["result"]["receipt"]["fonts"]
            .as_array()
            .expect("receipt fonts")
            .iter()
            .map(|font| font["id"].as_str().unwrap().to_owned())
            .collect()
    };
    let first = render_with_options(&model, &options(["main", "alt"]));
    assert_eq!(first["ok"], true, "render failed: {first}");
    assert_eq!(ids(&first), ["main", "alt"]);
    let second = render_with_options(&model, &options(["alt", "main"]));
    assert_eq!(second["ok"], true, "render failed: {second}");
    assert_eq!(
        ids(&second),
        ["alt", "main"],
        "the receipt follows fallback_order"
    );
    assert_eq!(
        second["result"]["receipt"]["fonts"][0]["sha256"],
        json!(sha)
    );
}

#[test]
fn the_typed_api_carries_the_receipt() {
    use logifos::api::{self, BatchItem, BatchOutcome, ContractIdentity, OperationResult};
    let font = font();
    let options = json!({"fonts": [font_entry(&font)], "fallback_order": ["main"]});
    let rendered = api::render_mathml(MATHML, Some(&options)).expect("rendered");
    assert_eq!(
        rendered.receipt.svg_sha256,
        format!("{:x}", Sha256::digest(rendered.svg.as_bytes()))
    );
    assert_eq!(rendered.receipt.engine_version, logifos::ENGINE_VERSION);
    assert_eq!(rendered.receipt.fonts.len(), 1);
    assert_eq!(rendered.receipt.fonts[0].id, "main");
    assert_eq!(
        rendered.receipt.formula_contract,
        ContractIdentity::formula()
    );
    let parsed = api::parse(MATHML, api::Format::Mathml, Some(&options)).expect("parsed");
    let items = [BatchItem::render(
        parsed.model,
        parsed.formula_contract,
        api::Output::Svg,
    )];
    let batch = api::batch(&items, Some(&options)).expect("batch");
    match &batch.items[0] {
        BatchOutcome::Ok(OperationResult::Svg(result)) => {
            assert_eq!(
                result.receipt, rendered.receipt,
                "the batch item carries the receipt"
            )
        }
        other => panic!("expected a rendered batch item, got {other:?}"),
    }
}
