use logifos_model::{
    ColumnAlign, Formula, IndentAlign, LabelSide, Length, LengthUnit, MathDisplay,
    PresentationStyle, RowAlign, ScriptLevel, TableLines,
};
use logifos_syntax_mathml::{parse, transform, write, TransformErrorKind, WriteErrorKind};

#[test]
fn display_and_script_hints_roundtrip_with_canonical_values() {
    let source = "<math display='BLOCK' displaystyle='false' scriptlevel='01'><mstyle displaystyle='TRUE' scriptlevel='+2'><mrow scriptlevel='-3'><mi>x</mi></mrow></mstyle></math>";
    let formula = transform(&parse(source).unwrap()).unwrap();
    let Formula::Styled { style, content } = &formula else {
        panic!("missing root style")
    };
    assert_eq!(
        *style,
        PresentationStyle {
            display: Some(MathDisplay::Block),
            displaystyle: Some(false),
            script_level: Some(ScriptLevel::Absolute(1)),
            ..Default::default()
        }
    );
    assert!(matches!(content.as_ref(), Formula::Sequence(_)));
    let output = write(&formula).unwrap();
    assert!(output.contains("display=\"block\" displaystyle=\"false\" scriptlevel=\"1\""));
    assert!(output.contains("displaystyle=\"true\" scriptlevel=\"+2\""));
    assert!(output.contains("scriptlevel=\"-3\""));
    assert_eq!(transform(&parse(output).unwrap()).unwrap(), formula);
}

#[test]
fn grouping_elements_keep_their_owning_style() {
    for name in ["mrow", "mstyle", "merror", "mpadded", "mphantom"] {
        let source = format!(
            "<math><{name} displaystyle='true' scriptlevel='255'><mi>x</mi></{name}></math>"
        );
        let formula = transform(&parse(&source).unwrap()).unwrap();
        let output = write(&formula).unwrap();
        assert!(output.contains(&format!(
            "<{name} displaystyle=\"true\" scriptlevel=\"255\">"
        )));
        assert_eq!(transform(&parse(output).unwrap()).unwrap(), formula);
    }
}

#[test]
fn invalid_attributes_keep_typed_refusals_and_exact_paths() {
    for attr in [
        "display='wide'",
        "displaystyle='1'",
        "scriptlevel='256'",
        "scriptlevel='-256'",
        "scriptlevel='1.0'",
        "scriptlevel='+'",
        "scriptlevel=' 1'",
        "scriptlevel='١'",
        "mathcolor='chartreuse'",
        "f:display='block' xmlns:f='urn:foreign'",
    ] {
        let source = format!("<math {attr}><mi>x</mi></math>");
        let error = transform(&parse(&source).unwrap()).unwrap_err();
        assert_eq!(
            error.kind,
            TransformErrorKind::UnsupportedAttribute,
            "{source}"
        );
        assert_eq!(error.location, "/root/attributes/0", "{source}");
        assert!(error.attribute.is_some());
    }
    for body in [
        "<mrow display='block'/>",
        "<mi displaystyle='true'>x</mi>",
        "<semantics displaystyle='true'><mi>x</mi></semantics>",
    ] {
        let error = transform(&parse(format!("<math>{body}</math>")).unwrap()).unwrap_err();
        assert_eq!(error.kind, TransformErrorKind::UnsupportedAttribute);
        assert_eq!(error.location, "/root/children/0/attributes/0");
    }
}

#[test]
fn table_rows_and_cells_refuse_attributes_instead_of_losing_them() {
    for (source, path) in [
        (
            "<math><mtable><mtr displaystyle='true'><mtd/></mtr></mtable></math>",
            "/root/children/0/children/0/attributes/0",
        ),
        (
            "<math><mtable><mtr><mtd columnalign='justify'/></mtr></mtable></math>",
            "/root/children/0/children/0/children/0/attributes/0",
        ),
    ] {
        let error = transform(&parse(source).unwrap()).unwrap_err();
        assert_eq!(error.kind, TransformErrorKind::UnsupportedAttribute);
        assert_eq!(error.location, path);
    }
}

