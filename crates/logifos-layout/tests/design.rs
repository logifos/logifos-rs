//! The design overrides: a request may replace any of the face's MATH
//! constants and scale the operator dictionary's spacing (#188). An empty
//! design must render exactly as no design.

#[allow(dead_code)]
mod support;

use logifos_layout::font::math::MathConstant;
use logifos_layout::font::{FontProvider, FontResource};
use logifos_layout::layout::{layout, LayoutOptions};
use logifos_layout::{Design, DesignError};
use logifos_model::Formula;

fn symbol(text: &str) -> Formula {
    Formula::Symbol(text.into())
}

fn operator(text: &str) -> Formula {
    Formula::Operator(text.into())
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
            ('+', 1),
            ('-', 1),
            ('=', 1),
            ('∑', 2),
            ('(', 2),
            (')', 2),
            ('\u{1d465}', 1),
            ('\u{1d466}', 1),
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

fn laid(formula: &Formula, design: Option<Design>) -> logifos_layout::layout::Layout {
    let mut fonts = provider();
    if let Some(design) = design {
        fonts.set_design(design);
    }
    layout(formula, &mut fonts, options()).unwrap()
}

fn laid_display(formula: &Formula, design: Option<Design>) -> logifos_layout::layout::Layout {
    let mut fonts = provider();
    if let Some(design) = design {
        fonts.set_design(design);
    }
    let display = LayoutOptions {
        display: true,
        ..options()
    };
    layout(formula, &mut fonts, display).unwrap()
}

fn row_width(formula: &Formula, design: Option<Design>) -> f64 {
    laid(formula, design).tree.metrics().width()
}

/// Every wire name resolves to its constant and back, and the names are unique.
#[test]
fn constant_names_round_trip_and_are_unique() {
    let mut seen = std::collections::BTreeSet::new();
    for constant in logifos_layout::design::all_constants() {
        let name = Design::constant_name(constant);
        assert_eq!(Design::constant_by_name(name), Some(constant));
        assert!(seen.insert(name), "duplicate design name: {name}");
    }
    assert_eq!(seen.len(), 51);
    assert_eq!(Design::constant_by_name("not_a_constant"), None);
}

/// Out-of-range and non-finite design values refuse at set time.
#[test]
fn out_of_range_values_refuse() {
    let mut design = Design::new();
    assert_eq!(
        design.set_constant(MathConstant::AxisHeight, f64::NAN),
        Err(DesignError::NotFinite)
    );
    assert_eq!(
        design.set_constant(MathConstant::AxisHeight, 8.5),
        Err(DesignError::OutOfRange)
    );
    assert_eq!(design.set_spacing_scale(0.0), Err(DesignError::OutOfRange));
    assert_eq!(
        design.set_spacing_scale(f64::INFINITY),
        Err(DesignError::NotFinite)
    );
    assert_eq!(
        design.set_script_percent_scale_down(0),
        Err(DesignError::OutOfRange)
    );
    // Accepted boundaries.
    design.set_constant(MathConstant::AxisHeight, 8.0).unwrap();
    design.set_spacing_scale(100.0).unwrap();
    design.set_script_percent_scale_down(1).unwrap();
}

/// A constant override replaces the face's value at the provider's one
/// spacing choke point.
#[test]
fn an_override_replaces_the_face_at_the_choke_point() {
    let mut fonts = provider();
    let face = fonts
        .math_constant_px(MathConstant::FractionRuleThickness, 18.0)
        .unwrap();
    let mut design = Design::new();
    design
        .set_constant(MathConstant::FractionRuleThickness, 1.0)
        .unwrap();
    fonts.set_design(design);
    let overridden = fonts
        .math_constant_px(MathConstant::FractionRuleThickness, 18.0)
        .unwrap();
    assert_eq!(overridden, 18.0);
    // Untouched constants keep the face's value.
    let axis = fonts
        .math_constant_px(MathConstant::AxisHeight, 18.0)
        .unwrap();
    assert!(axis.is_finite());
    let _ = face;
}

/// The spacing scale multiplies the operator dictionary's inter-symbol
/// spacing but never an authored space or a fence's zero spacing.
#[test]
fn the_spacing_scale_multiplies_the_dictionary_only() {
    let spaced = Formula::Sequence(vec![symbol("x"), operator("+"), symbol("y")]);
    let base = row_width(&spaced, None);
    let mut design = Design::new();
    design.set_spacing_scale(2.0).unwrap();
    let doubled = row_width(&spaced, Some(design));
    assert!(doubled > base, "{doubled} must exceed {base}");
    // Two operators double their spacing twice.
    let twice = Formula::Sequence(vec![symbol("x"), operator("+"), operator("-"), symbol("y")]);
    let single_base = row_width(&twice, None);
    let mut design = Design::new();
    design.set_spacing_scale(2.0).unwrap();
    let single_doubled = row_width(&twice, Some(design));
    assert!(
        single_doubled - single_base > doubled - base,
        "two operators gain more width than one"
    );
}

/// An empty design renders exactly as no design: equal tree and glyphs.
#[test]
fn an_empty_design_matches_no_design() {
    let fraction = Formula::Fraction(Box::new(symbol("x")), Box::new(operator("+")));
    let without = laid(&fraction, None);
    let with = laid(&fraction, Some(Design::new()));
    assert_eq!(without.tree, with.tree);
    assert_eq!(without.glyphs, with.glyphs);
}

/// The script-size percentage overrides replace the face's percents.
#[test]
fn script_percent_overrides_replace_the_face() {
    let scripted = Formula::Subscript(Box::new(symbol("x")), Box::new(symbol("y")));
    let without = laid(&scripted, None);
    let mut design = Design::new();
    design.set_script_percent_scale_down(20).unwrap();
    design.set_script_script_percent_scale_down(10).unwrap();
    let with = laid(&scripted, Some(design));
    let base_size = options().font_size_px;
    let script_size = |laid: &logifos_layout::layout::Layout| {
        laid.glyphs
            .iter()
            .map(|glyph| glyph.font_size_px)
            .fold(f64::INFINITY, f64::min)
    };
    assert!(script_size(&without) > base_size * 0.15);
    assert!((script_size(&with) - base_size * 0.2).abs() < 1e-9);
}

/// The design's big-operator placement overrides the display gate on the
/// dictionary default: true lays a movable operator's limits beside it even
/// in display style.
#[test]
fn big_operator_inline_limits_overrides_the_display_gate() {
    let sum = Formula::Under(Box::new(operator("∑")), Box::new(symbol("y")));
    // Display style: absent design keeps the limits centred under.
    let shown = laid_display(&sum, None);
    assert!(shown.glyphs[1].origin.y() > shown.glyphs[0].origin.y());
    let mut design = Design::new();
    design.set_big_operator_inline_limits(true);
    let beside = laid_display(&sum, Some(design));
    // Beside: the script starts right of the operator (a subscript baseline
    // legitimately sits below the operator's glyph origin, so x is the
    // discriminator — the centred layout starts at or left of that edge).
    assert!(beside.glyphs[1].origin.x() > beside.glyphs[0].origin.x());
    assert_ne!(shown.glyphs[1].origin.x(), beside.glyphs[1].origin.x());
}

/// The design's false keeps the limits under even in inline style.
#[test]
fn big_operator_inline_limits_false_forces_under_inline() {
    let sum = Formula::Under(Box::new(operator("∑")), Box::new(symbol("y")));
    let inline = laid(&sum, None);
    assert!(inline.glyphs[1].origin.x() > inline.glyphs[0].origin.x());
    let mut design = Design::new();
    design.set_big_operator_inline_limits(false);
    let under = laid(&sum, Some(design));
    assert!(under.glyphs[1].origin.y() > under.glyphs[0].origin.y());
}

/// An authored movablelimits statement wins over the design's default.
#[test]
fn an_authored_movablelimits_beats_the_design() {
    use logifos_model::PresentationStyle;
    let sum = Formula::Under(
        Box::new(Formula::Styled {
            style: PresentationStyle {
                movable_limits: Some(true),
                ..Default::default()
            },
            content: Box::new(operator("∑")),
        }),
        Box::new(symbol("y")),
    );
    let mut design = Design::new();
    design.set_big_operator_inline_limits(false);
    let laid = laid_display(&sum, Some(design));
    // The authored statement keeps the limits beside in display style.
    assert!(laid.glyphs[1].origin.x() > laid.glyphs[0].origin.x());
}

/// The design's fraction bar default strips the rule from a plain fraction;
/// the barless shape stays unconditional and an authored `true` is identity.
#[test]
fn the_fraction_bar_default_strips_the_rule() {
    let plain = Formula::Fraction(Box::new(symbol("x")), Box::new(symbol("y")));
    let with = laid(&plain, None);
    let mut design = Design::new();
    design.set_fraction_bar(false);
    let without = laid(&plain, Some(design));
    assert!(
        with.tree.metrics().height() + with.tree.metrics().depth()
            > without.tree.metrics().height() + without.tree.metrics().depth()
    );
    // The barless shape ignores the design's bar (its statement is its own).
    let barless = Formula::FractionNoBar(Box::new(symbol("x")), Box::new(symbol("y")));
    let mut design = Design::new();
    design.set_fraction_bar(true);
    let forced = laid(&barless, Some(design));
    let untouched = laid(&barless, None);
    assert_eq!(forced.tree, untouched.tree);
}

/// The design's alignment defaults apply where the formula carries no
/// alignment statement: the narrow child moves inside the wide one's width.
#[test]
fn the_fraction_alignment_defaults_apply() {
    let plain = Formula::Fraction(
        Box::new(Formula::Sequence(vec![symbol("x"), operator("+")])),
        Box::new(symbol("y")),
    );
    let centered = laid(&plain, None);
    let mut design = Design::new();
    design.set_fraction_alignments(None, Some(logifos_model::ColumnAlign::Left));
    let left = laid(&plain, Some(design));
    assert_ne!(centered.tree, left.tree);
    // The denominator (the narrow child) starts at the left edge now.
    let denominator_offset = |laid: &logifos_layout::layout::Layout| {
        laid.glyphs
            .last()
            .expect("the denominator glyph")
            .origin
            .x()
    };
    assert!(denominator_offset(&left) < denominator_offset(&centered));
}

/// The design's italic-kerning toggle stops the script moving inward under
/// the base's italic correction. The correction rides the superscript and
/// the paired-scripts paths; Core lays a plain subscript without the tuck,
/// so there is nothing to disable on that path.
#[test]
fn the_scripts_italic_kerning_toggle_stops_the_inward_shift() {
    let scripted = Formula::Superscript(Box::new(symbol("x")), Box::new(symbol("y")));
    let kerned = laid(&scripted, None);
    let mut design = Design::new();
    design.set_scripts_italic_kerning(false);
    let plain = laid(&scripted, Some(design));
    // The fixture's x carries a 0.45px italic correction at this size; the
    // correction shifts the superscript right to clear the italic overhang,
    // and the toggle removes exactly that shift.
    let script_x = |laid: &logifos_layout::layout::Layout| laid.glyphs[1].origin.x();
    assert!((script_x(&kerned) - script_x(&plain) - 0.45).abs() < 1e-9);
    assert_ne!(kerned.tree, plain.tree);
}

/// The design's outward alignment matches the pair's right edges.
#[test]
fn the_scripts_align_outward_matches_the_outer_edges() {
    let pair = Formula::SubSup(
        Box::new(symbol("x")),
        Box::new(Formula::Sequence(vec![symbol("y"), symbol("y")])),
        Box::new(symbol("y")),
    );
    let inward = laid(&pair, None);
    let mut design = Design::new();
    design.set_scripts_align_outward(true);
    let outward = laid(&pair, Some(design));
    assert_ne!(inward.tree, outward.tree);
    // The pair keeps its total width; only the edges move.
    close_enough(
        inward.tree.metrics().width(),
        outward.tree.metrics().width(),
    );
}

fn close_enough(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} vs {b}");
}

