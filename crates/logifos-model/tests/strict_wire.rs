//! Strict refusal and preservation checks for the pinned wire subset.

use logifos_model::{Formula, WireError};
use serde_json::{json, Value};

fn convert(node: Value) -> Result<Formula, WireError> {
    Formula::from_wire(node.as_object().expect("test node must be an object"))
}

fn sequence(children: Value) -> Value {
    json!({"class": "Math::Formula", "fields": {"value": children}})
}

fn symbol(text: Value) -> Value {
    json!({"class": "Math::Symbols::Symbol", "fields": {"value": text}})
}

fn assert_refused(node: Value) {
    let error = convert(node.clone()).expect_err(&format!("must refuse {node}"));
    assert!(
        !error.to_string().is_empty(),
        "refusal must explain the invalid node"
    );
}

#[test]
fn preserves_nonempty_nested_content_and_order() {
    let input = sequence(json!([
        symbol(json!("α")),
        sequence(json!([symbol(json!("+")), symbol(json!("β"))])),
        symbol(json!("tail"))
    ]));
    assert_eq!(
        convert(input).unwrap(),
        Formula::Sequence(vec![
            Formula::Symbol("α".into()),
            Formula::Sequence(vec![
                Formula::Symbol("+".into()),
                Formula::Symbol("β".into()),
            ]),
            Formula::Symbol("tail".into()),
        ])
    );
}

#[test]
fn accepts_an_explicit_empty_sequence() {
    assert_eq!(
        convert(sequence(json!([]))).unwrap(),
        Formula::Sequence(vec![])
    );
}

#[test]
fn preserves_symbol_strings_exactly() {
    for text in ["", "  x\n", "a\u{0}b", "∑𝑥"] {
        assert_eq!(
            convert(symbol(json!(text))).unwrap(),
            Formula::Symbol(text.into())
        );
    }
}

#[test]
fn refuses_a_missing_sequence_field() {
    assert_refused(json!({"class": "Math::Formula", "fields": {}}));
}

#[test]
fn refuses_wrongly_typed_sequence_fields() {
    for value in [
        Value::Null,
        json!(false),
        json!(7),
        json!("x"),
        symbol(json!("x")),
    ] {
        assert_refused(sequence(value));
    }
}

#[test]
fn refuses_nonobject_sequence_children() {
    for child in [Value::Null, json!(true), json!(1), json!("x"), json!([])] {
        assert_refused(sequence(json!([symbol(json!("valid")), child])));
    }
}

#[test]
fn refuses_missing_or_wrongly_typed_envelope_fields() {
    for node in [
        json!({}),
        json!({"fields": {}}),
        json!({"class": "Math::Formula"}),
        json!({"class": "Math::Symbols::Symbol"}),
    ] {
        assert_refused(node);
    }
    for value in [Value::Null, json!(false), json!(9), json!([]), json!({})] {
        assert_refused(json!({"class": value, "fields": {}}));
    }
    for class in ["Math::Formula", "Math::Symbols::Symbol"] {
        for fields in [Value::Null, json!(true), json!(9), json!("x"), json!([])] {
            assert_refused(json!({"class": class, "fields": fields}));
        }
    }
}

#[test]
fn refuses_missing_or_wrongly_typed_symbol_values() {
    assert_refused(json!({"class": "Math::Symbols::Symbol", "fields": {}}));
    for value in [json!(false), json!(1), json!([]), json!({})] {
        assert_refused(symbol(value));
    }
    // A null value is plurimath's empty token: a no-op row.
    assert_eq!(
        convert(symbol(Value::Null)).unwrap(),
        Formula::Sequence(Vec::new())
    );
}

#[test]
fn refuses_unexpected_node_information() {
    for mut node in [symbol(json!("x")), sequence(json!([]))] {
        node.as_object_mut()
            .unwrap()
            .insert("style".into(), json!("bold"));
        assert_refused(node);
    }
}

#[test]
fn refuses_unexpected_class_fields() {
    for node in [
        json!({"class": "Math::Formula", "fields": {"value": [], "parameter2": "lost"}}),
        json!({"class": "Math::Formula", "fields": {"value": [], "style": null}}),
        json!({"class": "Math::Symbols::Symbol", "fields": {"value": "x", "style": "bold"}}),
    ] {
        assert_refused(node);
    }
}

