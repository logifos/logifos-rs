use logifos_model::{
    Formula, LineBreakStyle, MathVariant, PresentationStyle, TableLines, TableStyle, MAX_DEPTH,
    MAX_NODES,
};
use logifos_syntax_mathml::{
    parse, transform, write, MathmlDocument, Node, TransformError, TransformErrorKind,
    MATHML_NAMESPACE,
};

fn converted(source: &str) -> Formula {
    let document = parse(source).unwrap();
    let original = document.clone();
    let formula = transform(&document).unwrap();
    assert_eq!(document, original, "conversion changed syntax");
    let serialized = logifos_syntax_mathml::write(&formula).unwrap();
    assert_eq!(transform(&parse(serialized).unwrap()).unwrap(), formula);
    formula
}

fn symbol(text: &str) -> Formula {
    Formula::Symbol(text.into())
}

/// Core 3.2.1: a single-character mi carries the italic mathvariant by
/// default.
fn identifier(text: &str) -> Formula {
    Formula::Styled {
        style: PresentationStyle {
            math_variant: Some(MathVariant::Italic),
            ..Default::default()
        },
        content: Box::new(symbol(text)),
    }
}

fn operator(text: &str) -> Formula {
    Formula::Operator(text.into())
}

fn refused(source: &str, kind: TransformErrorKind, name: &str, location: &str) -> TransformError {
    let document = parse(source).unwrap();
    let error = transform(&document).unwrap_err();
    assert_eq!(error.kind, kind, "{source}: {error}");
    assert_eq!(error.element.local, name, "{source}");
    assert_eq!(error.location, location, "{source}");
    assert_eq!(error.code(), "UNSUPPORTED_SYNTAX");
    assert!(error.to_string().contains(name));
    assert!(error.to_string().contains(location));
    error
}

fn unsupported(elements: &[(&str, &str)]) {
    for (name, markup) in elements {
        refused(
            &format!("<math><mi>before</mi>{markup}<mi>after</mi></math>"),
            TransformErrorKind::UnsupportedElement,
            name,
            "/root/children/1",
        );
    }
}

#[test]
fn dictionary_operators_keep_their_exact_spelling() {
    for text in ["≤", "±", "→", "∑", "∫", "¯", ",", "lim", "−", "\u{2004}"] {
        assert_eq!(
            converted(&format!("<math><mo>{text}</mo></math>")),
            Formula::Sequence(vec![Formula::Operator(text.into())]),
            "{text:?}"
        );
    }
    // The two-dot spelling is plurimath's dieresis: the transform
    // canonicalizes it to the table's spelling (rs#155b).
    assert_eq!(
        converted("<math><mo>..</mo></math>"),
        Formula::Sequence(vec![Formula::Operator("\u{308}".into())])
    );
}

#[test]
fn an_empty_operator_is_a_noop_token() {
    // An operator with no content paints nothing and carries no spacing of
    // its own — plurimath serializes its operator rspace stamp as an empty
    // mo — so it transforms to an empty sequence instead of an operator.
    assert_eq!(
        converted("<math><mo></mo></math>"),
        Formula::Sequence(vec![Formula::Sequence(vec![])])
    );
}

#[test]
fn implicit_row_retains_token_order_and_symbol_identity() {
    assert_eq!(
        converted("<math><mi>q</mi><mo>+</mo><mn>17</mn><mtext> units </mtext><mi>+</mi></math>"),
        Formula::Sequence(vec![
            identifier("q"),
            Formula::Operator("+".into()),
            symbol("17"),
            // Token whitespace collapses per MathML Core: the mtext's
            // boundary spaces drop before the glyph gate ever runs.
            symbol("units"),
            // An mi holding an operator character is still an identifier.
            identifier("+"),
        ])
    );
}

#[test]
fn all_five_typed_operators_keep_their_exact_spelling() {
    // The ASCII hyphen is plurimath's Minus: the transform canonicalizes it
    // to the minus sign, the spelling the wire and plurimath itself carry
    // (rs#155b).
    assert_eq!(
        converted("<math><mo>+</mo><mo>-</mo><mo>=</mo><mo>*</mo><mo>×</mo></math>"),
        Formula::Sequence(vec![
            Formula::Operator("+".into()),
            Formula::Operator("\u{2212}".into()),
            Formula::Operator("=".into()),
            Formula::Operator("*".into()),
            Formula::Operator("×".into()),
        ])
    );
}