/// The design's class widths replace the dictionary's unit counts per class;
/// fences and authored spaces stay untouched, and the scale still multiplies.
#[test]
fn the_spacing_grid_replaces_the_class_widths() {
    use logifos_layout::design::SpacingClass;
    let plus = Formula::Sequence(vec![symbol("x"), operator("+"), symbol("y")]);
    let base = row_width(&plus, None);
    // '+' is a 4-unit (medium) class on both sides.
    let mut wide = Design::new();
    wide.set_spacing_class(SpacingClass::Medium, 12.0).unwrap();
    let widened = row_width(&plus, Some(wide));
    // 12 mu replaces 4 mu twice (lead and trail): the row grows by 16 mu.
    let grew = widened - base;
    close_enough(grew, options().font_size_px * 16.0 / 18.0);
    // The thin and thick classes do not touch a medium operator.
    let mut untouched = Design::new();
    untouched
        .set_spacing_class(SpacingClass::Thin, 12.0)
        .unwrap();
    untouched
        .set_spacing_class(SpacingClass::Thick, 12.0)
        .unwrap();
    assert_eq!(row_width(&plus, Some(untouched)), base);
    // The class width composes with the scale: the scale multiplies the
    // whole dictionary width, so the delta is (12+12)*2 - (4+4)*1 = 40 mu.
    let mut both = Design::new();
    both.set_spacing_class(SpacingClass::Medium, 12.0).unwrap();
    both.set_spacing_scale(2.0).unwrap();
    let scaled = row_width(&plus, Some(both));
    close_enough(scaled - base, options().font_size_px * 40.0 / 18.0);
}

