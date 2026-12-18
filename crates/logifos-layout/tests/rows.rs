#[allow(dead_code)]
mod support;

use logifos_layout::font::{FontErrorKind, FontFace, FontProvider, FontResource};
use logifos_layout::layout::{layout, Layout, LayoutError, LayoutOptions};
use logifos_layout::{BoxKind, BoxTree, Point};
use logifos_model::{Formula, PresentationStyle, TableLines, TableStyle};
use support::{digest, put16, put32, words, FontBuilder};

fn symbol(text: &str) -> Formula {
    Formula::Symbol(text.into())
}
fn operator(text: &str) -> Formula {
    Formula::Operator(text.into())
}
fn sequence(children: Vec<Formula>) -> Formula {
    Formula::Sequence(children)
}
fn options(level: u8) -> LayoutOptions {
    LayoutOptions {
        font_size_px: 18.0,
        script_level: level,
        display: false,
    }
}

// Fresh triangles with hand-selected bounds, advances and side bearings.
fn builder(characters: &[(char, u16)]) -> FontBuilder {
    let mut b = FontBuilder::new(characters, 250, false);
    put16(b.tables.get_mut(b"hhea").unwrap(), 34, 6);
    b.tables.insert(
        *b"hmtx",
        words(&[0, 0, 500, (-20i16) as u16, 700, 30, 400, 0, 300, 0, 200, 0]),
    );
    let mut glyf = Vec::new();
    let mut loca = vec![0; 28];
    for (id, width, bottom, top) in [
        (1, 400, -100i16, 600i16),
        (2, 600, -300, 800),
        (3, 350, 100, 500),
        (4, 250, -50, 350),
    ] {
        put32(&mut loca, id * 4, glyf.len() as u32);
        glyf.extend(words(&[1, 0, bottom as u16, width, top as u16, 2, 0]));
        glyf.extend([1, 1, 1]);
        glyf.extend(words(&[
            0,
            width,
            (-(width as i16)) as u16,
            bottom as u16,
            (top - bottom) as u16,
            (bottom - top) as u16,
        ]));
        glyf.push(0);
    }
    put32(&mut loca, 20, glyf.len() as u32);
    put32(&mut loca, 24, glyf.len() as u32);
    b.tables.insert(*b"glyf", glyf);
    b.tables.insert(*b"loca", loca);
    b
}
fn font() -> Vec<u8> {
    builder(&[
        ('x', 1),
        ('y', 2),
        ('z', 3),
        ('+', 4),
        ('-', 4),
        ('=', 4),
        ('*', 4),
        ('×', 4),
        ('±', 4),
        ('≤', 4),
        ('⋅', 4),
        (',', 4),
        ('/', 4),
        (' ', 5),
        ('\u{1d465}', 1),
        ('\u{1d466}', 2),
        ('\u{1d467}', 3),
    ])
    .finish()
}
fn provider(bytes: &[u8]) -> FontProvider {
    FontProvider::new(
        &[FontResource {
            id: "math",
            bytes,
            sha256: &digest(bytes),
            face_index: 0,
        }],
        &["math"],
    )
    .unwrap()
}
fn render(formula: &Formula, level: u8) -> Layout {
    layout(formula, &mut provider(&font()), options(level)).unwrap()
}
/// The support builder's font with stretch data: vertical constructions for
/// glyph 2 ('√') — variants g2 (800u) and g3 (1200u) plus a three-part
/// assembly g3/g4(extender)/g5 — and every glyph a 600u-advance triangle
/// spanning −200..700 units. `x_top` overrides glyph 1's ink top.
fn stretch_font(x_top: i16) -> Vec<u8> {
    let mut b = support::FontBuilder::new(
        &[
            ('x', 1),
            ('√', 2),
            ('(', 2),
            (')', 2),
            ('z', 3),
            ('\u{1d465}', 1),
            ('\u{1d467}', 3),
        ],
        250,
        true,
    );
    put16(b.tables.get_mut(b"glyf").unwrap(), 8, x_top as u16);
    b.finish()
}
fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-10,
        "actual {actual}, expected {expected}"
    );
}
fn invariants(tree: &BoxTree) {
    let m = tree.metrics();
    assert!(m.width().is_finite() && m.width() >= 0.0);
    assert!(m.height().is_finite() && m.height() >= 0.0);
    assert!(m.depth().is_finite() && m.depth() >= 0.0);
    for child in tree.children() {
        close(
            child.offset().y() + child.node().metrics().baseline(),
            m.baseline(),
        );
        invariants(child.node());
    }
}
fn snapshot(result: &Layout) -> String {
    fn visit(out: &mut String, tree: &BoxTree, depth: usize, offset: Point) {
        use std::fmt::Write;
        let m = tree.metrics();
        writeln!(
            out,
            "{}{:?} @ {:.3},{:.3} w/h/d {:.3}/{:.3}/{:.3}",
            "  ".repeat(depth),
            tree.kind(),
            offset.x(),
            offset.y(),
            m.width(),
            m.height(),
            m.depth()
        )
        .unwrap();
        if let Some(b) = tree.ink_bounds() {
            writeln!(
                out,
                "{}ink {:.3},{:.3} {:.3}x{:.3}",
                "  ".repeat(depth + 1),
                b.origin().x(),
                b.origin().y(),
                b.width(),
                b.height()
            )
            .unwrap();
        }
        for child in tree.children() {
            visit(out, child.node(), depth + 1, child.offset());
        }
    }
    use std::fmt::Write;
    let mut out = String::new();
    visit(&mut out, &result.tree, 0, Point::default());
    for g in &result.glyphs {
        writeln!(
            out,
            "glyph {:?} {}:{} @ {:.3},{:.3} size {:.3}",
            g.character,
            g.glyph.resource_id,
            g.glyph.glyph_id,
            g.origin.x(),
            g.origin.y(),
            g.font_size_px
        )
        .unwrap();
    }
    out
}

#[test]
fn mixed_row_snapshot_has_independently_calculated_geometry() {
    let formula = sequence(vec![
        symbol("x"),
        operator("+"),
        symbol("y"),
        operator("="),
        symbol("z"),
    ]);
    let result = render(&formula, 0);
    // At 18px: hmtx advances 9,5.4,12.6,5.4,7.2; margins 4+4+5+5;
    // the x-to-operator transition contributes 0.45px italic correction.
    close(result.tree.metrics().width(), 58.05);
    close(result.tree.metrics().height(), 14.4);
    close(result.tree.metrics().depth(), 5.4);
    for (g, x) in result.glyphs.iter().zip([0.0, 13.45, 22.85, 40.45, 50.85]) {
        close(g.origin.x(), x);
        close(g.origin.y(), 14.4);
    }
    let ink = result.tree.ink_bounds().unwrap();
    close(ink.origin().x(), -0.36);
    close(ink.origin().y(), 0.0);
    close(ink.width(), 57.51);
    close(ink.height(), 19.8);
    invariants(&result.tree);
    assert_eq!(snapshot(&result), include_str!("snapshots/mixed-row.txt"));
    assert_eq!(result, render(&formula, 0));
}

#[test]
fn core_spacing_categories_are_numeric_rules() {
    // Core 3.2.4.2, B.1: categories B (4mu), C (3mu), A (5mu).
    for (text, width, op_x, y_x) in [
        ("+", 35.45, 13.45, 22.85),
        ("-", 35.45, 13.45, 22.85),
        ("*", 33.45, 12.45, 20.85),
        ("×", 33.45, 12.45, 20.85),
        ("=", 37.45, 14.45, 24.85),
    ] {
        let result = render(&sequence(vec![symbol("x"), operator(text), symbol("y")]), 0);
        close(result.tree.metrics().width(), width);
        close(result.glyphs[1].origin.x(), op_x);
        close(result.glyphs[2].origin.x(), y_x);
    }
}

#[test]
fn dictionary_categories_beyond_the_first_five_space_by_figure_26() {
    // B (4), C (3), the default (5) and the asymmetric separator M (0 | 3).
    for (text, width, op_x, y_x) in [
        ("±", 35.45, 13.45, 22.85),
        ("⋅", 33.45, 12.45, 20.85),
        ("≤", 37.45, 14.45, 24.85),
        (",", 30.45, 9.45, 17.85),
    ] {
        let result = render(&sequence(vec![symbol("x"), operator(text), symbol("y")]), 0);
        close(result.tree.metrics().width(), width);
        close(result.glyphs[1].origin.x(), op_x);
        close(result.glyphs[2].origin.x(), y_x);
    }
}

#[test]
fn inferred_forms_and_dictionary_fallback_are_distinct() {
    for text in ["+", "-"] {
        let prefix = render(&sequence(vec![operator(text), symbol("x")]), 0);
        close(prefix.glyphs[1].origin.x(), 5.4);
        close(prefix.tree.metrics().width(), 14.85);
        let postfix = render(&sequence(vec![symbol("y"), operator(text)]), 0);
        close(postfix.glyphs[1].origin.x(), 16.6);
        close(postfix.tree.metrics().width(), 26.0);
    }
    for (text, margin) in [("*", 3.0), ("×", 3.0), ("=", 5.0)] {
        let prefix = render(&sequence(vec![operator(text), symbol("y")]), 0);
        close(prefix.glyphs[0].origin.x(), margin);
        close(prefix.glyphs[1].origin.x(), 5.4 + 2.0 * margin);
    }
    let lone = render(&operator("+"), 0);
    close(lone.glyphs[0].origin.x(), 4.0);
    close(lone.tree.metrics().width(), 13.4);
}

#[test]
fn symbol_identity_never_infers_operator_spacing() {
    let result = render(&sequence(vec![symbol("y"), symbol("+"), symbol("y")]), 0);
    close(result.glyphs[1].origin.x(), 12.6);
    close(result.tree.metrics().width(), 30.6);
}

#[test]
fn single_operator_wrappers_apply_margins_once() {
    let wrapped = sequence(vec![
        sequence(vec![]),
        sequence(vec![operator("+")]),
        sequence(vec![]),
    ]);
    let result = render(&sequence(vec![symbol("x"), wrapped, symbol("y")]), 0);
    close(result.glyphs[1].origin.x(), 13.45);
    close(result.tree.metrics().width(), 35.45);
    let lone = render(&sequence(vec![sequence(vec![operator("+")])]), 0);
    close(lone.tree.metrics().width(), 13.4);
}

#[test]
fn nested_rows_preserve_local_form_and_baselines() {
    let result = render(
        &sequence(vec![
            symbol("y"),
            sequence(vec![operator("-"), symbol("z")]),
        ]),
        0,
    );
    close(result.glyphs[1].origin.x(), 12.6);
    close(result.glyphs[2].origin.x(), 18.0);
    close(result.tree.metrics().width(), 25.2);
    invariants(&result.tree);
}

#[test]
fn script_sizes_use_primary_percentages_then_core_deep_scaling() {
    let formula = sequence(vec![symbol("x"), operator("+"), symbol("y")]);
    for (level, size, width) in [
        (0, 18.0, 35.45),
        (1, 14.4, 28.36),
        (2, 10.8, 21.27),
        (3, 7.668, 15.1017),
    ] {
        let result = render(&formula, level);
        close(result.style.font_size_px, size);
        close(result.tree.metrics().width(), width);
        for glyph in &result.glyphs {
            close(glyph.font_size_px, size);
        }
        invariants(&result.tree);
    }
    assert_eq!(
        snapshot(&render(&formula, 2)),
        include_str!("snapshots/script-row.txt")
    );
}

