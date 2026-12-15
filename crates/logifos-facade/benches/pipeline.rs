//! The pipeline's stages over representative formulas, and the facade's
//! JSON boundary end to end.
//!
//! The stages, one group each: the MathML syntax (parse, transform into
//! Formula, write back), the wire (encode, decode), and the render (layout
//! with a synthetic face, SVG emit). The boundary group sends the same
//! formulas through the facade as a `parse` request and as a `render`
//! request, which adds the JSON decode and encode, the envelope checks and
//! the font identity checks to the stages above.
//!
//! Run with: cargo bench -p logifos-facade --bench pipeline
//! CI keeps a criterion baseline per commit
//! (`--save-baseline ci-<sha>`), and `docs.yml` publishes the reports.

#[allow(dead_code)]
#[path = "../tests/support/mod.rs"]
mod support;

use base64::{engine::general_purpose::STANDARD, Engine};
use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use logifos_facade::request_bytes;
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_model::Formula;
use logifos_svg::{emit, SvgOptions};
use sha2::{Digest, Sha256};
use std::hint::black_box;
use std::time::Duration;

/// The construct families the corpus grades, one formula each.
fn shapes() -> Vec<(&'static str, String)> {
    let mut table = String::from("<math><mtable frame=\"solid\">");
    for _ in 0..5 {
        table.push_str("<mtr>");
        for _ in 0..5 {
            table.push_str("<mtd><mrow><mi>a</mi><mo>+</mo><mn>1</mn></mrow></mtd>");
        }
        table.push_str("</mtr>");
    }
    table.push_str("</mtable></math>");
    vec![
        (
            "row",
            "<math><mi>x</mi><mo>+</mo><mn>1</mn></math>".to_owned(),
        ),
        (
            "fraction",
            "<math><mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mfrac><mi>c</mi><mi>d</mi></mfrac></mfrac></math>"
                .to_owned(),
        ),
        (
            "scripts",
            "<math><msubsup><mi>x</mi><mi>i</mi><mn>2</mn></msubsup></math>".to_owned(),
        ),
        (
            "radical",
            "<math><msqrt><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow></msqrt></math>".to_owned(),
        ),
        ("table", table),
        (
            "stack",
            concat!(
                "<math><mstack><mscarries crossout=\"updiagonalstrike\">",
                "<mn>1</mn><mscarry><none/></mscarry></mscarries>",
                "<mn>12</mn><msline/><mn>36</mn></mstack></math>"
            )
            .to_owned(),
        ),
    ]
}

/// A face with every character the shapes use, upright and plane-1 italic.
fn font() -> Vec<u8> {
    support::FontBuilder::new(
        &[
            ('x', 1),
            ('\u{1d465}', 1),
            ('a', 1),
            ('\u{1d44e}', 1),
            ('b', 1),
            ('\u{1d44f}', 1),
            ('c', 1),
            ('\u{1d450}', 1),
            ('d', 1),
            ('\u{1d451}', 1),
            ('i', 1),
            ('\u{1d456}', 1),
            ('+', 2),
            ('\u{221a}', 2),
            ('1', 3),
            ('2', 3),
            ('3', 3),
            ('6', 3),
        ],
        250,
        true,
    )
    .finish()
}

fn provider(bytes: &[u8]) -> FontProvider {
    let hash = format!("{:x}", Sha256::digest(bytes));
    FontProvider::new(
        &[FontResource {
            id: "bench",
            sha256: &hash,
            bytes,
            face_index: 0,
        }],
        &["bench"],
    )
    .expect("the bench font loads")
}

fn options() -> LayoutOptions {
    LayoutOptions {
        font_size_px: 18.0,
        script_level: 0,
        display: false,
    }
}

/// The plurimath conversion boundary (rs#211): the notation source converts
/// to this engine's Formula on plurimath's side. None when the conversion
/// refuses the shape (the mstack Stackrel shape, plurimath-rs#70).
fn convert(source: &str) -> Option<Formula> {
    let model = plurimath_facade::parse(source, "mathml").ok()?;
    Formula::from_wire(model.as_object()?).ok()
}

fn write_spelled(formula: &Formula) -> String {
    let wire = formula.to_wire().unwrap();
    plurimath_facade::writer::write(&wire, "mathml", &serde_json::json!({})).unwrap()
}