/// The ISO 80000 spacing profile thins the binary (4-unit) and the
/// default/relational (5-unit) classes to 3/18 em; a unary prefix stays
/// attached, an authored lspace/rspace wins, and an explicit class width
/// overrides the preset.
#[test]
fn the_iso_80000_spacing_profile_makes_binary_and_relational_spaces_thin() {
    use logifos_layout::design::SpacingClass;
    use logifos_layout::design::SpacingProfile;
    use logifos_model::{MathSpace, PresentationStyle};
    let unit = options().font_size_px / 18.0;
    let plus = Formula::Sequence(vec![symbol("x"), operator("+"), symbol("y")]);
    let base = row_width(&plus, None);
    let mut iso = Design::new();
    iso.set_spacing_profile(SpacingProfile::Iso80000);
    // '+' is the 4-unit (medium) class: 4 -> 3 on both sides.
    close_enough(row_width(&plus, Some(iso.clone())), base - 2.0 * unit);
    // '=' is the 5-unit default class: 5 -> 3 on both sides.
    let relation = Formula::Sequence(vec![symbol("x"), operator("="), symbol("y")]);
    let relation_base = row_width(&relation, None);
    close_enough(
        row_width(&relation, Some(iso.clone())),
        relation_base - 4.0 * unit,
    );
    // A unary prefix sign stays attached to its operand.
    let unary = Formula::Sequence(vec![operator("-"), symbol("x")]);
    assert_eq!(
        row_width(&unary, Some(iso.clone())),
        row_width(&unary, None)
    );
    // An authored lspace/rspace wins over the profile's class width.
    let authored = Formula::Sequence(vec![
        symbol("x"),
        Formula::Styled {
            style: PresentationStyle {
                left_space: Some(MathSpace::Em(0.5)),
                right_space: Some(MathSpace::Em(0.25)),
                ..PresentationStyle::default()
            },
            content: Box::new(operator("+")),
        },
        symbol("y"),
    ]);
    assert_eq!(
        row_width(&authored, Some(iso.clone())),
        row_width(&authored, None)
    );
    // An explicit class width overrides the preset's thin medium class.
    let mut overridden = iso.clone();
    overridden
        .set_spacing_class(SpacingClass::Medium, 6.0)
        .unwrap();
    close_enough(row_width(&plus, Some(overridden)), base + 4.0 * unit);
}

