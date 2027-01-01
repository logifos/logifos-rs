//! Per-call design overrides: a request names MATH constants to replace the
//! face's own values, and scales the operator dictionary's inter-symbol
//! spacing. An absent entry keeps the face's value, so a design without
//! overrides renders exactly as no design at all.
//!
//! Overrides are recorded in em and scaled to the call's size at use, the
//! same way the face's design-unit values are. The wire spells each constant
//! by its snake_case name and refuses an unknown name or an out-of-range value
//! before layout runs.

use crate::font::math::MathConstant;
use std::collections::BTreeMap;
use std::fmt;

/// An override outside the range a MATH constant can meaningfully take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesignError {
    /// The value is not a finite number.
    NotFinite,
    /// The value is outside the accepted range for its parameter.
    OutOfRange,
}

impl fmt::Display for DesignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFinite => f.write_str("design value must be a finite number"),
            Self::OutOfRange => f.write_str("design value is outside its accepted range"),
        }
    }
}

impl std::error::Error for DesignError {}

/// The largest magnitude a constant override may take, in em. The constants
/// describe distances and shifts inside one glyph em; anything past this is
/// a unit confusion, not a design.
pub const MAX_CONSTANT_EM: f64 = 8.0;

/// The wire names of the 51 MathValueRecords, in `MathConstant` order.
const NAMES: [&str; 51] = [
    "math_leading",
    "axis_height",
    "accent_base_height",
    "flattened_accent_base_height",
    "subscript_shift_down",
    "subscript_top_max",
    "subscript_baseline_drop_min",
    "superscript_shift_up",
    "superscript_shift_up_cramped",
    "superscript_bottom_min",
    "superscript_baseline_drop_max",
    "sub_superscript_gap_min",
    "superscript_bottom_max_with_subscript",
    "space_after_script",
    "upper_limit_gap_min",
    "upper_limit_baseline_rise_min",
    "lower_limit_gap_min",
    "lower_limit_baseline_drop_min",
    "stack_top_shift_up",
    "stack_top_display_style_shift_up",
    "stack_bottom_shift_down",
    "stack_bottom_display_style_shift_down",
    "stack_gap_min",
    "stack_display_style_gap_min",
    "stretch_stack_top_shift_up",
    "stretch_stack_bottom_shift_down",
    "stretch_stack_gap_above_min",
    "stretch_stack_gap_below_min",
    "fraction_numerator_shift_up",
    "fraction_numerator_display_style_shift_up",
    "fraction_denominator_shift_down",
    "fraction_denominator_display_style_shift_down",
    "fraction_numerator_gap_min",
    "fraction_num_display_style_gap_min",
    "fraction_rule_thickness",
    "fraction_denominator_gap_min",
    "fraction_denom_display_style_gap_min",
    "skewed_fraction_horizontal_gap",
    "skewed_fraction_vertical_gap",
    "overbar_vertical_gap",
    "overbar_rule_thickness",
    "overbar_extra_ascender",
    "underbar_vertical_gap",
    "underbar_rule_thickness",
    "underbar_extra_descender",
    "radical_vertical_gap",
    "radical_display_style_vertical_gap",
    "radical_rule_thickness",
    "radical_extra_ascender",
    "radical_kern_before_degree",
    "radical_kern_after_degree",
];

/// The largest magnitude a spacing class may take, in mu.
pub const MAX_CLASS_MU: f64 = 18.0;

/// The largest line-breaking width accepted, in CSS pixels: a wider line has
/// no practical line width, so a larger value is a unit confusion.
pub const MAX_LINE_WIDTH_PX: f64 = 100_000.0;

/// MathJax's `output.displayOverflow` policy (rs#362): what a render does
/// when the formula is wider than the available line width
/// (`line_breaking.width_px`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DisplayOverflow {
    /// The natural width: content stays on one line and overflows the width
    /// (the default; byte-identical to a render without a width).
    #[default]
    Overflow,
    /// Shrink the emitted SVG uniformly so its viewport fits the width.
    Scale,
    /// Clip content at the width: the viewport ends there and the content
    /// beyond it is cut.
    Truncate,
    /// Break the formula into stacked lines at MathJax's break opportunities
    /// (the line-breaking path; `line_breaking.inline` is bypassed).
    LineBreak,
}