#[test]
fn empty_singleton_and_nested_rows_keep_grouping() {
    assert_eq!(converted("<math/>"), Formula::Sequence(vec![]));
    assert_eq!(
        converted("<math><mrow/><mrow><mi>r</mi><mrow><mn>8</mn></mrow></mrow></math>"),
        Formula::Sequence(vec![
            Formula::Sequence(vec![]),
            Formula::Sequence(vec![identifier("r"), Formula::Sequence(vec![symbol("8")])]),
        ])
    );
}

#[test]
fn fraction_uses_numerator_then_denominator() {
    assert_eq!(
        converted(
            "<math><mfrac>\n<mi>top</mi>\t<mrow><mi>bottom</mi><mn>4</mn></mrow> </mfrac></math>"
        ),
        Formula::Sequence(vec![Formula::Fraction(
            Box::new(symbol("top")),
            Box::new(Formula::Sequence(vec![symbol("bottom"), symbol("4")])),
        )])
    );
}

#[test]
fn separate_scripts_use_base_then_script() {
    assert_eq!(
        converted(
            "<math><msub><mi>a</mi><mn>3</mn></msub><msup><mi>b</mi><mn>5</mn></msup></math>"
        ),
        Formula::Sequence(vec![
            Formula::Subscript(Box::new(identifier("a")), Box::new(symbol("3"))),
            Formula::Superscript(Box::new(identifier("b")), Box::new(symbol("5"))),
        ])
    );
}

#[test]
fn nested_fraction_and_scripts_keep_each_operand() {
    assert_eq!(
        converted("<math><msup><msub><mi>z</mi><mi>j</mi></msub><mfrac><mn>7</mn><msup><mi>t</mi><mn>2</mn></msup></mfrac></msup></math>"),
        Formula::Sequence(vec![Formula::Superscript(
            Box::new(Formula::Subscript(
                Box::new(identifier("z")),
                Box::new(identifier("j")),
            )),
            Box::new(Formula::Fraction(
                Box::new(symbol("7")),
                Box::new(Formula::Superscript(
                    Box::new(identifier("t")),
                    Box::new(symbol("2")),
                )),
            )),
        )])
    );
}

#[test]
fn decoded_text_and_cdata_keep_unicode_and_collapse_whitespace() {
    assert_eq!(
        converted("<math>\n<mi> α&#x301; </mi><mn>007.00</mn><mtext>a<![CDATA[<&]]>&amp;&#xA0;b</mtext><mi/></math>"),
        Formula::Sequence(vec![
            // References decode first, then token whitespace collapses —
            // NBSP survives as non-whitespace, the boundary spaces drop.
            symbol("α\u{301}"),
            symbol("007.00"),
            symbol("a<&&\u{a0}b"),
            symbol(""),
        ])
    );
}

#[test]
fn namespace_prefixes_do_not_change_formula() {
    let expected = Formula::Sequence(vec![identifier("ν")]);
    assert_eq!(converted("<math><mi>ν</mi></math>"), expected);
    assert_eq!(
        converted(&format!(
            "<math xmlns='{MATHML_NAMESPACE}'><mi>ν</mi></math>"
        )),
        expected
    );
    assert_eq!(
        converted(&format!(
            "<m:math xmlns:m='{MATHML_NAMESPACE}' xmlns:e='urn:unused'><m:mi>ν</m:mi></m:math>"
        )),
        expected
    );
}

#[test]
fn radicals_map_the_radicand_and_index() {
    assert_eq!(
        converted("<math><msqrt><mi>x</mi><mo>+</mo><mn>1</mn></msqrt></math>"),
        Formula::Sequence(vec![Formula::Sqrt(Box::new(Formula::Sequence(vec![
            identifier("x"),
            operator("+"),
            symbol("1"),
        ])))])
    );
    assert_eq!(
        converted("<math><msqrt/></math>"),
        Formula::Sequence(vec![Formula::Sqrt(Box::new(Formula::Sequence(vec![])))])
    );
    assert_eq!(
        converted("<math><mroot><mi>x</mi><mn>3</mn></mroot></math>"),
        Formula::Sequence(vec![Formula::Root(
            Box::new(identifier("x")),
            Box::new(symbol("3")),
        )])
    );
}

#[test]
fn mroot_outside_its_arity_becomes_a_row() {
    assert_eq!(
        converted("<math><mroot><mi>x</mi></mroot></math>"),
        Formula::Sequence(vec![Formula::Sequence(vec![identifier("x")])])
    );
    assert_eq!(
        converted("<math><mroot><mi>a</mi><mn>3</mn><mn>4</mn></mroot></math>"),
        Formula::Sequence(vec![Formula::Sequence(vec![
            identifier("a"),
            symbol("3"),
            symbol("4")
        ])])
    );
}

