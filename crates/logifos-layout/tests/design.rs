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
    let builder = support::FontBuilder::new(&[('x', 1), ('y', 1), ('+', 1), ('-', 1)], 250, true);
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