/// The operator dictionary's three space classes, by their unit widths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpacingClass {
    /// The 3-unit classes (the thin space of the dictionary).
    Thin,
    /// The 4-unit classes.
    Medium,
    /// The 5-unit classes (the thick space).
    Thick,
}

/// A named spacing preset: ISO 80000-1 7.1.3/7.2.1, where binary and
/// relational operators take thin (3/18 em) spaces and a unary sign stays
/// attached to its operand. An explicit class width or scale still overrides
/// the preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpacingProfile {
    Iso80000,
}

/// A named design preset: a coherent set of layout defaults a single design
/// field selects (logifos-rs#284). Explicit design fields still win.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    /// MathJax 4 (TeX rules): the TeX-class row spacing table, MathJax's
    /// TeX fraction parameters, and its script space.
    Mathjax,
}

/// The MATH-constant defaults a named profile supplies where the design
/// names none: MathJax's TeX parameters for the values that have a MATH
/// constant counterpart.
pub(crate) fn profile_constant(profile: Profile, constant: MathConstant) -> Option<f64> {
    match (profile, constant) {
        (Profile::Mathjax, MathConstant::AxisHeight) => Some(0.25),
        (Profile::Mathjax, MathConstant::SpaceAfterScript) => Some(0.05),
        _ => None,
    }
}

/// The operator-dictionary spacing settings one call carries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    pub scale: f64,
    pub thin_mu: Option<f64>,
    pub medium_mu: Option<f64>,
    pub thick_mu: Option<f64>,
}

/// Named replacements for a face's MATH constants, in em at the call's size.
#[derive(Debug, Clone, PartialEq)]
pub struct Design {
    constants: BTreeMap<MathConstant, f64>,
    profile: Option<Profile>,
    spacing_scale: f64,
    spacing_profile: Option<SpacingProfile>,
    script_percent_scale_down: Option<i16>,
    script_script_percent_scale_down: Option<i16>,
    big_operator_inline_limits: Option<bool>,
    big_operator_grow: Option<bool>,
    fraction_bar: Option<bool>,
    fraction_numerator_alignment: Option<logifos_model::ColumnAlign>,
    fraction_denominator_alignment: Option<logifos_model::ColumnAlign>,
    scripts_italic_kerning: Option<bool>,
    scripts_align_outward: Option<bool>,
    thin_mu: Option<f64>,
    medium_mu: Option<f64>,
    thick_mu: Option<f64>,
    bracket_extent_symmetric: Option<bool>,
    bracket_center_on_axis: Option<bool>,
    matrix_equal_row_heights: Option<bool>,
    matrix_equal_column_widths: Option<bool>,
    matrix_gap_outside_rows: Option<bool>,
    matrix_gap_outside_columns: Option<bool>,
    matrix_cell_alignment: Option<logifos_model::ColumnAlign>,
    matrix_row_gap_em: Option<f64>,
    matrix_column_gap_em: Option<f64>,
    stack_tight_layout: Option<bool>,
    nudge_x_em: Option<f64>,
    nudge_y_em: Option<f64>,
    explorer: bool,
    line_breaking_width_px: Option<f64>,
    line_breaking_inline: Option<bool>,
    display_overflow: DisplayOverflow,
}