#[test]
fn fences_become_stretchy_operators() {
    // MathML 3.3.8's equivalence: an mfenced expands to the open fence, the
    // children separated by the cycling separator list, and the close fence
    // — all ordinary operators.
    assert_eq!(
        converted("<math><mfenced><mi>x</mi><mo>+</mo><mn>1</mn></mfenced></math>"),
        Formula::Sequence(vec![Formula::Sequence(vec![
            operator("("),
            identifier("x"),
            operator(","),
            operator("+"),
            operator(","),
            symbol("1"),
            operator(")"),
        ])]),
    );
    // An empty separators value drops the separators.
    assert_eq!(
        converted("<math><mfenced separators=''><mi>x</mi><mo>+</mo><mn>1</mn></mfenced></math>"),
        Formula::Sequence(vec![Formula::Sequence(vec![
            operator("("),
            identifier("x"),
            operator("+"),
            symbol("1"),
            operator(")"),
        ])]),
    );
    assert_eq!(
        converted(
            "<math><mfenced open='[' close=']' separators=';;'><mi>x</mi><mi>y</mi></mfenced></math>"
        ),
        Formula::Sequence(vec![Formula::Sequence(vec![
            operator("["),
            identifier("x"),
            operator(";"),
            identifier("y"),
            operator("]"),
        ])]),
    );
    // An empty open omits that fence.
    assert_eq!(
        converted("<math><mfenced open=''><mi>x</mi></mfenced></math>"),
        Formula::Sequence(vec![Formula::Sequence(vec![
            identifier("x"),
            operator(")")
        ])]),
    );
    let expected = |token: &str| Formula::Sequence(vec![Formula::Operator(token.into())]);
    for token in ["(", ")", "[", "]", "{", "}", "|"] {
        assert_eq!(
            converted(&format!("<math><mo>{token}</mo></math>")),
            expected(token)
        );
    }
    for (token, escaped) in [
        ("\u{2016}", "&#x2016;"),
        ("\u{2308}", "&#x2308;"),
        ("\u{2309}", "&#x2309;"),
        ("\u{230a}", "&#x230a;"),
        ("\u{230b}", "&#x230b;"),
        ("\u{27e8}", "&#x27e8;"),
        ("\u{27e9}", "&#x27e9;"),
    ] {
        assert_eq!(
            converted(&format!("<math><mo>{escaped}</mo></math>")),
            expected(token)
        );
    }
}

#[test]
fn tables_map_rows_of_anonymous_row_cells() {
    assert_eq!(
        converted(
            "<math><mtable><mtr><mtd><mn>1</mn></mtd><mtd><mn>2</mn></mtd></mtr><mtr><mtd><mi>a</mi><mo>+</mo></mtd></mtr></mtable></math>"
        ),
        Formula::Sequence(vec![Formula::Table(vec![
            vec![
                Formula::Sequence(vec![symbol("1")]),
                Formula::Sequence(vec![symbol("2")]),
            ],
            vec![Formula::Sequence(vec![identifier("a"), operator("+")])],
        ], TableStyle::default())])
    );
    assert_eq!(
        converted("<math><mtable/></math>"),
        Formula::Sequence(vec![Formula::Table(vec![], TableStyle::default())])
    );
    // The outer frame: solid and dashed ride the tree's third field, none
    // is the default; any other spelling refuses at the attribute walk.
    assert_eq!(
        converted("<math><mtable frame='solid'><mtr><mtd><mn>1</mn></mtd></mtr></mtable></math>"),
        Formula::Sequence(vec![Formula::Table(
            vec![vec![Formula::Sequence(vec![symbol("1")])]],
            TableStyle {
                frame: TableLines::Solid,
                ..TableStyle::default()
            }
        )])
    );
    assert_eq!(
        converted("<math><mtable frame='dashed'><mtr><mtd><mn>1</mn></mtd></mtr></mtable></math>"),
        Formula::Sequence(vec![Formula::Table(
            vec![vec![Formula::Sequence(vec![symbol("1")])]],
            TableStyle {
                frame: TableLines::Dashed,
                ..TableStyle::default()
            }
        )])
    );
    let dotted =
        parse("<math><mtable frame='dotted'><mtr><mtd><mn>1</mn></mtd></mtr></mtable></math>")
            .unwrap();
    assert!(transform(&dotted).is_err());
    // A labeled row lays out as an ordinary row: the label becomes its
    // first cell.
    assert_eq!(
        converted(
            "<math><mtable><mlabeledtr><mtd><mn>0</mn></mtd><mtd><mi>x</mi></mtd></mlabeledtr></mtable></math>"
        ),
        Formula::Sequence(vec![Formula::Table(vec![vec![
            Formula::Sequence(vec![symbol("0")]),
            Formula::Sequence(vec![identifier("x")]),
        ]], TableStyle::default())])
    );
}