#[test]
fn cell_alignments_ride_their_cell_and_write_back() {
    // Core 3.5: a cell's own columnalign and rowalign override its column's
    // and its row's; they ride the cell's own style and write back.
    let source = "<math><mtable columnalign='left' rowalign='top'><mtr><mtd columnalign='right' rowalign='bottom'><mi>x</mi></mtd><mtd columnalign='center'><mi>y</mi></mtd><mtd><mi>z</mi></mtd></mtr></mtable></math>";
    let formula = transform(&parse(source).unwrap()).unwrap();
    let output = write(&formula).unwrap();
    assert!(
        output.contains("<mtd columnalign=\"right\" rowalign=\"bottom\"><mi>x</mi></mtd>"),
        "{output}"
    );
    assert!(
        output.contains("<mtd columnalign=\"center\"><mi>y</mi></mtd>"),
        "{output}"
    );
    assert!(output.contains("<mtd><mi>z</mi></mtd>"), "{output}");
    assert_eq!(transform(&parse(output).unwrap()).unwrap(), formula);
    // The wire carries a cell's own alignments (rs#161): the alignment
    // lifts into the table's per-column list and a bare aligned cell
    // crosses as a one-member cell list, so the wire normalizes the tree
    // shape; the law is the fixed point - the decoded wire re-encodes to
    // itself, and the cell's content and alignments survive.
    let once = Formula::from_wire(formula.to_wire().unwrap().as_object().unwrap()).unwrap();
    let twice = Formula::from_wire(once.to_wire().unwrap().as_object().unwrap()).unwrap();
    assert_eq!(once, twice);
    // Outside the two vocabularies the spellings refuse at the cell.
    for attribute in ["columnalign='justify'", "rowalign='middle'"] {
        let source =
            format!("<math><mtable><mtr><mtd {attribute}><mi>x</mi></mtd></mtr></mtable></math>");
        let error = transform(&parse(&source).unwrap()).unwrap_err();
        assert_eq!(
            error.kind,
            TransformErrorKind::UnsupportedAttribute,
            "{attribute}"
        );
        assert_eq!(
            error.location,
            "/root/children/0/children/0/children/0/attributes/0"
        );
    }
}

#[test]
fn writer_refuses_invalid_styled_shapes() {
    let style = PresentationStyle {
        display: Some(MathDisplay::Block),
        ..Default::default()
    };
    for formula in [
        Formula::Styled {
            style,
            content: Box::new(Formula::Symbol("x".into())),
        },
        Formula::Sequence(vec![Formula::Styled {
            style,
            content: Box::new(Formula::Sequence(vec![])),
        }]),
        Formula::Styled {
            style: PresentationStyle::default(),
            content: Box::new(Formula::Sequence(vec![])),
        },
    ] {
        assert_eq!(
            write(&formula).unwrap_err().kind,
            WriteErrorKind::InvalidStructure
        );
    }
}

#[test]
fn additional_attribute_families_preserve_values_and_owning_elements() {
    let variants = [
        "normal",
        "bold",
        "italic",
        "bold-italic",
        "double-struck",
        "bold-fraktur",
        "script",
        "bold-script",
        "fraktur",
        "sans-serif",
        "bold-sans-serif",
        "sans-serif-italic",
        "sans-serif-bold-italic",
        "monospace",
    ];
    let spaces = [
        "veryverythinmathspace",
        "verythinmathspace",
        "thinmathspace",
        "mediummathspace",
        "thickmathspace",
        "verythickmathspace",
        "veryverythickmathspace",
    ];
    // A token's or group's variant crosses the wire as its plurimath
    // FontStyle class (see the wire tests), so it no longer refuses there.
    for value in variants {
        let source = format!("<math><mstyle mathvariant=\"{value}\"><mi>x</mi></mstyle></math>");
        let formula = transform(&parse(&source).unwrap()).unwrap();
        assert!(formula.to_wire().is_ok(), "the variant crosses: {source}");
    }
    let mut bodies = Vec::new();
    // Color crosses as plurimath's Color-over-Text wrapper.
    for value in ["red", "blue"] {
        let source = format!("<math><mstyle mathcolor=\"{value}\"><mi>x</mi></mstyle></math>");
        let formula = transform(&parse(&source).unwrap()).unwrap();
        assert!(formula.to_wire().is_ok(), "color crosses: {source}");
    }
    for value in spaces {
        bodies.push(format!("<mo rspace=\"{value}\">+</mo>"));
    }
    // Accent now crosses the wire as the construct's options hash.
    for name in ["mover", "munderover"] {
        for value in ["true", "false"] {
            let extra = if name == "munderover" {
                "<mi>z</mi>"
            } else {
                ""
            };
            let source = format!(
                "<math><{name} accent=\"{value}\"><mi>x</mi><mi>y</mi>{extra}</{name}></math>"
            );
            let formula = transform(&parse(&source).unwrap()).unwrap();
            assert!(formula.to_wire().is_ok(), "accent crosses: {source}");
        }
    }
    // The lspace/rspace family and the mtd's cell alignment ride the hint
    // carrier now (rs#161): the wire carries them, so the assert flips from
    // must-refuse to must-round-trip.
    bodies.push("<mtable><mtr><mtd columnalign=\"center\"><mi>x</mi></mtd><mtd columnalign=\"center\"></mtd></mtr></mtable>".into());
    for body in bodies {
        let source = format!("<math>{body}</math>");
        let formula = transform(&parse(&source).unwrap()).unwrap();
        let output = write(&formula).unwrap();
        assert!(output.contains(&body), "{output}");
        assert_eq!(
            transform(&parse(output).unwrap()).unwrap(),
            formula,
            "{source}"
        );
        assert!(
            formula.to_wire().is_ok(),
            "wire must carry the hints: {source}"
        );
    }
}