#[test]
fn refuses_unsupported_classes_without_inventing_mappings() {
    for class in ["Math::Unknown", "Math::Fraction", "Math::Operator", ""] {
        assert_refused(json!({"class": class, "fields": {"value": "x"}}));
    }
}

#[test]
fn refuses_invalid_nested_nodes_without_partial_success() {
    for child in [
        json!({"class": "Math::Formula", "fields": {}}),
        sequence(Value::Null),
        symbol(json!(42)),
        json!({"class": "Math::Unknown", "fields": {}}),
        json!({"class": "Math::Symbols::Symbol", "fields": {"value": "x", "style": "bold"}}),
        json!({"class": "Math::Symbols::Symbol", "fields": {"value": "x"}, "extra": true}),
    ] {
        assert_refused(sequence(json!([
            symbol(json!("before")),
            sequence(json!([child])),
            symbol(json!("after"))
        ])));
    }
}

#[test]
fn a_large_operator_spelling_decodes_as_an_operator() {
    // U+2A0D FINITE PART INTEGRAL: plurimath carries it as a generic Symbol
    // (no Symbols class), and the dictionary's large-operator category makes
    // it an operator token like the other integral signs.
    assert_eq!(
        convert(symbol(json!("&#x2a0d;"))).unwrap(),
        Formula::Operator("\u{2a0d}".into())
    );
    // A plain symbol keeps its identity.
    assert_eq!(
        convert(symbol(json!("x"))).unwrap(),
        Formula::Symbol("x".into())
    );
}

#[test]
fn mtext_tokens_decode_as_literal_text() {
    // mtext is literal text: upright by default (the Core 3.2.1
    // single-character identifier italic default touches `<mi>` only) and
    // distinct from a symbol, so an enclosing mathvariant wrapper applies
    // instead of being overridden by a synthetic normal variant.
    let single = json!({"class": "Math::Function::Text",
        "fields": {"lang": null, "parameter_one": "a"}});
    assert_eq!(convert(single).unwrap(), Formula::Text("a".into()));
    let multi = json!({"class": "Math::Function::Text",
        "fields": {"lang": null, "parameter_one": "ab"}});
    assert_eq!(convert(multi).unwrap(), Formula::Text("ab".into()));
    // The variant wrapper sits outside the text token.
    let bold = json!({"class": "Math::Function::FontStyle::BoldFraktur",
    "fields": {
        "parameter_one": {"class": "Math::Function::Text",
            "fields": {"lang": null, "parameter_one": "A"}},
        "parameter_two": "bold-fraktur"
    }});
    assert_eq!(
        convert(bold).unwrap(),
        Formula::Styled {
            style: logifos_model::PresentationStyle {
                math_variant: Some(logifos_model::MathVariant::BoldFraktur),
                ..logifos_model::PresentationStyle::default()
            },
            content: Box::new(Formula::Text("A".into())),
        }
    );
}

#[test]
fn resolves_source_text_markers_and_folds_fence_whitespace() {
    // Plurimath's converted model spells symbols as unicode[:name] markers
    // and entity-encoded characters; the wire resolves them to the text they
    // display.
    assert_eq!(
        convert(symbol(json!("unicode[:alpha]&#x3b2;&beta;"))).unwrap(),
        Formula::Symbol("αββ".into())
    );
    // Core token whitespace processing folds an mfenced delimiter's boundary
    // whitespace before the operator gate.
    let fenced = json!({
        "class": "Math::Function::Fenced",
        "fields": {
            "parameter_one": symbol(json!("&#x20;&#x9;&#x9;a&#x20;")),
            "parameter_two": [symbol(json!("x"))],
            "parameter_three": symbol(json!("&#x20;)&#xA;")),
            "options": {}
        }
    });
    assert_eq!(
        convert(fenced).unwrap(),
        Formula::Sequence(vec![
            Formula::Operator("a".into()),
            Formula::Symbol("x".into()),
            Formula::Operator(")".into()),
        ])
    );
}