impl Default for Design {
    fn default() -> Self {
        Self {
            constants: BTreeMap::new(),
            profile: None,
            spacing_scale: 1.0,
            spacing_profile: None,
            script_percent_scale_down: None,
            script_script_percent_scale_down: None,
            big_operator_inline_limits: None,
            big_operator_grow: None,
            fraction_bar: None,
            fraction_numerator_alignment: None,
            fraction_denominator_alignment: None,
            scripts_italic_kerning: None,
            scripts_align_outward: None,
            thin_mu: None,
            medium_mu: None,
            thick_mu: None,
            bracket_extent_symmetric: None,
            bracket_center_on_axis: None,
            matrix_equal_row_heights: None,
            matrix_equal_column_widths: None,
            matrix_gap_outside_rows: None,
            matrix_gap_outside_columns: None,
            matrix_cell_alignment: None,
            matrix_row_gap_em: None,
            matrix_column_gap_em: None,
            stack_tight_layout: None,
            nudge_x_em: None,
            nudge_y_em: None,
            explorer: false,
            line_breaking_width_px: None,
            line_breaking_inline: None,
            display_overflow: DisplayOverflow::Overflow,
        }
    }
}

impl Design {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a constant's value in em.
    ///
    /// # Errors
    ///
    /// Refuses a non-finite value or one beyond [`MAX_CONSTANT_EM`].
    pub fn set_constant(&mut self, constant: MathConstant, em: f64) -> Result<(), DesignError> {
        if !em.is_finite() {
            return Err(DesignError::NotFinite);
        }
        if em.abs() > MAX_CONSTANT_EM {
            return Err(DesignError::OutOfRange);
        }
        self.constants.insert(constant, em);
        Ok(())
    }

    /// The override for a constant, in em.
    pub fn constant(&self, constant: MathConstant) -> Option<f64> {
        self.constants.get(&constant).copied()
    }

    /// The number of constants overridden.
    pub fn constant_count(&self) -> usize {
        self.constants.len()
    }

    /// Replaces the face's script-size percentage.
    ///
    /// # Errors
    ///
    /// Refuses a percentage outside 1..=100, the range the MATH table's
    /// `MathPercentScaleDown` values are specified within.
    pub fn set_script_percent_scale_down(&mut self, percent: i16) -> Result<(), DesignError> {
        if !(1..=100).contains(&percent) {
            return Err(DesignError::OutOfRange);
        }
        self.script_percent_scale_down = Some(percent);
        Ok(())
    }

    /// Replaces the face's script-script-size percentage; same range.
    pub fn set_script_script_percent_scale_down(
        &mut self,
        percent: i16,
    ) -> Result<(), DesignError> {
        if !(1..=100).contains(&percent) {
            return Err(DesignError::OutOfRange);
        }
        self.script_script_percent_scale_down = Some(percent);
        Ok(())
    }

    /// The overridden script-size percentage, if the design names one.
    pub fn script_percent_scale_down(&self) -> Option<i16> {
        self.script_percent_scale_down
    }

    /// The overridden script-script-size percentage, if the design names one.
    pub fn script_script_percent_scale_down(&self) -> Option<i16> {
        self.script_script_percent_scale_down
    }

    /// Scales the operator dictionary's inter-symbol spacing.
    ///
    /// # Errors
    ///
    /// Refuses zero, a negative, a non-finite value, or one above 100.
    pub fn set_spacing_scale(&mut self, scale: f64) -> Result<(), DesignError> {
        if !scale.is_finite() {
            return Err(DesignError::NotFinite);
        }
        if !(0.0..=100.0).contains(&scale) || scale == 0.0 {
            return Err(DesignError::OutOfRange);
        }
        self.spacing_scale = scale;
        Ok(())
    }

    /// The multiplier applied to the dictionary's spacing; 1.0 by default.
    pub fn spacing_scale(&self) -> f64 {
        self.spacing_scale
    }

    /// Names the big operators' limit placement: `true` lays a movable
    /// operator's limits beside it in display style too, `false` lays them
    /// under in inline style too. An operator with an authored
    /// `movablelimits` keeps its own statement; the design only replaces the
    /// dictionary default.
    pub fn set_big_operator_inline_limits(&mut self, inline: bool) {
        self.big_operator_inline_limits = Some(inline);
    }

