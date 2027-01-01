//! Width-aware line breaking and display-overflow policies (rs#286,
//! rs#362): under the `mathjax` profile a root row wider than the design's
//! `line_breaking.width_px` breaks before its binary and relational
//! operators and the lines stack in the one emitted tree, following
//! MathJax 4.1.3's break opportunities and line leading. Without a width
//! (or without the profile) nothing changes.

#[allow(dead_code)]
mod support;

use logifos_layout::design::{DisplayOverflow, Profile, MAX_LINE_WIDTH_PX};
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, Layout, LayoutOptions};
use logifos_layout::{BoxKind, Design, DesignError};
use logifos_model::{Formula, LineBreakStyle};

fn symbol(text: &str) -> Formula {
    Formula::Symbol(text.into())
}

fn operator(text: &str) -> Formula {
    Formula::Operator(text.into())
}

fn sequence(children: Vec<Formula>) -> Formula {
    Formula::Sequence(children)
}

fn options() -> LayoutOptions {
    LayoutOptions {
        font_size_px: 18.0,
        script_level: 0,
        display: false,
    }
}

fn provider() -> FontProvider {
    let mut builder = support::FontBuilder::new(
        &[
            ('x', 1),
            ('y', 1),
            ('z', 1),
            ('+', 1),
            ('-', 1),
            ('=', 1),
            ('\u{1d465}', 1),
            ('\u{1d466}', 1),
            ('\u{1d467}', 1),
        ],
        250,
        true,
    );
    support::put16(builder.tables.get_mut(b"glyf").unwrap(), 8, 700);
    let bytes = builder.finish();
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

fn laid(formula: &Formula, design: Option<Design>) -> Layout {
    laid_with(formula, design, false)
}

fn laid_with(formula: &Formula, design: Option<Design>, display: bool) -> Layout {
    let mut fonts = provider();
    if let Some(design) = design {
        fonts.set_design(design);
    }
    layout(
        formula,
        &mut fonts,
        LayoutOptions {
            display,
            ..options()
        },
    )
    .unwrap()
}

fn mathjax() -> Design {
    let mut design = Design::new();
    design.set_profile(Profile::Mathjax);
    design
}

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "{actual} should equal {expected}"
    );
}

/// The row (or the stacked lines' VBox) inside the finished root HBox.
fn inner(laid: &Layout) -> &logifos_layout::BoxTree {
    let children = laid.tree.children();
    assert_eq!(children.len(), 1, "the root row is one box");
    children[0].node()
}

/// The `x + y + z` row: 0.6 em tokens with MathJax's medium binary spaces.
fn sum3() -> Formula {
    sequence(vec![
        symbol("x"),
        operator("+"),
        symbol("y"),
        operator("+"),
        symbol("z"),
    ])
}

/// A row wider than the width breaks before each binary operator: `x` |
/// `+ y` | `+ z`, the operator opening the continuation line as MathJax's
/// default `linebreakstyle` (`before`) does. Each line is its own row, so
/// the leading binary operator becomes an ordinary atom with no left space.
#[test]
fn an_inline_row_breaks_before_binary_operators_at_the_width() {
    let formula = sum3();
    let full = laid(&formula, Some(mathjax()));
    let full_width = inner(&full).metrics().width();
    // Two breaks: the medium space on each side of each operator.
    assert!(full_width > 60.0, "the full row is wide: {full_width}");

    let mut design = mathjax();
    design.set_line_breaking(30.0, None).unwrap();
    let broken = laid(&formula, Some(design.clone()));
    let stack = inner(&broken);
    assert_eq!(stack.kind(), BoxKind::VBox, "lines stack vertically");
    let lines = stack.children();
    assert_eq!(lines.len(), 3, "one line per break opportunity");
    // The widest line fits the width.
    for line in lines {
        assert!(
            line.node().metrics().width() <= 30.0,
            "line width {} exceeds 30",
            line.node().metrics().width()
        );
    }
    // The glyphs: x | + y | + z. The operator opens its line at x = 0.
    assert_eq!(broken.glyphs.len(), 5);
    let x = broken.glyphs[0].origin;
    let plus1 = broken.glyphs[1].origin;
    let y = broken.glyphs[2].origin;
    let plus2 = broken.glyphs[3].origin;
    let z = broken.glyphs[4].origin;
    let baselines: Vec<f64> = lines
        .iter()
        .map(|line| line.offset().y() + line.node().metrics().height())
        .collect();
    close(x.y(), baselines[0]);
    close(plus1.y(), baselines[1]);
    close(y.y(), baselines[1]);
    close(plus2.y(), baselines[2]);
    close(z.y(), baselines[2]);
    assert!(baselines[0] < baselines[1] && baselines[1] < baselines[2]);
    close(plus1.x(), 0.0);
    close(plus2.x(), 0.0);
    assert!(y.x() > plus1.x() && z.x() > plus2.x());
    // Deterministic: equal inputs give equal trees and glyphs.
    let again = laid(&formula, Some(design));
    assert_eq!(broken.tree, again.tree);
    assert_eq!(broken.glyphs, again.glyphs);
}