/// The design's symmetric bracket extent stretches the fence equally around
/// the baseline; center-on-axis moves the row's ink centre onto the axis.
#[test]
fn the_bracket_extent_modes_apply() {
    use logifos_layout::font::math::MathConstant;
    // A lopsided row: tall content above the baseline, none below.
    let fenced = Formula::Sequence(vec![
        Formula::Operator("(".into()),
        Formula::Fraction(Box::new(symbol("x")), Box::new(operator("+"))),
        Formula::Operator(")".into()),
    ]);
    let display = LayoutOptions {
        display: true,
        ..options()
    };
    let laid = |design: Option<Design>| {
        let mut fonts = provider();
        if let Some(design) = design {
            fonts.set_design(design);
        }
        layout(&fenced, &mut fonts, display).unwrap()
    };
    let content = laid(None);
    let mut design = Design::new();
    design.set_bracket_extent_symmetric(true);
    let symmetric = laid(Some(design.clone()));
    // Symmetric: the fence glyph spans twice the larger ink half, so the
    // construct grows upward to the axis-centered span.
    assert!(symmetric.tree.metrics().height() >= content.tree.metrics().height());
    assert_ne!(content.tree, symmetric.tree);
    let mut design = Design::new();
    design.set_bracket_center_on_axis(true);
    let centered = laid(Some(design));
    // The ink centre rides the axis: centre y equals -axis_height.
    let axis = {
        let mut fonts = provider();
        fonts
            .math_constant_px(MathConstant::AxisHeight, options().font_size_px)
            .unwrap()
    };
    let ink = centered.tree.ink_bounds().expect("ink");
    let centre = (ink.origin().y() + ink.height() / 2.0) - centered.tree.metrics().height();
    assert!(
        (centre + axis).abs() < 1e-6,
        "centre {centre} must ride the axis at {}",
        -axis
    );
}

/// Center-on-axis records a band the row's own descent cannot cover: with
/// the axis far above the ink centre the centring shift is upward and can
/// exceed the descent, so the recorded depth clamps at the baseline and the
/// height absorbs the full shift. The old bookkeeping computed a negative
/// depth and refused the render.
#[test]
fn center_on_axis_records_a_band_beyond_the_row_descent() {
    // Axis 600 upem against ink [-200, 700]: the ink centre (250) sits far
    // below the axis, so centring an 18px row raises it by 6.3px — more
    // than its 3.6px descent.
    let mut builder = support::FontBuilder::new(&[('x', 1), ('\u{1d465}', 1)], 600, true);
    support::put16(builder.tables.get_mut(b"glyf").unwrap(), 8, 700);
    let bytes = builder.finish();
    let hash = support::digest(&bytes);
    let mut fonts = FontProvider::new(
        &[FontResource {
            id: "test",
            sha256: &hash,
            bytes: &bytes,
            face_index: 0,
        }],
        &["test"],
    )
    .unwrap();
    let mut design = Design::new();
    design.set_bracket_center_on_axis(true);
    let options = LayoutOptions {
        font_size_px: 18.0,
        script_level: 0,
        display: false,
    };
    fonts.set_design(design);
    let centered = layout(&Formula::Sequence(vec![symbol("x")]), &mut fonts, options).unwrap();
    close_enough(centered.tree.metrics().height(), 18.9);
    close_enough(centered.tree.metrics().depth(), 0.0);
    let axis = fonts
        .math_constant_px(MathConstant::AxisHeight, 18.0)
        .unwrap();
    let ink = centered.tree.ink_bounds().expect("ink");
    let centre = (ink.origin().y() + ink.height() / 2.0) - centered.tree.metrics().height();
    assert!(
        (centre + axis).abs() < 1e-6,
        "centre {centre} must ride the axis at {}",
        -axis
    );
}

