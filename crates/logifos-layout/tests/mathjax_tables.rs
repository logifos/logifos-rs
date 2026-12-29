//! MathJax's mtable geometry (rs#299), against the grading face; skips when
//! the fetched font is absent (the reference harness's skip convention).

use logifos_layout::design::Profile;
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_layout::Design;
use logifos_model::{Formula, Length, LengthUnit, TableLines, TableStyle};

const FS: f64 = 18.0;

fn stix() -> Option<(Vec<u8>, String)> {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../corpus/fonts/stix-two-math/STIXTwoMath-Regular.ttf"
    ))
    .ok()?;
    let digest = {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        format!("{:x}", hasher.finalize())
    };
    Some((bytes, digest))
}

fn provider(bytes: &[u8], digest: &str, design: Design) -> FontProvider {
    let mut fonts = FontProvider::new(
        &[FontResource {
            id: "stix",
            bytes,
            sha256: digest,
            face_index: 0,
        }],
        &["stix"],
    )
    .unwrap();
    fonts.set_design(design);
    fonts
}

fn mathjax() -> Design {
    let mut design = Design::new();
    design.set_profile(Profile::Mathjax);
    design
}

fn options() -> LayoutOptions {
    LayoutOptions {
        font_size_px: FS,
        script_level: 0,
        display: false,
    }
}

fn close_enough(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} vs {b}");
}

fn symbol(text: &str) -> Formula {
    Formula::Symbol(text.into())
}

fn empty() -> Formula {
    Formula::Sequence(Vec::new())
}

fn strut(height: f64, depth: f64) -> Formula {
    Formula::Space(
        Some(Length {
            value: 0.0,
            unit: LengthUnit::Em,
        }),
        Some(Length {
            value: height,
            unit: LengthUnit::Em,
        }),
        Some(Length {
            value: depth,
            unit: LengthUnit::Em,
        }),
    )
}

fn table(rows: Vec<Vec<Formula>>, style: TableStyle) -> Formula {
    Formula::Table(rows, style)
}

fn width_of(bytes: &[u8], digest: &str, text: &str) -> f64 {
    let mut fonts = provider(bytes, digest, mathjax());
    layout(&symbol(text), &mut fonts, options())
        .unwrap()
        .tree
        .metrics()
        .width()
}

/// A single empty cell: the strut makes the only row 0.75/0.25 em, the table
/// 1.0 em tall centred on the 0.25 em axis, with no width.
#[test]
fn struts_an_empty_cell() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &table(vec![vec![empty()]], TableStyle::default()),
        &mut fonts,
        options(),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), 0.0);
    close_enough(laid.tree.metrics().height(), 0.75 * FS);
    close_enough(laid.tree.metrics().depth(), 0.25 * FS);
}

/// Two one-cell rows of `a` (defaults): rowspacing 1ex = 0.431 em gives a
/// 2.431 em table with baselines at +/- 0.7155 em (each row is the 1.0 em
/// strut, centred on the axis).
#[test]
fn spaces_two_rows_by_mathjaxs_one_ex_and_centres_on_the_axis() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &table(
            vec![vec![symbol("a")], vec![symbol("a")]],
            TableStyle::default(),
        ),
        &mut fonts,
        options(),
    )
    .unwrap();
    let height = 1.4655 * FS;
    close_enough(laid.tree.metrics().height(), height);
    close_enough(laid.tree.metrics().depth(), 0.9655 * FS);
    assert_eq!(laid.glyphs.len(), 2);
    // Each glyph's baseline sits on its row's baseline: 0.75 em below the
    // row's top, the second row starting after 1.0 + 0.431 em.
    close_enough(laid.glyphs[0].origin.y(), 0.75 * FS);
    close_enough(laid.glyphs[1].origin.y(), 2.181 * FS);
    close_enough(laid.glyphs[0].origin.y() - height, -0.7155 * FS);
    close_enough(laid.glyphs[1].origin.y() - height, 0.7155 * FS);
}

/// A 2x2 matrix (defaults): columns are the widest cell, 0.8 em apart, with
/// no cell padding; a cell centres on its column width.
#[test]
fn lays_a_matrix_with_no_padding_and_a_point_eight_gap() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let widths = ["a", "b", "c", "d"].map(|text| width_of(&bytes, &digest, text));
    let col0 = widths[0].max(widths[2]);
    let col1 = widths[1].max(widths[3]);
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &table(
            vec![
                vec![symbol("a"), symbol("b")],
                vec![symbol("c"), symbol("d")],
            ],
            TableStyle::default(),
        ),
        &mut fonts,
        options(),
    )
    .unwrap();
    let gap = 0.8 * FS;
    close_enough(laid.tree.metrics().width(), col0 + gap + col1);
    let x = |c: usize, w: f64| {
        if c == 0 {
            (col0 - w) / 2.0
        } else {
            col0 + gap + (col1 - w) / 2.0
        }
    };
    assert_eq!(laid.glyphs.len(), 4);
    close_enough(laid.glyphs[0].origin.x(), x(0, widths[0]));
    close_enough(laid.glyphs[1].origin.x(), x(1, widths[1]));
    close_enough(laid.glyphs[2].origin.x(), x(0, widths[2]));
    close_enough(laid.glyphs[3].origin.x(), x(1, widths[3]));
    close_enough(laid.glyphs[2].origin.y(), 2.181 * FS);
}