/// A relation breaks the same way: `x = y` splits before `=`.
#[test]
fn a_relation_opens_the_continuation_line() {
    let formula = sequence(vec![symbol("x"), operator("="), symbol("y")]);
    let full = laid(&formula, Some(mathjax()));
    let full_width = inner(&full).metrics().width();
    // The width admits a single atom but not the whole row.
    let mut design = mathjax();
    design.set_line_breaking(20.0, None).unwrap();
    let broken = laid(&formula, Some(design));
    assert!(
        inner(&broken).metrics().width() < full_width,
        "the broken stack is no wider than the full row"
    );
    let stack = inner(&broken);
    assert_eq!(stack.kind(), BoxKind::VBox);
    let lines = stack.children();
    assert_eq!(lines.len(), 2, "x | = y");
    let x = broken.glyphs[0].origin;
    let equals = broken.glyphs[1].origin;
    let y = broken.glyphs[2].origin;
    close(equals.y(), y.y());
    assert!(equals.y() > x.y(), "= y sits on the second line");
    close(equals.x(), 0.0);
}

/// A width the row fits inside changes nothing: the layout is the ordinary
/// mathjax-profile row, tree and glyphs both.
#[test]
fn a_width_the_row_fits_changes_nothing() {
    let formula = sum3();
    let plain = laid(&formula, Some(mathjax()));
    let full_width = inner(&plain).metrics().width();
    let mut design = mathjax();
    design.set_line_breaking(full_width + 10.0, None).unwrap();
    let wide = laid(&formula, Some(design));
    assert_eq!(plain.tree, wide.tree);
    assert_eq!(plain.glyphs, wide.glyphs);
}

/// The stacked lines take MathJax's line breaking placement:
/// baseline-to-baseline is `max(0.25 em, depth) + 0.2 em + max(0.75 em,
/// next height)` (`computeLinebreakBBox`).
#[test]
fn the_stack_follows_mathjaxs_line_leading() {
    let formula = sum3();
    let mut design = mathjax();
    design.set_line_breaking(30.0, None).unwrap();
    let broken = laid(&formula, Some(design));
    let stack = inner(&broken);
    let lines = stack.children();
    assert_eq!(lines.len(), 3);
    let size: f64 = 18.0;
    for pair in lines.windows(2) {
        let first = pair[0].node().metrics();
        let second = pair[1].node().metrics();
        let first_baseline = pair[0].offset().y() + first.height();
        let second_baseline = pair[1].offset().y() + second.height();
        let expected =
            (0.25 * size).max(first.depth()) + 0.2 * size + (0.75 * size).max(second.height());
        close(second_baseline - first_baseline, expected);
    }
}

/// A row with no break opportunity — two adjacent operands, or a single
/// construct — stays on one line and overflows the width.
#[test]
fn a_row_without_break_opportunities_overflows() {
    let adjacent = sequence(vec![symbol("x"), symbol("y")]);
    let plain = laid(&adjacent, Some(mathjax()));
    let mut design = mathjax();
    design.set_line_breaking(1.0, None).unwrap();
    let narrow = laid(&adjacent, Some(design.clone()));
    assert_eq!(plain.tree, narrow.tree);
    assert_eq!(plain.glyphs, narrow.glyphs);

    let fraction = Formula::Fraction(Box::new(symbol("x")), Box::new(symbol("y")));
    let plain = laid(&fraction, Some(mathjax()));
    let mut design = mathjax();
    design.set_line_breaking(1.0, None).unwrap();
    let narrow = laid(&fraction, Some(design));
    assert_eq!(plain.tree, narrow.tree);
    assert_eq!(plain.glyphs, narrow.glyphs);
}

/// `line_breaking.inline: false` leaves inline math unbroken, and inline
/// breaking never touches display math under the default `overflow` policy.
#[test]
fn the_inline_flag_and_display_gate_the_breaking() {
    let formula = sum3();
    let plain = laid(&formula, Some(mathjax()));
    let mut off = mathjax();
    off.set_line_breaking(30.0, Some(false)).unwrap();
    let unbroken = laid(&formula, Some(off));
    assert_eq!(plain.tree, unbroken.tree);
    assert_eq!(plain.glyphs, unbroken.glyphs);

    // Inline math breaks by default; display math does not under `overflow`.
    let mut on = mathjax();
    on.set_line_breaking(30.0, None).unwrap();
    assert_eq!(
        inner(&laid(&formula, Some(on.clone()))).kind(),
        BoxKind::VBox
    );
    let display = laid_with(&formula, Some(on), true);
    let plain_display = laid_with(&formula, Some(mathjax()), true);
    assert_eq!(display.tree, plain_display.tree);
    assert_eq!(display.glyphs, plain_display.glyphs);
}