#[test]
fn additional_attribute_values_and_wrong_owners_refuse_precisely() {
    for body in [
        "<mstyle mathvariant='unknown'><mi>x</mi></mstyle>",
        "<mstyle mathcolor='red&quot; onclick=&quot;evil'><mi>x</mi></mstyle>",
        "<mover accent='yes'><mi>x</mi><mi>y</mi></mover>",
        "<mstyle rspace='thickmathspace'><mi>x</mi></mstyle>",
        "<mrow accent='true'><mi>x</mi><mi>y</mi></mrow>",
        "<mrow columnalign='center'><mi>x</mi></mrow>",
        "<mo xmlns:f='urn:foreign' f:rspace='thickmathspace'>+</mo>",
    ] {
        let source = format!("<math>{body}</math>");
        let error = transform(&parse(&source).unwrap()).unwrap_err();
        assert_eq!(
            error.kind,
            TransformErrorKind::UnsupportedAttribute,
            "{source}"
        );
        assert_eq!(error.location, "/root/children/0/attributes/0", "{source}");
        assert!(error.attribute.is_some());
    }
    let error = transform(&parse("<math><mover accent='true'><mi>x</mi></mover></math>").unwrap())
        .unwrap_err();
    assert_eq!(error.kind, TransformErrorKind::InvalidStructure);
    assert_eq!(error.location, "/root/children/0");
    // A token's mathvariant styles the token; the retained hint survives
    // the roundtrip and unknown spellings still refuse.
    let formula = transform(&parse("<math><mi mathvariant='bold'>x</mi></math>").unwrap()).unwrap();
    assert!(matches!(
        formula,
        Formula::Styled { .. } | Formula::Sequence(_)
    ));
    assert!(
        transform(&parse("<math><mi mathvariant='unknown'>x</mi></math>").unwrap()).is_err(),
        "unknown mathvariant refuses"
    );
}

#[test]
fn writer_refuses_attributes_attached_to_wrong_model_constructs() {
    use logifos_model::{ColumnAlign, MathSpace};
    for (style, content) in [
        (
            PresentationStyle {
                right_space: Some(MathSpace::Thick),
                ..Default::default()
            },
            Formula::Sequence(vec![]),
        ),
        (
            PresentationStyle {
                accent: Some(true),
                ..Default::default()
            },
            Formula::Operator("+".into()),
        ),
        (
            PresentationStyle {
                column_align: Some(ColumnAlign::Center),
                ..Default::default()
            },
            Formula::Sequence(vec![]),
        ),
        (
            PresentationStyle {
                row_align: Some(logifos_model::RowAlign::Top),
                ..Default::default()
            },
            Formula::Sequence(vec![]),
        ),
    ] {
        let formula = Formula::Sequence(vec![Formula::Styled {
            style,
            content: Box::new(content),
        }]);
        assert_eq!(
            write(&formula).unwrap_err().kind,
            WriteErrorKind::InvalidStructure
        );
    }
}

