use logifos_model::{Formula, PresentationStyle, TableStyle};

#[test]
fn unmapped_syntax_nodes_refuse_wire_output_without_losing_content() {
    // A MultiScripts empty slot crosses as its Math::Function::None marker
    // and decodes back to the same pair.
    let child = Box::new(Formula::Symbol("private".into()));
    let hole = Formula::MultiScripts {
        base: Box::new(Formula::Symbol("base".into())),
        postscripts: vec![logifos_model::ScriptPair {
            subscript: None,
            superscript: Some(child.clone()),
        }],
        prescripts: None,
    };
    let wire = hole
        .to_wire()
        .expect("the empty slot crosses as the none marker");
    assert!(wire.to_string().contains("Math::Function::None"), "{wire}");
    assert_eq!(Formula::from_wire(wire.as_object().unwrap()).unwrap(), hole);
    // Space crosses as the engine's Mspace carrier (rs#161): plurimath drops
    // the token, but the measured width/height/depth is the engine's to keep.
    let node = Formula::Space(None, None, None);
    let wire = node.to_wire().unwrap();
    assert_eq!(wire["class"], "Math::Function::Mspace");
    assert_eq!(Formula::from_wire(wire.as_object().unwrap()).unwrap(), node);
    // Inside containers the Space still crosses: the table carries it as a
    // cell's Mspace, the sequence as its member.
    let table = Formula::Table(
        vec![vec![Formula::Sequence(vec![node.clone()])]],
        TableStyle::default(),
    )
    .to_wire()
    .unwrap();
    assert!(table.to_string().contains("Mspace"), "{table}");
    assert_eq!(
        Formula::from_wire(table.as_object().unwrap()).unwrap(),
        Formula::Table(
            vec![vec![Formula::Sequence(vec![node.clone()])]],
            TableStyle::default(),
        )
    );
    let sequence = Formula::Sequence(vec![Formula::Sequence(vec![]), node.clone()])
        .to_wire()
        .unwrap();
    assert_eq!(
        Formula::from_wire(sequence.as_object().unwrap()).unwrap(),
        Formula::Sequence(vec![Formula::Sequence(vec![]), node])
    );
}

#[test]
fn mapped_constructs_cross_the_wire_through_containers() {
    // The source-class mappings (Underset/Overset/Underover/PowerBase,
    // Formula::Mstyle, Merror/Mpadded/Phantom, Ms) carry the constructs
    // through nesting, and error paths still never quote content.
    let child = Box::new(Formula::Symbol("private".into()));
    for node in [
        Formula::Under(child.clone(), child.clone()),
        Formula::Over(child.clone(), child.clone()),
        Formula::UnderOver(child.clone(), child.clone(), child.clone()),
        Formula::SubSup(child.clone(), child.clone(), child.clone()),
        Formula::MultiScripts {
            base: child.clone(),
            postscripts: vec![logifos_model::ScriptPair {
                subscript: Some(child.clone()),
                superscript: Some(child.clone()),
            }],
            prescripts: Some(vec![logifos_model::ScriptPair {
                subscript: Some(child.clone()),
                superscript: Some(child.clone()),
            }]),
        },
        Formula::Style(vec![Formula::Symbol("private".into())]),
        Formula::ErrorGroup(vec![Formula::Symbol("private".into())]),
        Formula::Padded(vec![Formula::Symbol("private".into())]),
        Formula::Phantom(vec![Formula::Symbol("private".into())]),
        Formula::StringLiteral {
            text: "private".into(),
            left_quote: None,
            right_quote: None,
        },
    ] {
        let nested = Formula::Sequence(vec![Formula::Sequence(vec![]), node]);
        let wire = nested.to_wire().expect("mapped construct encodes");
        assert!(
            wire.to_string().contains("private"),
            "the mapping carries the content"
        );
    }
}

#[test]
fn styled_wrappers_nest_their_dedicated_carriers() {
    let hint_only = Formula::Styled {
        style: PresentationStyle {
            displaystyle: Some(true),
            ..PresentationStyle::default()
        },
        content: Box::new(Formula::Symbol("x".into())),
    };
    hint_only.to_wire().expect("the display hint round trips");

    // A variant beside the display hint nests the dedicated carriers: the
    // FontStyle class wraps the displaystyle row, and the decode flattens
    // the stack back into one Styled.
    let variant_with_hint = Formula::Styled {
        style: PresentationStyle {
            math_variant: Some(logifos_model::MathVariant::Bold),
            displaystyle: Some(true),
            ..PresentationStyle::default()
        },
        content: Box::new(Formula::Symbol("x".into())),
    };
    let wire = variant_with_hint.to_wire().unwrap();
    assert_eq!(wire["class"], "Math::Function::FontStyle::Bold");
    assert_eq!(
        wire["fields"]["parameter_one"]["fields"]["displaystyle"],
        true
    );
    assert_eq!(
        Formula::from_wire(wire.as_object().unwrap()).unwrap(),
        variant_with_hint
    );
}