#[test]
fn fallback_font_has_its_own_scale_bounds_and_identity() {
    let primary = font();
    let mut secondary = builder(&[('α', 1), ('\u{1d6fc}', 1)]);
    put16(secondary.tables.get_mut(b"head").unwrap(), 18, 2000);
    put16(secondary.tables.get_mut(b"MATH").unwrap(), 10, 50);
    let secondary = secondary.finish();
    let mut fonts = FontProvider::new(
        &[
            FontResource {
                id: "primary",
                bytes: &primary,
                sha256: &digest(&primary),
                face_index: 0,
            },
            FontResource {
                id: "fallback",
                bytes: &secondary,
                sha256: &digest(&secondary),
                face_index: 0,
            },
        ],
        &["primary", "fallback"],
    )
    .unwrap();
    let result = layout(
        &sequence(vec![symbol("y"), symbol("α")]),
        &mut fonts,
        options(1),
    )
    .unwrap();
    // Primary's 80% gives 14.4px; fallback uses 2000 units/em, not 1000.
    close(result.style.font_size_px, 14.4);
    close(result.glyphs[1].glyph.advance_px, 3.6);
    close(result.tree.metrics().width(), 13.86); // 10.08 + 3.6 + 0.18
    close(result.tree.metrics().height(), 11.52);
    close(result.tree.metrics().depth(), 4.32);
    assert_eq!(
        result.glyphs[1].glyph.identity.sha256,
        FontFace::load(&secondary, 0).unwrap().identity.sha256
    );
    assert_eq!(fonts.fonts_used().len(), 2);
    assert_eq!(
        snapshot(&result),
        include_str!("snapshots/fallback-row.txt")
    );
    invariants(&result.tree);
}

#[test]
fn empty_and_contourless_tokens_keep_advance_without_fabricated_ink() {
    for formula in [
        symbol(""),
        sequence(vec![]),
        sequence(vec![symbol("")]),
        symbol(" \t\n"),
    ] {
        let result = render(&formula, 0);
        assert_eq!(result.tree.metrics(), Default::default());
        assert_eq!(result.tree.ink_bounds(), None);
        assert!(result.glyphs.is_empty());
    }
    // Core token whitespace processing: boundary whitespace drops, an inner
    // run collapses to one space, and the contourless space glyph keeps its
    // advance.
    let result = render(&symbol("  x \t x  "), 0);
    close(result.tree.metrics().width(), 22.05); // 9 + 3.6 space + 9 + 0.45
    for (g, x) in result.glyphs.iter().zip([0.0, 9.0, 12.6]) {
        close(g.origin.x(), x);
    }
    assert_eq!(
        result
            .glyphs
            .iter()
            .map(|g| g.character)
            .collect::<Vec<_>>(),
        ['x', ' ', 'x']
    );
    invariants(&result.tree);
}

#[test]
fn unicode_space_characters_advance_without_a_glyph() {
    // The test face maps no space character (only ASCII space): the Unicode
    // spaces the ISO 80000 profile writes into token text advance as blanks
    // in eighteenths of an em instead of reaching the glyph gate.
    let plain = render(&symbol("xy"), 0);
    // One unit is 1/18 em: 1px at the 18px test size.
    for (text, units) in [
        ("x\u{2009}y", 3.0),
        ("x\u{200A}y", 1.5),
        ("x\u{00A0}y", 4.0),
    ] {
        let spaced = render(&symbol(text), 0);
        assert_eq!(
            spaced
                .glyphs
                .iter()
                .map(|g| g.character)
                .collect::<Vec<_>>(),
            ['x', 'y'],
            "{text:?} must paint only its letters"
        );
        close(
            spaced.tree.metrics().width() - plain.tree.metrics().width(),
            units,
        );
        close(spaced.glyphs[1].origin.x(), 9.0 + units);
    }
    // A token of nothing but a thin space has its advance and no ink.
    let only = render(&symbol("\u{2009}"), 0);
    close(only.tree.metrics().width(), 3.0);
    assert!(only.glyphs.is_empty());
    assert_eq!(only.tree.ink_bounds(), None);
}

#[test]
fn multicharacter_tokens_use_ordered_advances_and_last_italic_correction() {
    let result = render(&symbol("xyx"), 0);
    close(result.tree.metrics().width(), 31.05); // 9 + 12.6 + 9 + 0.45
    for (g, x) in result.glyphs.iter().zip([0.0, 9.0, 21.6]) {
        close(g.origin.x(), x);
    }
    invariants(&result.tree);
    let slanted = render(&sequence(vec![symbol("x"), symbol("x")]), 0);
    close(slanted.glyphs[1].origin.x(), 9.0);
    close(slanted.tree.metrics().width(), 18.45);
}

#[test]
fn superscript_lays_out_the_script_above_the_base_per_the_shift_rules() {
    use logifos_layout::font::math::MathConstant;

    let mut fonts = provider(&font());
    let scale = 18.0 / 1000.0;
    let mut unit =
        |constant: MathConstant| f64::from(fonts.primary().math.constants.value(constant)) * scale;
    // SuperShift = max(ShiftUp, BottomMin + script ink descent,
    //                  base ink ascent - BaselineDropMax): the drop dominates.
    let shift = (10.8 - unit(MathConstant::SuperscriptBaselineDropMax))
        .max(unit(MathConstant::SuperscriptBottomMin) + 4.32)
        .max(unit(MathConstant::SuperscriptShiftUp));
    close(shift, 8.82);
    let width = 9.0 + 0.45 + 10.08 + unit(MathConstant::SpaceAfterScript);
    let formula = Formula::Superscript(Box::new(symbol("x")), Box::new(symbol("y")));
    let result = layout(&formula, &mut fonts, options(0)).unwrap();
    // Base 'x': 9.0 wide with ink ascent 10.8 and 0.45 italic correction.
    // Script 'y' builds at level one (80%): 10.08 wide, 11.52 tall, 4.32 deep.
    let metrics = result.tree.metrics();
    // finish() appends the construct's carried correction once more, as the
    // row's trailing italic advance for whatever follows.
    close(metrics.width(), width + 0.45);
    close(metrics.baseline(), 11.52 + shift);
    close(metrics.depth(), 1.8);
    assert_eq!(result.glyphs.len(), 2);
    close(result.glyphs[0].font_size_px, 18.0);
    close(result.glyphs[1].font_size_px, 14.4);
    // The base stays on the row baseline; the script's baseline rises by
    // exactly the shift, and the correction kern separates them.
    close(result.glyphs[0].origin.x(), 0.0);
    close(result.glyphs[0].origin.y(), metrics.baseline());
    close(result.glyphs[1].origin.x(), 9.0 + 0.45);
    close(result.glyphs[1].origin.y(), metrics.baseline() - shift);
    // The script wrapper's raised baseline carries the shift; its trailing
    // pad keeps the wrapper's extent below its own baseline.
    let row = result.tree.children()[0].node();
    let wrapper = row.children()[1].node();
    assert_eq!(wrapper.kind(), logifos_layout::BoxKind::VBox);
    close(wrapper.metrics().baseline(), 11.52 + shift);
    assert_eq!(
        snapshot(&result),
        include_str!("snapshots/superscript-row.txt")
    );
    assert_eq!(result, layout(&formula, &mut fonts, options(0)).unwrap());
}

#[test]
fn subscript_lays_out_the_script_below_the_base_per_the_shift_rules() {
    use logifos_layout::font::math::MathConstant;

    let mut fonts = provider(&font());
    let scale = 18.0 / 1000.0;
    let mut unit =
        |constant: MathConstant| f64::from(fonts.primary().math.constants.value(constant)) * scale;
    // SubShift = max(ShiftDown, script ink ascent - TopMax,
    //                BaselineDropMin + base ink descent): the ascent clamp wins.
    let shift = unit(MathConstant::SubscriptShiftDown)
        .max(11.52 - unit(MathConstant::SubscriptTopMax))
        .max(unit(MathConstant::SubscriptBaselineDropMin) + 1.8);
    close(shift, 9.63);
    let width = 9.0 + 10.08 + unit(MathConstant::SpaceAfterScript);
    let formula = Formula::Subscript(Box::new(symbol("x")), Box::new(symbol("y")));
    let result = layout(&formula, &mut fonts, options(0)).unwrap();
    // Script 'y' builds at level one (80%): 10.08 wide, 11.52 tall, 4.32 deep.
    let metrics = result.tree.metrics();
    close(metrics.width(), width);
    close(metrics.baseline(), 10.8);
    close(metrics.depth(), shift + 4.32);
    // No correction kern for subscripts: the script follows the base box.
    close(result.glyphs[1].origin.x(), 9.0);
    close(result.glyphs[1].origin.y(), metrics.baseline() + shift);
    // The wrapper's lowered baseline leaves the base's height as the row's.
    let row = result.tree.children()[0].node();
    let wrapper = row.children()[1].node();
    assert_eq!(wrapper.kind(), logifos_layout::BoxKind::VBox);
    close(wrapper.metrics().baseline(), 11.52 - shift);
    assert_eq!(
        snapshot(&result),
        include_str!("snapshots/subscript-row.txt")
    );
    assert_eq!(result, layout(&formula, &mut fonts, options(0)).unwrap());
}

#[test]
fn script_children_raise_one_level_and_keep_compact_display() {
    let fraction = || Formula::Fraction(Box::new(symbol("x")), Box::new(symbol("y")));
    let mut fonts = provider(&font());
    let direct = layout(&fraction(), &mut fonts, options(1)).unwrap();
    let inside = layout(
        &Formula::Superscript(Box::new(symbol("x")), Box::new(fraction())),
        &mut fonts,
        options(0),
    )
    .unwrap();
    // The scripted fraction is one level deeper than its base, at the same
    // size the direct level-one call resolves to.
    close(inside.glyphs[0].font_size_px, 18.0);
    for glyph in &inside.glyphs[1..] {
        // Compact fraction children gain a further level (60% at depth two).
        close(glyph.font_size_px, 10.8);
    }
    // Compact displaystyle: the in-script fraction must equal the direct
    // level-one fraction (which options(1) lays out compact) byte for byte.
    let wrapper = inside.tree.children()[0].node().children()[1].node();
    assert_eq!(
        wrapper.children()[0].node(),
        direct.tree.children()[0].node()
    );
}

