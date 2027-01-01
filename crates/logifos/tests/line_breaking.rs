//! The width-aware line-breaking design and the display-overflow policies on
//! the wire (rs#286, rs#362): `design.line_breaking` and
//! `design.display_overflow` under the `mathjax` profile, their typed
//! refusals, and their effect on the emitted SVG.

#[allow(dead_code)]
mod support;

use base64::{engine::general_purpose::STANDARD, Engine};
use logifos::request_json;
use logifos_model::FORMULA_CONTRACT;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn font() -> Vec<u8> {
    let mut builder = support::FontBuilder::new(
        &[
            ('x', 1),
            ('y', 1),
            ('z', 1),
            ('\u{1d465}', 1),
            ('\u{1d466}', 1),
            ('\u{1d467}', 1),
            ('+', 1),
            ('=', 1),
        ],
        250,
        true,
    );
    support::put16(builder.tables.get_mut(b"glyf").unwrap(), 8, 700);
    builder.finish()
}

fn parse_model(source: &str, design: &Value) -> Value {
    // The wire's parse runs the mathjax profile passes under the request's
    // own design, as the runtimes pass the same options to parse and render.
    let mut options = json!({});
    if !design.is_null() {
        options["design"] = design.clone();
    }
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "parse", "format": "mathml", "source": source,
        "options": options,
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "parse failed: {reply}");
    reply["result"]["model"].clone()
}

/// A render request for the refusal checks: the model is parsed without the
/// design, so the render request's own design validation answers.
fn render(source: &str, design: Value) -> Value {
    render_request(parse_model(source, &Value::Null), design, None)
}

fn render_options(source: &str, design: Value, display: Option<&str>) -> Value {
    let model = parse_model(source, &design);
    render_request(model, design, display)
}

fn render_request(model: Value, design: Value, display: Option<&str>) -> Value {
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
    if let Some(display) = display {
        options["display"] = json!(display);
    }
    if !design.is_null() {
        options["design"] = design;
    }
    let request = json!({
        "abi_version": 1, "schema_version": 1,
        "op": "render",
        "formula_contract": contract,
        "formula": model,
        "output": "svg",
        "options": options,
    });
    request_json(request.to_string().as_bytes())
}

fn rendered_svg(source: &str, design: Value) -> String {
    rendered_svg_options(source, design, None)
}