fn syntax(c: &mut Criterion) {
    let mut group = c.benchmark_group("syntax");
    for (name, source) in shapes() {
        group.bench_with_input(BenchmarkId::new("convert", name), &source, |b, source| {
            b.iter(|| convert(black_box(source)))
        });
        let Some(formula) = convert(&source) else {
            continue;
        };
        group.bench_with_input(BenchmarkId::new("write", name), &formula, |b, formula| {
            b.iter(|| write_spelled(black_box(formula)))
        });
    }
    group.finish();
}

fn wire(c: &mut Criterion) {
    let mut group = c.benchmark_group("wire");
    for (name, source) in shapes() {
        let Some(formula) = convert(&source) else {
            continue;
        };
        let model = formula.to_wire().unwrap();
        group.bench_with_input(BenchmarkId::new("encode", name), &formula, |b, formula| {
            b.iter(|| black_box(formula).to_wire().unwrap())
        });
        group.bench_with_input(BenchmarkId::new("decode", name), &model, |b, model| {
            b.iter(|| Formula::from_wire(black_box(model).as_object().unwrap()).unwrap())
        });
    }
    group.finish();
}

fn render(c: &mut Criterion) {
    let bytes = font();
    let mut group = c.benchmark_group("render");
    for (name, source) in shapes() {
        let Some(formula) = convert(&source) else {
            continue;
        };
        let mut fonts = provider(&bytes);
        group.bench_with_input(BenchmarkId::new("layout", name), &formula, |b, formula| {
            b.iter(|| layout(black_box(formula), &mut fonts, options()).unwrap())
        });
        let mut fonts = provider(&bytes);
        let laid = layout(&formula, &mut fonts, options()).unwrap();
        group.bench_with_input(BenchmarkId::new("emit", name), &laid.tree, |b, tree| {
            b.iter(|| emit(black_box(tree), &laid.glyphs, &SvgOptions::default()).unwrap())
        });
    }
    group.finish();
}

/// A render request of `source` carrying `font` as its only face. None when
/// the boundary refuses the shape (the mstack Stackrel shape, plurimath-rs#70).
fn render_request(source: &str, font: &[u8]) -> Option<Vec<u8>> {
    let parse_request = format!(
        "{{\"abi_version\":1,\"schema_version\":1,\"op\":\"parse\",\"format\":\"mathml\",\"source\":{}}}",
        serde_json::to_string(source).unwrap()
    );
    let parsed: serde_json::Value =
        serde_json::from_slice(&request_bytes(parse_request.as_bytes())).unwrap();
    if parsed["ok"] != true {
        return None;
    }
    let request = serde_json::json!({
        "abi_version": 1,
        "schema_version": 1,
        "op": "render",
        "output": "svg",
        "formula": parsed["result"]["model"],
        "formula_contract": parsed["result"]["formula_contract"],
        "options": {
            "fonts": [{
                "id": "bench",
                "sha256": format!("{:x}", Sha256::digest(font)),
                "bytes_base64": STANDARD.encode(font),
                "face_index": 0,
            }],
            "fallback_order": ["bench"],
        },
    });
    let request = request.to_string().into_bytes();
    let reply: serde_json::Value = serde_json::from_slice(&request_bytes(&request)).unwrap();
    if reply["ok"] != true {
        return None;
    }
    Some(request)
}

fn boundary(c: &mut Criterion) {
    let font = font();
    let mut group = c.benchmark_group("facade");
    for (name, source) in shapes() {
        let parse_request = format!(
            "{{\"abi_version\":1,\"schema_version\":1,\"op\":\"parse\",\"format\":\"mathml\",\"source\":{}}}",
            serde_json::to_string(&source).unwrap()
        )
        .into_bytes();
        let Some(render) = render_request(&source, &font) else {
            continue;
        };
        group.bench_with_input(
            BenchmarkId::new("parse", name),
            &parse_request,
            |b, request| b.iter(|| request_bytes(black_box(request))),
        );
        group.bench_with_input(BenchmarkId::new("render", name), &render, |b, request| {
            b.iter(|| request_bytes(black_box(request)))
        });
    }
    group.finish();
}

criterion_group! {
    name = benches;
    config = Criterion::default()
        .warm_up_time(Duration::from_millis(500))
        .measurement_time(Duration::from_secs(1));
    targets = syntax, wire, render, boundary
}
criterion_main!(benches);