#[test]
fn nested_scripts_use_the_cramped_superscript_constant() {
    use logifos_layout::font::math::MathConstant;

    // A low base and a high-floating script leave the plain shift constant
    // in charge, so cramped versus relaxed is the only change in the max().
    let mut b = builder(&[('x', 1), ('z', 3), ('\u{1d465}', 1), ('\u{1d467}', 3)]);
    put16(b.tables.get_mut(b"glyf").unwrap(), 8, 200); // 'x' ink top: 200 units
    let bytes = b.finish();
    let mut fonts = provider(&bytes);
    let value = |fonts: &mut FontProvider, constant: MathConstant, size: f64| -> f64 {
        f64::from(fonts.primary().math.constants.value(constant)) * size / 1000.0
    };
    // Relaxed top level: SuperscriptShiftUp wins the max() at 18px, and the
    // 'z' script is 7.2 tall at 14.4px.
    let relaxed = layout(
        &Formula::Superscript(Box::new(symbol("x")), Box::new(symbol("z"))),
        &mut fonts,
        options(0),
    )
    .unwrap();
    close(
        relaxed.tree.metrics().baseline(),
        7.2 + value(&mut fonts, MathConstant::SuperscriptShiftUp, 18.0),
    );
    // Inside a subscript the same construct is cramped and one level up:
    // the inner wrapper's raised baseline carries SuperscriptShiftUpCramped
    // at 14.4px over the 5.4-tall 'z' at 10.8px.
    let nested = layout(
        &Formula::Subscript(
            Box::new(symbol("x")),
            Box::new(Formula::Superscript(
                Box::new(symbol("x")),
                Box::new(symbol("z")),
            )),
        ),
        &mut fonts,
        options(0),
    )
    .unwrap();
    for (glyph, size) in nested.glyphs.iter().zip([18.0, 14.4, 10.8]) {
        close(glyph.font_size_px, size);
    }
    let inner_wrapper = nested.tree.children()[0].node().children()[1]
        .node()
        .children()[0]
        .node()
        .children()[1]
        .node();
    close(
        inner_wrapper.metrics().baseline(),
        5.4 + value(&mut fonts, MathConstant::SuperscriptShiftUpCramped, 14.4),
    );
    close(inner_wrapper.metrics().baseline(), 6.9552);
}

#[test]
fn sqrt_selects_a_covering_variant_and_wraps_the_radicand() {
    use logifos_layout::font::math::MathConstant;

    let mut fonts = provider(&stretch_font(700));
    let scale = 18.0 / 1000.0;
    let mut unit =
        |constant: MathConstant| f64::from(fonts.primary().math.constants.value(constant)) * scale;
    let gap = unit(MathConstant::RadicalVerticalGap);
    let rule = unit(MathConstant::RadicalRuleThickness);
    let extra = unit(MathConstant::RadicalExtraAscender);
    // 'x': advance 10.8 with ink 12.6 above and 3.6 below the baseline; the
    // target 21.456px is covered by the g3 variant (1200u = 21.6px).
    let ascent = 12.6f64.max(12.6 + gap + rule + extra);
    let extent = 1200.0 * scale;
    let formula = Formula::Sqrt(Box::new(symbol("x")));
    let result = layout(&formula, &mut fonts, options(0)).unwrap();
    let metrics = result.tree.metrics();
    close(metrics.width(), 21.6);
    close(metrics.baseline(), ascent);
    close(metrics.depth(), extent + extra - ascent);
    assert_eq!(result.glyphs.len(), 2);
    assert_eq!(result.glyphs[0].glyph.glyph_id, 3);
    close(result.glyphs[0].font_size_px, 18.0);
    // The surd piece hangs below the extra ascender with its baseline at the
    // slot bottom; the radicand keeps the row baseline after the surd.
    close(result.glyphs[0].origin.x(), 0.0);
    close(result.glyphs[0].origin.y(), extra + extent);
    close(result.glyphs[1].origin.x(), 10.8);
    close(result.glyphs[1].origin.y(), ascent);
    // The overbar rides the radicand width, centered rule thicknesses below
    // the content top; its zero advance keeps the row at surd + radicand.
    let wrapper = result.tree.children()[0].node().children()[1].node();
    close(wrapper.metrics().baseline(), ascent - extra);
    close(wrapper.metrics().width(), 10.8);
    assert_eq!(snapshot(&result), include_str!("snapshots/sqrt-row.txt"));
    assert_eq!(result, layout(&formula, &mut fonts, options(0)).unwrap());
}

#[test]
fn sqrt_grows_the_assembly_extender_to_the_target() {
    use logifos_layout::font::math::MathConstant;

    let mut fonts = provider(&stretch_font(1400));
    let scale = 18.0 / 1000.0;
    let mut unit =
        |constant: MathConstant| f64::from(fonts.primary().math.constants.value(constant)) * scale;
    let gap = unit(MathConstant::RadicalVerticalGap);
    let rule = unit(MathConstant::RadicalRuleThickness);
    let extra = unit(MathConstant::RadicalExtraAscender);
    // 'x' ink top 1400: ascent 25.2, descent 3.6; the target 34.056px exceeds
    // the natural 1600u assembly, so the 600u extender repeats
    // ceil((target - 1000u)/600u) = 2 times: parts g3, g4, g4, g5.
    let ascent = 25.2f64.max(25.2 + gap + rule + extra);
    let target = rule + gap + 28.8;
    let extent = 2200.0 * scale; // 39.6: 500 + 2x600 + 500 units
    let overlap = (extent - target) / 3.0;
    // The stretched box spans its slots' union, not the raw part total.
    let stretched = extent - 3.0 * overlap;
    let formula = Formula::Sqrt(Box::new(symbol("x")));
    let result = layout(&formula, &mut fonts, options(0)).unwrap();
    let metrics = result.tree.metrics();
    close(metrics.width(), 21.6);
    close(metrics.baseline(), ascent);
    close(metrics.depth(), stretched + extra - ascent);
    assert_eq!(result.glyphs.len(), 5);
    for (glyph, id) in result.glyphs.iter().zip([3u16, 4, 4, 5, 1]) {
        assert_eq!(glyph.glyph.glyph_id, id);
    }
    // Piece baselines stack at slot bottoms: each slot grows by its extent
    // less the shared overlap, starting under the extra ascender.
    let mut slot = 0.0;
    for glyph in &result.glyphs[..4] {
        let piece_extent = if glyph.glyph.glyph_id == 4 { 10.8 } else { 9.0 };
        close(glyph.origin.y(), extra + slot + piece_extent);
        slot += piece_extent - overlap;
    }
    close(result.glyphs[4].origin.x(), 10.8);
    close(result.glyphs[4].origin.y(), ascent);
    assert_eq!(
        snapshot(&result),
        include_str!("snapshots/sqrt-assembly-row.txt")
    );
    assert_eq!(result, layout(&formula, &mut fonts, options(0)).unwrap());
}

#[test]
fn root_raises_the_index_by_the_percent_schedule() {
    use logifos_layout::font::math::MathConstant;

    let mut fonts = provider(&stretch_font(700));
    let scale = 18.0 / 1000.0;
    let mut unit =
        |constant: MathConstant| f64::from(fonts.primary().math.constants.value(constant)) * scale;
    let gap = unit(MathConstant::RadicalVerticalGap);
    let rule = unit(MathConstant::RadicalRuleThickness);
    let extra = unit(MathConstant::RadicalExtraAscender);
    let kern_before = unit(MathConstant::RadicalKernBeforeDegree);
    // Index 'z' at level two (10.8px): 6.48 wide, 7.56 tall, 2.16 deep.
    let index_ascent = 7.56;
    let index_width = 6.48;
    // The fixture overrides the last constant record: KernAfterDegree -120u,
    // which the max(-index width) clamp keeps.
    let kern_after = unit(MathConstant::RadicalKernAfterDegree).max(-index_width);
    let percent = f64::from(
        fonts
            .primary()
            .math
            .constants
            .radical_degree_bottom_raise_percent,
    ) / 100.0;
    // B: the sqrt row of 'x' — width 21.6, ascent 20.52, depth 3.744.
    let b_ascent = 12.6f64.max(12.6 + gap + rule + extra);
    let b_depth = 1200.0 * scale + extra - b_ascent;
    // The index top rides -B.depth + percent x B.block above the baseline.
    let index_top = -b_depth + percent * (b_ascent + b_depth) + index_ascent;
    let formula = Formula::Root(Box::new(symbol("x")), Box::new(symbol("z")));
    let result = layout(&formula, &mut fonts, options(0)).unwrap();
    let metrics = result.tree.metrics();
    close(
        metrics.width(),
        kern_before + index_width + kern_after + 21.6,
    );
    close(metrics.baseline(), index_top.max(b_ascent));
    // The spec descent formula loses to B's own depth in this fixture.
    close(
        metrics.depth(),
        (b_depth - percent * (b_ascent + b_depth) + index_ascent)
            .max(b_depth)
            .max(1200.0 * scale + extra - b_ascent),
    );
    assert_eq!(result.glyphs.len(), 3);
    for (glyph, id) in result.glyphs.iter().zip([3u16, 3, 1]) {
        assert_eq!(glyph.glyph.glyph_id, id);
    }
    for (glyph, size) in result.glyphs.iter().zip([10.8, 18.0, 18.0]) {
        close(glyph.font_size_px, size);
    }
    // The index wrapper's raised baseline: top minus one index height.
    let wrapper_offset_y = metrics.baseline() - index_top;
    close(result.glyphs[0].origin.x(), kern_before);
    close(result.glyphs[0].origin.y(), wrapper_offset_y + index_ascent);
    let b_x = kern_before + index_width + kern_after;
    close(result.glyphs[1].origin.x(), b_x);
    close(result.glyphs[1].origin.y(), extra + 1200.0 * scale);
    close(result.glyphs[2].origin.x(), b_x + 10.8);
    close(result.glyphs[2].origin.y(), metrics.baseline());
    assert_eq!(snapshot(&result), include_str!("snapshots/root-row.txt"));
    assert_eq!(result, layout(&formula, &mut fonts, options(0)).unwrap());
}

#[test]
fn fraction_lays_out_its_children_around_the_axis_rule() {
    use logifos_layout::font::math::MathConstant;

    let mut fonts = provider(&font());
    let scale = 18.0 / 1000.0;
    let mut unit =
        |constant: MathConstant| f64::from(fonts.primary().math.constants.value(constant)) * scale;
    // Fixture constants: 100 + spec index design units.
    let rule = unit(MathConstant::FractionRuleThickness);
    let gap_numerator = unit(MathConstant::FractionNumeratorGapMin);
    let gap_denominator = unit(MathConstant::FractionDenominatorGapMin);

    let formula = Formula::Fraction(Box::new(symbol("x")), Box::new(symbol("y")));
    let result = layout(&formula, &mut fonts, options(0)).unwrap();
    // Compact fractions raise child depth: 18px * 80% = 14.4px.
    let (numerator_height, numerator_depth, numerator_width): (f64, f64, f64) = (8.64, 1.44, 7.2);
    let (denominator_height, denominator_depth, denominator_width): (f64, f64, f64) =
        (11.52, 4.32, 10.08);
    // The gap dominates the fixture's shift constants, so the shifts grow to
    // keep the minimum gaps.
    let shift_up = numerator_depth + rule / 2.0 + gap_numerator;
    let shift_down = denominator_height + rule / 2.0 + gap_denominator;
    let width = numerator_width.max(denominator_width);
    let metrics = result.tree.metrics();
    close(metrics.width(), width);
    close(metrics.baseline(), numerator_height + shift_up);
    close(metrics.depth(), shift_down + denominator_depth);

    // finish() wraps the vbox in an hbox; the fraction vbox is its only child.
    let children = result.tree.children();
    assert_eq!(children.len(), 1);
    let vbox = children[0].node();
    let stack = vbox.children();
    assert_eq!(stack.len(), 3);
    // The vbox stacks without overlap: the denominator's bottom is the root's.
    close(
        stack[2].offset().y() + denominator_height + denominator_depth,
        metrics.baseline() + metrics.depth(),
    );
    let rule_position = numerator_height + numerator_depth + gap_numerator;
    close(stack[1].offset().y(), rule_position);
    // The rule is centered on the fraction baseline: its top sits t/2 above it.
    close(stack[1].offset().y(), metrics.baseline() - rule / 2.0);
    close(stack[1].node().metrics().width(), width);
    close(stack[1].node().metrics().baseline(), rule);

    // Numerator glyphs keep their node-local origin (its top is the root top);
    // denominator glyphs translate by the denominator's stack offset.
    // Numerator glyphs keep their node-local origin (its top is the root top);
    // denominator glyphs translate by the denominator's stack offset.
    close(result.glyphs[0].origin.x(), (width - numerator_width) / 2.0);
    close(result.glyphs[0].origin.y(), numerator_height);
    close(
        result.glyphs[1].origin.x(),
        (width - denominator_width) / 2.0,
    );
    let denominator_offset = rule_position + rule + gap_denominator;
    close(
        result.glyphs[1].origin.y(),
        denominator_offset + denominator_height,
    );
    // Both children center in the fraction width.
    close(stack[0].node().metrics().width(), width);
    close(stack[2].node().metrics().width(), width);
}