/// The `linebreak` overflow policy breaks a display row (and an inline one)
/// regardless of the inline flag; `scale` and `truncate` leave the layout
/// alone and act at emission.
#[test]
fn the_display_overflow_policy_selects_the_path() {
    let formula = sum3();
    let plain_display = laid_with(&formula, Some(mathjax()), true);
    let mut linebreak = mathjax();
    linebreak.set_line_breaking(30.0, Some(false)).unwrap();
    linebreak.set_display_overflow(DisplayOverflow::LineBreak);
    let broken = laid_with(&formula, Some(linebreak.clone()), true);
    assert_eq!(inner(&broken).kind(), BoxKind::VBox);
    assert_ne!(broken.tree, plain_display.tree);
    // Also inline, though the inline flag is false.
    assert_eq!(
        inner(&laid(&formula, Some(linebreak))).kind(),
        BoxKind::VBox
    );

    for policy in [DisplayOverflow::Scale, DisplayOverflow::Truncate] {
        let mut design = mathjax();
        design.set_line_breaking(30.0, None).unwrap();
        design.set_display_overflow(policy);
        let inline = laid(&formula, Some(design.clone()));
        let plain_inline = laid(&formula, Some(mathjax()));
        assert_eq!(
            inline.tree, plain_inline.tree,
            "{policy:?} must not change the inline layout"
        );
        assert_eq!(inline.glyphs, plain_inline.glyphs);
        let display = laid_with(&formula, Some(design), true);
        assert_eq!(display.tree, plain_display.tree);
        assert_eq!(display.glyphs, plain_display.glyphs);
    }
}

/// Explicit `LineBreak` children still split the row; with a width, each
/// explicit line wider than the width breaks further at its operators.
#[test]
fn explicit_line_breaks_compose_with_the_width() {
    let line_break = Formula::LineBreak {
        content: None,
        style: LineBreakStyle::Before,
    };
    // Line A: x + y + x; line B: y + x.
    let formula = sequence(vec![
        symbol("x"),
        operator("+"),
        symbol("y"),
        operator("+"),
        symbol("x"),
        line_break,
        symbol("y"),
        operator("+"),
        symbol("x"),
    ]);
    let explicit = laid(&formula, Some(mathjax()));
    let explicit_lines = inner(&explicit).children().len();
    assert_eq!(explicit_lines, 2, "two explicit lines");
    assert_eq!(inner(&explicit).kind(), BoxKind::VBox);

    let mut design = mathjax();
    design.set_line_breaking(30.0, None).unwrap();
    let broken = laid(&formula, Some(design));
    let stack = inner(&broken);
    assert_eq!(stack.kind(), BoxKind::VBox);
    // x | + y | + x | y | + x
    let lines = stack.children();
    assert_eq!(lines.len(), 5);
    for line in lines {
        assert!(line.node().metrics().width() <= 30.0);
    }
    // The explicit break's line leading applies too: every pair follows the
    // MathJax placement.
    for pair in lines.windows(2) {
        let first = pair[0].node().metrics();
        let second = pair[1].node().metrics();
        let first_baseline = pair[0].offset().y() + first.height();
        let second_baseline = pair[1].offset().y() + second.height();
        let expected = (0.25_f64 * 18.0).max(first.depth())
            + 0.2 * 18.0
            + (0.75_f64 * 18.0).max(second.height());
        close(second_baseline - first_baseline, expected);
    }
}

/// Without the `mathjax` profile the width arms nothing: the break rules
/// are MathJax's.
#[test]
fn the_width_needs_the_mathjax_profile() {
    let formula = sum3();
    let plain = laid(&formula, None);
    let mut design = Design::new();
    design.set_line_breaking(30.0, None).unwrap();
    let narrow = laid(&formula, Some(design));
    assert_eq!(plain.tree, narrow.tree);
    assert_eq!(plain.glyphs, narrow.glyphs);
}

/// The design setters validate their ranges and the defaults.
#[test]
fn line_breaking_design_validation_and_defaults() {
    let design = Design::new();
    assert_eq!(design.display_overflow(), DisplayOverflow::Overflow);
    assert_eq!(design.line_breaking_width_px(), None);
    assert!(design.line_breaking_inline());

    let mut design = Design::new();
    assert_eq!(
        design.set_line_breaking(0.0, None),
        Err(DesignError::OutOfRange)
    );
    assert_eq!(
        design.set_line_breaking(-5.0, None),
        Err(DesignError::OutOfRange)
    );
    assert_eq!(
        design.set_line_breaking(f64::NAN, None),
        Err(DesignError::NotFinite)
    );
    assert_eq!(
        design.set_line_breaking(f64::INFINITY, None),
        Err(DesignError::NotFinite)
    );
    assert_eq!(
        design.set_line_breaking(MAX_LINE_WIDTH_PX + 1.0, None),
        Err(DesignError::OutOfRange)
    );
    design.set_line_breaking(MAX_LINE_WIDTH_PX, None).unwrap();
    assert_eq!(design.line_breaking_width_px(), Some(MAX_LINE_WIDTH_PX));
    assert!(design.line_breaking_inline());
    design.set_line_breaking(10.0, Some(false)).unwrap();
    assert_eq!(design.line_breaking_width_px(), Some(10.0));
    assert!(!design.line_breaking_inline());
    design.set_display_overflow(DisplayOverflow::Scale);
    assert_eq!(design.display_overflow(), DisplayOverflow::Scale);
}