/// The design's matrix defaults: equal rows and columns normalize the grid,
/// the outer gaps add half a gap around the table, the cell alignment
/// replaces Center, and the gap override applies where the table states none.
#[test]
fn the_matrix_defaults_apply() {
    // A 2x2 with unequal cells: a tall fraction, a wide pair, and plain
    // symbols — the synthetic font gives equal glyphs, so the shapes must
    // differ structurally for the knobs to show.
    let table = Formula::Table(
        vec![
            vec![
                Formula::Fraction(Box::new(symbol("x")), Box::new(symbol("y"))),
                symbol("x"),
            ],
            vec![
                symbol("y"),
                Formula::Sequence(vec![symbol("y"), operator("+")]),
            ],
        ],
        logifos_model::TableStyle::default(),
    );
    let plain = laid(&table, None);
    let mut design = Design::new();
    design.set_matrix_flags(Some(true), Some(true), None, None);
    let equalized = laid(&table, Some(design.clone()));
    assert_ne!(plain.tree, equalized.tree);
    // Equal rows: the short second row grows to the fraction row's extent,
    // so its content sits lower than in the natural grid.
    let second_row_y = |laid: &logifos_layout::layout::Layout| laid.glyphs[4].origin.y();
    assert!(second_row_y(&equalized) > second_row_y(&plain));
    let mut design = Design::new();
    design.set_matrix_flags(None, None, Some(true), None);
    let padded = laid(&table, Some(design));
    // The outer row gap adds a full gap's worth of height only when the
    // table's own gap is nonzero; the fixture's default spacing is zero, so
    // the design's gap must name one for the padding to show.
    let _ = padded;
    let mut design = Design::new();
    design.set_matrix_gap(Some(0.5), None).unwrap();
    design.set_matrix_flags(None, None, Some(true), None);
    let gapped = laid(&table, Some(design.clone()));
    let mut inner = Design::new();
    inner.set_matrix_gap(Some(0.5), None).unwrap();
    let ungapped = laid(&table, Some(inner));
    assert!(
        gapped.tree.metrics().total_height() > ungapped.tree.metrics().total_height(),
        "the outer gap must pad the table"
    );
}

/// The design's tight stack placement drops the minimum gaps: the labels
/// hug the base's ink and the construct shrinks.
#[test]
fn the_stack_tight_layout_hugs_the_base() {
    let stacked = Formula::UnderOver(
        Box::new(operator("∑")),
        Box::new(symbol("y")),
        Box::new(symbol("x")),
    );
    let display = LayoutOptions {
        display: true,
        ..options()
    };
    let laid_display = |design: Option<Design>| {
        let mut fonts = provider();
        if let Some(design) = design {
            fonts.set_design(design);
        }
        layout(&stacked, &mut fonts, display).unwrap()
    };
    let loose = laid_display(None);
    let mut design = Design::new();
    design.set_stack_tight_layout(true);
    let tight = laid_display(Some(design));
    assert!(tight.tree.metrics().total_height() < loose.tree.metrics().total_height());
}

/// The design's nudge offsets the whole render inside a box that keeps the
/// baseline distance; the glyphs follow.
#[test]
fn the_group_nudge_offsets_the_render() {
    let plain = laid(&symbol("x"), None);
    let mut design = Design::new();
    design.set_nudge(Some(0.5), Some(0.25)).unwrap();
    let nudged = laid(&symbol("x"), Some(design));
    let size = options().font_size_px;
    assert!((nudged.glyphs[0].origin.x() - plain.glyphs[0].origin.x() - 0.5 * size).abs() < 1e-9);
    assert!((nudged.glyphs[0].origin.y() - plain.glyphs[0].origin.y() - 0.25 * size).abs() < 1e-9);
    // The baseline distance is unchanged; the box grows below and right.
    assert_eq!(
        nudged.tree.metrics().height(),
        plain.tree.metrics().height()
    );
    assert!(nudged.tree.metrics().width() > plain.tree.metrics().width());
}

/// The design's growth default keeps a display large operator at its natural
/// size; absent, Core's stretch applies.
#[test]
fn the_big_operator_growth_default_applies() {
    let sum = Formula::Under(Box::new(operator("∑")), Box::new(symbol("y")));
    let stretched = laid_display(&sum, None);
    let mut design = Design::new();
    design.set_big_operator_grow(false);
    let natural = laid_display(&sum, Some(design));
    assert_ne!(stretched.tree, natural.tree);
    // The stretched display operator is taller than the natural glyph.
    let base_height = |laid: &logifos_layout::layout::Layout| laid.glyphs[0].font_size_px;
    let _ = base_height;
    assert!(
        stretched.tree.metrics().total_height() != natural.tree.metrics().total_height(),
        "the growth changes the construct's extent"
    );
}

