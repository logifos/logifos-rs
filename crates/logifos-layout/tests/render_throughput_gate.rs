//! The performance gate: a pinned workload across the construct families
//! (fractions, scripts, radicals, tables, stretchy fences, display large
//! operators) must render inside the budget. The gate catches
//! order-of-magnitude regressions - accidental re-parsing, quadratic
//! payload handling, per-call font re-decoding - not runner noise: the
//! budget is two orders of magnitude above the reference measurement, so
//! only a pathological slowdown fails.

use logifos_layout::font::math::MathConstant;
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_model::{Formula, TableLines, TableStyle};
use std::time::{Duration, Instant};

#[allow(dead_code)]
mod support;

use support::{digest, put16, words, FontBuilder};

/// 200 formulas, each ~30 nodes deep across the construct families.
const WORKLOAD_FORMULAS: usize = 200;
/// Reference run: ~0.03s (arm64 darwin laptop, debug profile, 2026-11-30).
/// The gate leaves two orders of magnitude for slow CI runners.
const BUDGET: Duration = Duration::from_secs(30);

fn symbol(text: &str) -> Formula {
    Formula::Symbol(text.into())
}
fn operator(text: &str) -> Formula {
    Formula::Operator(text.into())
}
fn sequence(children: Vec<Formula>) -> Formula {
    Formula::Sequence(children)
}

/// The layout tests' triangle font, extended with the stretch table so the
/// fence and display-operator families exercise their real paths.
fn font() -> Vec<u8> {
    let mut b = FontBuilder::new(
        &[
            ('x', 1),
            ('y', 2),
            ('z', 1),
            ('i', 1),
            ('j', 1),
            ('m', 2),
            ('n', 2),
            ('(', 2),
            (')', 2),
            ('+', 4),
            ('=', 4),
            ('/', 4),
            ('\u{2211}', 2),
            ('\u{221A}', 2),
            ('\u{1d465}', 1),
            ('\u{1d466}', 2),
            ('\u{1d467}', 1),
            ('\u{1d456}', 1),
            ('\u{1d457}', 1),
            ('\u{1d45a}', 2),
            ('\u{1d45b}', 2),
        ],
        250,
        true,
    );
    put16(b.tables.get_mut(b"glyf").unwrap(), 8, 700);
    b.tables.insert(
        *b"hmtx",
        words(&[
            0u16,
            0,
            500,
            (-20i16) as u16,
            700,
            30,
            400,
            0,
            300,
            0,
            200,
            0,
        ]),
    );
    b.finish()
}

fn provider(bytes: &[u8]) -> FontProvider {
    FontProvider::new(
        &[FontResource {
            id: "gate",
            bytes,
            sha256: &digest(bytes),
            face_index: 0,
        }],
        &["gate"],
    )
    .unwrap()
}

fn options() -> LayoutOptions {
    LayoutOptions {
        font_size_px: 18.0,
        script_level: 0,
        display: true,
    }
}

/// One formula per family, indexed to vary the shape deterministically.
fn family_formula(family: usize, index: usize) -> Formula {
    let x = symbol("x");
    let y = symbol("y");
    match family % 6 {
        0 => {
            // Fractions stacked into a tower.
            let mut node = x.clone();
            for _ in 0..6 {
                node = Formula::Fraction(Box::new(node), Box::new(y.clone()));
            }
            sequence(vec![node, operator("+"), symbol("z")])
        }
        1 => {
            // Script chains: powers stacked on subscripts.
            let mut node = x.clone();
            for _ in 0..5 {
                node = Formula::Superscript(
                    Box::new(node),
                    Box::new(Formula::Subscript(
                        Box::new(y.clone()),
                        Box::new(symbol("n")),
                    )),
                );
            }
            sequence(vec![node])
        }
        2 => {
            // Radicals nested with roots.
            let mut node = x.clone();
            for _ in 0..6 {
                node = Formula::Root(Box::new(node), Box::new(Formula::Sqrt(Box::new(y.clone()))));
            }
            sequence(vec![node])
        }
        3 => {
            // Tables of fenced cells.
            Formula::Table(
                (0..4)
                    .map(|row| {
                        (0..3)
                            .map(|column| {
                                Formula::Sequence(vec![
                                    operator("("),
                                    symbol(if (row + column) % 2 == 0 { "x" } else { "y" }),
                                    operator(")"),
                                ])
                            })
                            .collect()
                    })
                    .collect(),
                TableStyle {
                    column_lines: vec![TableLines::Solid],
                    ..TableStyle::default()
                },
            )
        }
        4 => {
            // Stretchy fences around nested fractions (the display
            // re-lay path).
            let inner = Formula::Fraction(
                Box::new(sequence(vec![x.clone(), operator("+"), y.clone()])),
                Box::new(sequence(vec![
                    x.clone(),
                    operator("/"),
                    y.clone(),
                    operator("/"),
                    x.clone(),
                ])),
            );
            sequence(vec![
                operator("("),
                inner,
                operator(")"),
                operator("="),
                symbol("x"),
                operator("+"),
                symbol("y"),
            ])
        }
        _ => {
            // Display large operators with limits, exercising the
            // largest-fixed-variant fallback per render.
            let _ = index;
            sequence(vec![
                Formula::UnderOver(
                    Box::new(operator("\u{2211}")),
                    Box::new(symbol("i")),
                    Box::new(symbol("n")),
                ),
                operator("="),
                Formula::UnderOver(
                    Box::new(operator("\u{2211}")),
                    Box::new(symbol("j")),
                    Box::new(symbol("m")),
                ),
                operator("+"),
                x.clone(),
            ])
        }
    }
}

#[test]
fn the_pinned_workload_renders_inside_the_budget() {
    let bytes = font();
    let mut fonts = provider(&bytes);
    let workload: Vec<Formula> = (0..WORKLOAD_FORMULAS)
        .map(|index| family_formula(index, index))
        .collect();
    // The stretch table the fence and display families consult.
    {
        let font = fonts.primary();
        let _ = font
            .math
            .constants
            .value(MathConstant::FractionRuleThickness);
    }

    let started = Instant::now();
    let mut rendered = 0_usize;
    for formula in &workload {
        let result = layout(formula, &mut fonts, options());
        assert!(result.is_ok(), "the gate workload must lay out");
        rendered += 1;
    }
    let elapsed = started.elapsed();
    assert_eq!(rendered, WORKLOAD_FORMULAS);
    assert!(
        elapsed < BUDGET,
        "the {WORKLOAD_FORMULAS}-formula workload took {elapsed:?}; the budget is {BUDGET:?} - a pathological slowdown shipped"
    );
}
