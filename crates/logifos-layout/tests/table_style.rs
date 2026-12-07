#[allow(dead_code)]
mod support;

use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_model::{ColumnAlign, Formula, Length, LengthUnit, RowAlign, TableLines, TableStyle};

fn symbol(text: &str) -> Formula {
    Formula::Symbol(text.into())
}

fn cell(formulas: Vec<Formula>) -> Formula {
    Formula::Sequence(formulas)
}

fn options() -> LayoutOptions {
    LayoutOptions {
        font_size_px: 18.0,
        script_level: 0,
        display: false,
    }
}

fn provider() -> FontProvider {
    let bytes = support::font();
    let hash = support::digest(&bytes);
    FontProvider::new(
        &[FontResource {
            id: "test",
            sha256: &hash,
            bytes: &bytes,
            face_index: 0,
        }],
        &["test"],
    )
    .unwrap()
}

fn table(rows: Vec<Vec<Formula>>, style: TableStyle) -> Formula {
    Formula::Table(rows, style)
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < 1e-9
}

/// Core 3.5: columnalign places each column's cells; a short list repeats
/// its last value.
#[test]
fn columnalign_places_narrow_cells_in_their_column() {
    let mut fonts = provider();
    let rows = || {
        vec![
            vec![cell(vec![symbol("x")])],
            vec![cell(vec![symbol("x"), symbol("x")])],
        ]
    };
    let with = |align: ColumnAlign| {
        table(
            rows(),
            TableStyle {
                column_align: vec![align],
                ..TableStyle::default()
            },
        )
    };
    let left = layout(&with(ColumnAlign::Left), &mut fonts, options()).unwrap();
    let center = layout(&with(ColumnAlign::Center), &mut fonts, options()).unwrap();
    let right = layout(&with(ColumnAlign::Right), &mut fonts, options()).unwrap();
    assert!(left.glyphs[0].origin.x() < center.glyphs[0].origin.x());
    assert!(center.glyphs[0].origin.x() < right.glyphs[0].origin.x());
}

/// Core 3.5: rowalign moves a short cell within its row's vertical extent.
#[test]
fn rowalign_places_short_cells_within_the_row() {
    let mut fonts = provider();
    let rows = || {
        vec![vec![
            cell(vec![symbol("x")]),
            cell(vec![Formula::Fraction(
                Box::new(symbol("x")),
                Box::new(symbol("x")),
            )]),
        ]]
    };
    let with = |align: RowAlign| {
        table(
            rows(),
            TableStyle {
                row_align: vec![align],
                ..TableStyle::default()
            },
        )
    };
    let top = layout(&with(RowAlign::Top), &mut fonts, options()).unwrap();
    let bottom = layout(&with(RowAlign::Bottom), &mut fonts, options()).unwrap();
    // The fraction's cells set the row's extent; the bare x moves between
    // the row's top and bottom.
    assert!(bottom.glyphs[0].origin.y() > top.glyphs[0].origin.y());
}

/// Core 3.5: rowspacing and columnspacing insert authored gaps.
#[test]
fn authored_spacings_grow_the_grid() {
    let mut fonts = provider();
    let two_rows = || vec![vec![cell(vec![symbol("x")])], vec![cell(vec![symbol("x")])]];
    let plain = layout(
        &table(two_rows(), TableStyle::default()),
        &mut fonts,
        options(),
    )
    .unwrap();
    let spaced = layout(
        &table(
            two_rows(),
            TableStyle {
                row_spacing: vec![Length {
                    value: 1.0,
                    unit: LengthUnit::Em,
                }],
                ..TableStyle::default()
            },
        ),
        &mut fonts,
        options(),
    )
    .unwrap();
    assert!(close(
        spaced.tree.metrics().height() + spaced.tree.metrics().depth()
            - (plain.tree.metrics().height() + plain.tree.metrics().depth()),
        18.0
    ));

    let one_row = || vec![vec![cell(vec![symbol("x")]), cell(vec![symbol("x")])]];
    let plain = layout(
        &table(one_row(), TableStyle::default()),
        &mut fonts,
        options(),
    )
    .unwrap();
    let spaced = layout(
        &table(
            one_row(),
            TableStyle {
                column_spacing: vec![Length {
                    value: 1.0,
                    unit: LengthUnit::Em,
                }],
                ..TableStyle::default()
            },
        ),
        &mut fonts,
        options(),
    )
    .unwrap();
    assert!(close(
        spaced.tree.metrics().width() - plain.tree.metrics().width(),
        18.0
    ));
}