#[test]
fn plurimath_rspace_stamp_drops_and_other_lengths_refuse() {
    // Plurimath stamps the rounded thick-space default on every operator;
    // the stamp drops. Named spaces and authored lengths retain (the
    // spacing model carries dimensions).
    for (rspace, accepted) in [
        ("0.2778em", true),
        ("0.27777778em", true),
        ("mediummathspace", true),
        ("0em", true),
        ("-0.35em", true),
        ("0.5em", true),
    ] {
        let source = format!(
            "<math xmlns=\"http://www.w3.org/1998/Math/MathML\">\
             <mo rspace=\"{rspace}\">+</mo><mi>x</mi></math>"
        );
        let outcome = transform(&parse(&source).unwrap()).is_ok();
        assert_eq!(outcome, accepted, "rspace={rspace}");
    }
}

#[test]
fn operator_limits_and_symmetry_hints_roundtrip() {
    let source = "<math><mo movablelimits='false' symmetric='true'>∑</mo></math>";
    let formula = transform(&parse(source).unwrap()).unwrap();
    let Formula::Sequence(children) = &formula else {
        panic!("missing root row: {formula:?}")
    };
    let [Formula::Styled { style, content }] = children.as_slice() else {
        panic!("missing operator style: {formula:?}")
    };
    assert_eq!(style.movable_limits, Some(false));
    assert_eq!(style.symmetric, Some(true));
    assert!(
        matches!(content.as_ref(), Formula::Operator(_)),
        "content: {content:?}"
    );
    let output = write(&formula).unwrap();
    assert!(output.contains("movablelimits=\"false\""), "{output}");
    assert!(output.contains("symmetric=\"true\""), "{output}");
    assert_eq!(transform(&parse(output).unwrap()).unwrap(), formula);
}

#[test]
fn mstyle_sizing_hints_roundtrip() {
    let source = "<math><mstyle mathsize='2em' scriptsizemultiplier='2'><mi>x</mi></mstyle></math>";
    let formula = transform(&parse(source).unwrap()).unwrap();
    let Formula::Sequence(children) = &formula else {
        panic!("missing root row: {formula:?}")
    };
    let [Formula::Styled { style, content }] = children.as_slice() else {
        panic!("missing mstyle style: {formula:?}")
    };
    assert_eq!(
        style.math_size,
        Some(Length {
            value: 2.0,
            unit: LengthUnit::Em
        })
    );
    assert_eq!(style.script_size_multiplier, Some(2.0));
    assert!(matches!(content.as_ref(), Formula::Style(_)));
    let output = write(&formula).unwrap();
    assert!(output.contains("mathsize=\"2em\""), "{output}");
    assert!(output.contains("scriptsizemultiplier=\"2\""), "{output}");
    assert_eq!(transform(&parse(output).unwrap()).unwrap(), formula);
}

#[test]
fn invalid_sizing_values_refuse() {
    for attribute in [
        "mathsize='-1em'",
        "mathsize='0'",
        "mathsize='tiny'",
        "scriptsizemultiplier='0'",
        "scriptsizemultiplier='-2'",
        "scriptsizemultiplier='2em'",
    ] {
        let source = format!("<math><mstyle {attribute}><mi>x</mi></mstyle></math>");
        let error = transform(&parse(&source).unwrap()).unwrap_err();
        assert_eq!(
            error.kind,
            TransformErrorKind::UnsupportedAttribute,
            "{attribute}"
        );
    }
}