#[test]
fn loose_table_content_refuses_at_the_offending_element() {
    refused(
        "<math><mtable><mtd><mi>x</mi></mtd></mtable></math>",
        TransformErrorKind::UnsupportedElement,
        "mtd",
        "/root/children/0/children/0",
    );
    refused(
        "<math><mtable><mtr><mi>x</mi></mtr></mtable></math>",
        TransformErrorKind::UnsupportedElement,
        "mi",
        "/root/children/0/children/0/children/0",
    );
}

#[test]
fn standalone_multiscript_markers_refuse() {
    // A bare none outside any multiscript is a stranded placeholder: it
    // paints nothing (Core has it as a carry slot; plurimath serializes
    // stranded ones under lossy stacks).
    converted("<math><none/></math>");
    unsupported(&[("mprescripts", "<mprescripts/>")]);
}

#[test]
fn standalone_annotations_refuse() {
    unsupported(&[
        ("annotation", "<annotation>meaning</annotation>"),
        (
            "annotation-xml",
            "<annotation-xml><mi>x</mi></annotation-xml>",
        ),
    ]);
}

#[test]
fn glyphs_refuse_and_actions_render_the_selected_child() {
    unsupported(&[("mglyph", "<mglyph/>")]);
    // MathML-3 3.7.1: an action shows the child its `selection` names, the
    // first by default and the first again for an index that names no
    // child. The action type names the interaction and changes nothing.
    let first = converted("<math><maction><mi>x</mi><mi>y</mi></maction></math>");
    assert_eq!(first, converted("<math><mi>x</mi></math>"));
    for spelling in [
        "<maction selection=\"2\"><mi>x</mi><mi>y</mi></maction>",
        "<maction actiontype=\"toggle\" selection=\"2\"><mi>x</mi><mi>y</mi></maction>",
        "<maction actiontype=\"statusline\"><mi>x</mi><mi>y</mi></maction>",
    ] {
        let shown = converted(&format!("<math>{spelling}</math>"));
        let expected = if spelling.contains("statusline") {
            "x"
        } else {
            "y"
        };
        assert_eq!(
            shown,
            converted(&format!("<math><mi>{expected}</mi></math>")),
            "{spelling}"
        );
    }
    assert_eq!(
        converted("<math><maction selection=\"7\"><mi>x</mi><mi>y</mi></maction></math>"),
        converted("<math><mi>x</mi></math>")
    );
    // An empty action paints nothing, like an empty row.
    assert_eq!(
        converted("<math><maction/></math>"),
        converted("<math><mrow/></math>")
    );
    // The other children are the interaction's alternative states: an
    // unsupported element in one of them is not read, in the shown child
    // it refuses.
    assert_eq!(
        converted("<math><maction><mi>x</mi><mglyph/></maction></math>"),
        converted("<math><mi>x</mi></math>")
    );
    refused(
        "<math><maction selection=\"2\"><mi>x</mi><mglyph/></maction></math>",
        TransformErrorKind::UnsupportedElement,
        "mglyph",
        "/root/children/0/children/1",
    );
    // A selection that is not a positive integer refuses at its attribute.
    for selection in ["0", "first", "-1", "1.5"] {
        let error = refused(
            &format!("<math><maction selection=\"{selection}\"><mi>x</mi></maction></math>"),
            TransformErrorKind::UnsupportedAttribute,
            "maction",
            "/root/children/0/attributes/0",
        );
        assert_eq!(error.attribute.unwrap().local, "selection");
    }
}

#[test]
fn alignment_markers_read_as_empty() {
    // MathML-3's alignment markers name a point and a group for an
    // alignment no Core renderer lays out; MathJax and plurimath read them
    // as empty, so each is an empty child of its row.
    let empty = Formula::Sequence(Vec::new());
    for marker in [
        "<malignmark/>",
        "<malignmark edge='right'/>",
        "<maligngroup/>",
        "<maligngroup groupalign='{left right}'/>",
    ] {
        assert_eq!(
            converted(&format!(
                "<math><mrow><mi>x</mi>{marker}<mi>y</mi></mrow></math>"
            )),
            Formula::Sequence(vec![Formula::Sequence(vec![
                identifier("x"),
                empty.clone(),
                identifier("y")
            ])]),
            "{marker}"
        );
    }
    assert_eq!(
        converted(
            "<math><mtable><mtr><mtd><mn>1</mn><maligngroup/><mn>2</mn></mtd></mtr></mtable></math>"
        ),
        Formula::Sequence(vec![Formula::Table(
            vec![vec![Formula::Sequence(vec![
                symbol("1"),
                empty.clone(),
                symbol("2")
            ])]],
            TableStyle::default()
        )])
    );
    // A marker with content is a structure error; an edge outside the two
    // spellings refuses at the attribute.
    refused(
        "<math><malignmark><mi>x</mi></malignmark></math>",
        TransformErrorKind::InvalidStructure,
        "mi",
        "/root/children/0/children/0",
    );
    refused(
        "<math><malignmark edge='center'/></math>",
        TransformErrorKind::UnsupportedAttribute,
        "malignmark",
        "/root/children/0/attributes/0",
    );
}