/// Authored spacing uses MathJax's length units: 4pt is 0.4 em (the TeX
/// point, not the CSS 96/72 px) and 1em is one em.
#[test]
fn reads_authored_spacing_in_mathjax_units() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let w = width_of(&bytes, &digest, "a");
    let style = TableStyle {
        row_spacing: vec![Length::parse("4pt").unwrap()],
        column_spacing: vec![Length::parse("1em").unwrap()],
        ..TableStyle::default()
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &table(
            vec![
                vec![symbol("a"), symbol("a")],
                vec![symbol("a"), symbol("a")],
            ],
            style,
        ),
        &mut fonts,
        options(),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), 2.0 * w + 1.0 * FS);
    close_enough(
        laid.tree.metrics().height(),
        (2.0 + 0.4) / 2.0 * FS + 0.25 * FS,
    );
    close_enough(laid.tree.metrics().depth(), 0.95 * FS);
}

/// The authored spacing lists repeat their last entry (MathJax's
/// getRowAttributes), they do not cycle: `0em 1em` over three boundaries is
/// 0, 1, 1 em.
#[test]
fn repeats_the_last_spacing_entry() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let style = TableStyle {
        row_spacing: vec![Length::parse("0em").unwrap(), Length::parse("1em").unwrap()],
        ..TableStyle::default()
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &table(
            vec![vec![empty()], vec![empty()], vec![empty()], vec![empty()]],
            style,
        ),
        &mut fonts,
        options(),
    )
    .unwrap();
    let total = (4.0 + 0.0 + 1.0 + 1.0) * FS;
    close_enough(laid.tree.metrics().height(), total / 2.0 + 0.25 * FS);
    close_enough(laid.tree.metrics().depth(), total / 2.0 - 0.25 * FS);
}

/// A solid frame pays the 0.07 em line and the 0.4 em / 0.5 ex (0.2155 em)
/// framespacing inside it: a 1.0 em row becomes 1.571 em tall and the cell
/// sits 0.07 + 0.4 em in from the left and 0.07 + 0.2155 em from the top.
#[test]
fn frames_the_table_with_framespacing_inside() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let w = width_of(&bytes, &digest, "a");
    let style = TableStyle {
        frame: TableLines::Solid,
        ..TableStyle::default()
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &table(vec![vec![symbol("a")]], style),
        &mut fonts,
        options(),
    )
    .unwrap();
    let total = 1.0 + 2.0 * (0.07 + 0.2155);
    close_enough(laid.tree.metrics().height(), (total / 2.0 + 0.25) * FS);
    close_enough(laid.tree.metrics().depth(), (total / 2.0 - 0.25) * FS);
    close_enough(
        laid.tree.metrics().width(),
        w + 2.0 * 0.07 * FS + 2.0 * 0.4 * FS,
    );
    close_enough(laid.glyphs[0].origin.x(), 0.47 * FS);
    close_enough(laid.glyphs[0].origin.y(), (total / 2.0 + 0.25) * FS);
}

/// A solid column rule between two columns: 0.07 em added to the 0.8 em
/// gap, the second column starting after the first width, the gap and the
/// rule.
#[test]
fn draws_a_column_rule_inside_the_gap() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let w = width_of(&bytes, &digest, "a");
    let style = TableStyle {
        column_lines: vec![TableLines::Solid],
        ..TableStyle::default()
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &table(vec![vec![symbol("a"), symbol("a")]], style),
        &mut fonts,
        options(),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), 2.0 * w + 0.8 * FS + 0.07 * FS);
    close_enough(laid.glyphs[1].origin.x(), w + 0.87 * FS);
}

/// A row rule adds its 0.07 em to the 0.431 em row gap.
#[test]
fn draws_a_row_rule_inside_the_gap() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let style = TableStyle {
        row_lines: vec![TableLines::Solid],
        ..TableStyle::default()
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &table(vec![vec![empty()], vec![empty()]], style),
        &mut fonts,
        options(),
    )
    .unwrap();
    let total = 2.0 + 0.431 + 0.07;
    close_enough(laid.tree.metrics().height(), (total / 2.0 + 0.25) * FS);
    // The second row's top is 1.0 + 0.431 + 0.07 em down.
    close_enough(
        laid.tree.metrics().height() + laid.tree.metrics().depth(),
        total * FS,
    );
}

/// Equal rows: the tallest row's total extent is shared, keeping each row's
/// baseline offset: rows (1.0, 0.25) and (1.5, 0.25) become (1.25, 0.5) and
/// (1.5, 0.25).
#[test]
fn equalises_row_extents() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let mut design = mathjax();
    design.set_matrix_flags(Some(true), None, None, None);
    let mut fonts = provider(&bytes, &digest, design);
    let laid = layout(
        &table(
            vec![vec![strut(1.0, 0.25)], vec![strut(1.5, 0.25)]],
            TableStyle::default(),
        ),
        &mut fonts,
        options(),
    )
    .unwrap();
    // E = 1.75 em per row, plus the 0.431 em row spacing: 3.931 em.
    let total = 2.0 * 1.75 + 0.431;
    close_enough(laid.tree.metrics().height(), (total / 2.0 + 0.25) * FS);
    close_enough(laid.tree.metrics().depth(), (total / 2.0 - 0.25) * FS);
}

/// A fixed width redistributes its leftover over the auto columns and
/// widens the box; the single cell centres in the widened column.
#[test]
fn spreads_a_fixed_width_over_the_columns() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let w = width_of(&bytes, &digest, "a");
    let style = TableStyle {
        width: Some(Length::parse("5em").unwrap()),
        ..TableStyle::default()
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &table(vec![vec![symbol("a")]], style),
        &mut fonts,
        options(),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), 5.0 * FS);
    close_enough(laid.glyphs[0].origin.x(), (5.0 * FS - w) / 2.0);
}
