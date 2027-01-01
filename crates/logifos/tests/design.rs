//! The design block on the wire (#188): named MATH-constant overrides, the
//! operator-spacing scale, and the emission's canvas and alternative text,
//! refused with typed paths when a name or value is not accepted.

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
            ('\u{1d465}', 1),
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

fn render(source: &str, design: Value) -> Value {
    render_wire(parse_model(source), design)
}

fn render_wire(formula: Value, design: Value) -> Value {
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
    if !design.is_null() {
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

fn rendered_svg(source: &str, design: Value) -> String {
    let reply = render(source, design);
    assert_eq!(reply["ok"], true, "render failed: {reply}");
    reply["result"]["svg"]
        .as_str()
        .expect("svg string")
        .to_owned()
}

fn error_of(reply: &Value) -> (String, String) {
    assert_eq!(reply["ok"], false, "expected refusal: {reply}");
    (
        reply["error"]["code"].as_str().unwrap().to_owned(),
        reply["error"]["path"].as_str().unwrap().to_owned(),
    )
}

/// The viewBox extents as four numbers.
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

const FRACTION: &str = "<math><mfrac><mi>x</mi><mn>1</mn></mfrac></math>";
const SUM: &str = "<math><mi>x</mi><mo>+</mo><mn>1</mn></math>";

/// The full block: padding expands the viewport symmetrically, the background
/// paints, and the alternative text carries the MathML spelling.
#[test]
fn the_design_block_renders_canvas_and_alt_text() {
    let base = view_box(&rendered_svg(FRACTION, Value::Null));
    let svg = rendered_svg(
        FRACTION,
        json!({
            "version": 1,
            "canvas": {"padding_px": 4, "background": "#FFFFFF"},
            "alt_text": "mathml",
        }),
    );
    let padded = view_box(&svg);
    assert_eq!(padded[0], base[0] - 4.0, "left padding: {svg}");
    assert_eq!(padded[1], base[1] - 4.0, "top padding: {svg}");
    assert_eq!(
        padded[2],
        base[2] + 8.0,
        "width grows by both paddings: {svg}"
    );
    assert_eq!(
        padded[3],
        base[3] + 8.0,
        "height grows by both paddings: {svg}"
    );
    assert!(svg.contains("fill=\"#ffffff\""), "background: {svg}");
    let start = svg.find("<desc>").expect("desc present");
    let end = svg.find("</desc>").expect("desc closed");
    let desc = &svg[start + 6..end];
    assert!(
        desc.contains("&lt;mfrac"),
        "alt text carries MathML: {desc}"
    );
}

/// A constant override changes the render and leaves determinism intact.
#[test]
fn a_constant_override_changes_the_render_deterministically() {
    let without = rendered_svg(FRACTION, Value::Null);
    let plain = rendered_svg(FRACTION, json!({"version": 1}));
    assert_eq!(without, plain, "an empty design renders as no design");
    let design = json!({"version": 1, "math_constants": {"fraction_rule_thickness": 0.5}});
    let first = rendered_svg(FRACTION, design.clone());
    assert_ne!(first, plain, "the override must change the bytes");
    // Plurimath's model carries displaystyle true for <math>, so the
    // fraction lays out in display style: the rule box is 14.4 wide.
    assert!(
        first.contains("width=\"14.4\" height=\"12\""),
        "the rule is now half an em tall: {first}"
    );
    let second = rendered_svg(FRACTION, design);
    assert_eq!(first, second, "the same request renders identical bytes");
}

/// The spacing scale widens the operator's spacing and accepts the boundaries.
#[test]
fn the_spacing_scale_applies_on_the_wire() {
    let plain = rendered_svg(SUM, json!({"version": 1}));
    let scaled = rendered_svg(SUM, json!({"version": 1, "spacing": {"scale": 3.0}}));
    assert_ne!(plain, scaled, "the scale must change the bytes");
    assert!(
        view_box(&scaled)[2] > view_box(&plain)[2],
        "more spacing means a wider viewport: {scaled}"
    );
    rendered_svg(SUM, json!({"version": 1, "spacing": {"scale": 100.0}}));
}

/// The ISO 80000 spacing profile thins the binary operator's spaces on the
/// wire; a profile name outside the vocabulary refuses at its path.
#[test]
fn the_iso_80000_spacing_profile_applies_on_the_wire() {
    let plain = rendered_svg(SUM, json!({"version": 1}));
    let iso = rendered_svg(
        SUM,
        json!({"version": 1, "spacing": {"profile": "iso-80000"}}),
    );
    assert_ne!(plain, iso, "the profile must change the bytes");
    assert!(
        view_box(&iso)[2] < view_box(&plain)[2],
        "thin binary spacing is narrower: {iso}"
    );
    assert_eq!(
        error_of(&render(
            SUM,
            json!({"version": 1, "spacing": {"profile": "iso-90000"}})
        )),
        (
            "INVALID_REQUEST".into(),
            "/options/design/spacing/profile".into()
        )
    );
    assert_eq!(
        error_of(&render(
            SUM,
            json!({"version": 1, "spacing": {"profile": 1}})
        )),
        (
            "INVALID_REQUEST".into(),
            "/options/design/spacing/profile".into()
        )
    );
}

/// The mathjax profile applies on the wire (the fraction gains MathJax's
/// padding); a profile name outside the vocabulary refuses at its path.
#[test]
fn the_mathjax_profile_applies_on_the_wire() {
    let plain = rendered_svg(FRACTION, json!({"version": 1}));
    let mathjax = rendered_svg(FRACTION, json!({"version": 1, "profile": "mathjax"}));
    assert_ne!(plain, mathjax, "the profile must change the bytes");
    assert!(
        view_box(&mathjax)[2] > view_box(&plain)[2],
        "the MathJax fraction padding widens it: {mathjax}"
    );
    // The profile shares identical glyph outlines under <defs> (rs#285).
    assert!(mathjax.contains("<defs><path id=\"g0\""), "{mathjax}");
    assert!(mathjax.contains("<use href=\"#g0\""), "{mathjax}");
    assert!(!plain.contains("<defs>"), "{plain}");
    for bad in [
        json!({"version": 1, "profile": "tex"}),
        json!({"version": 1, "profile": 1}),
    ] {
        assert_eq!(
            error_of(&render(FRACTION, bad)),
            ("INVALID_REQUEST".into(), "/options/design/profile".into())
        );
    }
}

/// Under the mathjax profile the parse boundary writes the source's MathML
/// display convention into the model root (rs#304): a plain and a
/// display="inline" document parse inline, so `api::render_mathml` (and the
/// CLI) lay them out like MathJax without the caller imitating the harness.
#[test]
fn the_mathjax_profile_parse_applies_the_sources_display_convention() {
    fn root_displaystyle(source: &str, options: Value) -> Option<bool> {
        let request = json!({
            "abi_version": 1, "schema_version": 1, "op": "parse",
            "options": options, "format": "mathml", "source": source,
        });
        let reply = request_json(request.to_string().as_bytes());
        assert_eq!(reply["ok"], true, "parse failed: {reply}");
        reply["result"]["model"]["fields"]["displaystyle"].as_bool()
    }
    let profile = json!({"design": {"version": 1, "profile": "mathjax"}});
    for source in [
        "<math><msup><mi>x</mi><mn>2</mn></msup></math>",
        "<math display=\"inline\"><msup><mi>x</mi><mn>2</mn></msup></math>",
    ] {
        assert_eq!(
            root_displaystyle(source, profile.clone()),
            Some(false),
            "{source}"
        );
        // Without the profile the conversion's displaystyle default stays.
        assert_eq!(root_displaystyle(source, json!({})), Some(true), "{source}");
    }
    for source in [
        "<math display=\"block\"><msup><mi>x</mi><mn>2</mn></msup></math>",
        "<math displaystyle=\"true\"><msup><mi>x</mi><mn>2</mn></msup></math>",
        "<math><mstyle displaystyle=\"true\"><msup><mi>x</mi><mn>2</mn></msup></mstyle></math>",
    ] {
        assert_eq!(
            root_displaystyle(source, profile.clone()),
            Some(true),
            "{source}"
        );
    }

    // The same normalization reaches the typed render_mathml entry.
    let font = font();
    let options = json!({
        "fonts": [{"id": "main", "sha256": format!("{:x}", Sha256::digest(&font)),
                   "bytes_base64": STANDARD.encode(&font), "face_index": 0}],
        "fallback_order": ["main"],
        "design": {"version": 1, "profile": "mathjax"},
    });
    let inline = logifos::api::render_mathml(
        "<math><msup><mi>x</mi><mn>2</mn></msup></math>",
        Some(&options),
    )
    .expect("inline render");
    let shown = logifos::api::render_mathml(
        "<math displaystyle=\"true\"><msup><mi>x</mi><mn>2</mn></msup></math>",
        Some(&options),
    )
    .expect("display render");
    assert_ne!(
        inline.svg, shown.svg,
        "the display convention reaches the layout"
    );
}

/// Under the mathjax profile the source's display convention reaches every
/// nested row (rs#346): the conversion marks each `Math::Formula` row with
/// the inherited `displaystyle: true` default, and a nested row's hint would
/// otherwise override the root's inline style. An authored nested `mstyle
/// displaystyle` stands for its content.
#[test]
fn the_mathjax_profile_parse_applies_the_display_convention_to_nested_rows() {
    let profile = json!({"design": {"version": 1, "profile": "mathjax"}});
    let parse = |source: &str, options: Value| -> Value {
        let request = json!({
            "abi_version": 1, "schema_version": 1, "op": "parse",
            "options": options, "format": "mathml", "source": source,
        });
        let reply = request_json(request.to_string().as_bytes());
        assert_eq!(reply["ok"], true, "parse failed: {reply}");
        reply["result"]["model"].clone()
    };
    let row = |model: &Value| model["fields"]["value"][0]["fields"]["displaystyle"].clone();

    // A nested row inherits the root's inline convention.
    let inline_row = "<math><mrow><mi>x</mi><mo>+</mo><mn>2</mn></mrow></math>";
    let model = parse(inline_row, profile.clone());
    assert_eq!(model["fields"]["displaystyle"], json!(false), "{model}");
    assert_eq!(row(&model), json!(false), "{model}");
    // Without the profile the conversion's displaystyle default stays.
    assert_eq!(row(&parse(inline_row, json!({}))), json!(true));

    // A block root keeps the rows in display style.
    let block_row = "<math display=\"block\"><mrow><mi>x</mi><mo>+</mo><mn>2</mn></mrow></math>";
    assert_eq!(row(&parse(block_row, profile.clone())), json!(true));

    // An authored nested mstyle displaystyle stands for its content: false
    // stays inline, true stays display, whichever the root says.
    let nested_mstyle = |display: &str, root: &str| {
        format!(
            "<math{root}><mrow><mi>x</mi><mstyle displaystyle=\"{display}\">\
             <mfrac><mn>1</mn><mn>2</mn></mfrac></mstyle></mrow></math>"
        )
    };
    for (display, expected) in [("false", false), ("true", true)] {
        for root in ["", " display=\"block\""] {
            let model = parse(&nested_mstyle(display, root), profile.clone());
            let mstyle = model["fields"]["value"][0]["fields"]["value"]
                .as_array()
                .expect("row children")
                .iter()
                .find(|child| child["class"] == "Math::Formula::Mstyle")
                .unwrap_or_else(|| panic!("no mstyle node: {model}"));
            assert_eq!(
                mstyle["fields"]["displaystyle"],
                json!(expected),
                "{display} under {root:?}: {model}"
            );
        }
    }
}

/// A nested mstyle's authored displaystyle reaches the layout (the wire
/// decode overlays the display hint): a text-style fraction beside a
/// display-style one is not the same box.
#[test]
fn a_nested_mstyle_displaystyle_reaches_the_layout() {
    let frac = "<mfrac><mn>1</mn><mn>2</mn></mfrac>";
    let with = |display: &str| {
        rendered_svg(
            &format!(
                "<math><mrow>{frac}<mstyle displaystyle=\"{display}\">{frac}</mstyle></mrow></math>"
            ),
            json!({"version": 1}),
        )
    };
    let inline = with("false");
    let display = with("true");
    assert_ne!(
        inline, display,
        "the mstyle displaystyle must reach the layout"
    );
    assert!(
        view_box(&inline)[2] < view_box(&display)[2],
        "the text-style fraction is the narrower box: {} vs {}",
        view_box(&inline)[2],
        view_box(&display)[2]
    );
}

/// Unknown names, bad values and unknown keys refuse with their paths.
#[test]
fn bad_names_and_values_refuse_with_paths() {
    let mut design = json!({"version": 1, "math_constants": {}});
    design["math_constants"]["not_a_constant"] = json!(1.0);
    assert_eq!(
        error_of(&render(FRACTION, design)),
        (
            "INVALID_REQUEST".into(),
            "/options/design/math_constants/not_a_constant".into()
        )
    );
    let mut big = json!({"version": 1, "math_constants": {}});
    big["math_constants"]["axis_height"] = json!(99.0);
    assert_eq!(
        error_of(&render(FRACTION, big)),
        (
            "INVALID_REQUEST".into(),
            "/options/design/math_constants/axis_height".into()
        )
    );
    assert_eq!(
        error_of(&render(
            FRACTION,
            json!({"version": 1, "canvas": {"padding_px": -1.0}})
        )),
        (
            "INVALID_REQUEST".into(),
            "/options/design/canvas/padding_px".into()
        )
    );
    assert_eq!(
        error_of(&render(
            FRACTION,
            json!({"version": 1, "canvas": {"background": "red"}})
        )),
        (
            "INVALID_REQUEST".into(),
            "/options/design/canvas/background".into()
        )
    );
    assert_eq!(
        error_of(&render(FRACTION, json!({"version": 1, "alt_text": "tex"}))),
        ("INVALID_REQUEST".into(), "/options/design/alt_text".into())
    );
    assert_eq!(
        error_of(&render(FRACTION, json!({"version": 1, "unknown_key": 1}))),
        ("UNKNOWN_OPTION".into(), "/options/design".into())
    );
    assert_eq!(
        error_of(&render(FRACTION, json!({"version": 2}))),
        ("INVALID_REQUEST".into(), "/options/design/version".into())
    );
    assert_eq!(
        error_of(&render(FRACTION, json!({}))),
        ("INVALID_REQUEST".into(), "/options/design/version".into())
    );
}

/// The design block validates for every operation, not only render.
#[test]
fn the_design_block_validates_before_any_operation() {
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "negotiate",
        "options": {"design": {"version": 1, "spacing": {"scale": 0.0}}},
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(
        error_of(&reply),
        (
            "INVALID_REQUEST".into(),
            "/options/design/spacing/scale".into()
        )
    );
}

/// The structures block carries the big-operator limit placement; unknown
/// structures keys and non-boolean values refuse with their paths.
#[test]
fn the_structures_block_carries_the_big_operator_placement() {
    let mut design = json!({"version": 1, "structures": {"big_operator": {"inline_limits": true}}});
    let reply = render(SUM, design.clone());
    assert_eq!(reply["ok"], true, "structures render failed: {reply}");
    design["structures"]["radical"] = json!({});
    assert_eq!(
        error_of(&render(SUM, design)),
        ("UNKNOWN_OPTION".into(), "/options/design/structures".into())
    );
    assert_eq!(
        error_of(&render(
            SUM,
            json!({"version": 1, "structures": {"big_operator": {"inline_limits": "yes"}}})
        )),
        (
            "INVALID_REQUEST".into(),
            "/options/design/structures/big_operator/inline_limits".into()
        )
    );
}

/// The fraction block carries the bar and alignment defaults; a bad
/// alignment spelling or a non-boolean bar refuses with its path.
#[test]
fn the_fraction_block_carries_the_defaults() {
    let design = json!({
        "version": 1,
        "structures": {"fraction": {"bar": false, "denominator_alignment": "left"}}
    });
    let reply = render(FRACTION, design);
    assert_eq!(reply["ok"], true, "fraction design failed: {reply}");
    let barless = reply["result"]["svg"].as_str().expect("svg");
    assert!(!barless.contains("<rect"), "the rule is gone: {barless}");
    assert_eq!(
        error_of(&render(
            FRACTION,
            json!({"version": 1, "structures": {"fraction": {"denominator_alignment": "middle"}}})
        )),
        (
            "INVALID_REQUEST".into(),
            "/options/design/structures/fraction/denominator_alignment".into()
        )
    );
    assert_eq!(
        error_of(&render(
            FRACTION,
            json!({"version": 1, "structures": {"fraction": {"bar": "no"}}})
        )),
        (
            "INVALID_REQUEST".into(),
            "/options/design/structures/fraction/bar".into()
        )
    );
}

/// The scripts block carries the italic-kerning and alignment toggles; a
/// non-boolean value refuses with its path.
#[test]
fn the_scripts_block_carries_the_toggles() {
    let design = json!({
        "version": 1,
        "structures": {"scripts": {"italic_kerning": false, "align_outward": true}}
    });
    let reply = render(SUM, design);
    assert_eq!(reply["ok"], true, "scripts design failed: {reply}");
    assert_eq!(
        error_of(&render(
            SUM,
            json!({"version": 1, "structures": {"scripts": {"align_outward": 1}}})
        )),
        (
            "INVALID_REQUEST".into(),
            "/options/design/structures/scripts/align_outward".into()
        )
    );
}

/// The typography block's alias lands on the canonical constant, conflicts
/// with it when both are named, and the reserved fields refuse typed; the
/// script-size percentages ride the wire.
#[test]
fn the_typography_block_aliases_and_reserves() {
    let alias = json!({"version": 1, "typography": {"axis_height_em": 8.0}});
    let canonical = json!({"version": 1, "math_constants": {"axis_height": 8.0}});
    let alias_svg = rendered_svg(SUM, alias);
    let canonical_svg = rendered_svg(SUM, canonical);
    assert_eq!(alias_svg, canonical_svg, "the alias renders identically");
    assert_eq!(
        error_of(&render(
            SUM,
            json!({"version": 1, "math_constants": {"axis_height": 0.3},
                   "typography": {"axis_height_em": 0.28}})
        )),
        (
            "INVALID_REQUEST".into(),
            "/options/design/typography/axis_height_em".into()
        )
    );
    assert_eq!(
        error_of(&render(
            SUM,
            json!({"version": 1, "typography": {"capital_height_em": 0.66}})
        )),
        (
            "NOT_IMPLEMENTED".into(),
            "/options/design/typography/capital_height_em".into()
        )
    );
    let percents =
        json!({"version": 1, "script_scale_percent": 20, "script_script_scale_percent": 10});
    assert_eq!(render(SUM, percents)["ok"], true, "the percents render");
}

/// The latex alternative-text spelling writes the formula's canonical LaTeX
/// into the desc; an unknown syntax still refuses.
#[test]
fn alt_text_latex_carries_the_latex_spelling() {
    let svg = rendered_svg(FRACTION, json!({"version": 1, "alt_text": "latex"}));
    let start = svg.find("<desc>").expect("desc present");
    let end = svg.find("</desc>").expect("desc closed");
    let desc = &svg[start + 6..end];
    assert!(desc.contains("frac"), "alt text carries LaTeX: {desc}");
    assert_eq!(
        error_of(&render(FRACTION, json!({"version": 1, "alt_text": "tex"}))),
        ("INVALID_REQUEST".into(), "/options/design/alt_text".into())
    );
}

/// Speech (rs#236): the narration is derived from the typed model, lands in
/// the desc, and the root is an accessible image with the same label.
#[test]
fn alt_text_speech_narrates_the_formula_and_marks_the_svg_accessible() {
    let svg = rendered_svg(FRACTION, json!({"version": 1, "alt_text": "speech"}));
    let start = svg.find("<desc>").expect("desc present");
    let end = svg.find("</desc>").expect("desc closed");
    let desc = &svg[start + 6..end];
    assert_eq!(desc, "x over 1", "speech narration: {desc}");
    let root = &svg[..svg.find('>').expect("root closed")];
    assert!(root.contains("role=\"img\""), "accessible root: {root}");
    assert!(
        root.contains("aria-label=\"x over 1\""),
        "accessible label: {root}"
    );
}

#[test]
fn alt_text_speech_reads_structures_and_scripts() {
    let root = rendered_svg(
        "<math><msqrt><mi>x</mi><mo>+</mo><mn>1</mn></msqrt></math>",
        json!({"version": 1, "alt_text": "speech"}),
    );
    assert!(
        root.contains("<desc>the square root of x plus 1</desc>"),
        "root narration: {root}"
    );
    let power = rendered_svg(
        "<math><msup><mi>x</mi><mn>2</mn></msup></math>",
        json!({"version": 1, "alt_text": "speech"}),
    );
    assert!(
        power.contains("<desc>x squared</desc>"),
        "power narration: {power}"
    );
    let sum = rendered_svg(SUM, json!({"version": 1, "alt_text": "speech"}));
    assert!(
        sum.contains("<desc>x plus 1</desc>"),
        "row narration: {sum}"
    );
}

/// SSML (rs#265): the same narration inside `<speak>`, a break after the
/// operator word and a mark per node, in the desc; the accessible name is
/// the plain narration (rs#280), so a screen reader hears words, not markup.
#[test]
fn alt_text_speech_ssml_wraps_the_narration_with_breaks_and_marks() {
    let svg = rendered_svg(SUM, json!({"version": 1, "alt_text": "speech-ssml"}));
    let start = svg.find("<desc>").expect("desc present");
    let end = svg.find("</desc>").expect("desc closed");
    let ssml = svg[start + 6..end]
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    assert!(
        ssml.starts_with(
            "<speak xmlns=\"http://www.w3.org/2001/10/synthesis\" version=\"1.1\" xml:lang=\"en\"><mark name=\"n\"/>"
        ),
        "the desc carries the SSML: {ssml}"
    );
    assert!(ssml.ends_with("</speak>"), "closed document: {ssml}");
    assert!(
        ssml.contains("<mark name=\"n/1\"/>plus<break time=\"250ms\"/> "),
        "a break after the operator word: {ssml}"
    );
    assert!(
        ssml.contains("<mark name=\"n/0\"/><say-as interpret-as=\"character\">x</say-as>"),
        "a single-letter identifier carries the character hint: {ssml}"
    );
    let mut words = String::new();
    let mut inside_tag = false;
    for character in ssml.chars() {
        match character {
            '<' => inside_tag = true,
            '>' => inside_tag = false,
            _ if !inside_tag => words.push(character),
            _ => {}
        }
    }
    assert_eq!(words, "x plus 1", "the words are the plain narration");
    let root = &svg[..svg.find('>').expect("root closed")];
    assert!(root.contains("role=\"img\""), "accessible root: {root}");
    assert!(
        root.contains("aria-label=\"x plus 1\""),
        "the accessible name is the plain narration: {root}"
    );
    assert!(
        !root.contains("&lt;speak") && !root.contains("speak"),
        "the label carries no SSML markup: {root}"
    );
    assert_eq!(
        error_of(&render(FRACTION, json!({"version": 1, "alt_text": "ssml"}))),
        ("INVALID_REQUEST".into(), "/options/design/alt_text".into())
    );
}

/// With alternative text the root is role="img" with an escaped aria-label;
/// without it the emission carries neither attribute.
#[test]
fn alt_text_marks_the_root_accessible_and_leaves_the_default_untouched() {
    let plain = rendered_svg(FRACTION, Value::Null);
    assert!(!plain.contains("aria-label"), "no label: {plain}");
    assert!(!plain.contains("role="), "no role: {plain}");
    let mathml = rendered_svg(FRACTION, json!({"version": 1, "alt_text": "mathml"}));
    assert!(
        mathml.contains(" role=\"img\" aria-label=\"&lt;math"),
        "mathml label is escaped: {mathml}"
    );
    assert!(
        mathml.contains("&lt;mfrac"),
        "mathml markup inside the label: {mathml}"
    );
    let latex = rendered_svg(FRACTION, json!({"version": 1, "alt_text": "latex"}));
    let root = &latex[..latex.find('>').expect("root closed")];
    assert!(root.contains(" role=\"img\" aria-label=\""), "{root}");
}

/// A font variant over a displaystyle row and a token's authored rspace
/// ride the nested dedicated carriers: the alternative-text writer emits
/// them instead of refusing the formula.
#[test]
fn alt_text_writes_the_nested_style_carriers() {
    let nested = json!({
        "class": "Math::Function::FontStyle::Normal",
        "fields": {
            "parameter_one": {
                "class": "Math::Formula",
                "fields": {
                    "value": [{"class": "Math::Symbols::Symbol", "fields": {"value": "x"}}],
                    "displaystyle": true
                }
            },
            "parameter_two": "normal"
        }
    });
    let reply = render_wire(nested, json!({"version": 1, "alt_text": "mathml"}));
    assert_eq!(
        reply["ok"], true,
        "variant over displaystyle alt text: {reply}"
    );
    let svg = reply["result"]["svg"].as_str().expect("svg string");
    assert!(svg.contains("<desc>"), "alt text present: {svg}");

    let spaced = json!({
        "class": "Math::Symbols::Symbol",
        "fields": {"value": "x", "options": {"rspace": "0em"}}
    });
    let reply = render_wire(spaced, json!({"version": 1, "alt_text": "mathml"}));
    assert_eq!(reply["ok"], true, "rspace alt text: {reply}");
    let svg = reply["result"]["svg"].as_str().expect("svg string");
    let start = svg.find("<desc>").expect("desc present");
    let end = svg.find("</desc>").expect("desc closed");
    let desc = &svg[start + 6..end];
    assert!(
        desc.contains("rspace=&quot;0em&quot;"),
        "rspace alt text: {desc}"
    );
}

/// The bracket block carries the extent and axis placement; bad values
/// refuse with their paths.
#[test]
fn the_bracket_block_carries_the_extent_modes() {
    let design = json!({
        "version": 1,
        "structures": {"bracket": {"extent": "symmetric", "center_on_axis": true}}
    });
    let reply = render(SUM, design);
    assert_eq!(reply["ok"], true, "bracket design failed: {reply}");
    assert_eq!(
        error_of(&render(
            SUM,
            json!({"version": 1, "structures": {"bracket": {"extent": "axis"}}})
        )),
        (
            "INVALID_REQUEST".into(),
            "/options/design/structures/bracket/extent".into()
        )
    );
}

/// The matrix block carries the table defaults; bad values refuse with
/// their paths.
#[test]
fn the_matrix_block_carries_the_defaults() {
    let design = json!({
        "version": 1,
        "structures": {"matrix": {"equal_row_heights": true, "cell_alignment": "left",
                                   "row_gap_em": 0.1, "gap_outside_rows": true}}
    });
    let reply = render(SUM, design);
    assert_eq!(reply["ok"], true, "matrix design failed: {reply}");
    assert_eq!(
        error_of(&render(
            SUM,
            json!({"version": 1, "structures": {"matrix": {"cell_alignment": "middle"}}})
        )),
        (
            "INVALID_REQUEST".into(),
            "/options/design/structures/matrix/cell_alignment".into()
        )
    );
    assert_eq!(
        error_of(&render(
            SUM,
            json!({"version": 1, "structures": {"matrix": {"column_gap_em": 9.0}}})
        )),
        (
            "INVALID_REQUEST".into(),
            "/options/design/structures/matrix".into()
        )
    );
}

/// The stack and group blocks carry the tight placement and the nudge; the
/// reserved adjustment scale and bad values refuse typed.
#[test]
fn the_stack_and_group_blocks_carry_their_fields() {
    let design = json!({
        "version": 1,
        "structures": {"stack": {"tight_layout": true}, "group": {"nudge_x_em": 0.1}}
    });
    let reply = render(SUM, design);
    assert_eq!(reply["ok"], true, "stack/group design failed: {reply}");
    assert_eq!(
        error_of(&render(
            SUM,
            json!({"version": 1, "structures": {"group": {"adjustment_scale": 1.5}}})
        )),
        (
            "NOT_IMPLEMENTED".into(),
            "/options/design/structures/group/adjustment_scale".into()
        )
    );
}

/// The growth default rides the wire beside the limit placement.
#[test]
fn the_big_operator_grow_rides_the_wire() {
    let design = json!({
        "version": 1,
        "structures": {"big_operator": {"inline_limits": true, "grow": false}}
    });
    let reply = render(SUM, design);
    assert_eq!(reply["ok"], true, "grow design failed: {reply}");
    assert_eq!(
        error_of(&render(
            SUM,
            json!({"version": 1, "structures": {"big_operator": {"grow": "no"}}})
        )),
        (
            "INVALID_REQUEST".into(),
            "/options/design/structures/big_operator/grow".into()
        )
    );
}

/// The styled hint carrier's presentation values (logifos#314): under the
/// mathjax profile `mathsize` resolves in MathJax's length grammar, a hidden
/// subtree keeps its space with no painted output, and `mathcolor` paints
/// the glyphs.
#[test]
fn the_mathjax_profile_resolves_the_style_hints() {
    let wire = |hints: Value| {
        let styled = json!({"class": "Math::Formula::Styled", "fields": {
            "hints": hints,
            "value": [{"class": "Math::Symbols::Symbol", "fields": {"value": "x"}}]
        }});
        json!({
            "class": "Math::Formula",
            "fields": {"displaystyle": true, "value": [styled]}
        })
    };
    let profile = json!({"version": 1, "profile": "mathjax"});
    let mathjax = |hints: Value| {
        let reply = render_wire(wire(hints), profile.clone());
        assert_eq!(reply["ok"], true, "render failed: {reply}");
        reply["result"]["svg"].as_str().unwrap().to_owned()
    };
    let viewbox_width = |svg: &str| -> f64 {
        let start = svg.find("viewBox=\"").unwrap() + "viewBox=\"".len();
        let end = svg[start..].find('"').unwrap() + start;
        svg[start..end]
            .split_whitespace()
            .nth(2)
            .unwrap()
            .parse()
            .unwrap()
    };
    let base = mathjax(json!({"mathsize": "1em"}));
    let scaled = mathjax(json!({"mathsize": "1.44em"}));
    let ratio = viewbox_width(&scaled) / viewbox_width(&base);
    assert!((ratio - 1.44).abs() < 1e-3, "ratio {ratio}");
    // 24pt is 2.4 em in MathJax's length grammar (its point is 0.1 em).
    let point = mathjax(json!({"mathsize": "24pt"}));
    let ratio = viewbox_width(&point) / viewbox_width(&base);
    assert!((ratio - 2.4).abs() < 1e-3, "ratio {ratio}");
    // The named `big` is 2 em.
    let big = mathjax(json!({"mathsize": "big"}));
    let ratio = viewbox_width(&big) / viewbox_width(&base);
    assert!((ratio - 2.0).abs() < 1e-3, "ratio {ratio}");
    // A hidden subtree keeps its width and paints nothing.
    let hidden = mathjax(json!({"visibility": "hidden"}));
    assert_eq!(viewbox_width(&hidden), viewbox_width(&base), "{hidden}");
    assert!(!hidden.contains("<path"), "{hidden}");
    // A coloured glyph carries the colour.
    let colored = mathjax(json!({"mathcolor": "red"}));
    assert!(colored.contains("fill=\"#ff0000\""), "{colored}");
}

/// Under the mathjax profile the parse boundary writes the source's
/// `mtable` attributes the conversion drops into the table's options
/// (rs#358): the inherited vocabulary reaches the layout, the per-cell
/// alignment rides the cell, and the conversion's columnline separator
/// cells are removed now that the layout draws the rule.
#[test]
fn the_mathjax_profile_parse_applies_the_tables_attributes() {
    let profile = json!({"design": {"version": 1, "profile": "mathjax"}});
    let parse = |source: &str, options: Value| -> Value {
        let request = json!({
            "abi_version": 1, "schema_version": 1, "op": "parse",
            "options": options, "format": "mathml", "source": source,
        });
        let reply = request_json(request.to_string().as_bytes());
        assert_eq!(reply["ok"], true, "parse failed: {reply}");
        reply["result"]["model"].clone()
    };
    let source = "<math rowspacing=\"3em\"><mtable columnspacing=\"2em\" columnalign=\"left\" rowlines=\"solid\"><mtr><mtd>x</mtd><mtd columnalign=\"right\">1</mtd></mtr></mtable></math>";
    let model = parse(source, profile.clone());
    let table = &model["fields"]["value"][0];
    let options = &table["fields"]["options"];
    assert_eq!(options["rowspacing"], json!("3em"));
    assert_eq!(options["columnspacing"], json!("2em"));
    assert_eq!(options["columnalign"], json!("left"));
    assert_eq!(options["rowlines"], json!("solid"));
    let cells = table["fields"]["value"][0]["fields"]["parameter_one"]
        .as_array()
        .unwrap();
    assert!(cells[0]["fields"]["parameter_two"].is_null());
    assert_eq!(
        cells[1]["fields"]["parameter_two"],
        json!({"columnalign": "right"})
    );

    // Without the profile the conversion's own options stand (rowlines is
    // the mtable's own; the inherited rowspacing and the cell alignment
    // never cross).
    let plain = parse(source, json!({}));
    let options = &plain["fields"]["value"][0]["fields"]["options"];
    assert!(options.get("rowspacing").is_none());
    assert!(options.get("columnalign").is_none());
    assert_eq!(options["rowlines"], json!("solid"));

    // The hints reach the layout: MathJax's rowspacing 3em makes the table
    // taller than the default 1ex.
    let height = |svg: &str| -> f64 {
        let start = svg.find("viewBox=\"").unwrap() + "viewBox=\"".len();
        let end = svg[start..].find('"').unwrap() + start;
        svg[start..end]
            .split_whitespace()
            .nth(3)
            .unwrap()
            .parse()
            .unwrap()
    };
    let font = font();
    let options = json!({
        "fonts": [{"id": "main", "sha256": format!("{:x}", Sha256::digest(&font)),
                   "bytes_base64": STANDARD.encode(&font), "face_index": 0}],
        "fallback_order": ["main"],
        "design": {"version": 1, "profile": "mathjax"},
    });
    let spaced = logifos::api::render_mathml(
        "<math><mtable rowspacing=\"3em\"><mtr><mtd>x</mtd></mtr><mtr><mtd>1</mtd></mtr></mtable></math>",
        Some(&options),
    )
    .expect("spaced render")
    .svg;
    let default = logifos::api::render_mathml(
        "<math><mtable><mtr><mtd>x</mtd></mtr><mtr><mtd>1</mtd></mtr></mtable></math>",
        Some(&options),
    )
    .expect("default render")
    .svg;
    assert!(
        height(&spaced) > height(&default),
        "{} vs {}",
        height(&spaced),
        height(&default)
    );
}
