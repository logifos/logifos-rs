//! MathJax's mtable geometry (rs#299), against the grading face; skips when
//! the fetched font is absent (the reference harness's skip convention).

use logifos_layout::design::Profile;
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_layout::{BoxKind, BoxTree, Design};
use logifos_model::{
    ColumnWidth, Formula, Length, LengthUnit, MathColor, PresentationStyle, TableAlign, TableLines,
    TableStyle, TableVerticalAlign,
};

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

fn height_of(bytes: &[u8], digest: &str, text: &str) -> f64 {
    let mut fonts = provider(bytes, digest, mathjax());
    layout(&symbol(text), &mut fonts, options())
        .unwrap()
        .tree
        .metrics()
        .height()
}

fn find_kind_y(tree: &BoxTree, matches: &dyn Fn(BoxKind) -> bool, offset: f64) -> Option<f64> {
    if matches(tree.kind()) {
        return Some(offset);
    }
    for child in tree.children() {
        if let Some(y) = find_kind_y(child.node(), matches, offset + child.offset().y()) {
            return Some(y);
        }
    }
    None
}

/// An explicit `mtable displaystyle="true"` gives the cells display style
/// (rs#358): the sum takes MathJax's 1.112 em display variant instead of
/// the 0.936 em inline glyph.
#[test]
fn an_authored_displaystyle_gives_the_cells_display_style() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let rows = || vec![vec![Formula::Operator("∑".into())]];
    let mut fonts = provider(&bytes, &digest, mathjax());
    let styled = layout(
        &table(
            rows(),
            TableStyle {
                displaystyle: Some(true),
                ..TableStyle::default()
            },
        ),
        &mut fonts,
        options(),
    )
    .unwrap();
    close_enough(styled.tree.metrics().width(), 1.112 * FS);
    let mut fonts = provider(&bytes, &digest, mathjax());
    let plain = layout(&table(rows(), TableStyle::default()), &mut fonts, options()).unwrap();
    close_enough(plain.tree.metrics().width(), 0.936 * FS);
}

/// A fixed columnwidth and an auto column under a fixed table width: the
/// frame pays 0.07 em each side and framespacing 0.4 em each side, the
/// boundary 0.8 em, leaving 8.4 em for the columns: the 2 em column takes
/// its length and the auto column the rest (MathJax's getColumnWidthsFixed).
#[test]
fn fixed_columnwidths_and_a_table_width_distribute_like_mathjax() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let w = width_of(&bytes, &digest, "a") / FS;
    let style = TableStyle {
        frame: TableLines::Solid,
        width: Some(Length::parse("10em").unwrap()),
        column_width: vec![
            ColumnWidth::Length(Length::parse("2em").unwrap()),
            ColumnWidth::Auto,
        ],
        ..TableStyle::default()
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &table(vec![vec![symbol("a"), symbol("a")]], style),
        &mut fonts,
        options(),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), 10.14 * FS);
    close_enough(
        laid.glyphs[0].origin.x(),
        (0.07 + 0.4 + (2.0 - w) / 2.0) * FS,
    );
    close_enough(
        laid.glyphs[1].origin.x(),
        (0.07 + 0.4 + 2.0 + 0.8 + (6.4 - w) / 2.0) * FS,
    );
}

/// A fit column takes a fixed table width's leftover before an auto column
/// (MathJax's getColumnWidthsFixed): 10 em without a frame leaves 9.2 em
/// for two columns, so the fit column takes 9.2 - w and the auto column w.
#[test]
fn a_fit_column_takes_the_leftover_before_an_auto_column() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let w = width_of(&bytes, &digest, "a") / FS;
    let style = TableStyle {
        width: Some(Length::parse("10em").unwrap()),
        column_width: vec![ColumnWidth::Fit, ColumnWidth::Auto],
        ..TableStyle::default()
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &table(vec![vec![symbol("a"), symbol("a")]], style),
        &mut fonts,
        options(),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), 10.14 * FS);
    close_enough(laid.glyphs[0].origin.x(), (9.2 - 2.0 * w) / 2.0 * FS);
    close_enough(laid.glyphs[1].origin.x(), (10.0 - w) * FS);
}