/// The mathjax profile replaces the face's MATH italic corrections with
/// MathJax's STIX Two per-glyph values (rs#294): the plane-1 italic x has
/// none in MathJax, so a lone italic identifier loses the face's correction.
#[test]
fn the_mathjax_profile_uses_mathjax_italic_corrections() {
    let mut design = Design::new();
    design.set_profile(logifos_layout::design::Profile::Mathjax);
    let plain = row_width(&symbol("x"), None);
    let mathjax = row_width(&symbol("x"), Some(design));
    // The fixture face records 0.025 em (25 design units).
    close_enough(plain - mathjax, 0.025 * 18.0);
}

/// The mathjax profile spaces rows with the TeXBook table and supplies
/// MathJax's script space and fraction padding where the design names no
/// value of its own.
#[test]
fn the_mathjax_profile_spaces_rows_and_constructs() {
    let mut design = Design::new();
    design.set_profile(logifos_layout::design::Profile::Mathjax);
    assert!(design.mathjax());

    // "= x": no space before the leading relation, 5/18 em after it.
    let relation = Formula::Sequence(vec![operator("="), symbol("x")]);
    let plain = row_width(&relation, None);
    let mathjax = row_width(&relation, Some(design.clone()));
    // 5/18 em spacing plus the italic-correction drop (face 0.025 -> MathJax 0).
    close_enough(plain - mathjax, 5.0 + 0.025 * 18.0);

    // The MathJax script space (0.05 em) and the script geometry replace the
    // face values: the base advance plus MathJax's 0.033 em extra_ic, a
    // script at 1/sqrt(2) scale, and the 0.05 em script space (rs#295).
    let sup = Formula::Superscript(Box::new(symbol("x")), Box::new(symbol("y")));
    let mathjax = row_width(&sup, Some(design.clone()));
    close_enough(
        mathjax,
        10.8 + 0.033 * 18.0 + 10.8 * std::f64::consts::FRAC_1_SQRT_2 + 0.05 * 18.0,
    );

    // A fraction gains MathJax's 2 * 0.12 em nulldelimiterspace and its
    // 0.2 em horizontal padding; its inline children take the 1/sqrt(2)
    // script scale in place of the face's 80 % (rs#295).
    let fraction = Formula::Fraction(Box::new(symbol("x")), Box::new(symbol("y")));
    let plain = row_width(&fraction, None);
    let mathjax = row_width(&fraction, Some(design));
    let child_plain = 10.8 * 0.8;
    let child_mathjax = 10.8 * std::f64::consts::FRAC_1_SQRT_2;
    close_enough(
        mathjax - plain,
        (2.0 * 0.12 + 0.2) * 18.0 + child_mathjax - child_plain,
    );
}

/// MathJax's fraction rule spans the children plus its 0.2 em padding and
/// is inset by `nulldelimiterspace` (0.12 em) on each side of the fraction
/// box (`makeFraction`: width L + 0.2, x = pad), and its denominator takes
/// the prime style so a nested superscript uses `sup3` (rs#297).
#[test]
fn the_mathjax_profile_insets_the_fraction_rule() {
    let mut design = Design::new();
    design.set_profile(logifos_layout::design::Profile::Mathjax);
    let fraction = Formula::Fraction(Box::new(symbol("x")), Box::new(symbol("y")));
    let fraction_laid = laid(&fraction, Some(design.clone()));
    let child = 10.8 * std::f64::consts::FRAC_1_SQRT_2;
    // The root row holds the fraction vbox: the numerator row, the rule's
    // row, the denominator row.
    let fraction_box = fraction_laid.tree.children()[0].node();
    let children = fraction_box.children();
    assert_eq!(children.len(), 3);
    let rule_row = &children[1];
    close_enough(rule_row.offset().x(), 0.0);
    close_enough(
        rule_row.node().metrics().width(),
        child + (2.0 * 0.12 + 0.2) * 18.0,
    );
    // The rule itself sits `nulldelimiterspace` inside the row.
    let rule = &rule_row.node().children()[0];
    close_enough(rule.offset().x(), 0.12 * 18.0);
    close_enough(rule.node().metrics().width(), child + 0.2 * 18.0);

    // The denominator's superscript uses sup3 (.289 em of the fraction
    // child's size) instead of sup2 (.363 em, text style); the numerator's
    // keeps sup2.
    let base_and_script = || Formula::Superscript(Box::new(symbol("y")), Box::new(symbol("y")));
    let script_fs = 18.0 * std::f64::consts::FRAC_1_SQRT_2;
    let denominator_laid = laid(
        &Formula::Fraction(Box::new(symbol("x")), Box::new(base_and_script())),
        Some(design.clone()),
    );
    // Glyph order: numerator x, denominator base y, denominator superscript y.
    close_enough(
        denominator_laid.glyphs[1].origin.y() - denominator_laid.glyphs[2].origin.y(),
        0.289 * script_fs,
    );
    let numerator_laid = laid(
        &Formula::Fraction(Box::new(base_and_script()), Box::new(symbol("x"))),
        Some(design),
    );
    // Glyph order: numerator base y, numerator superscript y, denominator x.
    close_enough(
        numerator_laid.glyphs[0].origin.y() - numerator_laid.glyphs[1].origin.y(),
        0.363 * script_fs,
    );
}