    /// The named big-operator limit placement, if the design names one.
    pub fn big_operator_inline_limits(&self) -> Option<bool> {
        self.big_operator_inline_limits
    }

    /// Names the big operators' vertical growth: `false` keeps a display
    /// large operator at its natural (first-variant) size where the formula
    /// carries no authored `stretchy`/`maxsize` hint; an authored hint wins.
    pub fn set_big_operator_grow(&mut self, grow: bool) {
        self.big_operator_grow = Some(grow);
    }

    /// The named big-operator growth default, if the design names one.
    pub fn big_operator_grow(&self) -> Option<bool> {
        self.big_operator_grow
    }

    /// Names the plain fraction's default: `false` lays `Fraction` without
    /// its rule. The barless shape (`FractionNoBar`) stays unconditional.
    pub fn set_fraction_bar(&mut self, bar: bool) {
        self.fraction_bar = Some(bar);
    }

    /// The named fraction bar default, if the design names one.
    pub fn fraction_bar(&self) -> Option<bool> {
        self.fraction_bar
    }

    /// Names the fraction children's default alignment; an authored
    /// alignment hint on the formula keeps its own statement.
    pub fn set_fraction_alignments(
        &mut self,
        numerator: Option<logifos_model::ColumnAlign>,
        denominator: Option<logifos_model::ColumnAlign>,
    ) {
        if numerator.is_some() {
            self.fraction_numerator_alignment = numerator;
        }
        if denominator.is_some() {
            self.fraction_denominator_alignment = denominator;
        }
    }

    /// The named numerator alignment default, if the design names one.
    pub fn fraction_numerator_alignment(&self) -> Option<logifos_model::ColumnAlign> {
        self.fraction_numerator_alignment
    }

    /// The named denominator alignment default, if the design names one.
    pub fn fraction_denominator_alignment(&self) -> Option<logifos_model::ColumnAlign> {
        self.fraction_denominator_alignment
    }

    /// Names the scripts' italic kerning: `false` stops scripts moving
    /// inward under the base's italic correction.
    pub fn set_scripts_italic_kerning(&mut self, kerning: bool) {
        self.scripts_italic_kerning = Some(kerning);
    }

    /// The named scripts italic-kerning default, if the design names one.
    pub fn scripts_italic_kerning(&self) -> Option<bool> {
        self.scripts_italic_kerning
    }

    /// Names the paired scripts' alignment: `true` aligns their outer
    /// edges (the right edge of postscripts, the left edge of prescripts).
    pub fn set_scripts_align_outward(&mut self, outward: bool) {
        self.scripts_align_outward = Some(outward);
    }

    /// The named scripts alignment default, if the design names one.
    pub fn scripts_align_outward(&self) -> Option<bool> {
        self.scripts_align_outward
    }

    /// Names a spacing class width in mu, replacing the dictionary's value
    /// (thin = the 3-unit classes, medium = 4, thick = 5).
    ///
    /// # Errors
    ///
    /// Refuses a non-finite value or one beyond ±18 mu.
    pub fn set_spacing_class(&mut self, class: SpacingClass, mu: f64) -> Result<(), DesignError> {
        if !mu.is_finite() {
            return Err(DesignError::NotFinite);
        }
        if mu.abs() > MAX_CLASS_MU {
            return Err(DesignError::OutOfRange);
        }
        let slot = match class {
            SpacingClass::Thin => &mut self.thin_mu,
            SpacingClass::Medium => &mut self.medium_mu,
            SpacingClass::Thick => &mut self.thick_mu,
        };
        *slot = Some(mu);
        Ok(())
    }

    /// Names a spacing preset: `iso-80000` gives the binary (4-unit) and
    /// default/relational (5-unit) classes the thin 3/18 em space. A class
    /// width this design names itself keeps its own value.
    pub fn set_spacing_profile(&mut self, profile: SpacingProfile) {
        self.spacing_profile = Some(profile);
    }

    /// The named spacing preset, if the design names one.
    pub fn spacing_profile(&self) -> Option<SpacingProfile> {
        self.spacing_profile
    }