#[test]
fn integral_limits_decode_as_scripts_and_sum_limits_as_under_over() {
    let integral = json!({
        "class": "Math::Function::Int",
        "fields": {
            "parameter_one": symbol(json!("a")),
            "parameter_two": symbol(json!("b")),
            "parameter_three": symbol(json!("x")),
        }
    });
    assert_eq!(
        convert(integral).unwrap(),
        Formula::Sequence(vec![
            Formula::SubSup(
                Box::new(Formula::Operator("∫".into())),
                Box::new(Formula::Symbol("a".into())),
                Box::new(Formula::Symbol("b".into())),
            ),
            Formula::Symbol("x".into()),
        ])
    );
    let sum = json!({
        "class": "Math::Function::Sum",
        "fields": {
            "parameter_one": symbol(json!("i")),
            "parameter_two": symbol(json!("n")),
            "parameter_three": Value::Null,
        }
    });
    assert_eq!(
        convert(sum).unwrap(),
        Formula::Sequence(vec![Formula::UnderOver(
            Box::new(Formula::Operator("∑".into())),
            Box::new(Formula::Symbol("i".into())),
            Box::new(Formula::Symbol("n".into())),
        )])
    );
    let oint = json!({
        "class": "Math::Function::Oint",
        "fields": {
            "parameter_one": symbol(json!("a")),
            "parameter_two": Value::Null,
            "parameter_three": Value::Null,
        }
    });
    assert_eq!(
        convert(oint).unwrap(),
        Formula::Sequence(vec![Formula::Subscript(
            Box::new(Formula::Operator("∮".into())),
            Box::new(Formula::Symbol("a".into())),
        )])
    );
}

#[test]
fn overset_and_underset_decode_with_the_script_first() {
    let over = json!({
        "class": "Math::Function::Overset",
        "fields": {"parameter_one": symbol(json!("n")), "parameter_two": symbol(json!("x"))}
    });
    assert_eq!(
        convert(over).unwrap(),
        Formula::Over(
            Box::new(Formula::Symbol("x".into())),
            Box::new(Formula::Symbol("n".into())),
        )
    );
    let under = json!({
        "class": "Math::Function::Underset",
        "fields": {
            "parameter_one": symbol(json!("n")),
            "parameter_two": symbol(json!("x")),
            "options": {}
        }
    });
    assert_eq!(
        convert(under).unwrap(),
        Formula::Under(
            Box::new(Formula::Symbol("x".into())),
            Box::new(Formula::Symbol("n".into())),
        )
    );
}

#[test]
fn mathjax_mfenced_fences_keep_their_hints_and_separators_render_upright() {
    // The mathjax profile's mfenced pass (rs#393): the open and close
    // delimiters arrive as Styled operators carrying the normal variant and
    // the fence attribute, the separators as normal-variant operators.
    let delimiter = |text: &str| {
        json!({
            "class": "Math::Formula::Styled",
            "fields": {
                "hints": {"mathvariant": "normal", "fence": true},
                "value": [symbol(json!(text))],
            },
        })
    };
    let fenced = json!({
        "class": "Math::Function::Fenced",
        "fields": {
            "parameter_one": delimiter("("),
            "parameter_two": [symbol(json!("a")), symbol(json!("b"))],
            "parameter_three": delimiter(")"),
            "options": {"separators": ";", "mathjax": true},
        },
    });
    let fence = |text: &str| Formula::Styled {
        style: logifos_model::PresentationStyle {
            math_variant: Some(logifos_model::MathVariant::Normal),
            fence: Some(true),
            ..logifos_model::PresentationStyle::default()
        },
        content: Box::new(Formula::Operator(text.into())),
    };
    let separator = Formula::Styled {
        style: logifos_model::PresentationStyle {
            math_variant: Some(logifos_model::MathVariant::Normal),
            ..logifos_model::PresentationStyle::default()
        },
        content: Box::new(Formula::Operator(";".into())),
    };
    assert_eq!(
        convert(fenced).unwrap(),
        Formula::Sequence(vec![
            fence("("),
            Formula::Symbol("a".into()),
            separator,
            Formula::Symbol("b".into()),
            fence(")"),
        ])
    );
}