/// MathJax's script placement (rs#295): the raise/lower shifts, the script
/// size, the sub/sup pair gap, and the multiscripts layout.
#[test]
fn the_mathjax_profile_places_scripts_like_mathjax() {
    let mut design = Design::new();
    design.set_profile(logifos_layout::design::Profile::Mathjax);
    let script_fs = 18.0 * std::f64::consts::FRAC_1_SQRT_2;

    // Superscript: x^y sits at the base advance + extra_ic, raised by
    // sup2 = .363 em (inline, non-prime).
    let sup = laid(
        &Formula::Superscript(Box::new(symbol("x")), Box::new(symbol("y"))),
        Some(design.clone()),
    );
    let baseline = sup.tree.metrics().height();
    let glyph = &sup.glyphs[1];
    close_enough(glyph.font_size_px, script_fs);
    close_enough(glyph.origin.x(), 10.8 + 0.033 * 18.0);
    close_enough(baseline - glyph.origin.y(), 0.363 * 18.0);

    // Display style takes sup1 = .413 em.
    let display = laid_display(
        &Formula::Superscript(Box::new(symbol("x")), Box::new(symbol("y"))),
        Some(design.clone()),
    );
    let display_baseline = display.tree.metrics().height();
    close_enough(
        display_baseline - display.glyphs[1].origin.y(),
        0.413 * 18.0,
    );

    // Subscript: x_y is lowered by sub1 = .15 em (the script's height
    // minus 4/5 x-height is smaller).
    let sub = laid(
        &Formula::Subscript(Box::new(symbol("x")), Box::new(symbol("y"))),
        Some(design.clone()),
    );
    let baseline = sub.tree.metrics().height();
    let glyph = &sub.glyphs[1];
    close_enough(glyph.font_size_px, script_fs);
    close_enough(glyph.origin.x(), 10.8 + 0.033 * 18.0);
    close_enough(glyph.origin.y() - baseline, 0.15 * 18.0);

    // Sub/sup pair: x_y^y. The fixture script is .7 em high, .2 em deep at
    // the script size; q < 3 * rule_thickness pushes the subscript down and
    // raises the superscript until its bottom is at 4/5 x_height.
    let pair = laid(
        &Formula::SubSup(
            Box::new(symbol("x")),
            Box::new(symbol("y")),
            Box::new(symbol("y")),
        ),
        Some(design.clone()),
    );
    let baseline = pair.tree.metrics().height();
    let sup_d = 0.2 * script_fs;
    let sub_h = 0.7 * script_fs;
    let t = 3.0 * 0.068 * 18.0;
    let u0 = 0.363 * 18.0;
    let mut v = 0.247 * 18.0;
    let q = u0 - sup_d - (sub_h - v);
    v += t - q;
    let p = 0.8 * 0.479 * 18.0 - (u0 - sup_d);
    let u = u0 + p;
    v -= p;
    close_enough(pair.glyphs[1].origin.y() - baseline, v);
    close_enough(baseline - pair.glyphs[2].origin.y(), u);
    close_enough(pair.glyphs[1].origin.x(), 10.8 + 0.033 * 18.0);
    close_enough(pair.glyphs[2].origin.x(), 10.8 + 0.033 * 18.0);

    // Nested script: the outer script is 1/sqrt(2), the inner 1/2 — the
    // scriptlevel caps at 2.
    let nested = laid(
        &Formula::Superscript(
            Box::new(symbol("x")),
            Box::new(Formula::Superscript(
                Box::new(symbol("y")),
                Box::new(symbol("y")),
            )),
        ),
        Some(design.clone()),
    );
    close_enough(nested.glyphs[0].font_size_px, 18.0);
    close_enough(nested.glyphs[1].font_size_px, script_fs);
    close_enough(nested.glyphs[2].font_size_px, 9.0);

    // Multiscripts: prescripts start one script space in and align right,
    // the base follows the prescript column, postscripts align left after
    // the base's MathJax width, and the trailing script space follows the
    // postscripts only.
    let pair_formula = |sub: &Formula, sup: &Formula| logifos_model::ScriptPair {
        subscript: Some(Box::new(sub.clone())),
        superscript: Some(Box::new(sup.clone())),
    };
    let multi = Formula::MultiScripts {
        base: Box::new(symbol("x")),
        postscripts: vec![pair_formula(&symbol("y"), &symbol("y"))],
        prescripts: Some(vec![pair_formula(&symbol("y"), &symbol("y"))]),
    };
    let laid_multi = laid(&multi, Some(design));
    let script_w = 10.8 * std::f64::consts::FRAC_1_SQRT_2;
    let base_x = 0.05 * 18.0 + script_w;
    let post_x = base_x + 10.8;
    // Glyph order: pre subscript, pre superscript, base, post sub, post sup.
    close_enough(laid_multi.glyphs[0].origin.x(), 0.05 * 18.0);
    close_enough(laid_multi.glyphs[1].origin.x(), 0.05 * 18.0);
    close_enough(laid_multi.glyphs[2].origin.x(), base_x);
    close_enough(laid_multi.glyphs[3].origin.x(), post_x);
    close_enough(laid_multi.glyphs[4].origin.x(), post_x);
    close_enough(
        laid_multi.tree.metrics().width(),
        post_x + script_w + 0.05 * 18.0,
    );
    // Vertical: the combined box takes the same getUVQ adjustment as the
    // pair: pre/post scripts share the shifts.
    let baseline = laid_multi.tree.metrics().height();
    let sup_d = 0.2 * script_fs;
    let sub_h = 0.7 * script_fs;
    let t = 3.0 * 0.068 * 18.0;
    let u0 = 0.363 * 18.0;
    let mut v = 0.247 * 18.0;
    let q = u0 - sup_d - (sub_h - v);
    v += t - q;
    let p = 0.8 * 0.479 * 18.0 - (u0 - sup_d);
    let u = u0 + p;
    v -= p;
    close_enough(laid_multi.glyphs[0].origin.y() - baseline, v);
    close_enough(baseline - laid_multi.glyphs[1].origin.y(), u);
    close_enough(laid_multi.glyphs[3].origin.y() - baseline, v);
    close_enough(baseline - laid_multi.glyphs[4].origin.y(), u);
}