    /// Names a design preset: `mathjax` applies MathJax 4's layout rules
    /// (the TeX-class spacing table, TeX fraction parameters, script space).
    pub fn set_profile(&mut self, profile: Profile) {
        self.profile = Some(profile);
    }

    /// The named design preset, if the design names one.
    pub fn profile(&self) -> Option<Profile> {
        self.profile
    }

    /// Whether the `mathjax` preset is in effect.
    pub fn mathjax(&self) -> bool {
        self.profile == Some(Profile::Mathjax)
    }

    /// The operator-dictionary spacing settings in effect for this call.
    pub fn spacing(&self) -> Spacing {
        // The ISO 80000 profile makes the binary (4-unit) and the
        // default/relational (5-unit) classes thin, 3/18 em; an explicit
        // class width wins over the preset.
        let iso_thin = (self.spacing_profile == Some(SpacingProfile::Iso80000)).then_some(3.0);
        Spacing {
            scale: self.spacing_scale,
            thin_mu: self.thin_mu.or(iso_thin),
            medium_mu: self.medium_mu.or(iso_thin),
            thick_mu: self.thick_mu.or(iso_thin),
        }
    }

    /// Names the brackets' vertical extent: `true` makes a stretched fence
    /// extend equally above and below the math axis (twice the row's larger
    /// ink half), instead of spanning the row's ink extents.
    pub fn set_bracket_extent_symmetric(&mut self, symmetric: bool) {
        self.bracket_extent_symmetric = Some(symmetric);
    }

    /// The named bracket extent, if the design names one.
    pub fn bracket_extent_symmetric(&self) -> Option<bool> {
        self.bracket_extent_symmetric
    }

    /// Names the bracket contents' placement: `true` shifts a fence's row
    /// so its ink centre rides the math axis.
    pub fn set_bracket_center_on_axis(&mut self, center: bool) {
        self.bracket_center_on_axis = Some(center);
    }

    /// The named bracket content placement, if the design names one.
    pub fn bracket_center_on_axis(&self) -> Option<bool> {
        self.bracket_center_on_axis
    }

    /// Names the matrix defaults: equal row heights, equal column widths,
    /// half the gap outside the first/last row or column, and the default
    /// cell alignment.
    pub fn set_matrix_flags(
        &mut self,
        equal_row_heights: Option<bool>,
        equal_column_widths: Option<bool>,
        gap_outside_rows: Option<bool>,
        gap_outside_columns: Option<bool>,
    ) {
        if equal_row_heights.is_some() {
            self.matrix_equal_row_heights = equal_row_heights;
        }
        if equal_column_widths.is_some() {
            self.matrix_equal_column_widths = equal_column_widths;
        }
        if gap_outside_rows.is_some() {
            self.matrix_gap_outside_rows = gap_outside_rows;
        }
        if gap_outside_columns.is_some() {
            self.matrix_gap_outside_columns = gap_outside_columns;
        }
    }

    /// The named equal-row-heights default, if the design names one.
    pub fn matrix_equal_row_heights(&self) -> Option<bool> {
        self.matrix_equal_row_heights
    }

    /// The named equal-column-widths default, if the design names one.
    pub fn matrix_equal_column_widths(&self) -> Option<bool> {
        self.matrix_equal_column_widths
    }

    /// The named outer-row-gap default, if the design names one.
    pub fn matrix_gap_outside_rows(&self) -> Option<bool> {
        self.matrix_gap_outside_rows
    }

    /// The named outer-column-gap default, if the design names one.
    pub fn matrix_gap_outside_columns(&self) -> Option<bool> {
        self.matrix_gap_outside_columns
    }

    /// Names the default cell alignment, replacing Center where neither the
    /// cell nor the table states one.
    pub fn set_matrix_cell_alignment(&mut self, align: logifos_model::ColumnAlign) {
        self.matrix_cell_alignment = Some(align);
    }