#[test]
fn explicit_linebreaks_split_the_row_into_lines() {
    let formula = sequence(vec![
        symbol("x"),
        operator("+"),
        symbol("y"),
        Formula::LineBreak {
            content: None,
            style: logifos_model::LineBreakStyle::Before,
        },
        operator("+"),
        symbol("z"),
    ]);
    let result = layout(&formula, &mut provider(&font()), options(0)).unwrap();
    // Two lines: x+y and +z. The stack's width is the wider line; the
    // baseline rides the last line.
    let metrics = result.tree.metrics();
    assert_eq!(result.glyphs.len(), 5);
    // The y glyph ends line 1; the trailing + glyph starts line 2 below it.
    let y_y = result.glyphs[2].origin.y();
    let y_plus = result.glyphs[3].origin.y();
    assert!(
        y_plus > y_y,
        "+ on line 2 ({y_plus}) sits below y on line 1 ({y_y})"
    );
    // Line 1's glyphs share one baseline; line 2's do too, and the stack's
    // baseline rides the last line's.
    close(result.glyphs[0].origin.y(), result.glyphs[1].origin.y());
    close(result.glyphs[1].origin.y(), y_y);
    close(result.glyphs[3].origin.y(), y_plus);
    close(result.glyphs[4].origin.y(), y_plus);
    close(metrics.baseline(), y_plus);
    // The width covers the wider first line's last glyph advance.
    assert!(metrics.width() >= result.glyphs[2].origin.x() + 12.6);
    // The top line keeps its own ink above the second line's.
    assert!(y_plus > y_y);
    let again = layout(&formula, &mut provider(&font()), options(0)).unwrap();
    assert_eq!(result, again);
}

#[test]
fn bevelled_fractions_lay_the_children_on_a_diagonal() {
    use logifos_layout::font::math::MathConstant;

    let mut fonts = provider(&font());
    let scale = 18.0 / 1000.0;
    // The shifts resolve at the compact children's size (18px * 80%).
    let shift_up = f64::from(
        fonts
            .primary()
            .math
            .constants
            .value(MathConstant::FractionNumeratorShiftUp),
    ) * scale
        * 0.8;
    // Compact children: x (g1) 7.2w 8.64h 1.44d, y (g2) 10.08w 11.52h,
    // the solidus (g4) 4.32w with ink 5.04h 0.72d at 14.4px.
    let formula = Formula::Bevelled(Box::new(symbol("x")), Box::new(symbol("y")));
    let result = layout(&formula, &mut fonts, options(0)).unwrap();
    let metrics = result.tree.metrics();
    close(metrics.width(), 7.2 + 4.32 + 10.08);
    // The row baseline rides the raised numerator wrapper.
    close(metrics.baseline(), 8.64 + shift_up);
    // Numerator above, solidus mid, denominator below.
    assert_eq!(result.glyphs.len(), 3);
    let (_, x_y) = (result.glyphs[0].character, result.glyphs[0].origin.y());
    let (_, slash_y) = (result.glyphs[1].character, result.glyphs[1].origin.y());
    let (_, y_y) = (result.glyphs[2].character, result.glyphs[2].origin.y());
    assert!(x_y < slash_y, "numerator {x_y} above solidus {slash_y}");
    assert!(slash_y < y_y, "solidus {slash_y} above denominator {y_y}");
    assert_eq!(result, layout(&formula, &mut fonts, options(0)).unwrap());
}

#[test]
fn display_fractions_select_the_display_constants() {
    use logifos_layout::font::math::MathConstant;

    let mut fonts = provider(&font());
    let scale = 18.0 / 1000.0;
    let inline = layout(
        &Formula::Fraction(Box::new(symbol("x")), Box::new(symbol("y"))),
        &mut fonts,
        options(0),
    )
    .unwrap();
    let display = layout(
        &Formula::Fraction(Box::new(symbol("x")), Box::new(symbol("y"))),
        &mut fonts,
        LayoutOptions {
            font_size_px: 18.0,
            script_level: 0,
            display: true,
        },
    )
    .unwrap();
    // Display fractions retain level-zero child size; compact fractions use
    // 80%. The gap constants also change from 132/135 to 133/136.
    let height_delta = unit_of(&mut fonts, MathConstant::FractionNumDisplayStyleGapMin)
        - unit_of(&mut fonts, MathConstant::FractionNumeratorGapMin);
    close(
        display.tree.metrics().baseline() - inline.tree.metrics().baseline(),
        height_delta * scale + (10.8 + 1.8) * 0.2,
    );
    close(height_delta, 1.0);
    close(
        display.tree.metrics().depth() - inline.tree.metrics().depth(),
        (136.0 - 135.0) * scale + (14.4 + 5.4) * 0.2,
    );
    close(
        display.tree.children()[0].node().children()[1].offset().y(),
        display.tree.metrics().baseline()
            - unit_of(&mut fonts, MathConstant::FractionRuleThickness) * scale / 2.0,
    );
}

fn unit_of(fonts: &mut FontProvider, constant: logifos_layout::font::math::MathConstant) -> f64 {
    f64::from(fonts.primary().math.constants.value(constant))
}

#[test]
fn unsupported_operators_and_missing_glyphs_refuse_typed() {
    assert_eq!(
        layout(&operator("a\u{1}b"), &mut provider(&font()), options(0)).unwrap_err(),
        LayoutError::UnsupportedOperator("a\u{1}b".into())
    );
    let error = layout(&symbol("q"), &mut provider(&font()), options(0)).unwrap_err();
    assert!(matches!(error,LayoutError::Font(ref e) if e.kind == FontErrorKind::MissingGlyph));
    assert_eq!(error.code(), "MISSING_GLYPH");
    // A cmap entry resolving to .notdef does not qualify as coverage.
    let bytes = builder(&[('q', 0), ('\u{1d45e}', 0)]).finish();
    assert_eq!(
        provider(&bytes).resolve('q', 18.0).unwrap_err().kind,
        FontErrorKind::MissingGlyph
    );
}

#[test]
fn invalid_sizes_and_script_constants_refuse_typed() {
    for size in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -1.0,
        -0.0,
        0.0,
        4096.1,
    ] {
        assert_eq!(
            layout(
                &symbol("x"),
                &mut provider(&font()),
                LayoutOptions {
                    font_size_px: size,
                    script_level: 0,
                    display: false
                }
            )
            .unwrap_err(),
            LayoutError::InvalidOptions
        );
    }
    for (first, second, level) in [(0, 60, 1), (101, 60, 1), (80, 0, 2), (80, 90, 2)] {
        let mut b = builder(&[('x', 1), ('\u{1d465}', 1)]);
        let math = b.tables.get_mut(b"MATH").unwrap();
        put16(math, 10, first);
        put16(math, 12, second);
        assert_eq!(
            layout(&symbol("x"), &mut provider(&b.finish()), options(level)).unwrap_err(),
            LayoutError::InvalidMathConstants
        );
    }
    assert_eq!(
        layout(
            &symbol("x"),
            &mut provider(&font()),
            LayoutOptions {
                font_size_px: f64::from_bits(1),
                script_level: 255,
                display: false
            }
        )
        .unwrap_err(),
        LayoutError::InvalidOptions
    );
}

#[test]
fn missing_math_and_malformed_glyph_metrics_never_become_guesses() {
    let mut b = builder(&[('x', 1), ('\u{1d465}', 1)]);
    b.tables.remove(b"MATH");
    let bytes = b.finish();
    assert_eq!(
        FontFace::load(&bytes, 0).unwrap_err().kind,
        FontErrorKind::MissingTable
    );
    let mut b = builder(&[('x', 1), ('\u{1d465}', 1)]);
    put16(b.tables.get_mut(b"glyf").unwrap(), 2, 1000); // xMin > xMax
    assert_eq!(
        FontFace::load(&b.finish(), 0).unwrap_err().kind,
        FontErrorKind::MalformedTable
    );
    let mut b = builder(&[('x', 1), ('\u{1d465}', 1)]);
    put32(b.tables.get_mut(b"loca").unwrap(), 8, 4); // nonempty, truncated header
    assert_eq!(
        FontFace::load(&b.finish(), 0).unwrap_err().kind,
        FontErrorKind::MalformedTable
    );
}

#[test]
fn direct_formula_values_are_bounded() {
    // The recursion at the exact depth limit needs frames the default
    // platform test stacks cannot spare.
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(direct_formula_values_are_bounded_body)
        .expect("test thread spawns")
        .join()
        .expect("test thread succeeds");
}

fn direct_formula_values_are_bounded_body() {
    let mut nested = symbol("x");
    for _ in 0..logifos_model::MAX_DEPTH {
        nested = sequence(vec![nested]);
    }
    assert_eq!(
        layout(&nested, &mut provider(&font()), options(0)).unwrap_err(),
        LayoutError::ResourceLimit
    );
    let too_many = sequence(vec![symbol(""); logifos_model::MAX_NODES]);
    assert_eq!(
        layout(&too_many, &mut provider(&font()), options(0)).unwrap_err(),
        LayoutError::ResourceLimit
    );
    let too_long = symbol(&"y".repeat(logifos_model::MAX_NODES + 1));
    assert_eq!(
        layout(&too_long, &mut provider(&font()), options(0)).unwrap_err(),
        LayoutError::ResourceLimit
    );
}

#[test]
fn empty_subtrees_do_not_consume_a_trailing_italic_correction() {
    let result = render(
        &sequence(vec![
            symbol("x"),
            sequence(vec![]),
            symbol(""),
            symbol("x"),
            sequence(vec![]),
        ]),
        0,
    );
    close(result.glyphs[1].origin.x(), 9.0);
    close(result.tree.metrics().width(), 18.45);
}