/// Core 3.5: the authored width sets the table's logical width.
#[test]
fn an_authored_width_sets_the_table_extent() {
    let mut fonts = provider();
    let formula = table(
        vec![vec![cell(vec![symbol("x")])]],
        TableStyle {
            width: Some(Length {
                value: 4.0,
                unit: LengthUnit::Em,
            }),
            ..TableStyle::default()
        },
    );
    let laid = layout(&formula, &mut fonts, options()).unwrap();
    assert!(close(laid.tree.metrics().width(), 72.0));
}

/// Core 3.5: solid rowlines draw a rule at every interior row boundary.
#[test]
fn solid_rowlines_draw_a_rule_at_each_row_boundary() {
    let mut fonts = provider();
    let rows = vec![vec![cell(vec![symbol("x")])], vec![cell(vec![symbol("x")])]];
    let plain = layout(
        &table(rows.clone(), TableStyle::default()),
        &mut fonts,
        options(),
    )
    .unwrap();
    let lined = layout(
        &table(
            rows,
            TableStyle {
                row_lines: TableLines::Solid,
                ..TableStyle::default()
            },
        ),
        &mut fonts,
        options(),
    )
    .unwrap();
    // The plain table's tree carries no rule; the lined one composes the
    // rows with one rule for the single interior boundary.
    let plain_tree = plain.tree.children()[0].node();
    assert!(plain_tree
        .children()
        .iter()
        .all(|child| child.node().kind() != logifos_layout::BoxKind::Rule));
    let lined_tree = lined.tree.children()[0].node();
    let rule = lined_tree.children().last().unwrap().node();
    assert_eq!(rule.kind(), logifos_layout::BoxKind::Rule);
    assert!(close(rule.metrics().width(), lined.tree.metrics().width()));
}

#[test]
fn dashed_table_rules_draw_dashed_strokes_where_solid_rules_stand() {
    // A dashed rule is a stroke as thick as the solid rule would be, at the
    // place the solid rule occupies: the layout is the same to the pixel.
    #[derive(Debug, PartialEq)]
    struct RuleBox {
        kind: logifos_layout::BoxKind,
        at: (f64, f64),
        size: (f64, f64, f64),
        stroke: f64,
    }
    fn rules(tree: &logifos_layout::BoxTree, x: f64, y: f64, out: &mut Vec<RuleBox>) {
        for child in tree.children() {
            let node = child.node();
            let at = (x + child.offset().x(), y + child.offset().y());
            if matches!(
                node.kind(),
                logifos_layout::BoxKind::Rule | logifos_layout::BoxKind::DashedRule
            ) {
                let metrics = node.metrics();
                out.push(RuleBox {
                    kind: node.kind(),
                    at,
                    size: (metrics.width(), metrics.height(), metrics.depth()),
                    stroke: node.stroke_width(),
                });
            }
            rules(node, at.0, at.1, out);
        }
    }
    let rows = vec![
        vec![cell(vec![symbol("x")]), cell(vec![symbol("x")])],
        vec![cell(vec![symbol("x")]), cell(vec![symbol("x")])],
    ];
    let mut fonts = provider();
    let solid = layout(
        &table(
            rows.clone(),
            TableStyle {
                row_lines: TableLines::Solid,
                column_lines: TableLines::Solid,
                ..TableStyle::default()
            },
        ),
        &mut fonts,
        options(),
    )
    .unwrap();
    let dashed = layout(
        &table(
            rows,
            TableStyle {
                row_lines: TableLines::Dashed,
                column_lines: TableLines::Dashed,
                ..TableStyle::default()
            },
        ),
        &mut fonts,
        options(),
    )
    .unwrap();
    assert_eq!(solid.tree.metrics(), dashed.tree.metrics());
    let mut solid_rules = Vec::new();
    rules(&solid.tree, 0.0, 0.0, &mut solid_rules);
    let mut dashed_rules = Vec::new();
    rules(&dashed.tree, 0.0, 0.0, &mut dashed_rules);
    // One rule at the interior row boundary and one at the column boundary.
    assert_eq!(solid_rules.len(), 2, "{solid_rules:?}");
    assert_eq!(dashed_rules.len(), 2, "{dashed_rules:?}");
    for (solid, dashed) in solid_rules.iter().zip(&dashed_rules) {
        assert_eq!(solid.kind, logifos_layout::BoxKind::Rule);
        assert_eq!(solid.stroke, 0.0);
        assert_eq!(dashed.kind, logifos_layout::BoxKind::DashedRule);
        assert_eq!(solid.at, dashed.at);
        assert_eq!(solid.size, dashed.size);
        // The stroke is as thick as the rule is thin.
        let (width, height, depth) = dashed.size;
        assert_eq!(dashed.stroke, width.min(height + depth));
    }
}