    /// The named cell alignment default, if the design names one.
    pub fn matrix_cell_alignment(&self) -> Option<logifos_model::ColumnAlign> {
        self.matrix_cell_alignment
    }

    /// Names a matrix gap in em, applying where the table states none.
    ///
    /// # Errors
    ///
    /// Refuses a non-finite value or one beyond ±8 em.
    pub fn set_matrix_gap(
        &mut self,
        row: Option<f64>,
        column: Option<f64>,
    ) -> Result<(), DesignError> {
        for value in [row, column].into_iter().flatten() {
            if !value.is_finite() {
                return Err(DesignError::NotFinite);
            }
            if value.abs() > MAX_CONSTANT_EM {
                return Err(DesignError::OutOfRange);
            }
        }
        if row.is_some() {
            self.matrix_row_gap_em = row;
        }
        if column.is_some() {
            self.matrix_column_gap_em = column;
        }
        Ok(())
    }

    /// The named row gap in em, if the design names one.
    pub fn matrix_row_gap_em(&self) -> Option<f64> {
        self.matrix_row_gap_em
    }

    /// The named column gap in em, if the design names one.
    pub fn matrix_column_gap_em(&self) -> Option<f64> {
        self.matrix_column_gap_em
    }

    /// Names the stack labels' tight placement: `true` drops the minimum
    /// gaps so the labels hug the base's ink.
    pub fn set_stack_tight_layout(&mut self, tight: bool) {
        self.stack_tight_layout = Some(tight);
    }

    /// The named stack placement, if the design names one.
    pub fn stack_tight_layout(&self) -> Option<bool> {
        self.stack_tight_layout
    }

    /// Names the whole render's offset from its origin, in em.
    ///
    /// # Errors
    ///
    /// Refuses a non-finite value or one beyond ±8 em.
    pub fn set_nudge(&mut self, x_em: Option<f64>, y_em: Option<f64>) -> Result<(), DesignError> {
        for value in [x_em, y_em].into_iter().flatten() {
            if !value.is_finite() {
                return Err(DesignError::NotFinite);
            }
            if value.abs() > MAX_CONSTANT_EM {
                return Err(DesignError::OutOfRange);
            }
        }
        if x_em.is_some() {
            self.nudge_x_em = x_em;
        }
        if y_em.is_some() {
            self.nudge_y_em = y_em;
        }
        Ok(())
    }

    /// The named horizontal offset in em, if the design names one.
    pub fn nudge_x_em(&self) -> Option<f64> {
        self.nudge_x_em
    }

    /// The named vertical offset in em, if the design names one.
    pub fn nudge_y_em(&self) -> Option<f64> {
        self.nudge_y_em
    }

    /// Whether the emission groups glyphs per Formula node (rs#266): off by
    /// default, so the default emission is unchanged.
    pub fn set_explorer(&mut self, explorer: bool) {
        self.explorer = explorer;
    }

    /// The explorer's node groups: on only when `design.explorer` asked.
    pub fn explorer(&self) -> bool {
        self.explorer
    }

    /// The available line width in CSS pixels (rs#286, rs#362). Its presence
    /// arms the width-aware line-breaking path under the `mathjax` profile;
    /// absent leaves the row on one line.
    ///
    /// # Errors
    ///
    /// Refuses a non-finite value or one outside `(0, MAX_LINE_WIDTH_PX]`.
    pub fn set_line_breaking(
        &mut self,
        width_px: f64,
        inline: Option<bool>,
    ) -> Result<(), DesignError> {
        if !width_px.is_finite() {
            return Err(DesignError::NotFinite);
        }
        if width_px <= 0.0 || width_px > MAX_LINE_WIDTH_PX {
            return Err(DesignError::OutOfRange);
        }
        self.line_breaking_width_px = Some(width_px);
        if inline.is_some() {
            self.line_breaking_inline = inline;
        }
        Ok(())
    }