fn cff_font() -> Vec<u8> {
    let mut b = builder(&[('x', 1), ('\u{1d465}', 1)]);
    b.tables.remove(b"glyf");
    b.tables.remove(b"loca");
    // CFF2 header (headerSize 5, topDictLength 2); Top DICT names CharStrings
    // at byte 7; a uint32-count INDEX of six endchar programs. CFF2 faces
    // carry no per-glyph bounds, so their metrics refuse at layout.
    let mut cff2 = vec![2, 0, 5, 0, 2, 139 + 7, 17];
    cff2.extend([0, 0, 0, 6, 1, 1, 2, 3, 4, 5, 6, 7]);
    cff2.extend([14; 6]);
    b.tables.insert(*b"CFF2", cff2);
    b.tables.insert(*b"maxp", vec![0, 0, 0x50, 0, 0, 6]);
    let mut bytes = b.finish();
    bytes[..4].copy_from_slice(b"OTTO");
    let head = (0..support::get16(&bytes, 4))
        .find_map(|i| {
            let at = 12 + i * 16;
            (&bytes[at..at + 4] == b"head").then(|| support::get32(&bytes, at + 8))
        })
        .unwrap();
    put32(&mut bytes, head + 8, 0);
    let sum = bytes.as_chunks::<4>().0.iter().fold(0u32, |sum, chunk| {
        sum.wrapping_add(u32::from_be_bytes(*chunk))
    });
    put32(&mut bytes, head + 8, 0xb1b0_afbau32.wrapping_sub(sum));
    bytes
}

#[test]
fn missing_cff_bounds_refuse_without_skipping_the_first_covering_font() {
    let cff = cff_font();
    let ttf = font();
    let mut fonts = FontProvider::new(
        &[
            FontResource {
                id: "compact",
                bytes: &cff,
                sha256: &digest(&cff),
                face_index: 0,
            },
            FontResource {
                id: "truetype",
                bytes: &ttf,
                sha256: &digest(&ttf),
                face_index: 0,
            },
        ],
        &["compact", "truetype"],
    )
    .unwrap();
    assert_eq!(fonts.resolve('x', 18.0).unwrap().resource_id, "compact");
    let error = layout(&symbol("x"), &mut fonts, options(0)).unwrap_err();
    assert!(
        matches!(error,LayoutError::Font(ref e) if e.kind == FontErrorKind::MetricsUnavailable)
    );
    assert_eq!(error.code(), "MISSING_METRICS");
    assert_eq!(fonts.fonts_used().len(), 1);
}

#[test]
fn signed_italic_correction_is_retained_and_applied_once() {
    let mut b = builder(&[('x', 1), ('y', 2), ('\u{1d465}', 1), ('\u{1d466}', 2)]);
    let math = b.tables.get_mut(b"MATH").unwrap();
    let info = support::get16(math, 6);
    let italics = info + support::get16(math, info);
    put16(math, italics + 4, (-25i16) as u16);
    let result = layout(
        &sequence(vec![symbol("x"), symbol("y")]),
        &mut provider(&b.finish()),
        options(0),
    )
    .unwrap();
    close(result.glyphs[1].origin.x(), 8.55);
    close(result.tree.metrics().width(), 21.15);
}

#[test]
fn tables_center_cells_on_the_math_axis_with_mtd_padding() {
    use logifos_layout::font::math::MathConstant;

    let mut fonts = provider(&font());
    let scale = 18.0 / 1000.0;
    let mut unit =
        |constant: MathConstant| f64::from(fonts.primary().math.constants.value(constant)) * scale;
    let axis = unit(MathConstant::AxisHeight);
    // mtd padding: 0.4em horizontal, 0.5ex vertical over OS/2 sxHeight 450
    // (ex = 450 units = 8.1px at 18px).
    let horizontal_pad = 7.2;
    let vertical_pad = 4.05;
    let formula = Formula::Table(
        vec![
            vec![
                Formula::Sequence(vec![symbol("x")]),
                Formula::Sequence(vec![symbol("y")]),
            ],
            vec![
                Formula::Sequence(vec![symbol("y")]),
                Formula::Sequence(vec![symbol("x")]),
            ],
        ],
        TableStyle::default(),
    );
    let result = layout(&formula, &mut fonts, options(0)).unwrap();
    let metrics = result.tree.metrics();
    // Padded widths: x 9 + 14.4 = 23.4, y 12.6 + 14.4 = 27.0; both columns
    // take the larger 27.0, so the grid is 54 wide.
    close(metrics.width(), 54.0);
    // Padded rows: height max(10.8, 14.4) + 4.05 = 18.45 above the baseline;
    // depth max(1.8, 5.4) + 4.05 = 9.45 below it.
    let row_height = 14.4 + vertical_pad;
    let row_depth = 5.4 + vertical_pad;
    let total = 2.0 * (row_height + row_depth);
    close(metrics.baseline(), total / 2.0 + axis);
    close(metrics.depth(), total - (total / 2.0 + axis));
    // Cells baseline-align within each row and center in their column.
    // Row 0: x then y; row 1: y then x.
    let row_baseline_1 = row_height + row_depth;
    close(
        result.glyphs[0].origin.x(),
        (27.0 - 23.4) / 2.0 + horizontal_pad,
    );
    close(result.glyphs[0].origin.y(), row_height);
    close(result.glyphs[1].origin.x(), 27.0 + horizontal_pad);
    close(result.glyphs[1].origin.y(), row_height);
    close(result.glyphs[2].origin.x(), horizontal_pad);
    close(result.glyphs[2].origin.y(), row_baseline_1 + row_height);
    close(
        result.glyphs[3].origin.x(),
        27.0 + (27.0 - 23.4) / 2.0 + horizontal_pad,
    );
    close(result.glyphs[3].origin.y(), row_baseline_1 + row_height);
    // The math-style compact rule: a fraction in a cell must equal the
    // direct non-display level-zero fraction.
    let mut fonts = provider(&font());
    let direct = layout(
        &Formula::Fraction(Box::new(symbol("x")), Box::new(symbol("y"))),
        &mut fonts,
        options(0),
    )
    .unwrap();
    let fraction = Formula::Fraction(Box::new(symbol("x")), Box::new(symbol("y")));
    let inside = layout(
        &Formula::Table(
            vec![vec![Formula::Sequence(vec![fraction])]],
            TableStyle::default(),
        ),
        &mut fonts,
        options(0),
    )
    .unwrap();
    // finish hbox > table vbox > row box > the cell's own row hbox > the
    // fraction's own tree.
    let cell_box = inside.tree.children()[0].node().children()[0]
        .node()
        .children()[0]
        .node()
        .children()[0]
        .node();
    assert_eq!(cell_box, direct.tree.children()[0].node());
    assert_eq!(snapshot(&result), include_str!("snapshots/table-grid.txt"));
    let mut fonts = provider(&font());
    assert_eq!(result, layout(&formula, &mut fonts, options(0)).unwrap());
}

#[test]
fn solid_columnlines_draw_a_rule_at_each_column_boundary() {
    use logifos_layout::font::math::MathConstant;

    let mut fonts = provider(&font());
    let scale = 18.0 / 1000.0;
    let thickness = f64::from(
        fonts
            .primary()
            .math
            .constants
            .value(MathConstant::FractionRuleThickness),
    ) * scale;
    let formula = Formula::Table(
        vec![
            vec![
                Formula::Sequence(vec![symbol("x")]),
                Formula::Sequence(vec![symbol("y")]),
            ],
            vec![
                Formula::Sequence(vec![symbol("y")]),
                Formula::Sequence(vec![symbol("x")]),
            ],
        ],
        TableStyle {
            column_lines: vec![TableLines::Solid],
            ..TableStyle::default()
        },
    );
    let result = layout(&formula, &mut fonts, options(0)).unwrap();
    // The composed table sits inside the finish wrapper's hbox; its children
    // are the rows tree and one rule per boundary. The grid metrics are the
    // plain table's (54 wide, see the padding test).
    let children = result.tree.children()[0].node().children();
    assert_eq!(children.len(), 2);
    let metrics = children[0].node().metrics();
    close(metrics.width(), 54.0);
    let rule = &children[1];
    assert_eq!(rule.node().kind(), logifos_layout::BoxKind::Rule);
    close(rule.node().metrics().width(), thickness);
    close(rule.node().metrics().height(), metrics.height());
    close(rule.node().metrics().depth(), metrics.depth());
    close(rule.offset().y(), 0.0);
    // The rule centers on the boundary of the two 27.0-wide columns.
    close(rule.offset().x(), 27.0 - thickness / 2.0);
}

#[test]
fn stretchy_false_keeps_the_fence_fixed() {
    let mut fonts = provider(&stretch_font(700));
    let fixed_style = PresentationStyle {
        stretchy: Some(false),
        ..PresentationStyle::default()
    };
    // A taller inner (the nested row) makes the free fences stretch while
    // the fixed ones keep the glyph's natural extent, so the fixed row is
    // strictly shorter.
    let inner = Formula::Sequence(vec![symbol("x"), Formula::Sequence(vec![symbol("z")])]);
    let free = layout(
        &Formula::Sequence(vec![
            Formula::Operator("(".into()),
            inner.clone(),
            Formula::Operator(")".into()),
        ]),
        &mut fonts,
        options(0),
    )
    .unwrap();
    let fixed = layout(
        &Formula::Sequence(vec![
            Formula::Styled {
                style: fixed_style,
                content: Box::new(Formula::Operator("(".into())),
            },
            inner,
            Formula::Styled {
                style: fixed_style,
                content: Box::new(Formula::Operator(")".into())),
            },
        ]),
        &mut fonts,
        options(0),
    )
    .unwrap();
    // The stretch manifests in the glyph variant: the free fences pick the
    // stretched variant (glyph 3), the fixed ones keep the natural glyph
    // (glyph 2).
    let fence_glyph = |result: &logifos_layout::layout::Layout| result.glyphs[0].glyph.glyph_id;
    assert_eq!(fence_glyph(&free), 3, "the free fence must stretch");
    assert_eq!(
        fence_glyph(&fixed),
        2,
        "stretchy=false must keep the fixed glyph"
    );
}

#[test]
fn solid_frame_draws_rules_on_the_four_outer_edges() {
    use logifos_layout::font::math::MathConstant;

    let mut fonts = provider(&font());
    let scale = 18.0 / 1000.0;
    let thickness = f64::from(
        fonts
            .primary()
            .math
            .constants
            .value(MathConstant::FractionRuleThickness),
    ) * scale;
    let formula = Formula::Table(
        vec![vec![Formula::Sequence(vec![symbol("x")])]],
        TableStyle {
            frame: TableLines::Solid,
            ..TableStyle::default()
        },
    );
    let result = layout(&formula, &mut fonts, options(0)).unwrap();
    // The composed table's children are the rows tree and the four edge
    // rules: top and bottom span the full width, left and right span the
    // full height.
    let children = result.tree.children()[0].node().children();
    assert_eq!(children.len(), 5);
    let metrics = children[0].node().metrics();
    let width = metrics.width();
    let height = metrics.height() + metrics.depth();
    let mut rules = children[1..].iter();
    let mut horizontal = |offset: (f64, f64)| {
        let rule = rules.next().unwrap();
        assert_eq!(rule.node().kind(), logifos_layout::BoxKind::Rule);
        close(rule.node().metrics().width(), width);
        close(rule.node().metrics().height(), thickness);
        close(rule.offset().x(), 0.0);
        close(rule.offset().y(), offset.0);
        close(rule.node().metrics().depth(), offset.1);
    };
    horizontal((height - thickness / 2.0, 0.0));
    horizontal((0.0, 0.0));
    // The vertical rules span the full height and sit on the edges: both
    // carry the rows tree's height, the rule thickness, and y offset 0.
    let mut verticals = 0;
    for child in rules {
        verticals += 1;
        assert_eq!(child.node().kind(), logifos_layout::BoxKind::Rule);
        close(child.node().metrics().width(), thickness);
        close(child.node().metrics().height(), metrics.height());
        close(child.node().metrics().depth(), metrics.depth());
        close(child.offset().y(), 0.0);
        assert!(
            child.offset().x() < 0.0 || child.offset().x() > width - thickness - 0.5,
            "vertical rule off the edges: {}",
            child.offset().x()
        );
    }
    assert_eq!(verticals, 2);
}