#[test]
fn content_math_unknown_elements_and_nested_math_refuse() {
    unsupported(&[
        ("apply", "<apply><plus/><ci>x</ci><cn>2</cn></apply>"),
        ("future", "<future><mi>x</mi></future>"),
        ("math", "<math><mi>x</mi></math>"),
    ]);
}

#[test]
fn foreign_namespace_elements_refuse_despite_known_local_name() {
    let error = refused(
        "<math><f:mi xmlns:f='urn:foreign'>x</f:mi></math>",
        TransformErrorKind::UnsupportedElement,
        "mi",
        "/root/children/0",
    );
    assert_eq!(error.element.namespace.as_deref(), Some("urn:foreign"));
    assert_eq!(error.element.prefix.as_deref(), Some("f"));
}

#[test]
fn inherited_presentation_attributes_refuse_at_their_owner() {
    for attribute in [
        "mathcolor='chartreuse'",
        "mathbackground='white'",
        "mathvariant='unknown'",
        "mathsize='12pt'",
        "dir='sideways'",
        "displaystyle='invalid'",
        "scriptlevel='256'",
        "display='invalid'",
    ] {
        let error = refused(
            &format!("<math {attribute}><mi>x</mi></math>"),
            TransformErrorKind::UnsupportedAttribute,
            "math",
            "/root/attributes/0",
        );
        assert_eq!(
            error.attribute.unwrap().local,
            attribute.split('=').next().unwrap()
        );
    }
}

#[test]
fn operator_hints_admit_and_roundtrip() {
    // The explicit stretch posture and left space ride the operator's
    // Styled wrapper: admitted at the walk, written back, and parsed
    // equal.
    let formula = Formula::Sequence(vec![Formula::Styled {
        style: PresentationStyle {
            stretchy: Some(false),
            left_space: Some(logifos_model::MathSpace::Thick),
            ..PresentationStyle::default()
        },
        content: Box::new(operator("+")),
    }]);
    assert_eq!(
        transform(
            &parse("<math><mo stretchy='false' lspace='thickmathspace'>+</mo></math>").unwrap()
        )
        .unwrap(),
        formula
    );
    let output = write(&formula).unwrap();
    assert!(output.contains("stretchy=\"false\""));
    assert!(output.contains("lspace="));
    assert_eq!(transform(&parse(&output).unwrap()).unwrap(), formula);
}

#[test]
fn construct_attributes_refuse_even_when_empty_or_default() {
    for (name, markup, attribute) in [
        ("mrow", "<mrow data-label=''/>", "data-label"),
        (
            "msub",
            "<msub subscriptshift='0'><mi>x</mi><mi>i</mi></msub>",
            "subscriptshift",
        ),
        (
            "msup",
            "<msup superscriptshift='0'><mi>x</mi><mi>i</mi></msup>",
            "superscriptshift",
        ),
    ] {
        let error = refused(
            &format!("<math>{markup}</math>"),
            TransformErrorKind::UnsupportedAttribute,
            name,
            "/root/children/0/attributes/0",
        );
        assert_eq!(error.attribute.unwrap().local, attribute);
    }
    // A token's mathvariant styles the token (see the comment contract),
    // and the fraction's linethickness stays with the layout batch: the
    // model keeps the fraction structure and the attribute drops.
    assert_eq!(
        converted("<math><mi mathvariant='italic'>x</mi></math>"),
        Formula::Sequence(vec![Formula::Styled {
            style: logifos_model::PresentationStyle {
                math_variant: Some(logifos_model::MathVariant::Italic),
                ..Default::default()
            },
            content: Box::new(symbol("x")),
        }]),
    );
    assert_eq!(
        converted("<math><mfrac linethickness='1'><mi>x</mi><mi>y</mi></mfrac></math>"),
        Formula::Sequence(vec![Formula::Fraction(
            Box::new(identifier("x")),
            Box::new(identifier("y")),
        )]),
    );
}