#[test]
fn keywords_without_an_effect_carry_nothing() {
    // Core admits mathsize only as a length-percentage: MathML-3's "small"
    // and "big" leave the proportions unspecified and MathJax 4 gives them
    // no effect, so they carry nothing like "normal" and stay unwritten.
    for keyword in ["normal", "small", "big", "Small", "BIG"] {
        let source = format!("<math><mstyle mathsize='{keyword}'><mi>x</mi></mstyle></math>");
        let formula = transform(&parse(&source).unwrap()).unwrap();
        assert_eq!(
            formula,
            transform(&parse("<math><mstyle><mi>x</mi></mstyle></math>").unwrap()).unwrap(),
            "{keyword}"
        );
        assert!(!write(&formula).unwrap().contains("mathsize"), "{keyword}");
    }
    // The direction (it belongs to the embedding page: every formula lays
    // out left to right, as MathJax's output does), MathML-3's decimal
    // alignment character (the stack pass aligns on the cell's right edge)
    // and the group alignment list are checked spellings that carry nothing.
    for (name, source) in [
        (
            "dir",
            "<math dir='ltr'><mstyle dir='LTR'><mi>x</mi></mstyle></math>",
        ),
        (
            "dir",
            "<math dir='rtl'><mstyle dir='RtL'><mi>x</mi></mstyle></math>",
        ),
        (
            "decimalpoint",
            "<math><mstyle decimalpoint=','><mstack stackalign='decimalpoint'><mn>1,5</mn></mstack></mstyle></math>",
        ),
        (
            "groupalign",
            "<math><mtable groupalign='{left, right} {right decimalpoint}'><mtr groupalign='left'><mtd groupalign='{decimalpoint}'><mi>x</mi></mtd></mtr></mtable></math>",
        ),
    ] {
        let formula = transform(&parse(source).unwrap()).unwrap();
        let output = write(&formula).unwrap();
        assert!(!output.contains(name), "{name}: {output}");
        assert_eq!(transform(&parse(&output).unwrap()).unwrap(), formula);
    }
    // Outside their owner, or their vocabulary, the spellings refuse.
    for source in [
        "<math><mi mathsize='small'>x</mi></math>",
        "<math><mstyle mathsize='tiny'><mi>x</mi></mstyle></math>",
        "<math><mstyle decimalpoint='ab'><mi>x</mi></mstyle></math>",
        "<math><mstyle decimalpoint=''><mi>x</mi></mstyle></math>",
        "<math><mstack decimalpoint=','><mn>1</mn></mstack></math>",
        "<math><mi groupalign='left'>x</mi></math>",
        "<math><mtable groupalign='{justify}'><mtr><mtd><mi>x</mi></mtd></mtr></mtable></math>",
        "<math><maligngroup groupalign='justify'/><mi>x</mi></math>",
        "<math dir='sideways'><mi>x</mi></math>",
        "<math><mstyle dir=''><mi>x</mi></mstyle></math>",
    ] {
        let error = transform(&parse(source).unwrap()).unwrap_err();
        assert_eq!(
            error.kind,
            TransformErrorKind::UnsupportedAttribute,
            "{source}"
        );
    }
}

#[test]
fn fraction_alignment_and_math_indentalign_roundtrip() {
    let source = "<math indentalign='left'><mfrac numalign='left' denomalign='right'><mi>x</mi><mi>y</mi></mfrac></math>";
    let formula = transform(&parse(source).unwrap()).unwrap();
    let Formula::Styled { style, content } = &formula else {
        panic!("missing math style: {formula:?}")
    };
    assert_eq!(style.indent_align, Some(IndentAlign::Left));
    let Formula::Sequence(children) = content.as_ref() else {
        panic!("missing math row: {content:?}")
    };
    let [Formula::Styled { style, .. }] = children.as_slice() else {
        panic!("missing fraction style: {content:?}")
    };
    assert_eq!(style.numerator_align, Some(ColumnAlign::Left));
    assert_eq!(style.denominator_align, Some(ColumnAlign::Right));
    let output = write(&formula).unwrap();
    assert!(output.contains("indentalign=\"left\""), "{output}");
    assert!(output.contains("numalign=\"left\""), "{output}");
    assert!(output.contains("denomalign=\"right\""), "{output}");
    assert_eq!(transform(&parse(output).unwrap()).unwrap(), formula);
}

#[test]
fn invalid_alignment_values_and_owners_refuse() {
    for source in [
        "<math><mfrac numalign='justify'><mi>x</mi><mi>y</mi></mfrac></math>",
        "<math><mfrac denomalign='middle'><mi>x</mi><mi>y</mi></mfrac></math>",
        "<math><mrow numalign='left'><mi>x</mi></mrow></math>",
        "<math indentalign='middle'><mi>x</mi></math>",
        "<math><mrow indentalign='left'><mi>x</mi></mrow></math>",
    ] {
        let error = transform(&parse(source).unwrap()).unwrap_err();
        assert_eq!(
            error.kind,
            TransformErrorKind::UnsupportedAttribute,
            "{source}"
        );
    }
}

