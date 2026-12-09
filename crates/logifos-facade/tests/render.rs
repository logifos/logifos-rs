mod support;

use base64::{engine::general_purpose::STANDARD, Engine};
use logifos_facade::request_json;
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
    // An unknown spelling inside the known key refuses at the transform,
    // before the wire: the native stages refuse it too.
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml",
        "source": "<math><mtable rowlines='dotted'><mtr><mtd><mi>x</mi></mtd></mtr></mtable></math>",
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["error"]["code"], "TRANSFORM_FAILED", "{reply}");
}

/// Core 3.3.6.2: mpadded lays its content out unchanged and reports the
/// authored metrics. The width grows the box, the left space shifts the
/// content inside it, and a percentage resolves against the content's own
/// extent. An mpadded without metrics is the plain padded group.
#[test]
fn render_applies_mpadded_metrics_through_the_wire() {
    let font = font();
    let plain = parse_mathml("<math><mpadded><mi>x</mi></mpadded></math>");
    let padded =
        parse_mathml("<math><mpadded width='2em' lspace='1em'><mi>x</mi></mpadded></math>");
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
    // The left space shifts the content's glyph inside the box.
    let glyph_x = |svg: &str| {
        svg.split("M")
            .nth(1)
            .unwrap()
            .split(' ')
            .next()
            .unwrap()
            .parse::<f64>()
            .unwrap()
    };
    assert!(
        glyph_x(&padded_svg) > glyph_x(&plain_svg) + 12.0,
        "the left space must shift the content"
    );

    // A percentage resolves against the content's own extent, and the
    // spelling round-trips through the wire.
    let percent = parse_mathml("<math><mpadded width='200%'><mi>x</mi></mpadded></math>");
    assert!(width(&rendered(&percent)) > plain_width * 1.5);
}

/// Core 3.2.1: a single-character mi takes the italic mathvariant by
/// default, so its glyph resolves through the plane-1 italic character. A
/// face carrying only that character renders it; one carrying only the
/// upright character refuses, since the default never falls back to it.
#[test]
fn render_styles_a_bare_identifier_italic_through_the_wire() {
    let model = parse_mathml("<math><mi>x</mi></math>");
    assert!(
        model
            .to_string()
            .contains("Math::Function::FontStyle::Italic"),
        "the bare mi must cross the wire styled italic: {model}"
    );

    let italic_only = support::FontBuilder::new(&[('\u{1d465}', 1)], 250, true).finish();
    let rendered = request_json(&render_request(&model, Some(&italic_only)));
    assert_eq!(rendered["ok"], true, "render failed: {rendered}");
    let svg = rendered["result"]["svg"].as_str().expect("svg string");
    assert_eq!(svg.matches("<path").count(), 1, "one glyph path: {svg}");

    let upright_only = support::FontBuilder::new(&[('x', 1)], 250, true).finish();
    let refused = request_json(&render_request(&model, Some(&upright_only)));
    assert_eq!(refused["error"]["code"], "MISSING_GLYPH", "{refused}");

    // A longer identifier takes no default and keeps the upright characters.
    let name = parse_mathml("<math><mi>xy</mi></math>");
    let upright_pair = support::FontBuilder::new(&[('x', 1), ('y', 1)], 250, true).finish();
    let named = request_json(&render_request(&name, Some(&upright_pair)));
    assert_eq!(named["ok"], true, "render failed: {named}");
}

/// #124: the bare Greek identifier resolves through the plane-1 italic
/// Omega the grading faces carry instead of refusing for want of the BMP
/// glyph; an explicit mathvariant keeps the character it names.
#[test]
fn render_resolves_a_bare_greek_identifier_through_the_plane_one_glyph() {
    let bare = parse_mathml("<math><mi>\u{3a9}</mi></math>");
    let plane_one = support::FontBuilder::new(&[('\u{1d6fa}', 1)], 250, true).finish();
    let rendered = request_json(&render_request(&bare, Some(&plane_one)));
    assert_eq!(rendered["ok"], true, "render failed: {rendered}");
    let svg = rendered["result"]["svg"].as_str().expect("svg string");
    assert_eq!(svg.matches("<path").count(), 1, "one glyph path: {svg}");

    let bmp = support::FontBuilder::new(&[('\u{3a9}', 1)], 250, true).finish();
    let refused = request_json(&render_request(&bare, Some(&bmp)));
    assert_eq!(refused["error"]["code"], "MISSING_GLYPH", "{refused}");

    let upright = parse_mathml("<math><mi mathvariant=\"normal\">\u{3a9}</mi></math>");
    let normal = request_json(&render_request(&upright, Some(&bmp)));
    assert_eq!(
        normal["ok"], true,
        "an explicit normal keeps the BMP character: {normal}"
    );
}

/// Elementary stacks (MathML 3): the stack geometry rides the Stackrel
/// extension map, so a positioned row and a sized rule cross the boundary
/// and lay out instead of refusing.
#[test]
fn render_carries_stack_geometry_through_the_wire() {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml",
        "source": "<math><mstack stackalign='right'><msrow position='1'><mn>1</mn></msrow><msline length='2'/></mstack></math>",
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "parse failed: {reply}");
    let model = reply["result"]["model"].clone();
    assert!(
        model.to_string().contains("stackalign"),
        "the alignment must ride the extension map: {model}"
    );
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
    let font = support::FontBuilder::new(&[('"', 1), ('x', 2)], 250, true).finish();
    let rendered = request_json(&render_request(&model, Some(&font)));
    assert_eq!(rendered["ok"], true, "render failed: {rendered}");
    let svg = rendered["result"]["svg"].as_str().expect("svg string");
    assert_eq!(svg.matches("<path").count(), 3, "quote, text, quote: {svg}");

    let authored = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml",
        "source": "<math><ms lquote=\"'\">x</ms></math>",
    });
    let refused = request_json(authored.to_string().as_bytes());
    assert_eq!(refused["error"]["code"], "WIRE_FAILED", "{refused}");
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
    // The surd variant (glyph 3) hangs below the row baseline (27.36px =
    // 16.8 ink + 3.48 gap + 3.528 rule + 3.552 extra ascender); its piece
    // baseline sits one slot bottom lower, and the rule overlays 'x'.
    let glyphs_start = svg.find("<g id=\"glyphs\">").expect("glyph layer");
    let layer = &svg[glyphs_start..];
    assert_eq!(
        layer,
        concat!(
            "<g id=\"glyphs\"><path d=\"M0 37.152 L12 15.552000000000003 L0 37.152 Z\"/>",
            "<path d=\"M14.4 32.16 L26.4 10.559999999999999 L14.4 32.16 Z\"/>",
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