#[test]
fn namespaced_metadata_and_unknown_attributes_refuse() {
    for (source, namespace, name) in [
        (
            "<math><mi xml:lang='en'>x</mi></math>",
            "http://www.w3.org/XML/1998/namespace",
            "lang",
        ),
        (
            "<math xmlns:a='urn:extra'><mi a:flag=''>x</mi></math>",
            "urn:extra",
            "flag",
        ),
    ] {
        let error = refused(
            source,
            TransformErrorKind::UnsupportedAttribute,
            "mi",
            "/root/children/0/attributes/0",
        );
        let attribute = error.attribute.unwrap();
        assert_eq!(attribute.namespace.as_deref(), Some(namespace));
        assert_eq!(attribute.local, name);
    }
}

#[test]
fn dictionary_and_arbitrary_operator_text_both_convert() {
    // Boundary whitespace strips per MathML Core; the invisible operators
    // are dictionary operators, and any other mo text converts with the
    // default spacing class — the dictionary tunes spacing, it does not
    // gate acceptance.
    assert_eq!(
        converted("<math><mo> + </mo></math>"),
        Formula::Sequence(vec![operator("+")]),
    );
    assert_eq!(
        converted("<math><mo>\u{2062}</mo></math>"),
        Formula::Sequence(vec![operator("\u{2062}")]),
    );
    assert_eq!(
        converted("<math><mo> there exists </mo></math>"),
        Formula::Sequence(vec![operator("there exists")]),
    );
}

#[test]
fn binary_constructs_require_exactly_two_element_operands() {
    for name in ["mfrac", "msub", "msup"] {
        for content in ["", "<mi>x</mi>", "<mi>x</mi><mi>y</mi><mi>z</mi>"] {
            refused(
                &format!("<math><{name}>{content}</{name}></math>"),
                TransformErrorKind::InvalidStructure,
                name,
                "/root/children/0",
            );
        }
    }
}

#[test]
fn nested_token_markup_refuses_instead_of_flattening() {
    for name in ["mi", "mn", "mtext", "mo"] {
        refused(
            &format!("<math><{name}>a<mi>b</mi>c</{name}></math>"),
            TransformErrorKind::InvalidStructure,
            "mi",
            "/root/children/0/children/1",
        );
    }
}

#[test]
fn mpadded_metrics_roundtrip_through_transform_and_writer() {
    use logifos_model::{Length, LengthUnit};
    let length = |value: f64, unit: LengthUnit| Some(Length { value, unit });
    assert_eq!(
        converted("<math><mpadded width='2em' height='1ex' depth='0.5em' lspace='3px' voffset='-2px'><mi>x</mi></mpadded></math>"),
        Formula::Sequence(vec![Formula::PaddedBox {
            content: vec![identifier("x")],
            width: length(2.0, LengthUnit::Em),
            height: length(1.0, LengthUnit::Ex),
            depth: length(0.5, LengthUnit::Em),
            left_space: length(3.0, LengthUnit::Px),
            vertical_offset: length(-2.0, LengthUnit::Px),
        }])
    );
    // A percentage is an authored extent here, unlike an mspace extent.
    assert_eq!(
        converted("<math><mpadded width='200%'><mi>x</mi></mpadded></math>"),
        Formula::Sequence(vec![Formula::PaddedBox {
            content: vec![identifier("x")],
            width: length(200.0, LengthUnit::Percent),
            height: None,
            depth: None,
            left_space: None,
            vertical_offset: None,
        }])
    );
    // Without metrics the element stays the plain padded group.
    assert_eq!(
        converted("<math><mpadded><mi>x</mi></mpadded></math>"),
        Formula::Sequence(vec![Formula::Padded(vec![identifier("x")])])
    );
    // A pseudo-unit is not a length and refuses at its attribute.
    let error = refused(
        "<math><mpadded width='2'><mi>x</mi></mpadded></math>",
        TransformErrorKind::UnsupportedAttribute,
        "mpadded",
        "/root/children/0/attributes/0",
    );
    assert_eq!(error.attribute.unwrap().local, "width");
}