/// Authored equalcolumns widens every column to the widest and equalrows
/// splits the tallest row's total extent, keeping each row's baseline
/// offset (the design flags stay off): columns "a" and "mmm" both take
/// mmm's width; rows (0.75, 0.25) and (1.5, 0.25) become (1.125, 0.625)
/// and (1.5, 0.25).
#[test]
fn an_authored_equalrows_and_equalcolumns_override_the_design_flags() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let w_a = width_of(&bytes, &digest, "a") / FS;
    let w_m = width_of(&bytes, &digest, "mmm") / FS;
    let w_d = width_of(&bytes, &digest, "d") / FS;
    assert!(w_m > w_a);
    let tall = Formula::Space(
        Some(Length {
            value: 0.0,
            unit: LengthUnit::Em,
        }),
        Some(Length {
            value: 1.5,
            unit: LengthUnit::Em,
        }),
        Some(Length {
            value: 0.25,
            unit: LengthUnit::Em,
        }),
    );
    let style = TableStyle {
        equal_rows: Some(true),
        equal_columns: Some(true),
        ..TableStyle::default()
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &table(
            vec![vec![symbol("a"), symbol("mmm")], vec![tall, symbol("d")]],
            style,
        ),
        &mut fonts,
        options(),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), (2.0 * w_m + 0.8) * FS);
    let total = 2.0 * 1.75 + 0.431;
    close_enough(laid.tree.metrics().height(), (total / 2.0 + 0.25) * FS);
    close_enough(laid.tree.metrics().depth(), (total / 2.0 - 0.25) * FS);
    // Row 0's baseline sits 1.125 em into the row; row 1 starts at
    // 1.75 + 0.431 em and its baseline 1.5 em further.
    close_enough(laid.glyphs[0].origin.y(), 1.125 * FS);
    close_enough(laid.glyphs[1].origin.y(), 1.125 * FS);
    close_enough(laid.glyphs[2].origin.y(), (1.75 + 0.431 + 1.5) * FS);
    close_enough(laid.glyphs[0].origin.x(), (w_m - w_a) / 2.0 * FS);
    close_enough(
        laid.glyphs[2].origin.x(),
        (w_m + 0.8 + (w_m - w_d) / 2.0) * FS,
    );
}

/// Authored align anchors the table (top, bottom, center) or a named edge
/// of a row (MathJax's getBBoxHD/getVerticalPosition): two strut rows total
/// 2.431 em; align "axis 1" puts the first row's axis 0.75 - 0.25 em below
/// the table's top, and "top -1" anchors the last row's slot top 1.2155 em
/// down.
#[test]
fn an_authored_align_anchors_the_table_or_a_row() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let total = 2.0 + 0.431;
    let laid_with = |align: TableAlign| -> (f64, f64) {
        let style = TableStyle {
            align: Some(align),
            ..TableStyle::default()
        };
        let mut fonts = provider(&bytes, &digest, mathjax());
        let laid = layout(
            &table(vec![vec![empty()], vec![empty()]], style),
            &mut fonts,
            options(),
        )
        .unwrap();
        (laid.tree.metrics().height(), laid.tree.metrics().depth())
    };
    for (vertical, height, depth) in [
        (TableVerticalAlign::Top, 0.0, total),
        (TableVerticalAlign::Bottom, total, 0.0),
        (TableVerticalAlign::Center, total / 2.0, total / 2.0),
        (TableVerticalAlign::Baseline, total / 2.0, total / 2.0),
        (
            TableVerticalAlign::Axis,
            total / 2.0 + 0.25,
            total / 2.0 - 0.25,
        ),
    ] {
        let (h, d) = laid_with(TableAlign {
            vertical,
            row: None,
        });
        close_enough(h, height * FS);
        close_enough(d, depth * FS);
    }
    let (h, d) = laid_with(TableAlign {
        vertical: TableVerticalAlign::Axis,
        row: Some(1),
    });
    close_enough(h, 0.5 * FS);
    close_enough(d, (total - 0.5) * FS);
    let (h, d) = laid_with(TableAlign {
        vertical: TableVerticalAlign::Top,
        row: Some(-1),
    });
    close_enough(h, 1.2155 * FS);
    close_enough(d, (total - 1.2155) * FS);
}

/// Authored framespacing replaces the 0.4 em / 0.5 ex default inside the
/// frame: "1em 2em" makes a one-symbol table (w + 0.14 + 2) em wide and
/// (1.0 + 2*(0.07 + 2)) em tall, the cell inset 0.07 + 1 em from the left
/// and 0.07 + 2 em from the top.
#[test]
fn authored_framespacing_replaces_the_default_inside_the_frame() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let w = width_of(&bytes, &digest, "a") / FS;
    let style = TableStyle {
        frame: TableLines::Solid,
        frame_spacing: vec![Length::parse("1em").unwrap(), Length::parse("2em").unwrap()],
        ..TableStyle::default()
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &table(vec![vec![symbol("a")]], style),
        &mut fonts,
        options(),
    )
    .unwrap();
    let total = 1.0 + 2.0 * (0.07 + 2.0);
    close_enough(laid.tree.metrics().width(), (w + 0.14 + 2.0) * FS);
    close_enough(laid.tree.metrics().height(), (total / 2.0 + 0.25) * FS);
    close_enough(laid.tree.metrics().depth(), (total / 2.0 - 0.25) * FS);
    close_enough(laid.glyphs[0].origin.x(), (0.07 + 1.0) * FS);
    close_enough(laid.glyphs[0].origin.y(), (0.07 + 2.0 + 0.75) * FS);
}