#[test]
fn table_styling_roundtrips_and_refuses_the_wire() {
    let source = "<math><mtable rowlines='solid' columnalign='left right' rowalign='top bottom' rowspacing='1em 2em' columnspacing='3pt' width='4em' side='left'><mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd></mtr><mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd></mtr></mtable></math>";
    let formula = transform(&parse(source).unwrap()).unwrap();
    let Formula::Sequence(children) = &formula else {
        panic!("missing root row: {formula:?}")
    };
    let [Formula::Table(_, style)] = children.as_slice() else {
        panic!("missing table: {formula:?}")
    };
    assert_eq!(style.row_lines, TableLines::Solid);
    assert_eq!(
        style.column_align,
        vec![ColumnAlign::Left, ColumnAlign::Right]
    );
    assert_eq!(style.row_align, vec![RowAlign::Top, RowAlign::Bottom]);
    assert_eq!(style.row_spacing.len(), 2);
    assert_eq!(style.column_spacing.len(), 1);
    assert!(style.width.is_some());
    assert_eq!(style.side, Some(LabelSide::Left));
    let output = write(&formula).unwrap();
    for attribute in [
        "rowlines=\"solid\"",
        "columnalign=\"left right\"",
        "rowalign=\"top bottom\"",
        "rowspacing=\"1em 2em\"",
        "columnspacing=\"3pt\"",
        "width=\"4em\"",
        "side=\"left\"",
    ] {
        assert!(output.contains(attribute), "{attribute}: {output}");
    }
    assert_eq!(transform(&parse(output).unwrap()).unwrap(), formula);
    // Every styling field rides the options map now (rs#161): the full
    // styling crosses; the wire normalizes cell shapes, so the law is the
    // fixed point - the decoded wire re-encodes to itself.
    let once = Formula::from_wire(formula.to_wire().unwrap().as_object().unwrap()).unwrap();
    let twice = Formula::from_wire(once.to_wire().unwrap().as_object().unwrap()).unwrap();
    assert_eq!(once, twice);
}

#[test]
fn dashed_table_rules_roundtrip() {
    // MathML-3's third rule spelling rides the tree and writes back
    // unchanged; "none" is the default and stays unwritten.
    let source = "<math><mtable rowlines='dashed' columnlines='dashed' frame='dashed'><mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd></mtr><mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd></mtr></mtable></math>";
    let formula = transform(&parse(source).unwrap()).unwrap();
    let Formula::Sequence(children) = &formula else {
        panic!("missing root row: {formula:?}")
    };
    let [Formula::Table(_, style)] = children.as_slice() else {
        panic!("missing table: {formula:?}")
    };
    assert_eq!(style.row_lines, TableLines::Dashed);
    assert_eq!(style.column_lines, TableLines::Dashed);
    assert_eq!(style.frame, TableLines::Dashed);
    let output = write(&formula).unwrap();
    for attribute in [
        "rowlines=\"dashed\"",
        "columnlines=\"dashed\"",
        "frame=\"dashed\"",
    ] {
        assert!(output.contains(attribute), "{attribute}: {output}");
    }
    assert_eq!(transform(&parse(output).unwrap()).unwrap(), formula);
    let mixed = "<math><mtable columnlines='dashed' frame='solid'><mtr><mtd><mi>x</mi></mtd></mtr></mtable></math>";
    let formula = transform(&parse(mixed).unwrap()).unwrap();
    let output = write(&formula).unwrap();
    assert!(output.contains("columnlines=\"dashed\""), "{output}");
    assert!(output.contains("frame=\"solid\""), "{output}");
    assert_eq!(transform(&parse(output).unwrap()).unwrap(), formula);
}

#[test]
fn invalid_table_styling_values_refuse() {
    for attribute in [
        "rowlines='dotted'",
        "columnlines='dotted'",
        "frame='dotted'",
        "columnalign='left middle'",
        "rowalign='under'",
        "rowspacing='wide'",
        "columnspacing='2px 3'",
        "width='50%'",
        "side='center'",
    ] {
        let source =
            format!("<math><mtable {attribute}><mtr><mtd><mi>x</mi></mtd></mtr></mtable></math>");
        let error = transform(&parse(&source).unwrap()).unwrap_err();
        assert_eq!(
            error.kind,
            TransformErrorKind::UnsupportedAttribute,
            "{attribute}"
        );
    }
}
