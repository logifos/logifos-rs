#[allow(dead_code)]
#[path = "../../logifos-layout/tests/support/mod.rs"]
mod support;

use logifos_layout::{
    font::{FontProvider, FontResource},
    layout::{layout, Layout, LayoutError, LayoutOptions},
};
use logifos_model::Formula;
use logifos_svg::{emit, SvgOptions};

fn render(body: &str) -> Result<Layout, LayoutError> {
    // The bare identifiers resolve through their plane-1 italic characters
    // (Core 3.2.1), which ride the same glyphs as the upright ones here.
    let bytes = support::FontBuilder::new(
        &[
            ('x', 1),
            ('y', 1),
            ('\u{1d465}', 1),
            ('\u{1d466}', 1),
            ('+', 1),
            ('(', 2),
            (')', 2),
        ],
        250,
        true,
    )
    .finish();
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
    let source = format!("<math>{body}</math>");
    let model = plurimath::parse(&source, "mathml").unwrap();
    let formula = Formula::from_wire(model.as_object().unwrap()).unwrap();
    layout(
        &formula,
        &mut fonts,
        LayoutOptions {
            font_size_px: 18.0,
            script_level: 0,
            display: false,
        },
    )
}

fn svg(layout: &Layout) -> String {
    emit(&layout.tree, &layout.glyphs, &SvgOptions::default())
        .unwrap()
        .as_str()
        .to_owned()
}

#[test]
fn mathbackground_paints_the_mstyle_panel() {
    // plurimath keeps mstyle's mathbackground as a Color marked
    // backgroundcolor (rs#326), so the panel paints behind the content
    // (Core 3.3.6.2); plurimath 0.1.13 reads the presentation attributes on
    // every element (plurimath-rs#108), so an mpadded mathbackground paints
    // its own panel too.
    let laid = render("<mstyle mathbackground='red'><mi>x</mi></mstyle>").unwrap();
    let mstyle_svg = svg(&laid);
    assert!(mstyle_svg.contains("fill=\"red\""), "{mstyle_svg}");
    assert!(mstyle_svg.matches("<path").count() >= 1, "{mstyle_svg}");
    let padded = render("<mpadded width='2em' mathbackground='red'><mi>x</mi></mpadded>").unwrap();
    let padded_svg = svg(&padded);
    assert!(padded_svg.contains("fill=\"red\""), "{padded_svg}");
}

#[test]
fn visible_containers_have_row_layout_and_svg() {
    for content in [
        "",
        "<mi>x</mi>",
        "<mi>x</mi><mo>+</mo><mi>y</mi>",
        "<mfrac><mi>x</mi><mi>y</mi></mfrac>",
    ] {
        let row = render(&format!("<mrow>{content}</mrow>")).unwrap();
        for name in ["mstyle", "merror", "mpadded"] {
            let grouped = render(&format!("<{name}>{content}</{name}>")).unwrap();
            if name != "mstyle" {
                // plurimath keeps Math::Function::Merror and Mpadded and the
                // layout wraps each group in its own HBox; metrics and
                // glyphs equal the plain row's.
                assert_eq!(grouped.tree.metrics(), row.tree.metrics(), "{name}");
                assert_eq!(grouped.glyphs, row.glyphs, "{name}");
                continue;
            }
            assert_eq!(grouped.tree, row.tree, "{name}");
            assert_eq!(grouped.glyphs, row.glyphs, "{name}");
            assert_eq!(svg(&grouped), svg(&row), "{name}");
        }
    }
}

#[test]
fn phantom_retains_dimensions_without_glyph_or_rule_output() {
    let content = "<mfrac><mi>x</mi><mi>y</mi></mfrac>";
    let visible = render(&format!("<mrow>{content}</mrow>")).unwrap();
    assert!(visible.tree.ink_bounds().is_some());
    assert!(!visible.glyphs.is_empty());
    assert!(svg(&visible).contains("<rect"));
    for name in ["mphantom", "mstyle"] {
        let hidden = render(&format!("<{name}><mphantom>{content}</mphantom></{name}>")).unwrap();
        assert_eq!(hidden.tree.metrics(), visible.tree.metrics());
        assert!(hidden.tree.ink_bounds().is_none());
        assert!(hidden.glyphs.is_empty());
        let output = svg(&hidden);
        assert!(!output.contains("<path"));
        assert!(!output.contains("<use"));
        assert!(!output.contains("<rect"));
    }
    let empty = render("<mphantom/>").unwrap();
    assert_eq!(empty.tree.metrics().width(), 0.0);
    assert!(empty.tree.ink_bounds().is_none());
}

#[test]
fn phantom_reserves_space_between_visible_siblings() {
    let visible =
        render("<mi>x</mi><mrow><mfrac><mi>x</mi><mi>y</mi></mfrac></mrow><mi>y</mi>").unwrap();
    let hidden =
        render("<mi>x</mi><mphantom><mfrac><mi>x</mi><mi>y</mi></mfrac></mphantom><mi>y</mi>")
            .unwrap();
    assert_eq!(hidden.tree.metrics(), visible.tree.metrics());
    assert_eq!(hidden.glyphs.len(), 2);
    assert_eq!(hidden.glyphs[0], visible.glyphs[0]);
    assert_eq!(hidden.glyphs[1], *visible.glyphs.last().unwrap());
    assert!(hidden.tree.ink_bounds().is_some());
    assert!(!svg(&hidden).contains("<rect"));
    assert!(svg(&hidden).contains("<path"));
}

#[test]
fn phantom_still_requires_its_contents_to_lay_out() {
    assert_eq!(
        render("<mphantom><mi>q</mi></mphantom>")
            .unwrap_err()
            .code(),
        "MISSING_GLYPH"
    );
    // A bare mspace now lays out: authored extents are all absent, which
    // Core resolves to a zero-sized spacer.
    let space = render("<mphantom><mspace/></mphantom>").unwrap();
    assert_eq!(space.tree.metrics(), Default::default());
    assert!(space.glyphs.is_empty());
}

#[test]
fn phantom_operators_keep_spacing_and_stretch_without_reappearing() {
    let visible = render("<mrow><mo>+</mo></mrow>").unwrap();
    let hidden = render("<mphantom><mo>+</mo></mphantom>").unwrap();
    assert_eq!(hidden.tree.metrics(), visible.tree.metrics());
    assert!(hidden.glyphs.is_empty());
    for wrapper in ["mstyle", "mrow", "mphantom"] {
        let visible = render(&format!(
            "<{wrapper}><mrow><mo>(</mo></mrow></{wrapper}><mfrac><mi>x</mi><mi>y</mi></mfrac>"
        ))
        .unwrap();
        let hidden = render(&format!("<{wrapper}><mphantom><mo>(</mo></mphantom></{wrapper}><mfrac><mi>x</mi><mi>y</mi></mfrac>")).unwrap();
        assert_eq!(hidden.tree.metrics(), visible.tree.metrics(), "{wrapper}");
        assert_eq!(hidden.glyphs.len(), 2, "{wrapper}");
        assert!(hidden.glyphs.iter().all(|glyph| glyph.character != '('));
    }
}