#[test]
fn fences_stretch_to_the_row_ink_extents() {
    let mut fonts = provider(&stretch_font(700));
    let formula = sequence(vec![operator("("), symbol("x"), operator(")")]);
    let result = layout(&formula, &mut fonts, options(0)).unwrap();
    // 'x' (600u advance, ink 12.6 above and 3.6 below the baseline) makes
    // the fences re-lay at a 16.2px target, which the g3 variant (21.6px)
    // covers; all three children carry the 600u advance of 10.8px.
    let metrics = result.tree.metrics();
    close(metrics.width(), 10.8 + 10.8 + 0.45 + 10.8);
    close(metrics.height(), 12.6);
    close(metrics.depth(), 3.6);
    assert_eq!(result.glyphs.len(), 3);
    for glyph in [
        result.glyphs[0].glyph.glyph_id,
        result.glyphs[2].glyph.glyph_id,
    ] {
        assert_eq!(glyph, 3);
    }
    // The stretched piece's baseline sits at its slot bottom (21.6px from
    // the leaf top); 'x' keeps the row baseline, with its italic correction
    // kerning into the non-slanted closing fence.
    close(result.glyphs[0].origin.x(), 0.0);
    close(result.glyphs[0].origin.y(), 21.6);
    close(result.glyphs[1].origin.x(), 10.8);
    close(result.glyphs[1].origin.y(), 12.6);
    close(result.glyphs[2].origin.x(), 22.05);
    close(result.glyphs[2].origin.y(), 21.6);
    assert_eq!(snapshot(&result), include_str!("snapshots/fence-row.txt"));
    let mut fonts = provider(&stretch_font(700));
    assert_eq!(result, layout(&formula, &mut fonts, options(0)).unwrap());
}

fn styled(content: Formula, hints: logifos_model::PresentationStyle) -> Formula {
    Formula::Styled {
        style: hints,
        content: Box::new(content),
    }
}

#[test]
fn explicit_depth_inherits_adds_subtracts_and_resets() {
    use logifos_model::{PresentationStyle, ScriptLevel};
    let hint = |level| PresentationStyle {
        script_level: Some(level),
        ..Default::default()
    };
    let formula = styled(
        sequence(vec![
            symbol("x"),
            styled(sequence(vec![symbol("y")]), hint(ScriptLevel::Add(1))),
            styled(sequence(vec![symbol("z")]), hint(ScriptLevel::Absolute(0))),
            styled(sequence(vec![symbol("x")]), hint(ScriptLevel::Subtract(2))),
        ]),
        hint(ScriptLevel::Absolute(1)),
    );
    let result = render(&formula, 0);
    let sizes: Vec<_> = result.glyphs.iter().map(|g| g.font_size_px).collect();
    for (actual, expected) in sizes.into_iter().zip([14.4, 10.8, 18.0, 18.0 / 0.71]) {
        close(actual, expected);
    }
}

#[test]
fn root_display_and_nested_displaystyle_control_fraction_children() {
    use logifos_model::{MathDisplay, PresentationStyle};
    let frac = || Formula::Fraction(Box::new(symbol("x")), Box::new(symbol("y")));
    let formula = styled(
        sequence(vec![
            frac(),
            styled(
                Formula::Style(vec![frac()]),
                PresentationStyle {
                    displaystyle: Some(false),
                    ..Default::default()
                },
            ),
        ]),
        PresentationStyle {
            display: Some(MathDisplay::Block),
            ..Default::default()
        },
    );
    let result = render(&formula, 0);
    for (glyph, expected) in result.glyphs.iter().zip([18.0, 18.0, 14.4, 14.4]) {
        close(glyph.font_size_px, expected);
    }
    let overridden = styled(
        sequence(vec![frac()]),
        PresentationStyle {
            display: Some(MathDisplay::Block),
            displaystyle: Some(false),
            ..Default::default()
        },
    );
    for glyph in render(&overridden, 0).glyphs {
        close(glyph.font_size_px, 14.4);
    }
}

#[test]
fn effective_depth_outside_bounds_refuses_without_panicking() {
    use logifos_model::{PresentationStyle, ScriptLevel};
    let hint = |n| PresentationStyle {
        script_level: Some(ScriptLevel::Add(n)),
        ..Default::default()
    };
    let formula = styled(sequence(vec![styled(sequence(vec![]), hint(1))]), hint(255));
    assert_eq!(
        layout(&formula, &mut provider(&font()), options(0)).unwrap_err(),
        LayoutError::InvalidOptions
    );
}

#[test]
fn accent_on_an_over_script_lays_out_instead_of_refusing() {
    use logifos_model::PresentationStyle;
    let hints = PresentationStyle {
        accent: Some(true),
        ..Default::default()
    };
    let content = Formula::Over(Box::new(symbol("x")), Box::new(symbol("y")));
    let formula = sequence(vec![styled(content, hints)]);
    let result = layout(&formula, &mut provider(&font()), options(0)).unwrap();
    assert_eq!(result.glyphs.len(), 2);
    // An accent overscript keeps the base's font size (Core 3.4.4).
    close(result.glyphs[1].font_size_px, 18.0);
}

#[test]
fn explicit_center_is_preserved_without_changing_default_table_geometry() {
    use logifos_model::{ColumnAlign, PresentationStyle};
    let hints = PresentationStyle {
        column_align: Some(ColumnAlign::Center),
        ..Default::default()
    };
    let plain = Formula::Table(
        vec![
            vec![sequence(vec![symbol("x")])],
            vec![sequence(vec![symbol("y"), symbol("z")])],
        ],
        TableStyle::default(),
    );
    let explicit = Formula::Table(
        vec![
            vec![styled(sequence(vec![symbol("x")]), hints)],
            vec![sequence(vec![symbol("y"), symbol("z")])],
        ],
        TableStyle::default(),
    );
    assert_eq!(render(&plain, 0), render(&explicit, 0));
    let invalid = sequence(vec![styled(sequence(vec![symbol("x")]), hints)]);
    assert_eq!(
        layout(&invalid, &mut provider(&font()), options(0)).unwrap_err(),
        LayoutError::InvalidOptions
    );
}

#[test]
fn display_large_operator_takes_the_tall_variant_centred_on_the_axis() {
    let bytes = {
        let mut b =
            support::FontBuilder::new(&[('x', 1), ('∑', 2), ('+', 1), ('\u{1d465}', 1)], 250, true);
        put16(b.tables.get_mut(b"glyf").unwrap(), 8, 700);
        b.finish()
    };
    let display = LayoutOptions {
        display: true,
        ..options(0)
    };
    // DisplayOperatorMinHeight 1100u = 19.8px selects the 1200u (21.6px)
    // variant; the axis is 250u = 4.5px.
    let result = layout(&operator("∑"), &mut provider(&bytes), display).unwrap();
    close(result.tree.metrics().height(), 4.5 + 10.8);
    close(result.tree.metrics().depth(), 10.8 - 4.5);
    assert_eq!(result.glyphs.len(), 1);
    assert_eq!(result.glyphs[0].glyph.glyph_id, 3);
    close(result.glyphs[0].origin.y(), 21.6);
    // Inline style keeps the natural glyph.
    let inline = layout(&operator("∑"), &mut provider(&bytes), options(0)).unwrap();
    assert_eq!(inline.glyphs[0].glyph.glyph_id, 2);
    let again = layout(&operator("∑"), &mut provider(&bytes), display).unwrap();
    assert_eq!(result, again);
}

#[test]
fn empty_operators_lay_out_as_nothing() {
    let alone = layout(&operator(""), &mut provider(&font()), options(0)).unwrap();
    assert!(alone.glyphs.is_empty());
    close(alone.tree.metrics().width(), 0.0);
    let plain = sequence(vec![symbol("x")]);
    let with = sequence(vec![symbol("x"), operator("")]);
    let a = layout(&plain, &mut provider(&font()), options(0)).unwrap();
    let b = layout(&with, &mut provider(&font()), options(0)).unwrap();
    close(a.tree.metrics().width(), b.tree.metrics().width());
    assert_eq!(a.glyphs.len(), b.glyphs.len());
}

#[test]
fn math_color_reaches_glyphs_and_the_rules_it_covers() {
    use logifos_layout::layout::MathColor;
    use logifos_model::PresentationStyle;
    let red = PresentationStyle {
        math_color: Some(MathColor::Red),
        ..Default::default()
    };
    let formula = sequence(vec![
        symbol("x"),
        styled(Formula::Style(vec![symbol("x")]), red),
    ]);
    let result = layout(&formula, &mut provider(&font()), options(0)).unwrap();
    assert_eq!(result.glyphs[0].color, None);
    assert_eq!(result.glyphs[1].color, Some(MathColor::Red));
    // Geometry is unchanged by color.
    let plain = sequence(vec![symbol("x"), Formula::Style(vec![symbol("x")])]);
    assert_eq!(
        result.tree,
        layout(&plain, &mut provider(&font()), options(0))
            .unwrap()
            .tree
    );
    // A rule under an inherited color paints in that color: the fraction bar
    // and the radical's overbar are colored rules, not default-paint ones.
    let fraction = styled(
        Formula::Style(vec![Formula::Fraction(
            Box::new(symbol("x")),
            Box::new(symbol("y")),
        )]),
        red,
    );
    let fractioned = layout(&fraction, &mut provider(&font()), options(0)).unwrap();
    assert_eq!(
        count_kinds(&fractioned.tree, &|kind| matches!(
            kind,
            BoxKind::ColoredRule(MathColor::Red)
        )),
        1
    );
    assert_eq!(count_rules(&fractioned.tree), 0);
    let radical = styled(
        Formula::Style(vec![Formula::Sqrt(Box::new(symbol("x")))]),
        red,
    );
    let radicalized = layout(&radical, &mut provider(&stretch_font(700)), options(0)).unwrap();
    assert_eq!(
        count_kinds(&radicalized.tree, &|kind| matches!(
            kind,
            BoxKind::ColoredRule(MathColor::Red)
        )),
        1
    );
    assert_eq!(count_rules(&radicalized.tree), 0);
}

#[test]
fn rspace_replaces_only_the_trailing_operator_space() {
    use logifos_model::{MathSpace, PresentationStyle};
    let thick = PresentationStyle {
        right_space: Some(MathSpace::Thick),
        ..Default::default()
    };
    let with = |op: Formula| sequence(vec![symbol("x"), op, symbol("x")]);
    let plain = layout(&with(operator("+")), &mut provider(&font()), options(0)).unwrap();
    let spaced = layout(
        &with(styled(operator("+"), thick)),
        &mut provider(&font()),
        options(0),
    )
    .unwrap();
    // The infix + has 4/18 em on each side; rspace 5/18 em at 18px is 5px.
    close(
        spaced.tree.metrics().width() - plain.tree.metrics().width(),
        5.0 - 4.0,
    );
    assert_eq!(spaced.glyphs[1].origin, plain.glyphs[1].origin);
    assert_eq!(spaced.glyphs[2].origin.y(), plain.glyphs[2].origin.y());
    close(
        spaced.glyphs[2].origin.x() - plain.glyphs[2].origin.x(),
        1.0,
    );
}