fn rendered_svg_options(source: &str, design: Value, display: Option<&str>) -> String {
    let reply = render_options(source, design, display);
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

/// The root's `width` attribute as a number of CSS pixels.
fn root_width(svg: &str) -> f64 {
    let at = svg.find("width=\"").expect("width present") + 7;
    let rest = &svg[at..];
    let end = rest.find("px\"").expect("width in px");
    rest[..end].parse().expect("width number")
}

/// The distinct glyph baselines (`<use>` y placements under the mathjax
/// profile's shared glyph outlines), in ascending order.
fn baselines(svg: &str) -> Vec<f64> {
    let mut ys: Vec<f64> = Vec::new();
    let mut rest = svg;
    while let Some(at) = rest.find("<use ") {
        rest = &rest[at..];
        let end = rest.find("/>").expect("use element closed");
        let element = &rest[..end];
        if let Some(y_at) = element.find(" y=\"") {
            let after = &element[y_at + 4..];
            let close = after.find('"').expect("y closed");
            let y: f64 = after[..close].parse().expect("y number");
            if !ys.iter().any(|seen| (seen - y).abs() < 1e-6) {
                ys.push(y);
            }
        }
        rest = &rest[end..];
    }
    ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
    ys
}

const SUM3: &str = "<math><mi>x</mi><mo>+</mo><mi>y</mi><mo>+</mo><mi>z</mi></math>";
const SUM3_BLOCK: &str =
    "<math display=\"block\"><mi>x</mi><mo>+</mo><mi>y</mi><mo>+</mo><mi>z</mi></math>";
const MSEARCH: &str =
    "<math><mi>x</mi><mo>+</mo><mi>y</mi><mspace linebreak=\"newline\"/><mi>z</mi></math>";

fn profile() -> Value {
    json!({"version": 1, "profile": "mathjax"})
}

fn profile_design(extra: Value) -> Value {
    let mut design = profile();
    for (key, value) in extra.as_object().expect("design object") {
        design[key] = value.clone();
    }
    design
}

/// The width-aware path on the wire: a row wider than the width stacks on
/// several baselines and gets narrower; a width it fits changes nothing.
#[test]
fn line_breaking_design_breaks_the_row_on_the_wire() {
    let plain = rendered_svg(SUM3, profile());
    let plain_box = view_box(&plain);
    assert_eq!(baselines(&plain).len(), 1, "one line unbroken");
    let design = profile_design(json!({"line_breaking": {"width_px": 30}}));
    let broken = rendered_svg(SUM3, design.clone());
    let broken_box = view_box(&broken);
    let lines = baselines(&broken);
    assert_eq!(lines.len(), 3, "one baseline per line: {broken}");
    assert!(
        broken_box[2] < plain_box[2],
        "the broken stack is narrower: {} vs {}",
        broken_box[2],
        plain_box[2]
    );
    assert!(
        broken_box[3] > plain_box[3],
        "the stacked lines are taller: {} vs {}",
        broken_box[3],
        plain_box[3]
    );
    // Deterministic bytes.
    assert_eq!(broken, rendered_svg(SUM3, design));
    // A width the formula fits renders as the unbroken profile row.
    let wide = rendered_svg(
        SUM3,
        profile_design(json!({"line_breaking": {"width_px": 1000}})),
    );
    assert_eq!(wide, plain);
    // `inline: false` leaves inline math unbroken.
    let off = rendered_svg(
        SUM3,
        profile_design(json!({"line_breaking": {"width_px": 30, "inline": false}})),
    );
    assert_eq!(off, plain);
}

/// MathML `mspace linebreak` is an explicit break; with a width each
/// explicit line breaks further at its operators.
#[test]
fn mspace_linebreak_composes_with_the_width_on_the_wire() {
    let explicit = rendered_svg(MSEARCH, profile());
    assert_eq!(
        baselines(&explicit).len(),
        2,
        "the explicit mspace break splits the row: {explicit}"
    );
    let broken = rendered_svg(
        MSEARCH,
        profile_design(json!({"line_breaking": {"width_px": 15}})),
    );
    assert_eq!(
        baselines(&broken).len(),
        3,
        "x | + y | z under the width: {broken}"
    );
}

/// `display_overflow: scale` shrinks the SVG to the width; a width the
/// formula fits leaves the bytes unchanged.
#[test]
fn display_overflow_scale_fits_the_svg_to_the_width() {
    let plain = rendered_svg(SUM3, profile());
    let plain_box = view_box(&plain);
    let scaled = rendered_svg(
        SUM3,
        profile_design(json!({
            "line_breaking": {"width_px": 40},
            "display_overflow": "scale",
        })),
    );
    assert_eq!(root_width(&scaled), 40.0, "{scaled}");
    let box_ = view_box(&scaled);
    assert_eq!(box_[2], 40.0, "{scaled}");
    let expected_height = plain_box[3] * 40.0 / plain_box[2];
    assert!(
        (box_[3] - expected_height).abs() < 0.01,
        "height scales proportionally: {} vs {expected_height}",
        box_[3]
    );
    assert!(scaled.contains("transform=\"scale("), "{scaled}");
    // A width the formula fits changes nothing.
    let fits = rendered_svg(
        SUM3,
        profile_design(json!({
            "line_breaking": {"width_px": 1000},
            "display_overflow": "scale",
        })),
    );
    assert_eq!(fits, plain);
}

/// `display_overflow: truncate` clips the SVG at the width with an explicit
/// clip path; a width the formula fits leaves the bytes unchanged.
#[test]
fn display_overflow_truncate_clips_at_the_width() {
    let plain = rendered_svg(SUM3, profile());
    let plain_box = view_box(&plain);
    let clipped = rendered_svg(
        SUM3,
        profile_design(json!({
            "line_breaking": {"width_px": 40},
            "display_overflow": "truncate",
        })),
    );
    assert_eq!(root_width(&clipped), 40.0, "{clipped}");
    let box_ = view_box(&clipped);
    assert_eq!(box_[2], 40.0, "{clipped}");
    assert_eq!(box_[3], plain_box[3], "the height stays natural: {clipped}");
    assert!(
        clipped.contains("<clipPath id=\"logifos-clip\">"),
        "{clipped}"
    );
    assert!(
        clipped.contains("clip-path=\"url(#logifos-clip)\""),
        "{clipped}"
    );
    assert!(
        clipped.contains("<rect x=\"0\" y=\"0\" width=\"40\" height="),
        "the clip rectangle ends at the width: {clipped}"
    );
    let fits = rendered_svg(
        SUM3,
        profile_design(json!({
            "line_breaking": {"width_px": 1000},
            "display_overflow": "truncate",
        })),
    );
    assert_eq!(fits, plain);
}

/// `display_overflow: linebreak` breaks the row in display and inline style
/// even with the inline flag off.
#[test]
fn display_overflow_linebreak_breaks_the_row() {
    let display = Some("block");
    let plain = rendered_svg_options(SUM3_BLOCK, profile(), display);
    assert_eq!(baselines(&plain).len(), 1);
    let design = profile_design(json!({
        "line_breaking": {"width_px": 30, "inline": false},
        "display_overflow": "linebreak",
    }));
    let broken = rendered_svg_options(SUM3_BLOCK, design.clone(), display);
    assert_eq!(baselines(&broken).len(), 3, "{broken}");
    assert!(view_box(&broken)[3] > view_box(&plain)[3]);
    let inline = rendered_svg(SUM3, design);
    assert_eq!(baselines(&inline).len(), 3, "{inline}");
}

/// Every new design field refuses typed at its own path.
#[test]
fn the_line_breaking_design_refuses_typed() {
    // The break rules are MathJax's: the block needs the mathjax profile.
    assert_eq!(
        error_of(&render(
            SUM3,
            json!({"version": 1, "line_breaking": {"width_px": 30}})
        )),
        (
            "INVALID_REQUEST".into(),
            "/options/design/line_breaking".into()
        )
    );
    for (design, path) in [
        (
            json!({"version": 1, "profile": "mathjax", "line_breaking": 30}),
            "/options/design/line_breaking",
        ),
        (
            json!({"version": 1, "profile": "mathjax", "line_breaking": {}}),
            "/options/design/line_breaking/width_px",
        ),
        (
            json!({"version": 1, "profile": "mathjax", "line_breaking": {"width_px": 0}}),
            "/options/design/line_breaking/width_px",
        ),
        (
            json!({"version": 1, "profile": "mathjax", "line_breaking": {"width_px": -1}}),
            "/options/design/line_breaking/width_px",
        ),
        (
            json!({"version": 1, "profile": "mathjax", "line_breaking": {"width_px": "30"}}),
            "/options/design/line_breaking/width_px",
        ),
        (
            json!({"version": 1, "profile": "mathjax", "line_breaking": {"width_px": 100001}}),
            "/options/design/line_breaking/width_px",
        ),
        (
            json!({"version": 1, "profile": "mathjax", "line_breaking": {"width_px": 30, "inline": "yes"}}),
            "/options/design/line_breaking/inline",
        ),
        (
            json!({"version": 1, "profile": "mathjax", "display_overflow": "scale"}),
            "/options/design/display_overflow",
        ),
        (
            json!({"version": 1, "display_overflow": "scale"}),
            "/options/design/display_overflow",
        ),
        (
            json!({"version": 1, "profile": "mathjax", "line_breaking": {"width_px": 30}, "display_overflow": "clip"}),
            "/options/design/display_overflow",
        ),
        (
            json!({"version": 1, "profile": "mathjax", "display_overflow": 1}),
            "/options/design/display_overflow",
        ),
    ] {
        assert_eq!(
            error_of(&render(SUM3, design)),
            ("INVALID_REQUEST".to_owned(), path.to_owned()),
        );
    }
    assert_eq!(
        error_of(&render(
            SUM3,
            json!({"version": 1, "profile": "mathjax", "line_breaking": {"width_px": 30, "other": 1}})
        )),
        (
            "UNKNOWN_OPTION".into(),
            "/options/design/line_breaking".into()
        )
    );
}

/// The default `overflow` policy without a width is the unchanged render:
/// naming it explicitly is the same bytes as an empty design.
#[test]
fn the_default_overflow_policy_is_byte_identical() {
    let empty = rendered_svg(SUM3, json!({"version": 1}));
    let named = rendered_svg(SUM3, json!({"version": 1, "display_overflow": "overflow"}));
    assert_eq!(empty, named);
    let profile = rendered_svg(SUM3, profile());
    let profile_named = rendered_svg(
        SUM3,
        profile_design(json!({"display_overflow": "overflow"})),
    );
    assert_eq!(profile, profile_named);
}