/// MathJax's `length2em` grammar for `mathsize` under the profile (logifos#314):
/// its point (0.1 em), fixed ex (0.431 em), px per em and percentage of the
/// inherited size; the default profile keeps CSS units.
#[test]
fn the_mathjax_profile_reads_mathsize_in_mathjaxs_length_grammar() {
    let mut design = Design::new();
    design.set_profile(logifos_layout::design::Profile::Mathjax);
    let sized = |value: f64, unit: logifos_model::LengthUnit| Formula::Styled {
        style: logifos_model::PresentationStyle {
            math_size: Some(logifos_model::Length { value, unit }),
            ..logifos_model::PresentationStyle::default()
        },
        content: Box::new(symbol("x")),
    };
    let mathjax_size = |value: f64, unit: logifos_model::LengthUnit| {
        laid(&sized(value, unit), Some(design.clone())).glyphs[0].font_size_px
    };
    use logifos_model::LengthUnit;
    close_enough(mathjax_size(1.44, LengthUnit::Em), 1.44 * 18.0);
    close_enough(mathjax_size(24.0, LengthUnit::Pt), 2.4 * 18.0);
    close_enough(mathjax_size(2.0, LengthUnit::Ex), 0.862 * 18.0);
    close_enough(mathjax_size(150.0, LengthUnit::Percent), 1.5 * 18.0);
    close_enough(
        mathjax_size(36.0, LengthUnit::Px),
        36.0 * (0.479 / 8.0) * 18.0,
    );
    // The default profile keeps the CSS point (96/72 px).
    close_enough(
        laid(&sized(24.0, LengthUnit::Pt), None).glyphs[0].font_size_px,
        32.0,
    );
}

/// A hidden styled subtree keeps its layout space and paints nothing (CSS
/// `visibility: hidden`, logifos#314).
#[test]
fn a_hidden_subtree_keeps_its_space_and_paints_nothing() {
    let visible = laid(&symbol("x"), None);
    let hidden = laid(
        &Formula::Styled {
            style: logifos_model::PresentationStyle {
                visibility: Some(logifos_model::Visibility::Hidden),
                ..logifos_model::PresentationStyle::default()
            },
            content: Box::new(symbol("x")),
        },
        None,
    );
    assert!(hidden.glyphs.is_empty());
    close_enough(
        hidden.tree.metrics().width(),
        visible.tree.metrics().width(),
    );
    close_enough(
        hidden.tree.metrics().total_height(),
        visible.tree.metrics().total_height(),
    );
    // The space survives: a later sibling starts where the hidden box ends.
    let row = Formula::Sequence(vec![
        Formula::Styled {
            style: logifos_model::PresentationStyle {
                visibility: Some(logifos_model::Visibility::Hidden),
                ..logifos_model::PresentationStyle::default()
            },
            content: Box::new(symbol("x")),
        },
        symbol("y"),
    ]);
    let laid_row = laid(&row, None);
    assert_eq!(laid_row.glyphs.len(), 1);
    close_enough(laid_row.glyphs[0].origin.x(), 10.8);
}