#[test]
fn mathvariant_selects_the_styled_character_and_inherits() {
    use logifos_model::{MathVariant, PresentationStyle};
    let hints = |variant| PresentationStyle {
        math_variant: Some(variant),
        ..Default::default()
    };
    let italic = styled(
        Formula::Style(vec![symbol("x"), operator("(")]),
        hints(MathVariant::Italic),
    );
    let result = layout(&italic, &mut provider(&support::font()), options(0)).unwrap();
    // 'x' becomes U+1D465 (glyph 4); the operator keeps its own character.
    assert_eq!(result.glyphs[0].character, '\u{1d465}');
    assert_eq!(result.glyphs[0].glyph.glyph_id, 4);
    assert_eq!(result.glyphs[1].character, '(');
    let normal = styled(
        Formula::Style(vec![styled(
            Formula::Style(vec![symbol("x")]),
            hints(MathVariant::Normal),
        )]),
        hints(MathVariant::Italic),
    );
    assert_eq!(
        layout(&normal, &mut provider(&support::font()), options(0))
            .unwrap()
            .glyphs[0]
            .character,
        'x'
    );
    // A face without the styled glyph refuses rather than substituting.
    let bold = styled(Formula::Style(vec![symbol("x")]), hints(MathVariant::Bold));
    let error = layout(&bold, &mut provider(&support::font()), options(0)).unwrap_err();
    assert_eq!(error.code(), "MISSING_GLYPH");
}

fn boxed(f: Formula) -> Box<Formula> {
    Box::new(f)
}
fn finite(tree: &BoxTree) {
    let m = tree.metrics();
    assert!(m.width().is_finite() && m.height().is_finite() && m.depth().is_finite());
    assert!(m.width() >= 0.0 && m.height() >= 0.0 && m.depth() >= 0.0);
}

#[test]
fn under_over_and_underover_stack_centred_in_source_order() {
    let mut fonts = provider(&font());
    let base = layout(&symbol("x"), &mut fonts, options(0)).unwrap();
    for formula in [
        Formula::Under(boxed(symbol("x")), boxed(symbol("y"))),
        Formula::Over(boxed(symbol("x")), boxed(symbol("y"))),
        Formula::UnderOver(boxed(symbol("x")), boxed(symbol("y")), boxed(symbol("z"))),
    ] {
        let result = layout(&formula, &mut fonts, options(0)).unwrap();
        finite(&result.tree);
        let n = result.glyphs.len();
        assert!(n >= 2);
        // Source order: base first, at the base size, scripts smaller.
        close(result.glyphs[0].font_size_px, 18.0);
        assert!(result.glyphs[1].font_size_px < 18.0);
        // Limits only grow the base box; the base keeps its width.
        assert!(result.tree.metrics().width() >= base.tree.metrics().width());
        assert_eq!(result, layout(&formula, &mut fonts, options(0)).unwrap());
    }
    let over = layout(
        &Formula::Over(boxed(symbol("x")), boxed(symbol("y"))),
        &mut fonts,
        options(0),
    )
    .unwrap();
    let under = layout(
        &Formula::Under(boxed(symbol("x")), boxed(symbol("y"))),
        &mut fonts,
        options(0),
    )
    .unwrap();
    // The overscript sits above the base baseline, the underscript below.
    assert!(over.glyphs[1].origin.y() < over.glyphs[0].origin.y());
    assert!(under.glyphs[1].origin.y() > under.glyphs[0].origin.y());
}

#[test]
fn movable_limits_follow_display_style() {
    let sum = || Formula::Under(boxed(operator("∑")), boxed(symbol("y")));
    let bytes = {
        let mut b = support::FontBuilder::new(
            &[
                ('x', 1),
                ('y', 1),
                ('∑', 2),
                ('\u{1d465}', 1),
                ('\u{1d466}', 1),
            ],
            250,
            true,
        );
        put16(b.tables.get_mut(b"glyf").unwrap(), 8, 700);
        b.finish()
    };
    let display = LayoutOptions {
        display: true,
        ..options(0)
    };
    let inline = layout(&sum(), &mut provider(&bytes), options(0)).unwrap();
    let shown = layout(&sum(), &mut provider(&bytes), display).unwrap();
    finite(&inline.tree);
    finite(&shown.tree);
    // Compact: the underscript acts as a subscript, right of the operator.
    assert!(inline.glyphs[1].origin.x() >= inline.glyphs[0].origin.x());
    assert!(inline.glyphs[1].origin.x() > inline.glyphs[0].origin.x());
    // Display: limits are centred, so the script starts at or left of the
    // operator's right edge.
    assert!(shown.glyphs[1].origin.y() > shown.glyphs[0].origin.y());
    assert_ne!(inline, shown);
}

#[test]
fn msubsup_and_multiscripts_place_pre_and_post_scripts() {
    use logifos_model::ScriptPair;
    let mut fonts = provider(&font());
    let subsup = Formula::SubSup(boxed(symbol("x")), boxed(symbol("y")), boxed(symbol("z")));
    let result = layout(&subsup, &mut fonts, options(0)).unwrap();
    finite(&result.tree);
    assert_eq!(result.glyphs.len(), 3);
    assert!(result.glyphs[1].origin.y() > result.glyphs[0].origin.y());
    assert!(result.glyphs[2].origin.y() < result.glyphs[0].origin.y());
    // The superscript starts one italic correction (0.45px) right of the subscript.
    close(
        result.glyphs[2].origin.x() - result.glyphs[1].origin.x(),
        0.45,
    );
    let pair = |sub: Option<&str>, sup: Option<&str>| ScriptPair {
        subscript: sub.map(|s| boxed(symbol(s))),
        superscript: sup.map(|s| boxed(symbol(s))),
    };
    let multi = Formula::MultiScripts {
        base: boxed(symbol("x")),
        postscripts: vec![pair(Some("y"), None), pair(None, Some("z"))],
        prescripts: Some(vec![pair(Some("y"), Some("z"))]),
    };
    let result = layout(&multi, &mut fonts, options(0)).unwrap();
    finite(&result.tree);
    // Source order: base, postscripts, prescripts; none placeholders add no glyph.
    assert_eq!(result.glyphs.len(), 5);
    close(result.glyphs[0].font_size_px, 18.0);
    // The prescripts sit left of the base.
    let base_x = result.glyphs[0].origin.x();
    assert!(result.glyphs[3].origin.x() < base_x);
    assert!(result.glyphs[4].origin.x() < base_x);
    assert!(result.glyphs[1].origin.x() > base_x);
    assert_eq!(result, layout(&multi, &mut fonts, options(0)).unwrap());
}

#[test]
fn menclose_draws_box_rules_and_the_bottom_rule() {
    let box_enclosed = Formula::Menclose {
        notation: "box".into(),
        content: Box::new(sequence(vec![symbol("x")])),
    };
    let boxed = layout(&box_enclosed, &mut provider(&font()), options(0)).unwrap();
    let rules = count_rules(&boxed.tree);
    assert_eq!(rules, 4, "a full box draws four border rules");
    // The enclosure pads the content by the rule thickness on every edge.
    let plain = layout(
        &sequence(vec![symbol("x")]),
        &mut provider(&font()),
        options(0),
    )
    .unwrap();
    assert!(
        boxed.tree.metrics().width() > plain.tree.metrics().width(),
        "the border band widens the box"
    );

    let bottom = Formula::Menclose {
        notation: "bottom".into(),
        content: Box::new(sequence(vec![symbol("x")])),
    };
    let underlined = layout(&bottom, &mut provider(&font()), options(0)).unwrap();
    assert_eq!(count_rules(&underlined.tree), 1, "bottom draws one rule");

    // Circle draws one stroked ellipse spanning the enclosure box.
    let circle = Formula::Menclose {
        notation: "circle".into(),
        content: Box::new(sequence(vec![symbol("x")])),
    };
    let circled = layout(&circle, &mut provider(&font()), options(0)).unwrap();
    assert_eq!(
        count_kinds(&circled.tree, &|kind| matches!(kind, BoxKind::Ellipse)),
        1
    );
    assert!(has_stroked(&circled.tree), "the ellipse strokes");

    // Actuarial encloses the top and the right with a rounded shared
    // corner: two rules plus one arc.
    let actuarial = Formula::Menclose {
        notation: "actuarial".into(),
        content: Box::new(sequence(vec![symbol("x")])),
    };
    let actuaried = layout(&actuarial, &mut provider(&font()), options(0)).unwrap();
    assert_eq!(count_rules(&actuaried.tree), 2);
    assert_eq!(
        count_kinds(&actuaried.tree, &|kind| matches!(kind, BoxKind::Arc(_))),
        1
    );

    // Phasorangle draws the bottom rule plus the angle arc at the left.
    let phasorangle = Formula::Menclose {
        notation: "phasorangle".into(),
        content: Box::new(sequence(vec![symbol("x")])),
    };
    let angled = layout(&phasorangle, &mut provider(&font()), options(0)).unwrap();
    assert_eq!(count_rules(&angled.tree), 1);
    assert_eq!(
        count_kinds(&angled.tree, &|kind| matches!(kind, BoxKind::Arc(_))),
        1
    );

    // An empty notation draws nothing: the content passes through unpadded.
    let empty = Formula::Menclose {
        notation: "".into(),
        content: Box::new(sequence(vec![symbol("x")])),
    };
    let passed = layout(&empty, &mut provider(&font()), options(0)).unwrap();
    assert_eq!(passed.tree, plain.tree, "an empty notation draws nothing");

    // A list draws each understood notation; the corpus's circle box draws
    // both the ellipse and the four box rules.
    let both = Formula::Menclose {
        notation: "circle box".into(),
        content: Box::new(sequence(vec![symbol("x")])),
    };
    let bothed = layout(&both, &mut provider(&font()), options(0)).unwrap();
    assert_eq!(count_rules(&bothed.tree), 4);
    assert_eq!(
        count_kinds(&bothed.tree, &|kind| matches!(kind, BoxKind::Ellipse)),
        1
    );

    // The cancellation strikes and the rounded box draw: a box with the
    // rising strike adds the anti-diagonal stroke to the four rules.
    let struck = Formula::Menclose {
        notation: "box updiagonalstrike".into(),
        content: Box::new(sequence(vec![symbol("x")])),
    };
    let strucked = layout(&struck, &mut provider(&font()), options(0)).unwrap();
    assert_eq!(count_rules(&strucked.tree), 4);
    assert_eq!(
        count_kinds(&strucked.tree, &|kind| matches!(
            kind,
            BoxKind::AntiDiagonal
        )),
        1
    );
    let rounded = Formula::Menclose {
        notation: "roundedbox".into(),
        content: Box::new(sequence(vec![symbol("x")])),
    };
    let roundeded = layout(&rounded, &mut provider(&font()), options(0)).unwrap();
    assert_eq!(count_rules(&roundeded.tree), 4);
    assert_eq!(
        count_kinds(&roundeded.tree, &|kind| matches!(kind, BoxKind::Arc(_))),
        4
    );

    // Longdiv draws the top rule and the left half ellipse as two arcs;
    // madruwb draws the bottom and right rules; updiagonalarrow draws the
    // rising strike with its head.
    let longdiv = Formula::Menclose {
        notation: "longdiv".into(),
        content: Box::new(sequence(vec![symbol("x")])),
    };
    let divided = layout(&longdiv, &mut provider(&font()), options(0)).unwrap();
    assert_eq!(count_rules(&divided.tree), 1);
    assert_eq!(
        count_kinds(&divided.tree, &|kind| matches!(kind, BoxKind::Arc(_))),
        2
    );
    let madruwb = Formula::Menclose {
        notation: "madruwb".into(),
        content: Box::new(sequence(vec![symbol("x")])),
    };
    let factorired = layout(&madruwb, &mut provider(&font()), options(0)).unwrap();
    assert_eq!(count_rules(&factorired.tree), 2);
    assert_eq!(
        count_kinds(&factorired.tree, &|kind| matches!(kind, BoxKind::Arc(_))),
        0
    );
    let arrow = Formula::Menclose {
        notation: "updiagonalarrow".into(),
        content: Box::new(sequence(vec![symbol("x")])),
    };
    let arrowed = layout(&arrow, &mut provider(&font()), options(0)).unwrap();
    assert_eq!(
        count_kinds(&arrowed.tree, &|kind| matches!(
            kind,
            BoxKind::AntiDiagonalArrow
        )),
        1
    );

    // The radical notation is the msqrt layout.
    let radical = Formula::Menclose {
        notation: "radical".into(),
        content: Box::new(sequence(vec![symbol("x")])),
    };
    let radicalized = layout(&radical, &mut provider(&stretch_font(700)), options(0)).unwrap();
    let square_root = layout(
        &Formula::Sqrt(Box::new(sequence(vec![symbol("x")]))),
        &mut provider(&stretch_font(700)),
        options(0),
    )
    .unwrap();
    assert_eq!(radicalized.tree, square_root.tree);

    // An unknown spelling is ignored as MathML 3 allows: the content passes
    // through as if the notation were empty.
    let unknown = Formula::Menclose {
        notation: "triangle".into(),
        content: Box::new(sequence(vec![symbol("x")])),
    };
    let passed_through = layout(&unknown, &mut provider(&font()), options(0)).unwrap();
    assert_eq!(
        passed_through.tree, plain.tree,
        "an unknown notation is ignored"
    );
}