#[test]
fn mathbackground_paints_a_container_panel_through_transform_and_writer() {
    use logifos_model::MathColor;
    let panel = |background| PresentationStyle {
        math_background: Some(background),
        ..Default::default()
    };
    assert_eq!(
        converted("<math><mstyle mathbackground='red'><mi>x</mi></mstyle></math>"),
        Formula::Sequence(vec![Formula::Styled {
            style: panel(MathColor::Red),
            content: Box::new(Formula::Style(vec![identifier("x")])),
        }])
    );
    // mspace has no content model but takes the panel, and a hex spelling is
    // part of the bounded vocabulary.
    assert_eq!(
        converted("<math><mspace mathbackground='#00ff00'/></math>"),
        Formula::Sequence(vec![Formula::Styled {
            style: panel(MathColor::Hex(0x00ff00)),
            content: Box::new(Formula::Space(None, None, None)),
        }])
    );
    // Outside the vocabulary the color refuses at its own attribute.
    let error = refused(
        "<math><mstyle mathbackground='white'><mi>x</mi></mstyle></math>",
        TransformErrorKind::UnsupportedAttribute,
        "mstyle",
        "/root/children/0/attributes/0",
    );
    assert_eq!(error.attribute.unwrap().local, "mathbackground");
}

#[test]
fn non_whitespace_character_data_becomes_an_implied_token() {
    // Core 3.2: character data in a container is an implied token, kept
    // verbatim like an mi — and, like a multi-character mi, upright: the
    // italic default of Core 3.2.1 is the mi element's, not the container's.
    for text in ["lost", "\u{a0}", "\u{2003}"] {
        assert_eq!(
            converted(&format!(
                "<math><mrow><mi>x</mi>{text}<mi>y</mi></mrow></math>"
            )),
            Formula::Sequence(vec![Formula::Sequence(vec![
                identifier("x"),
                symbol(text),
                identifier("y"),
            ])]),
        );
    }
}

#[test]
fn comments_are_authoring_annotations_inside_and_outside_the_document_element() {
    // Comments around the root, between a container's operands, inside a
    // text token and inside ms are authoring annotations: they drop and
    // the characters stay exact. Comments where no content model exists
    // (mspace) still refuse.
    assert_eq!(converted("<!--note--><math/>"), Formula::Sequence(vec![]));
    assert_eq!(converted("<math/><!--note-->"), Formula::Sequence(vec![]));
    assert_eq!(
        converted("<math><!--note--></math>"),
        Formula::Sequence(vec![])
    );
    refused(
        "<math><mspace><!--note--></mspace></math>",
        TransformErrorKind::UnsupportedContent,
        "mspace",
        "/root/children/0/children/0",
    );
    // A comment inside a text token annotates its characters; the
    // annotation drops and the characters stay. ms stays a literal.
    assert_eq!(
        converted("<math><mi>a<!--note-->b</mi></math>"),
        Formula::Sequence(vec![symbol("ab")]),
    );
    assert_eq!(
        converted("<math><mn>1<!--note--></mn></math>"),
        Formula::Sequence(vec![symbol("1")]),
    );
    assert_eq!(
        converted("<math><mtext>t<!--note--></mtext></math>"),
        Formula::Sequence(vec![symbol("t")]),
    );
    assert_eq!(
        converted("<math><ms><!--note--></ms></math>"),
        Formula::Sequence(vec![Formula::StringLiteral {
            text: String::new(),
            left_quote: None,
            right_quote: None
        }]),
    );
}

#[test]
fn nested_refusal_location_counts_indentation_and_preserves_namespace() {
    let error = refused(
        &format!("<math xmlns:m='{MATHML_NAMESPACE}'>\n<mfrac><mi>x</mi><mrow> <m:mprescripts/></mrow></mfrac></math>"),
        TransformErrorKind::UnsupportedElement,
        "mprescripts",
        "/root/children/1/children/1/children/1",
    );
    assert_eq!(error.element.namespace.as_deref(), Some(MATHML_NAMESPACE));
    assert_eq!(error.element.prefix.as_deref(), Some("m"));
}

#[test]
fn manually_constructed_non_math_root_refuses() {
    let mut document = parse("<math/>").unwrap();
    document.root.name.local = "mrow".into();
    let error = transform(&document).unwrap_err();
    assert_eq!(error.kind, TransformErrorKind::InvalidStructure);
    assert_eq!(error.element.local, "mrow");
    assert_eq!(error.location, "/root");
}

fn nested_document(depth: usize) -> MathmlDocument {
    let mut row = parse("<math><mrow/></math>").unwrap();
    let Node::Element(mut element) = row.root.children.pop().unwrap() else {
        panic!("expected element");
    };
    for _ in 2..depth {
        let mut parent = element.clone();
        parent.children = vec![Node::Element(element)];
        element = parent;
    }
    row.root.children = vec![Node::Element(element)];
    row
}

#[test]
fn manually_constructed_trees_enforce_depth_before_recursing() {
    // The recursion at the exact depth limit needs frames the default
    // platform test stacks cannot spare.
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(manually_constructed_trees_enforce_depth_before_recursing_body)
        .expect("test thread spawns")
        .join()
        .expect("test thread succeeds");
}