    /// The available line width in CSS pixels, if the design names one.
    pub fn line_breaking_width_px(&self) -> Option<f64> {
        self.line_breaking_width_px
    }

    /// Whether inline math breaks at its break opportunities (MathJax's
    /// `linebreaks.inline`, default `true`): on when `line_breaking.width_px`
    /// is set unless this design turns it off.
    pub fn line_breaking_inline(&self) -> bool {
        self.line_breaking_inline.unwrap_or(true)
    }

    /// Names the display-overflow policy (MathJax's `output.displayOverflow`).
    pub fn set_display_overflow(&mut self, policy: DisplayOverflow) {
        self.display_overflow = policy;
    }

    /// The display-overflow policy in effect; `Overflow` by default.
    pub fn display_overflow(&self) -> DisplayOverflow {
        self.display_overflow
    }

    /// The constant a wire name spells.
    pub fn constant_by_name(name: &str) -> Option<MathConstant> {
        NAMES
            .iter()
            .position(|candidate| *candidate == name)
            .map(|index| all_constants()[index])
    }

    /// The wire name of a constant.
    pub fn constant_name(constant: MathConstant) -> &'static str {
        NAMES[constant as usize]
    }
}

/// Every constant in declaration order.
pub fn all_constants() -> [MathConstant; 51] {
    [
        MathConstant::MathLeading,
        MathConstant::AxisHeight,
        MathConstant::AccentBaseHeight,
        MathConstant::FlattenedAccentBaseHeight,
        MathConstant::SubscriptShiftDown,
        MathConstant::SubscriptTopMax,
        MathConstant::SubscriptBaselineDropMin,
        MathConstant::SuperscriptShiftUp,
        MathConstant::SuperscriptShiftUpCramped,
        MathConstant::SuperscriptBottomMin,
        MathConstant::SuperscriptBaselineDropMax,
        MathConstant::SubSuperscriptGapMin,
        MathConstant::SuperscriptBottomMaxWithSubscript,
        MathConstant::SpaceAfterScript,
        MathConstant::UpperLimitGapMin,
        MathConstant::UpperLimitBaselineRiseMin,
        MathConstant::LowerLimitGapMin,
        MathConstant::LowerLimitBaselineDropMin,
        MathConstant::StackTopShiftUp,
        MathConstant::StackTopDisplayStyleShiftUp,
        MathConstant::StackBottomShiftDown,
        MathConstant::StackBottomDisplayStyleShiftDown,
        MathConstant::StackGapMin,
        MathConstant::StackDisplayStyleGapMin,
        MathConstant::StretchStackTopShiftUp,
        MathConstant::StretchStackBottomShiftDown,
        MathConstant::StretchStackGapAboveMin,
        MathConstant::StretchStackGapBelowMin,
        MathConstant::FractionNumeratorShiftUp,
        MathConstant::FractionNumeratorDisplayStyleShiftUp,
        MathConstant::FractionDenominatorShiftDown,
        MathConstant::FractionDenominatorDisplayStyleShiftDown,
        MathConstant::FractionNumeratorGapMin,
        MathConstant::FractionNumDisplayStyleGapMin,
        MathConstant::FractionRuleThickness,
        MathConstant::FractionDenominatorGapMin,
        MathConstant::FractionDenomDisplayStyleGapMin,
        MathConstant::SkewedFractionHorizontalGap,
        MathConstant::SkewedFractionVerticalGap,
        MathConstant::OverbarVerticalGap,
        MathConstant::OverbarRuleThickness,
        MathConstant::OverbarExtraAscender,
        MathConstant::UnderbarVerticalGap,
        MathConstant::UnderbarRuleThickness,
        MathConstant::UnderbarExtraDescender,
        MathConstant::RadicalVerticalGap,
        MathConstant::RadicalDisplayStyleVerticalGap,
        MathConstant::RadicalRuleThickness,
        MathConstant::RadicalExtraAscender,
        MathConstant::RadicalKernBeforeDegree,
        MathConstant::RadicalKernAfterDegree,
    ]
}