/// A cell's box-tree content (a background panel, a fraction bar, a rule)
/// is placed relative to its row's box in the stack, not at an absolute
/// table offset: the second row's panel sits at row 1's own top
/// (1.0 + 0.431 em) plus the cell inset, never a row height too low.
#[test]
fn a_cell_panel_in_a_later_row_stays_in_its_row() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let h_a = height_of(&bytes, &digest, "a") / FS;
    let panel = Formula::Sequence(vec![Formula::Styled {
        style: PresentationStyle {
            math_background: Some(MathColor::parse("red").unwrap()),
            ..PresentationStyle::default()
        },
        content: Box::new(symbol("a")),
    }]);
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &table(vec![vec![empty()], vec![panel]], TableStyle::default()),
        &mut fonts,
        options(),
    )
    .unwrap();
    let panel_y = find_kind_y(
        &laid.tree,
        &|kind| matches!(kind, BoxKind::Background(_)),
        0.0,
    )
    .expect("background panel laid out")
        / FS;
    close_enough(panel_y, 1.431 + 0.75 - h_a);
    // The table's ink stays inside its own logical box.
    let ink = laid.tree.ink_bounds().expect("panel ink");
    assert!(ink.origin().y() >= 0.0);
    assert!(ink.origin().y() + ink.height() <= 1.4655 * FS + 0.9655 * FS + 1e-9);
}

/// An `mlabeledtr` label sits outside the grid on its side, minlabelspacing
/// apart: an inline table pays the margin on the label's side only, while
/// a display-block math centres the grid between two margins (MathJax's
/// getBBoxLR and full-width display layout, rs#358).
#[test]
fn labels_sit_outside_the_grid_on_their_side() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let w = width_of(&bytes, &digest, "a") / FS;
    let w1 = width_of(&bytes, &digest, "1") / FS;
    let m = 0.8;
    let labelled = |side: Option<logifos_model::LabelSide>| {
        table(
            vec![vec![symbol("a")]],
            TableStyle {
                labels: vec![Some(symbol("1"))],
                side,
                ..TableStyle::default()
            },
        )
    };
    // Inline, side right: the grid leads, the label follows.
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(&labelled(None), &mut fonts, options()).unwrap();
    close_enough(laid.tree.metrics().width(), (w + m + w1) * FS);
    close_enough(laid.glyphs[0].origin.x(), 0.0);
    close_enough(laid.glyphs[1].origin.x(), (w + m) * FS);
    // Display block: the grid is centred between two label margins and
    // the label sits flush at the canvas edge.
    let mut fonts = provider(&bytes, &digest, mathjax());
    let displayed = LayoutOptions {
        display: true,
        ..options()
    };
    let laid = layout(&labelled(None), &mut fonts, displayed).unwrap();
    close_enough(laid.tree.metrics().width(), (w + 2.0 * (w1 + m)) * FS);
    close_enough(laid.glyphs[0].origin.x(), (w1 + m) * FS);
    close_enough(laid.glyphs[1].origin.x(), (w + w1 + 2.0 * m) * FS);
    // Inline, side left: the label leads, the grid follows after its margin.
    let mut fonts = provider(&bytes, &digest, mathjax());
    let laid = layout(
        &labelled(Some(logifos_model::LabelSide::Left)),
        &mut fonts,
        options(),
    )
    .unwrap();
    close_enough(laid.tree.metrics().width(), (w + w1 + m) * FS);
    close_enough(laid.glyphs[0].origin.x(), 0.0);
    close_enough(laid.glyphs[1].origin.x(), (w1 + m) * FS);
}

/// A display indent shift moves the grid inside the labeled table's
/// canvas: align "left" with side "left" pays the label margin on the left
/// only and places the grid at the larger of the margin and the shift
/// (MathJax's getPadAlignShift and topTable).
#[test]
fn a_display_indent_shift_moves_the_grid_inside_the_labeled_canvas() {
    let Some((bytes, digest)) = stix() else {
        return;
    };
    let w = width_of(&bytes, &digest, "a") / FS;
    let w1 = width_of(&bytes, &digest, "1") / FS;
    let m = 0.8;
    let style = TableStyle {
        labels: vec![Some(symbol("1"))],
        side: Some(logifos_model::LabelSide::Left),
        indent_align: Some(logifos_model::IndentAlign::Left),
        indent_shift: Some(Length::parse("2em").unwrap()),
        ..TableStyle::default()
    };
    let mut fonts = provider(&bytes, &digest, mathjax());
    let displayed = LayoutOptions {
        display: true,
        ..options()
    };
    let laid = layout(
        &table(vec![vec![symbol("a")]], style),
        &mut fonts,
        displayed,
    )
    .unwrap();
    // Single left margin (label width + minlabelspacing); the shift 2em is
    // wider than the margin, so the grid starts 2 em in.
    close_enough(laid.tree.metrics().width(), (w + w1 + m) * FS);
    close_enough(laid.glyphs[0].origin.x(), 2.0 * FS);
    close_enough(laid.glyphs[1].origin.x(), 0.0);
}