fn manually_constructed_trees_enforce_depth_before_recursing_body() {
    assert!(transform(&nested_document(MAX_DEPTH)).is_ok());
    let error = transform(&nested_document(MAX_DEPTH + 1)).unwrap_err();
    assert_eq!(error.kind, TransformErrorKind::ResourceLimit);
    assert_eq!(error.element.local, "mrow");
    assert_eq!(error.location.matches("/children/0").count(), MAX_DEPTH);
    assert_eq!(error.code(), "RESOURCE_LIMIT");
}

#[test]
fn manually_constructed_trees_count_ignored_whitespace_toward_node_limit() {
    let mut document = parse("<math/>").unwrap();
    document.root.children = vec![Node::Text(" ".into()); MAX_NODES - 1];
    assert_eq!(transform(&document).unwrap(), Formula::Sequence(vec![]));
    document.root.children.push(Node::Text(" ".into()));
    let error = transform(&document).unwrap_err();
    assert_eq!(error.kind, TransformErrorKind::ResourceLimit);
    assert_eq!(error.location, format!("/root/children/{}", MAX_NODES - 1));
}

#[test]
fn menclose_carries_its_notation_verbatim_and_defaults_to_box() {
    let with_notation =
        converted("<math><menclose notation=\"circle box\"><mi>x</mi></menclose></math>");
    assert_eq!(
        with_notation,
        Formula::Sequence(vec![Formula::Menclose {
            notation: "circle box".into(),
            content: Box::new(Formula::Sequence(vec![identifier("x")]))
        }])
    );
    let default = converted("<math><menclose><mi>x</mi></menclose></math>");
    assert_eq!(
        default,
        Formula::Sequence(vec![Formula::Menclose {
            notation: "box".into(),
            content: Box::new(Formula::Sequence(vec![identifier("x")]))
        }])
    );
}

#[test]
fn explicit_linebreaks_carry_content_and_style() {
    let bare =
        transform(&parse("<math><mi>a</mi><mo linebreak=\"newline\"/><mi>b</mi></math>").unwrap())
            .unwrap();
    let Formula::Sequence(items) = &bare else {
        panic!("{bare:?}");
    };
    assert!(items.iter().any(|item| matches!(
        item,
        Formula::LineBreak {
            content: None,
            style: LineBreakStyle::Before
        }
    )));
    // Content rides the break; before is the default style.
    let carried = transform(
        &parse("<math><mo linebreak=\"newline\" linebreakstyle=\"before\">=</mo></math>").unwrap(),
    )
    .unwrap();
    assert!(matches!(
        carried,
        Formula::Sequence(ref items) if matches!(items[0], Formula::LineBreak { content: Some(_), style: LineBreakStyle::Before })
    ));
    let after = transform(
        &parse("<math><mo linebreak=\"newline\" linebreakstyle=\"after\">=</mo></math>").unwrap(),
    )
    .unwrap();
    assert!(matches!(
        after,
        Formula::Sequence(ref items) if matches!(items[0], Formula::LineBreak { content: Some(_), style: LineBreakStyle::After })
    ));
}

#[test]
fn linebreak_hints_drop_and_unknown_styles_refuse() {
    // A linebreakstyle without the newline drops with the mo.
    let hinted = "<math><mo linebreakstyle=\"before\">=</mo></math>";
    let formula = transform(&parse(hinted).unwrap()).unwrap();
    assert_eq!(
        formula,
        Formula::Sequence(vec![Formula::Operator("=".into())])
    );
    // An explicit break with an unmodeled style refuses.
    let infix = "<math><mo linebreak=\"newline\" linebreakstyle=\"infix\">=</mo></math>";
    assert!(transform(&parse(infix).unwrap()).is_err());
    // Hint-only spellings of the linebreak attribute accept-drop.
    let nobreak = "<math><mo linebreak=\"nobreak\">=</mo></math>";
    assert_eq!(
        transform(&parse(nobreak).unwrap()).unwrap(),
        Formula::Sequence(vec![Formula::Operator("=".into())])
    );
}

#[test]
fn linebreaks_roundtrip_through_the_writer() {
    let source = "<math><mi>a</mi><mo linebreak=\"newline\"/><mo linebreak=\"newline\" linebreakstyle=\"after\">=</mo><mi>b</mi></math>";
    let formula = transform(&parse(source).unwrap()).unwrap();
    let output = write(&formula).unwrap();
    assert!(output.contains("linebreak=\"newline\""), "{output}");
    assert!(output.contains("linebreakstyle=\"after\""), "{output}");
    assert_eq!(transform(&parse(&output).unwrap()).unwrap(), formula);
}