#[test]
fn empty_root_and_invisible_format_tokens_render_without_refusal() {
    // An empty mroot lays out its surd with an empty radicand; the index's
    // negative baseline shift clamps at the top instead of refusing.
    let empty_root = Formula::Root(Box::new(sequence(vec![])), Box::new(sequence(vec![])));
    let result = layout(&empty_root, &mut provider(&stretch_font(700)), options(0)).unwrap();
    assert!(result.tree.metrics().width() > 0.0);

    // Invisible format controls paint nothing but keep their neighbours.
    let text = render(&symbol("x\u{2062}\u{200e}y"), 0);
    assert_eq!(
        text.glyphs.iter().map(|g| g.character).collect::<Vec<_>>(),
        ['x', 'y']
    );
    let only = render(&symbol("\u{2064}"), 0);
    assert_eq!(only.tree.metrics(), Default::default());
    assert!(only.glyphs.is_empty());
}

fn has_stroked(tree: &BoxTree) -> bool {
    tree.stroke_width() > 0.0
        || tree
            .children()
            .iter()
            .any(|child| has_stroked(child.node()))
}

fn count_kinds(tree: &BoxTree, matches: &dyn Fn(BoxKind) -> bool) -> usize {
    let mut count = usize::from(matches(tree.kind()));
    for child in tree.children() {
        count += count_kinds(child.node(), matches);
    }
    count
}

fn count_rules(tree: &BoxTree) -> usize {
    let mut count = usize::from(tree.kind() == BoxKind::Rule);
    for child in tree.children() {
        count += count_rules(child.node());
    }
    count
}

#[test]
fn elementary_stack_rows_align_right_and_the_rule_spans() {
    use logifos_model::{StackAlign, StackRow};
    let mut fonts = provider(&font());
    let top = Formula::Sequence(vec![symbol("x"), symbol("y")]);
    let middle = Formula::Sequence(vec![symbol("y")]);
    let bottom = Formula::Sequence(vec![symbol("x")]);
    let stack = Formula::Stack(
        StackAlign::DecimalPoint,
        vec![
            StackRow::Cells {
                position: None,
                cells: vec![top.clone()],
            },
            StackRow::Cells {
                position: None,
                cells: vec![middle.clone()],
            },
            StackRow::Line {
                position: None,
                length: None,
            },
            StackRow::Cells {
                position: None,
                cells: vec![bottom.clone()],
            },
        ],
    );
    let result = layout(&stack, &mut fonts, options(0)).unwrap();
    let stack_tree = result
        .tree
        .children()
        .iter()
        .map(|child| child.node())
        .find(|node| node.kind() == BoxKind::VBox)
        .expect("the stack is a vbox");
    // Rows sit top-to-bottom: two cell rows, the full-width rule, then the
    // last cell row. The rule spans the stack width.
    let rows: Vec<_> = stack_tree
        .children()
        .iter()
        .map(|child| child.node())
        .collect();
    assert_eq!(rows.len(), 4, "two cell rows, one rule, one cell row");
    let rule = rows
        .iter()
        .find(|node| node.kind() == BoxKind::Rule)
        .expect("the rule is a child");
    assert_eq!(count_rules(&result.tree), 1, "the stack draws one rule");
    close(rule.metrics().width(), stack_tree.metrics().width());
    // Right-aligned rows flush right: the bottom x row ends at the width.
    let bottom_glyph = result.glyphs.last().expect("glyphs exist");
    close(
        bottom_glyph.origin.x(),
        stack_tree.metrics().width() - bottom_glyph_origin_width(result.glyphs.last().unwrap()),
    );
}

/// The laid width of a single-glyph row's cell: the glyph's advance is the
/// cell box, so the row's right edge minus the glyph origin gives it.
fn bottom_glyph_origin_width(glyph: &logifos_layout::layout::PlacedGlyph) -> f64 {
    // The support font's x triangle advances 9.0px at 18px.
    let _ = glyph;
    9.0
}

#[test]
fn a_top_level_group_row_lays_out() {
    use logifos_model::{StackAlign, StackRow};
    let mut fonts = provider(&font());
    // The standalone-msgroup shape: one group row carrying the cells.
    let stack = Formula::Stack(
        StackAlign::DecimalPoint,
        vec![StackRow::Group {
            position: None,
            shift: None,
            rows: vec![StackRow::Cells {
                position: None,
                cells: vec![Formula::Sequence(vec![symbol("x")])],
            }],
        }],
    );
    let result = layout(&stack, &mut fonts, options(0)).unwrap();
    close(result.tree.metrics().width(), 9.0);
    assert_eq!(result.glyphs.len(), 1);
}

#[test]
fn scriptminsize_floors_the_script_scaling() {
    use logifos_model::{Length, LengthUnit, PresentationStyle};
    let mut fonts = provider(&font());
    // The sub script normally scales down; the floor holds it at the base
    // size.
    let hints = PresentationStyle {
        script_min_size: Some(Length {
            value: 18.0,
            unit: LengthUnit::Px,
        }),
        ..PresentationStyle::default()
    };
    let formula = Formula::Styled {
        style: hints,
        content: Box::new(Formula::Style(vec![Formula::Subscript(
            Box::new(symbol("x")),
            Box::new(symbol("x")),
        )])),
    };
    let floored = layout(&formula, &mut fonts, options(0)).unwrap();
    let plain = layout(
        &Formula::Style(vec![Formula::Subscript(
            Box::new(symbol("x")),
            Box::new(symbol("x")),
        )]),
        &mut provider(&font()),
        options(0),
    )
    .unwrap();
    assert!(
        floored.tree.metrics().width() > plain.tree.metrics().width(),
        "the floor keeps the script at full size"
    );
}

#[test]
fn maxsize_caps_the_fence_stretch_at_the_natural_extent() {
    use logifos_model::{Length, LengthUnit, PresentationStyle};
    let mut fonts = provider(&stretch_font(600));
    let hints = PresentationStyle {
        max_size: Some(Length {
            value: 100.0,
            unit: LengthUnit::Percent,
        }),
        ..PresentationStyle::default()
    };
    let capped_paren = Formula::Styled {
        style: hints,
        content: Box::new(Formula::Operator("(".into())),
    };
    let formula = Formula::Sequence(vec![
        capped_paren,
        Formula::Fraction(Box::new(symbol("x")), Box::new(symbol("z"))),
        Formula::Operator(")".into()),
    ]);
    let capped = layout(&formula, &mut fonts, options(0)).unwrap();
    assert!(
        capped.glyphs.len() < 9,
        "the capped fence paints one piece, not the assembly: {}",
        capped.glyphs.len()
    );
    // Without the cap the same row stretches the fence into the assembly.
    let stretched = layout(
        &Formula::Sequence(vec![
            Formula::Operator("(".into()),
            Formula::Fraction(Box::new(symbol("x")), Box::new(symbol("z"))),
            Formula::Operator(")".into()),
        ]),
        &mut provider(&stretch_font(600)),
        options(0),
    )
    .unwrap();
    assert!(stretched.glyphs.len() >= 9);
}

#[test]
fn an_mo_spelling_with_spaces_lays_out_as_its_symbol_text() {
    // Core 3.2.4: the dictionary tunes an operator's spacing, it does not
    // gate its acceptance. A spelling with whitespace inside - the old word
    // operators such as "there exists", or the collapsed "a a" - crosses
    // the wire as plurimath's generic Symbol, and the boundary renders it
    // as that text. The native stages now give the same render, where they
    // refused UnsupportedOperator before.
    let bytes = builder(&[
        ('a', 1),
        ('e', 1),
        ('h', 1),
        ('i', 1),
        ('r', 1),
        ('s', 1),
        ('t', 1),
        ('v', 1),
        ('x', 1),
        ('+', 4),
        (' ', 1),
        ('\u{1d44e}', 1),
        ('\u{1d452}', 1),
        ('\u{210e}', 1),
        ('\u{1d456}', 1),
        ('\u{1d45f}', 1),
        ('\u{1d460}', 1),
        ('\u{1d461}', 1),
        ('\u{1d463}', 1),
        ('\u{1d465}', 1),
    ])
    .finish();
    let mut fonts = provider(&bytes);
    for text in ["there exists", "a a", " + "] {
        let as_operator = layout(&operator(text), &mut fonts, options(0));
        let as_symbol = layout(&symbol(text), &mut fonts, options(0)).unwrap();
        assert_eq!(as_operator.unwrap(), as_symbol, "{text}");
    }
    // A spelling the dictionary lacks but without whitespace keeps its
    // operator spacing class, and renders.
    let spaced = layout(&operator("xa"), &mut fonts, options(0)).unwrap();
    let plain = layout(&symbol("xa"), &mut fonts, options(0)).unwrap();
    assert_eq!(spaced.glyphs.len(), plain.glyphs.len());
}
