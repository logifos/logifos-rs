//! Independent wire and typed-tree round trips, including refusal atomicity.

use logifos_model::{
    CarryCell, CarryLocation, Crossout, Formula, LongDivStyle, LongDivision, StackAlign, StackRow,
    WireError, WireErrorCode, MAX_DEPTH, MAX_NODES,
};
use serde_json::{json, Value};

fn symbol(text: &str) -> Value {
    json!({"class": "Math::Symbols::Symbol", "fields": {"value": text}})
}

fn sequence(children: Vec<Value>) -> Value {
    json!({"class": "Math::Formula", "fields": {"value": children}})
}

fn binary(class: &str, first: Value, second: Value) -> Value {
    json!({"class": class, "fields": {"parameter_one": first, "parameter_two": second}})
}

fn round_trip(wire: &Value, expected: &Formula) {
    let snapshot = wire.clone();
    let typed = Formula::try_from(wire).unwrap();
    assert_eq!(&typed, expected);
    let output = typed.to_wire().unwrap();
    assert_eq!(
        &output, wire,
        "every field, value, class and child must survive"
    );
    assert_eq!(Formula::try_from(&output).unwrap(), typed);
    assert_eq!(wire, &snapshot, "input must remain unchanged");
    assert_eq!(
        Formula::from_wire(wire.as_object().unwrap()).unwrap(),
        typed
    );
}

fn round_trips(wire: &Value) {
    let typed = Formula::try_from(wire).expect("wire decodes");
    let output = typed.to_wire().expect("model re-encodes");
    assert_eq!(&output, wire);
}

fn accent_shape(class: &str, inner: Value) -> Value {
    json!({"class": class, "fields": {"attributes": {}, "parameter_one": inner}})
}

/// A plurimath shape decodes to the native tree and re-encodes as the
/// canonical spelling of that tree.
fn decodes_to(wire: &Value, expected: &Formula, canonical: &Value) {
    let typed = Formula::try_from(wire).unwrap();
    assert_eq!(&typed, expected);
    assert_eq!(&typed.to_wire().unwrap(), canonical, "canonical spelling");
    assert_eq!(Formula::try_from(canonical).unwrap(), typed);
}

fn refused(wire: &Value, code: WireErrorCode, path: &str) {
    let snapshot = wire.clone();
    assert_eq!(
        Formula::try_from(wire),
        Err(WireError {
            code,
            path: path.to_owned()
        }),
    );
    assert_eq!(wire, &snapshot, "refusal must leave the full input intact");
}

#[test]
fn nonempty_round_trip_preserves_scalar_bytes_and_child_order() {
    let texts = ["", "  x\n", "a\0b", "e\u{301}", "é", "∑𝑥", "<>&"];
    round_trip(
        &sequence(texts.iter().map(|text| symbol(text)).collect()),
        &Formula::Sequence(
            texts
                .iter()
                .map(|text| Formula::Symbol((*text).into()))
                .collect(),
        ),
    );
    round_trip(&sequence(vec![]), &Formula::Sequence(vec![]));
}

#[test]
fn nested_round_trip_covers_all_six_variants() {
    let wire = sequence(vec![
        binary(
            "Math::Function::Frac",
            symbol("numerator"),
            symbol("denominator"),
        ),
        binary(
            "Math::Function::Power",
            symbol("base"),
            sequence(vec![symbol("exponent")]),
        ),
        binary("Math::Function::Base", symbol("indexed"), symbol("index")),
        json!({"class": "Math::Symbols::Plus", "fields": {"value": null}}),
    ]);
    round_trip(
        &wire,
        &Formula::Sequence(vec![
            Formula::Fraction(
                Box::new(Formula::Symbol("numerator".into())),
                Box::new(Formula::Symbol("denominator".into())),
            ),
            Formula::Superscript(
                Box::new(Formula::Symbol("base".into())),
                Box::new(Formula::Sequence(vec![Formula::Symbol("exponent".into())])),
            ),
            Formula::Subscript(
                Box::new(Formula::Symbol("indexed".into())),
                Box::new(Formula::Symbol("index".into())),
            ),
            Formula::Operator("+".into()),
        ]),
    );
}

#[test]
fn named_operator_round_trips_preserve_class_identity_and_explicit_null() {
    for (name, text) in [
        ("Plus", "+"),
        // plurimath's own spelling for Minus is the minus sign.
        ("Minus", "\u{2212}"),
        ("Equal", "="),
        ("Asterisk", "*"),
        ("Times", "×"),
    ] {
        round_trip(
            &json!({"class": format!("Math::Symbols::{name}"), "fields": {"value": null}}),
            &Formula::Operator(text.into()),
        );
        round_trip(&symbol(text), &Formula::Symbol(text.into()));
    }
}

#[test]
fn fences_and_shared_spellings_follow_plurimaths_inventory() {
    let named = |class: &str| json!({"class": format!("Math::Symbols::{class}"), "fields": {"value": null}});
    // plurimath lists a single bar as Vert and the double bar as Norm.
    for (class, text) in [
        ("Paren::Vert", "|"),
        ("Paren::Norm", "\u{2016}"),
        ("Paren::Lbbrack", "\u{27e6}"),
        ("Paren::Rbbrack", "\u{27e7}"),
        ("Paren::OpenParen", "\u{3016}"),
        ("Paren::CloseParen", "\u{3017}"),
        ("Paren::UpcaseLangle", "\u{27ea}"),
        ("Paren::UpcaseRangle", "\u{27eb}"),
    ] {
        round_trip(&named(class), &Formula::Operator(text.into()));
    }
    // Two classes share a spelling: both decode, the first one's name encodes.
    for (class, first, text) in [
        ("Paren::Lcurly", "Paren::Lbrace", "{"),
        ("Paren::Rcurly", "Paren::Rbrace", "}"),
        ("Paren::Lbrack", "Paren::Lsquare", "["),
    ] {
        let typed = Formula::try_from(&named(class)).unwrap();
        assert_eq!(typed, Formula::Operator(text.into()));
        assert_eq!(typed.to_wire().unwrap(), named(first));
        round_trip(&named(first), &Formula::Operator(text.into()));
    }
    // A class with several spellings decodes to plurimath's own: the ASCII
    // hyphen is Minus, and the deprecated brackets are the primaries.
    for (from, class, to) in [
        ("-", "Minus", "\u{2212}"),
        ("\u{2329}", "Paren::Langle", "\u{27e8}"),
        ("\u{232a}", "Paren::Rangle", "\u{27e9}"),
    ] {
        let wire = Formula::Operator(from.into()).to_wire().unwrap();
        assert_eq!(wire, named(class));
        assert_eq!(
            Formula::try_from(&wire).unwrap(),
            Formula::Operator(to.into())
        );
    }
    // A class whose spelling another class claims still decodes.
    for (class, text) in [
        ("Forall", "\u{2200}"),
        ("Xx", "\u{00d7}"),
        ("Hat", "^"),
        ("Pi", "\u{3c0}"),
    ] {
        assert_eq!(
            Formula::try_from(&named(class)).unwrap(),
            Formula::Operator(text.into())
        );
    }
}

#[test]
fn malformed_round_trips_refuse_instead_of_coercing_or_defaulting() {
    for invalid in [
        Value::Null,
        json!(true),
        json!(42),
        json!("node"),
        json!([]),
    ] {
        refused(&invalid, WireErrorCode::InvalidValue, "");
        refused(
            &json!({"class": invalid, "fields": {}}),
            if invalid.is_string() {
                WireErrorCode::UnsupportedClass
            } else {
                WireErrorCode::InvalidValue
            },
            "/class",
        );
        refused(
            &json!({"class": "Math::Formula", "fields": invalid}),
            WireErrorCode::InvalidValue,
            "/fields",
        );
    }
    refused(&json!({}), WireErrorCode::MissingField, "/class");
    refused(
        &json!({"class": "Math::Formula"}),
        WireErrorCode::MissingField,
        "/fields",
    );
    refused(
        &json!({"class": "Math::Formula", "fields": {}}),
        WireErrorCode::MissingField,
        "/fields/value",
    );
    for value in [Value::Null, json!(false), json!(1), json!("x"), json!({})] {
        refused(
            &json!({"class": "Math::Formula", "fields": {"value": value}}),
            WireErrorCode::InvalidValue,
            "/fields/value",
        );
    }
    for value in [json!(false), json!(1), json!([]), json!({})] {
        refused(
            &json!({"class": "Math::Symbols::Symbol", "fields": {"value": value}}),
            WireErrorCode::InvalidValue,
            "/fields/value",
        );
    }
    // A null Symbol value is plurimath's empty token: a no-op row.
    assert_eq!(
        Formula::try_from(
            &json!({"class": "Math::Symbols::Symbol", "fields": {"value": Value::Null}})
        )
        .unwrap(),
        Formula::Sequence(Vec::new())
    );
}

#[test]
fn plurimaths_conversion_vocabulary_decodes_to_the_native_shapes() {
    let number = json!({"class": "Math::Number", "fields": {
        "base": Value::Null, "mini_sub_sized": false, "mini_sup_sized": false, "value": "1"}});
    decodes_to(&number, &Formula::Symbol("1".into()), &symbol("1"));
    let mut based = number.clone();
    based["fields"]["base"] = json!({"class": "Math::Symbols::Symbol", "fields": {"value": null}});
    refused(&based, WireErrorCode::UnsupportedField, "/fields/base");
    let mut sized = number.clone();
    sized["fields"]["mini_sub_sized"] = json!(true);
    refused(
        &sized,
        WireErrorCode::UnsupportedField,
        "/fields/mini_sub_sized",
    );

    let text = json!({"class": "Math::Function::Text",
        "fields": {"lang": Value::Null, "parameter_one": "if x"}});
    let canonical_text = json!({"class": "Math::Function::Text",
        "fields": {"parameter_one": "if x"}});
    decodes_to(&text, &Formula::Text("if x".into()), &canonical_text);

    let fence = |class: &str, delimiter: Value| json!({"class": class, "fields": {"parameter_one": delimiter}});
    let lround = json!({"class": "Math::Symbols::Paren::Lround", "fields": {"value": null}});
    let rround = json!({"class": "Math::Symbols::Paren::Rround", "fields": {"value": null}});
    decodes_to(
        &fence("Math::Function::Left", json!("(")),
        &Formula::Operator("(".into()),
        &lround,
    );
    decodes_to(
        &fence("Math::Function::Right", json!(")")),
        &Formula::Operator(")".into()),
        &rround,
    );
    // A null delimiter renders as plurimath's empty <mo/>: a no-op token.
    decodes_to(
        &fence("Math::Function::Left", Value::Null),
        &Formula::Sequence(vec![]),
        &sequence(vec![]),
    );

    let over = |base: &Formula, accent: &str| {
        Formula::Over(
            Box::new(base.clone()),
            Box::new(Formula::Operator(accent.into())),
        )
    };
    let canonical_accent = |accent: &str| Formula::Operator(accent.into()).to_wire().unwrap();
    let overset = |inner: Value, accent: Value| {
        json!({"class": "Math::Function::Overset", "fields": {
        "parameter_one": accent, "parameter_two": inner}})
    };
    decodes_to(
        &accent_shape("Math::Function::Vec", symbol("x")),
        &over(&Formula::Symbol("x".into()), "\u{2192}"),
        &overset(symbol("x"), canonical_accent("\u{2192}")),
    );
    decodes_to(
        &accent_shape("Math::Function::Dot", symbol("s")),
        &over(&Formula::Symbol("s".into()), "\u{02d9}"),
        &overset(symbol("s"), canonical_accent("\u{02d9}")),
    );
    let braced = sequence(vec![symbol("x")]);
    let under = |base: &Formula, accent: &str| {
        Formula::Under(
            Box::new(base.clone()),
            Box::new(Formula::Operator(accent.into())),
        )
    };
    let underset = |inner: Value, accent: Value| {
        json!({"class": "Math::Function::Underset", "fields": {
        "parameter_one": accent, "parameter_two": inner}})
    };
    let braced_typed = Formula::Sequence(vec![Formula::Symbol("x".into())]);
    decodes_to(
        &accent_shape("Math::Function::Ubrace", braced.clone()),
        &under(&braced_typed, "\u{23df}"),
        &underset(braced, canonical_accent("\u{23df}")),
    );
    let mut decorated = accent_shape("Math::Function::Vec", symbol("x"));
    decorated["fields"]["attributes"] = json!({"stretchy": false});
    refused(
        &decorated,
        WireErrorCode::UnsupportedField,
        "/fields/attributes",
    );

    let function = |name: &str, argument: &Formula| {
        Formula::Sequence(vec![Formula::Symbol(name.into()), argument.clone()])
    };
    let named = |class: &str, argument: Value| {
        json!({"class": class, "fields": {
        "parameter_one": argument, "parameter_two": Value::Null}})
    };
    decodes_to(
        &named("Math::Function::Sin", symbol("x")),
        &function("sin", &Formula::Symbol("x".into())),
        &sequence(vec![symbol("sin"), symbol("x")]),
    );
    decodes_to(
        &named("Math::Function::Log", Value::Null),
        &Formula::Sequence(vec![Formula::Symbol("log".into())]),
        &sequence(vec![symbol("log")]),
    );

    let big = |class: &str, lower: Value, upper: Value, body: Value| {
        json!({"class": class, "fields": {
        "parameter_one": lower, "parameter_two": upper, "parameter_three": body}})
    };
    decodes_to(
        &big("Math::Function::Sum", symbol("i"), symbol("n"), symbol("x")),
        &Formula::Sequence(vec![
            Formula::UnderOver(
                Box::new(Formula::Operator("\u{2211}".into())),
                Box::new(Formula::Symbol("i".into())),
                Box::new(Formula::Symbol("n".into())),
            ),
            Formula::Symbol("x".into()),
        ]),
        &sequence(vec![
            json!({"class": "Math::Function::Underover", "fields": {
                "parameter_one": {"class": "Math::Symbols::Sum", "fields": {"value": null}},
                "parameter_two": symbol("i"),
                "parameter_three": symbol("n")}}),
            symbol("x"),
        ]),
    );
    decodes_to(
        &big("Math::Function::Int", Value::Null, Value::Null, Value::Null),
        &Formula::Sequence(vec![Formula::Operator("\u{222b}".into())]),
        &sequence(vec![
            json!({"class": "Math::Symbols::Int", "fields": {"value": null}}),
        ]),
    );
    // A lone limit keeps the under placement (the sign over its bound).
    let lone = Formula::from_wire(
        big("Math::Function::Sum", symbol("i"), Value::Null, Value::Null)
            .as_object()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        lone,
        Formula::Sequence(vec![Formula::Under(
            Box::new(Formula::Operator("\u{2211}".into())),
            Box::new(Formula::Symbol("i".into())),
        )])
    );

    decodes_to(
        &binary("Math::Function::Base", symbol("base"), symbol("2")),
        &Formula::Subscript(
            Box::new(Formula::Symbol("base".into())),
            Box::new(Formula::Symbol("2".into())),
        ),
        &binary("Math::Function::Base", symbol("base"), symbol("2")),
    );
    // Plurimath renders its Rule as an empty token; decode matches that.
    decodes_to(
        &json!({"class": "Math::Function::Rule", "fields": {
            "parameter_one": Value::Null, "parameter_two": Value::Null, "parameter_three": Value::Null}}),
        &Formula::Sequence(vec![]),
        &sequence(vec![]),
    );
}

#[test]
fn plurimaths_color_short_hex_and_stacking_decode() {
    // The color name rides a Symbol in plurimath's shape and a Text in the
    // canonical one; the short CSS hex expands.
    let plurimath = json!({"class": "Math::Function::Color", "fields": {
        "parameter_one": {"class": "Math::Symbols::Symbol", "fields": {"value": "#f00"}},
        "parameter_two": symbol("y")}});
    let canonical = json!({"class": "Math::Function::Color", "fields": {
        "parameter_one": {"class": "Math::Function::Text", "fields": {"parameter_one": "#ff0000"}},
        "parameter_two": symbol("y")}});
    let typed = Formula::try_from(&plurimath).unwrap();
    assert_eq!(typed, Formula::try_from(&canonical).unwrap());
    // The writer emits the canonical shape.
    assert_eq!(typed.to_wire().unwrap(), canonical);
    assert_eq!(
        Formula::try_from(&json!({"class": "Math::Function::Color", "fields": {
            "parameter_one": {"class": "Math::Symbols::Symbol", "fields": {"value": "notacolor"}},
            "parameter_two": symbol("y")}}))
        .unwrap(),
        Formula::Symbol("y".into())
    );

    // Plurimath stacks the font style outside the row's displaystyle; the
    // pair flattens into one Styled, which the layout accepts.
    let stacked = json!({"class": "Math::Function::FontStyle::Normal", "fields": {
        "parameter_one": {"class": "Math::Formula", "fields": {
            "displaystyle": true, "left_right_wrapper": true, "value": [symbol("A")]}},
        "parameter_two": "mathrm"}});
    let typed = Formula::try_from(&stacked).unwrap();
    assert_eq!(
        typed,
        Formula::Styled {
            style: logifos_model::PresentationStyle {
                math_variant: Some(logifos_model::MathVariant::Normal),
                displaystyle: Some(true),
                ..logifos_model::PresentationStyle::default()
            },
            content: Box::new(Formula::Symbol("A".into())),
        }
    );
}

#[test]
fn plurimaths_tables_and_stackrel_decode_to_the_native_shapes() {
    let cell = |content: Value, align: Value| {
        json!({"class": "Math::Function::Td", "fields": {
        "parameter_one": [content], "parameter_two": align}})
    };
    let row =
        |cells: Value| json!({"class": "Math::Function::Tr", "fields": {"parameter_one": cells}});
    let table = |rows: Value| {
        json!({"class": "Math::Function::Table::Array", "fields": {
        "open_paren": Value::Null, "close_paren": Value::Null, "options": {}, "value": rows}})
    };
    // The cell alignment builds the per-column alignment; unknown keys refuse.
    let aligned = table(json!([row(json!([
        cell(symbol("1"), json!({"columnalign": "left"})),
        cell(symbol("2"), Value::Null)
    ]))]));
    let typed = Formula::try_from(&aligned).unwrap();
    assert_eq!(
        typed,
        Formula::Table(
            vec![vec![
                Formula::Sequence(vec![Formula::Symbol("1".into())]),
                Formula::Sequence(vec![Formula::Symbol("2".into())]),
            ]],
            logifos_model::TableStyle {
                column_align: vec![
                    logifos_model::ColumnAlign::Left,
                    logifos_model::ColumnAlign::Center
                ],
                ..logifos_model::TableStyle::default()
            },
        )
    );
    let mut foreign = aligned.clone();
    foreign["fields"]["value"][0]["fields"]["parameter_one"][0]["fields"]["parameter_two"] =
        json!({"columnalign": "up"});
    refused(
        &foreign,
        WireErrorCode::UnsupportedField,
        "/fields/value/0/fields/parameter_one/0/fields/parameter_two/columnalign",
    );
    // The star of an unnumbered environment renders like the plain one.
    let mut starred = aligned.clone();
    starred["fields"]["options"] = json!({"asterisk": true});
    assert_eq!(Formula::try_from(&starred).unwrap(), typed);

    // Pmatrix's round fences wrap the table: plurimath's own MathML emits
    // mtable, and the fences ride its fields.
    let pmatrix = json!({"class": "Math::Function::Table::Pmatrix", "fields": {
        "open_paren": {"class": "Math::Symbols::Paren::Lround", "fields": {"value": null}},
        "close_paren": {"class": "Math::Symbols::Paren::Rround", "fields": {"value": null}},
        "options": {}, "value": [row(json!([cell(symbol("1"), Value::Null)]))] }});
    let typed = Formula::try_from(&pmatrix).unwrap();
    assert_eq!(
        typed,
        Formula::Sequence(vec![
            Formula::Operator("(".into()),
            Formula::Table(
                vec![vec![Formula::Sequence(vec![Formula::Symbol("1".into())])]],
                logifos_model::TableStyle {
                    column_align: vec![logifos_model::ColumnAlign::Center],
                    ..logifos_model::TableStyle::default()
                },
            ),
            Formula::Operator(")".into()),
        ])
    );
}

#[test]
fn the_hint_carrier_rides_its_mathml_spellings() {
    // A logifos extension (rs#161): a styled wrapper whose hints map carries
    // the MathML attribute spellings, decoded into the fields the layout
    // resolves, and re-encoded as the same map.
    let wire = json!({"class": "Math::Formula::Styled", "fields": {
        "hints": {
            "mathbackground": "#fff",
            "stretchy": false,
            "lspace": "0.2778em",
            "scriptlevel": "+1",
            "indentalign": "center"},
        "value": [symbol("x")]}});
    let typed = Formula::try_from(&wire).unwrap();
    assert_eq!(
        typed,
        Formula::Styled {
            style: logifos_model::PresentationStyle {
                math_background: logifos_model::MathColor::parse("#ffffff"),
                stretchy: Some(false),
                left_space: logifos_model::MathSpace::parse("0.2778em"),
                script_level: Some(logifos_model::ScriptLevel::Add(1)),
                indent_align: Some(logifos_model::IndentAlign::Center),
                ..logifos_model::PresentationStyle::default()
            },
            content: Box::new(Formula::Symbol("x".into())),
        }
    );
    let encoded = typed.to_wire().unwrap();
    assert_eq!(encoded["fields"]["hints"]["mathbackground"], "#ffffff");
    assert_eq!(encoded["fields"]["hints"]["scriptlevel"], "+1");
    assert_eq!(
        Formula::from_wire(encoded.as_object().unwrap()).unwrap(),
        typed
    );
    // A multi-child value is the row's sequence.
    let multi = json!({"class": "Math::Formula::Styled", "fields": {
        "hints": {"stretchy": true},
        "value": [symbol("x"), symbol("+")]}});
    let typed = Formula::try_from(&multi).unwrap();
    assert_eq!(
        typed,
        Formula::Styled {
            style: logifos_model::PresentationStyle {
                stretchy: Some(true),
                ..logifos_model::PresentationStyle::default()
            },
            content: Box::new(Formula::Sequence(vec![
                Formula::Symbol("x".into()),
                Formula::Symbol("+".into()),
            ])),
        }
    );
    // An unknown key, an empty map and a malformed value refuse.
    let mut unknown = multi.clone();
    unknown["fields"]["hints"]["dpi"] = json!(96);
    refused(
        &unknown,
        WireErrorCode::UnsupportedField,
        "/fields/hints/dpi",
    );
    let empty = json!({"class": "Math::Formula::Styled", "fields": {
        "hints": {}, "value": [symbol("x")]}});
    refused(&empty, WireErrorCode::InvalidValue, "/fields/hints");
    let malformed = json!({"class": "Math::Formula::Styled", "fields": {
        "hints": {"scriptlevel": "later"}, "value": [symbol("x")]}});
    refused(
        &malformed,
        WireErrorCode::InvalidValue,
        "/fields/hints/scriptlevel",
    );
}

#[test]
fn a_variant_over_a_displaystyle_nests_the_dedicated_carriers() {
    // The dedicated carriers nest instead of riding the hint carrier: the
    // font style wraps the displaystyle row (and the color innermost), and
    // the decode flattens the stack back into one Styled.
    let wire = json!({"class": "Math::Formula::Styled", "fields": {
        "hints": {"displaystyle": true, "mathcolor": "red", "mathvariant": "bold-italic"},
        "value": [symbol("x")]}});
    let typed = Formula::try_from(&wire).unwrap();
    assert_eq!(
        typed,
        Formula::Styled {
            style: logifos_model::PresentationStyle {
                math_variant: Some(logifos_model::MathVariant::BoldItalic),
                math_color: logifos_model::MathColor::parse("red"),
                displaystyle: Some(true),
                ..logifos_model::PresentationStyle::default()
            },
            content: Box::new(Formula::Symbol("x".into())),
        }
    );
    let encoded = typed.to_wire().unwrap();
    assert_eq!(encoded["class"], "Math::Function::FontStyle::BoldItalic");
    assert_eq!(encoded["fields"]["parameter_one"]["class"], "Math::Formula");
    assert_eq!(
        encoded["fields"]["parameter_one"]["fields"]["displaystyle"],
        true
    );
    assert_eq!(
        encoded["fields"]["parameter_one"]["fields"]["value"][0]["class"],
        "Math::Function::Color"
    );
    assert_eq!(
        Formula::from_wire(encoded.as_object().unwrap()).unwrap(),
        typed
    );
}

#[test]
fn a_spaced_token_crosses_as_the_symbol_options_map() {
    // mo@rspace: plurimath's conversion carries the authored right space in
    // the Symbol's options map; a displaystyle over it nests in the
    // Math::Formula row. The decode flattens both back into one Styled.
    let wire = json!({"class": "Math::Symbols::Symbol", "fields": {
        "value": "lim", "options": {"rspace": "0em"}}});
    let typed = Formula::try_from(&wire).unwrap();
    assert_eq!(
        typed,
        Formula::Styled {
            style: logifos_model::PresentationStyle {
                right_space: Some(logifos_model::MathSpace::Em(0.0)),
                ..logifos_model::PresentationStyle::default()
            },
            content: Box::new(Formula::Symbol("lim".into())),
        }
    );
    assert_eq!(typed.to_wire().unwrap(), wire);

    let display = json!({"class": "Math::Formula", "fields": {
        "value": [wire.clone()], "displaystyle": true}});
    let typed = Formula::try_from(&display).unwrap();
    assert_eq!(
        typed,
        Formula::Styled {
            style: logifos_model::PresentationStyle {
                displaystyle: Some(true),
                right_space: Some(logifos_model::MathSpace::Em(0.0)),
                ..logifos_model::PresentationStyle::default()
            },
            content: Box::new(Formula::Symbol("lim".into())),
        }
    );
    assert_eq!(typed.to_wire().unwrap(), display);

    // An operator keeps its operator identity: the options map carries the
    // operator marker beside the rspace.
    let operator = json!({"class": "Math::Symbols::Symbol", "fields": {
        "value": "+", "options": {"operator": true, "rspace": "0.2778em"}}});
    let typed = Formula::try_from(&operator).unwrap();
    assert_eq!(
        typed,
        Formula::Styled {
            style: logifos_model::PresentationStyle {
                right_space: Some(logifos_model::MathSpace::Em(0.2778)),
                ..logifos_model::PresentationStyle::default()
            },
            content: Box::new(Formula::Operator("+".into())),
        }
    );
    assert_eq!(typed.to_wire().unwrap(), operator);
}

#[test]
fn an_accent_under_a_displaystyle_nests_the_under_over_options() {
    // An accent flag rides the under/over construct's options hash; a
    // displaystyle over the construct nests the row around it. The decode
    // flattens the stack back into one Styled.
    let wire = json!({"class": "Math::Formula", "fields": {
        "value": [{"class": "Math::Function::Underset", "fields": {
            "parameter_one": symbol("a"),
            "parameter_two": symbol("x"),
            "options": {"accent": true}}}],
        "displaystyle": true}});
    let typed = Formula::try_from(&wire).unwrap();
    assert_eq!(
        typed,
        Formula::Styled {
            style: logifos_model::PresentationStyle {
                accent: Some(true),
                displaystyle: Some(true),
                ..logifos_model::PresentationStyle::default()
            },
            content: Box::new(Formula::Under(
                Box::new(Formula::Symbol("x".into())),
                Box::new(Formula::Symbol("a".into()))
            )),
        }
    );
    assert_eq!(typed.to_wire().unwrap(), wire);
}

#[test]
fn the_plurimath_011_latex_shapes_decode() {
    use logifos_model::{MathColor, MathVariant, PresentationStyle, TableStyle};
    // The bare \over shape is a fraction.
    let over = json!({"class": "Math::Function::Over", "fields": {
        "parameter_one": symbol("a"), "parameter_two": symbol("b")}});
    assert_eq!(
        Formula::try_from(&over).unwrap(),
        Formula::Fraction(
            Box::new(Formula::Symbol("a".into())),
            Box::new(Formula::Symbol("b".into()))
        )
    );
    // \boxed and \cancel become their menclose notations.
    let boxed = json!({"class": "Math::Function::Box", "fields": {"parameter_one": symbol("x")}});
    assert_eq!(
        Formula::try_from(&boxed).unwrap(),
        Formula::Menclose {
            notation: "box".into(),
            content: Box::new(Formula::Symbol("x".into())),
        }
    );
    let canceled =
        json!({"class": "Math::Function::Cancel", "fields": {"parameter_one": symbol("x")}});
    assert_eq!(
        Formula::try_from(&canceled).unwrap(),
        Formula::Menclose {
            notation: "updiagonalstrike".into(),
            content: Box::new(Formula::Symbol("x".into())),
        }
    );
    // The colour name may ride a Text value field.
    let color = json!({"class": "Math::Function::Color", "fields": {
        "parameter_one": {"class": "Math::Function::Text", "fields": {"value": "blue"}},
        "parameter_two": symbol("a")}});
    assert_eq!(
        Formula::try_from(&color).unwrap(),
        Formula::Styled {
            style: PresentationStyle {
                math_color: MathColor::parse("blue"),
                ..PresentationStyle::default()
            },
            content: Box::new(Formula::Symbol("a".into())),
        }
    );
    // The LaTeX font commands agree with their classes.
    let normal = json!({"class": "Math::Function::FontStyle::Italic", "fields": {
        "parameter_one": symbol("x"), "parameter_two": "mathnormal"}});
    assert_eq!(
        Formula::try_from(&normal).unwrap(),
        Formula::Styled {
            style: PresentationStyle {
                math_variant: Some(MathVariant::Italic),
                ..PresentationStyle::default()
            },
            content: Box::new(Formula::Symbol("x".into())),
        }
    );
    let sfit = json!({"class": "Math::Function::FontStyle::SansSerifItalic", "fields": {
        "parameter_one": symbol("x"), "parameter_two": "mathsfit"}});
    assert_eq!(
        Formula::try_from(&sfit).unwrap(),
        Formula::Styled {
            style: PresentationStyle {
                math_variant: Some(MathVariant::SansSerifItalic),
                ..PresentationStyle::default()
            },
            content: Box::new(Formula::Symbol("x".into())),
        }
    );
    // The size commands carry their em scale; the layout-only commands and
    // the KaTeX wrappers cross unchanged.
    for (command, factor) in [("Large", 1.44), ("footnotesize", 0.8)] {
        let sized = json!({"class": "Math::Function::FontStyle", "fields": {
            "parameter_one": symbol("x"), "parameter_two": command}});
        assert_eq!(
            Formula::try_from(&sized).unwrap(),
            Formula::Styled {
                style: PresentationStyle {
                    math_size: Some(logifos_model::Length {
                        value: factor,
                        unit: logifos_model::LengthUnit::Em,
                    }),
                    ..PresentationStyle::default()
                },
                content: Box::new(Formula::Symbol("x".into())),
            }
        );
    }
    for pass in ["mathchoice", "raisebox", "htmlId", "htmlStyle", "hbox"] {
        let wrapping = json!({"class": "Math::Function::FontStyle", "fields": {
            "parameter_one": symbol("x"), "parameter_two": pass}});
        assert_eq!(
            Formula::try_from(&wrapping).unwrap(),
            Formula::Symbol("x".into())
        );
    }
    let widecheck = json!({"class": "Math::Function::FontStyle", "fields": {
        "parameter_one": symbol("x"), "parameter_two": "widecheck"}});
    assert_eq!(
        Formula::try_from(&widecheck).unwrap(),
        Formula::Over(
            Box::new(Formula::Symbol("x".into())),
            Box::new(Formula::Operator("\u{02c7}".into()))
        )
    );
    // \substack is a bare mtable.
    let row = json!({"class": "Math::Function::Tr", "fields": {"parameter_one": [
        {"class": "Math::Function::Td", "fields": {"parameter_one": [symbol("a")], "parameter_two": null}}]}});
    let cell = Formula::Sequence(vec![Formula::Symbol("a".into())]);
    let substack =
        json!({"class": "Math::Function::Substack", "fields": {"parameter_one": [row.clone()]}});
    assert_eq!(
        Formula::try_from(&substack).unwrap(),
        Formula::Table(vec![vec![cell.clone()]], TableStyle::default())
    );
    // The LaTeX table environments carry the same fields as Array; the
    // cases pseudo-delimiter :} stays off the fence row.
    let cases = json!({"class": "Math::Function::Table::Cases", "fields": {
        "value": [row.clone()],
        "options": {},
        "open_paren": {"class": "Math::Symbols::Paren::Lcurly", "fields": {"value": null}},
        "close_paren": {"class": "Math::Symbols::Symbol", "fields": {"value": ":}"}}}});
    assert_eq!(
        Formula::try_from(&cases).unwrap(),
        Formula::Sequence(vec![
            Formula::Operator("{".into()),
            Formula::Table(
                vec![vec![cell.clone()]],
                TableStyle {
                    column_align: vec![logifos_model::ColumnAlign::Center],
                    ..TableStyle::default()
                }
            ),
        ])
    );
    // The \binom shape: parameter_one rows, parameter_two/three the fences.
    let binom = json!({"class": "Math::Function::Table", "fields": {
        "parameter_one": [row],
        "parameter_two": {"class": "Math::Symbols::Paren::Lcurly", "fields": {"value": null}},
        "parameter_three": {"class": "Math::Symbols::Paren::Rcurly", "fields": {"value": null}}}});
    assert_eq!(
        Formula::try_from(&binom).unwrap(),
        Formula::Sequence(vec![
            Formula::Operator("{".into()),
            Formula::Table(vec![vec![cell]], TableStyle::default()),
            Formula::Operator("}".into()),
        ])
    );
}

#[test]
fn plurimaths_stackrel_rides_the_over_construct() {
    // \stackrel{def}{=}: plurimath's own MathML is a mover with the base
    // below and the label above; the chain shape stays the engine's stacks.
    let mover = json!({"class": "Math::Function::Stackrel", "fields": {
        "parameter_one": {"class": "Math::Function::Text", "fields": {"parameter_one": "def"}},
        "parameter_two": symbol("=")}});
    let typed = Formula::try_from(&mover).unwrap();
    assert_eq!(
        typed,
        Formula::Over(
            Box::new(Formula::Sequence(vec![Formula::Symbol("=".into())])),
            Box::new(Formula::Sequence(vec![Formula::Text("def".into())])),
        )
    );
    // The chain shape keeps decoding as the engine's stacks (the mstack
    // vocabulary rides it).
    let stack = json!({"class": "Math::Function::Stackrel", "fields": {
        "parameter_one": {"class": "Math::Function::Stackrel", "fields": {
            "parameter_one": Value::Null, "parameter_two": sequence(vec![symbol("2")])}},
        "parameter_two": sequence(vec![symbol("1")])}});
    let typed = Formula::try_from(&stack).unwrap();
    assert!(matches!(typed, Formula::Stack(_, rows) if rows.len() == 2));
}

#[test]
fn plurimaths_descriptive_fields_are_accepted_and_not_carried() {
    let plain = sequence(vec![symbol("x"), symbol("y")]);
    let described = json!({"class": "Math::Formula", "fields": {
        "value": [symbol("x"), symbol("y")],
        "input_string": "\\frac{a}{b}", "left_right_wrapper": true}});
    let typed = Formula::try_from(&described).unwrap();
    assert_eq!(typed, Formula::try_from(&plain).unwrap());
    assert_eq!(typed.to_wire().unwrap(), plain);
    // With the display hint, a lone child round trips untouched.
    let hinted = json!({"class": "Math::Formula", "fields": {
        "value": [symbol("x")], "displaystyle": true,
        "input_string": "x", "left_right_wrapper": false}});
    let hinted_plain = json!({"class": "Math::Formula",
        "fields": {"value": [symbol("x")], "displaystyle": true}});
    let typed = Formula::try_from(&hinted).unwrap();
    assert_eq!(typed.to_wire().unwrap(), hinted_plain);
}

#[test]
fn descriptive_fields_refuse_wrong_types_and_unknown_fields_still_refuse() {
    refused(
        &json!({"class": "Math::Formula", "fields": {"value": [symbol("x")], "input_string": 1}}),
        WireErrorCode::InvalidValue,
        "/fields/input_string",
    );
    refused(
        &json!({"class": "Math::Formula",
            "fields": {"value": [symbol("x")], "left_right_wrapper": "yes"}}),
        WireErrorCode::InvalidValue,
        "/fields/left_right_wrapper",
    );
    refused(
        &json!({"class": "Math::Formula",
            "fields": {"value": [symbol("x")], "input_string": "x", "wrapper": true}}),
        WireErrorCode::UnsupportedField,
        "/fields/wrapper",
    );
}

#[test]
fn unknown_class_round_trips_refuse_at_any_depth() {
    for class in [
        "",
        "Math::Unknown",
        "Math::Number::Unknown",
        "Math::Fraction",
        "Math::Symbol",
        "Other::Symbol",
        "Other::Function::Frac",
        "Math::Symbols::Symbol::Unknown",
    ] {
        let wire = json!({"class": class, "fields": {"value": "must survive"}});
        refused(&wire, WireErrorCode::UnsupportedClass, "/class");
        refused(
            &sequence(vec![
                symbol("before"),
                sequence(vec![wire]),
                symbol("after"),
            ]),
            WireErrorCode::UnsupportedClass,
            "/fields/value/1/fields/value/0/class",
        );
    }
}

#[test]
fn binary_round_trips_reject_missing_null_and_nonnode_operands() {
    for class in [
        "Math::Function::Frac",
        "Math::Function::Power",
        "Math::Function::Base",
    ] {
        for key in ["parameter_one", "parameter_two"] {
            let mut wire = binary(class, symbol("left"), symbol("right"));
            wire["fields"].as_object_mut().unwrap().remove(key);
            refused(
                &wire,
                WireErrorCode::MissingField,
                &format!("/fields/{key}"),
            );
            for invalid in [json!(true), json!(1), json!("text"), json!([])] {
                wire["fields"][key] = invalid;
                refused(
                    &wire,
                    WireErrorCode::InvalidValue,
                    &format!("/fields/{key}"),
                );
            }
            // A null operand is plurimath's absent/<none/> slot: the empty row.
            wire["fields"][key] = Value::Null;
            let empty_row = Formula::Sequence(Vec::new());
            let left = if key == "parameter_one" {
                empty_row.clone()
            } else {
                Formula::Symbol("left".into())
            };
            let right = if key == "parameter_two" {
                empty_row
            } else {
                Formula::Symbol("right".into())
            };
            let expected = match class {
                "Math::Function::Frac" => Formula::Fraction(Box::new(left), Box::new(right)),
                "Math::Function::Power" => Formula::Superscript(Box::new(left), Box::new(right)),
                _ => Formula::Subscript(Box::new(left), Box::new(right)),
            };
            assert_eq!(Formula::try_from(&wire).unwrap(), expected);
        }
    }
}

#[test]
fn every_supported_shape_refuses_additional_information_even_when_null() {
    let mut nodes = vec![sequence(vec![symbol("child")]), symbol("text")];
    for class in [
        "Math::Function::Frac",
        "Math::Function::Power",
        "Math::Function::Base",
    ] {
        nodes.push(binary(class, symbol("left"), symbol("right")));
    }
    for name in ["Plus", "Minus", "Equal", "Asterisk", "Times"] {
        nodes.push(json!({"class": format!("Math::Symbols::{name}"), "fields": {"value": null}}));
    }
    // The marker-carrying Symbol's additional keys are pinned in its own
    // test: null options are its no-op spelling, everything else refuses.
    for node in nodes {
        for value in [
            Value::Null,
            json!({}),
            json!([]),
            json!(false),
            json!("retained"),
        ] {
            for key in ["attributes", "options", "future~field/data"] {
                for envelope in [true, false] {
                    let mut wire = node.clone();
                    let (object, prefix) = if envelope {
                        (wire.as_object_mut().unwrap(), "")
                    } else {
                        (wire["fields"].as_object_mut().unwrap(), "/fields")
                    };
                    object.insert(key.into(), value.clone());
                    let pointer = format!("{prefix}/{}", key.replace('~', "~0").replace('/', "~1"));
                    refused(&wire, WireErrorCode::UnsupportedField, &pointer);
                    refused(
                        &sequence(vec![symbol("before"), wire, symbol("after")]),
                        WireErrorCode::UnsupportedField,
                        &format!("/fields/value/1{pointer}"),
                    );
                }
            }
        }
    }
}

#[test]
fn upstream_optional_metadata_is_refused_even_when_null() {
    for metadata in [
        Value::Null,
        json!({}),
        json!({"schema": "ruby_values_v1", "fields": {}}),
    ] {
        let mut wire = symbol("unmodified");
        wire["source_values"] = metadata;
        refused(&wire, WireErrorCode::UnsupportedField, "/source_values");
    }
}

#[test]
fn named_operators_refuse_missing_or_overridden_values() {
    for name in ["Plus", "Minus", "Equal", "Asterisk", "Times"] {
        let class = format!("Math::Symbols::{name}");
        refused(
            &json!({"class": class, "fields": {}}),
            WireErrorCode::MissingField,
            "/fields/value",
        );
        for value in [json!("+"), json!(false), json!(1), json!([]), json!({})] {
            refused(
                &json!({"class": class, "fields": {"value": value}}),
                WireErrorCode::InvalidValue,
                "/fields/value",
            );
        }
    }
}

#[test]
fn arbitrary_operators_ride_the_generic_symbol_class() {
    // plurimath's own tree carries any operator spelling no Symbols class
    // claims as the generic Symbols::Symbol holding the text, so the wire
    // mirrors that and marks the carrier as an operator: the token keeps
    // its operator spacing through the round trip (rs#155c).
    for text in ["", "arbitrary"] {
        let node = Formula::Operator(text.into());
        let wire = node.to_wire().unwrap();
        assert_eq!(wire["class"], "Math::Symbols::Symbol");
        assert_eq!(wire["fields"]["value"], text);
        assert_eq!(wire["fields"]["options"], json!({"operator": true}));
        let decoded = Formula::from_wire(wire.as_object().unwrap()).unwrap();
        assert_eq!(decoded, Formula::Operator(text.into()));
    }
    // A marker-less Symbol stays a symbol, and a lying or foreign marker
    // refuses instead of reinterpreting.
    let plain = symbol("a");
    let decoded = Formula::from_wire(plain.as_object().unwrap()).unwrap();
    assert_eq!(decoded, Formula::Symbol("a".into()));
    let mut lying = plain.clone();
    lying["fields"]["options"] = json!({"operator": false});
    refused(&lying, WireErrorCode::UnsupportedField, "/fields/options");
    let mut foreign = plain.clone();
    foreign["fields"]["options"] = json!({"edition": "longdividend"});
    refused(&foreign, WireErrorCode::UnsupportedField, "/fields/options");
}
#[test]
fn bootstrap_field_alias_is_refused_instead_of_reinterpreted() {
    refused(
        &json!({"class": "Math::Formula", "fields": {"parameter1": []}}),
        WireErrorCode::UnsupportedField,
        "/fields/parameter1",
    );
    refused(
        &json!({"class": "Math::Function::Frac", "fields": {"parameter1": symbol("a"), "parameter2": symbol("b")}}),
        WireErrorCode::UnsupportedField,
        "/fields/parameter1",
    );
}

#[test]
fn exact_depth_limit_round_trips_and_the_next_level_refuses_both_directions() {
    // The recursion at the exact depth limit needs frames the default test
    // stack cannot spare.
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(exact_depth_limit_body)
        .expect("test thread spawns")
        .join()
        .expect("test thread succeeds");
}

fn exact_depth_limit_body() {
    let mut wire = symbol("leaf");
    let mut typed = Formula::Symbol("leaf".into());
    for _ in 1..MAX_DEPTH {
        wire = sequence(vec![wire]);
        typed = Formula::Sequence(vec![typed]);
    }
    round_trip(&wire, &typed);
    let too_deep = sequence(vec![wire]);
    assert_eq!(
        Formula::try_from(&too_deep).unwrap_err().code,
        WireErrorCode::ResourceLimit
    );
    assert_eq!(
        Formula::Sequence(vec![typed]).to_wire().unwrap_err().code,
        WireErrorCode::ResourceLimit
    );
}

#[test]
fn exact_node_limit_round_trips_and_the_next_node_refuses_both_directions() {
    let mut typed = Formula::Sequence(vec![Formula::Symbol("n".into()); MAX_NODES - 1]);
    let wire = typed.to_wire().unwrap();
    assert_eq!(Formula::try_from(&wire).unwrap(), typed);
    if let Formula::Sequence(children) = &mut typed {
        children.push(Formula::Symbol("overflow".into()));
    }
    assert_eq!(
        typed.to_wire().unwrap_err().code,
        WireErrorCode::ResourceLimit
    );
    let mut too_wide = wire;
    too_wide["fields"]["value"]
        .as_array_mut()
        .unwrap()
        .push(symbol("overflow"));
    assert_eq!(
        Formula::try_from(&too_wide).unwrap_err().code,
        WireErrorCode::ResourceLimit
    );
}

#[test]
fn plurimaths_envelope_fields_are_accepted_but_not_carried() {
    // Plurimath describes every Math::Formula it emits with the source text it
    // parsed and a wrapper preference (rs#94: what plurimath converts must
    // decode). Both describe the input, not the formula: decode accepts them
    // at any depth and drops them; the writer never emits them.
    let mut wire = sequence(vec![symbol("kept")]);
    wire["fields"]["input_string"] = json!("\\frac{a}{b}");
    wire["fields"]["left_right_wrapper"] = json!(true);
    let typed = Formula::try_from(&wire).unwrap();
    assert_eq!(typed.to_wire().unwrap(), sequence(vec![symbol("kept")]));
    let nested = sequence(vec![symbol("before"), wire, symbol("after")]);
    let typed = Formula::try_from(&nested).unwrap();
    assert_eq!(
        typed.to_wire().unwrap(),
        sequence(vec![
            symbol("before"),
            json!({"class": "Math::Formula", "fields": {"value": [symbol("kept")]}}),
            symbol("after")
        ])
    );
    refused(
        &json!({"class": "Math::Formula",
            "fields": {"value": [symbol("kept")], "input_string": Value::Null}}),
        WireErrorCode::InvalidValue,
        "/fields/input_string",
    );
    refused(
        &json!({"class": "Math::Formula",
            "fields": {"value": [symbol("kept")], "left_right_wrapper": Value::Null}}),
        WireErrorCode::InvalidValue,
        "/fields/left_right_wrapper",
    );
    refused(
        &json!({"class": "Math::Formula",
            "fields": {"value": [symbol("kept")], "constructor": true}}),
        WireErrorCode::UnsupportedField,
        "/fields/constructor",
    );
}

#[test]
fn root_display_hint_round_trips() {
    for displaystyle in [true, false] {
        let wire = json!({
            "class": "Math::Formula",
            "fields": {"value": [symbol("kept")], "displaystyle": displaystyle}
        });
        round_trips(&wire);
    }
    let wire = json!({
        "class": "Math::Formula",
        "fields": {"value": [symbol("kept")], "displaystyle": Value::Null}
    });
    refused(&wire, WireErrorCode::InvalidValue, "/fields/displaystyle");
}

#[test]
fn mstyle_displaystyle_decodes_to_the_display_hint() {
    // Plurimath's nested mstyle carries the authored displaystyle (or its
    // inherited default): it overlays the content as the display hint, and
    // the canonical spelling is the displaystyle row the encoder writes.
    for displaystyle in [true, false] {
        let mstyle = json!({
            "class": "Math::Formula::Mstyle",
            "fields": {"value": [symbol("kept")], "displaystyle": displaystyle}
        });
        let typed = Formula::try_from(&mstyle).unwrap();
        assert_eq!(
            typed,
            Formula::Styled {
                style: logifos_model::PresentationStyle {
                    displaystyle: Some(displaystyle),
                    ..logifos_model::PresentationStyle::default()
                },
                content: Box::new(Formula::Symbol("kept".into())),
            }
        );
        assert_eq!(
            typed.to_wire().unwrap(),
            json!({
                "class": "Math::Formula",
                "fields": {"value": [symbol("kept")], "displaystyle": displaystyle}
            })
        );
    }
    // An absent or null displaystyle stays the plain group.
    let plain = json!({
        "class": "Math::Formula::Mstyle",
        "fields": {"value": [symbol("kept")], "displaystyle": Value::Null}
    });
    assert_eq!(
        Formula::try_from(&plain).unwrap(),
        Formula::Style(vec![Formula::Symbol("kept".into())])
    );
    refused(
        &json!({
            "class": "Math::Formula::Mstyle",
            "fields": {"value": [symbol("kept")], "displaystyle": 1}
        }),
        WireErrorCode::InvalidValue,
        "/fields/displaystyle",
    );
}

#[test]
fn presentation_attributes_beyond_the_display_hint_refuse() {
    for (field, value) in [
        ("display", json!("block")),
        ("scriptlevel", json!(1)),
        ("mathvariant", json!("bold")),
        ("mathcolor", json!("#112233")),
    ] {
        let wire = json!({
            "class": "Math::Formula",
            "fields": {"value": [symbol("kept")], field: value}
        });
        refused(
            &wire,
            WireErrorCode::UnsupportedField,
            &format!("/fields/{field}"),
        );
    }
}

#[test]
fn construct_classes_round_trip_and_preserve_children() {
    let base = symbol("x");
    let script = symbol("n");
    let under = json!({
        "class": "Math::Function::Underset",
        "fields": {"parameter_one": base, "parameter_two": script}
    });
    round_trips(&under);
    let over = json!({
        "class": "Math::Function::Overset",
        "fields": {"parameter_one": base, "parameter_two": script}
    });
    round_trips(&over);
    let underover = json!({
        "class": "Math::Function::Underover",
        "fields": {
            "parameter_one": base, "parameter_two": script, "parameter_three": symbol("k")
        }
    });
    round_trips(&underover);
    let power_base = json!({
        "class": "Math::Function::PowerBase",
        "fields": {
            "parameter_one": base, "parameter_two": script, "parameter_three": symbol("k")
        }
    });
    round_trips(&power_base);
    let mstyle = json!({
        "class": "Math::Formula::Mstyle",
        "fields": {"value": [symbol("kept")]}
    });
    round_trips(&mstyle);
    for class in [
        "Math::Function::Merror",
        "Math::Function::Mpadded",
        "Math::Function::Phantom",
    ] {
        let group = json!({
            "class": class,
            "fields": {"parameter_one": [symbol("a"), symbol("b")]}
        });
        round_trips(&group);
    }
    let literal = json!({
        "class": "Math::Function::Ms",
        "fields": {"parameter_one": "quoted"}
    });
    round_trips(&literal);
}

#[test]
fn font_style_and_multiscript_round_trip() {
    // A token's variant crosses as its plurimath FontStyle class with the
    // canonical spelling as the scalar second parameter.
    let styled = json!({
        "class": "Math::Function::FontStyle::Bold",
        "fields": {"parameter_one": symbol("x"), "parameter_two": "bold"}
    });
    round_trips(&styled);
    // A misspelled parameter refuses rather than re-coercing.
    let mismatched = json!({
        "class": "Math::Function::FontStyle::Bold",
        "fields": {"parameter_one": symbol("x"), "parameter_two": "italic"}
    });
    refused(
        &mismatched,
        WireErrorCode::InvalidValue,
        "/fields/parameter_two",
    );

    // Postscripts nest into the base as a PowerBase over the parallel
    // lists; prescripts are the ternary's parallel parameters.
    let multiscript = json!({
        "class": "Math::Function::Multiscript",
        "fields": {
            "parameter_one": {
                "class": "Math::Function::PowerBase",
                "fields": {
                    "parameter_one": symbol("x"),
                    "parameter_two": symbol("a"),
                    "parameter_three": symbol("b")
                }
            },
            "parameter_two": [symbol("c")],
            "parameter_three": [symbol("d")]
        }
    });
    round_trips(&multiscript);
    // Without prescripts the ternary's trailing parameters are null; the
    // base still crosses as its PowerBase wrapper.
    let posts_only = json!({
        "class": "Math::Function::Multiscript",
        "fields": {
            "parameter_one": {
                "class": "Math::Function::PowerBase",
                "fields": {
                    "parameter_one": symbol("x"),
                    "parameter_two": Value::Null,
                    "parameter_three": Value::Null
                }
            },
            "parameter_two": Value::Null,
            "parameter_three": Value::Null
        }
    });
    round_trips(&posts_only);
}

#[test]
fn multiscript_empty_slots_cross_as_none_markers() {
    // An empty slot crosses as its Math::Function::None marker — the
    // conversion's <none/> spelling, the one plurimath's writer accepts
    // inside a list; a lone real node still unwraps to the bare node, and
    // the prescripts ride arrays.
    let none = json!({"class": "Math::Function::None", "fields": {"parameter_one": Value::Null}});
    let hole = json!({
        "class": "Math::Function::Multiscript",
        "fields": {
            "parameter_one": {
                "class": "Math::Function::PowerBase",
                "fields": {
                    "parameter_one": symbol("x"),
                    "parameter_two": none,
                    "parameter_three": symbol("b")
                }
            },
            "parameter_two": [symbol("c")],
            "parameter_three": [none]
        }
    });
    round_trips(&hole);
    let empty_pair = json!({
        "class": "Math::Function::Multiscript",
        "fields": {
            "parameter_one": {
                "class": "Math::Function::PowerBase",
                "fields": {
                    "parameter_one": symbol("x"),
                    "parameter_two": none,
                    "parameter_three": none
                }
            },
            "parameter_two": Value::Null,
            "parameter_three": Value::Null
        }
    });
    round_trips(&empty_pair);
}

#[test]
fn color_and_accent_round_trip() {
    // Color wraps the content innermost as a Color over a Text carrying the
    // name (plurimath's own wrapping order).
    let colored = json!({
        "class": "Math::Function::Color",
        "fields": {
            "parameter_one": {
                "class": "Math::Function::Text",
                "fields": {"parameter_one": "red"}
            },
            "parameter_two": symbol("x")
        }
    });
    round_trips(&colored);
    // An unmapped color name paints nothing in MathJax (CSS ignores the
    // invalid fill, rs#402): the wrapper decodes as its content.
    let unknown = json!({
        "class": "Math::Function::Color",
        "fields": {
            "parameter_one": {
                "class": "Math::Function::Text",
                "fields": {"parameter_one": "notacolor"}
            },
            "parameter_two": symbol("x")
        }
    });
    decodes_to(&unknown, &Formula::Symbol("x".into()), &symbol("x"));

    // Accent rides the under/over construct's options hash.
    let accented = json!({
        "class": "Math::Function::Overset",
        "fields": {
            "parameter_one": symbol("x"),
            "parameter_two": symbol("."),
            "options": {"accent": true}
        }
    });
    round_trips(&accented);
    let unaccented = json!({
        "class": "Math::Function::Overset",
        "fields": {
            "parameter_one": symbol("x"),
            "parameter_two": symbol("."),
            "options": {"accent": false}
        }
    });
    round_trips(&unaccented);
    // A foreign option key refuses.
    let foreign = json!({
        "class": "Math::Function::Overset",
        "fields": {
            "parameter_one": symbol("x"),
            "parameter_two": symbol("."),
            "options": {"align": "center"}
        }
    });
    refused(&foreign, WireErrorCode::UnsupportedField, "/options/align");
}

#[test]
fn background_color_and_mpadded_rspace_round_trip() {
    // plurimath 0.1.9's mstyle mathbackground spelling (rs#326): a Color
    // marked backgroundcolor paints the panel behind the content, so it
    // decodes as the presentation style's background, not its ink color.
    let background = json!({
        "class": "Math::Function::Color",
        "fields": {
            "parameter_one": {
                "class": "Math::Function::Text",
                "fields": {"parameter_one": "blue"}
            },
            "parameter_two": symbol("x"),
            "options": {"backgroundcolor": true}
        }
    });
    round_trips(&background);
    assert_eq!(
        Formula::try_from(&background).unwrap(),
        Formula::Styled {
            style: logifos_model::PresentationStyle {
                math_background: logifos_model::MathColor::parse("blue"),
                ..logifos_model::PresentationStyle::default()
            },
            content: Box::new(Formula::Symbol("x".into())),
        }
    );
    // The background wraps the ink color: plurimath's own nesting.
    let both = json!({
        "class": "Math::Function::Color",
        "fields": {
            "parameter_one": {
                "class": "Math::Function::Text",
                "fields": {"parameter_one": "blue"}
            },
            "parameter_two": {
                "class": "Math::Function::Color",
                "fields": {
                    "parameter_one": {
                        "class": "Math::Function::Text",
                        "fields": {"parameter_one": "red"}
                    },
                    "parameter_two": symbol("x")
                }
            },
            "options": {"backgroundcolor": true}
        }
    });
    round_trips(&both);
    assert_eq!(
        Formula::try_from(&both).unwrap(),
        Formula::Styled {
            style: logifos_model::PresentationStyle {
                math_color: logifos_model::MathColor::parse("red"),
                math_background: logifos_model::MathColor::parse("blue"),
                ..logifos_model::PresentationStyle::default()
            },
            content: Box::new(Formula::Symbol("x".into())),
        }
    );
    // A foreign Color option refuses rather than dropping.
    let foreign = json!({
        "class": "Math::Function::Color",
        "fields": {
            "parameter_one": {
                "class": "Math::Function::Text",
                "fields": {"parameter_one": "blue"}
            },
            "parameter_two": symbol("x"),
            "options": {"backgroundcolor": true, "align": "center"}
        }
    });
    refused(
        &foreign,
        WireErrorCode::UnsupportedField,
        "/fields/options/align",
    );

    // plurimath 0.1.9 keeps mpadded lspace, rspace and voffset (rs#326);
    // the model carries all three.
    let padded = json!({
        "class": "Math::Function::Mpadded",
        "fields": {
            "parameter_one": [symbol("x")],
            "options": {"lspace": "1em", "rspace": "0.5em", "voffset": "2px"}
        }
    });
    round_trips(&padded);
    assert_eq!(
        Formula::try_from(&padded).unwrap(),
        Formula::PaddedBox {
            content: vec![Formula::Symbol("x".into())],
            width: None,
            height: None,
            depth: None,
            left_space: Some(logifos_model::PaddedExtent {
                value: Some(1.0),
                unit: logifos_model::PaddedUnit::Em,
                relative: false,
                word: None,
            }),
            right_space: Some(logifos_model::PaddedExtent {
                value: Some(0.5),
                unit: logifos_model::PaddedUnit::Em,
                relative: false,
                word: None,
            }),
            vertical_offset: Some(logifos_model::PaddedExtent {
                value: Some(2.0),
                unit: logifos_model::PaddedUnit::Px,
                relative: false,
                word: None,
            }),
        }
    );
}

#[test]
fn mpadded_extents_keep_their_authored_form_through_the_wire() {
    use logifos_model::{NamedLength, PaddedDimension, PaddedExtent, PaddedUnit, RuleThickness};
    let cases = [
        (
            "+1em",
            PaddedExtent {
                value: Some(1.0),
                unit: PaddedUnit::Em,
                relative: true,
                word: None,
            },
        ),
        (
            "-1em",
            PaddedExtent {
                value: Some(-1.0),
                unit: PaddedUnit::Em,
                relative: true,
                word: None,
            },
        ),
        (
            "width",
            PaddedExtent {
                value: None,
                unit: PaddedUnit::Width,
                relative: false,
                word: Some(PaddedDimension::Width),
            },
        ),
        (
            "+width",
            PaddedExtent {
                value: None,
                unit: PaddedUnit::Width,
                relative: true,
                word: Some(PaddedDimension::Width),
            },
        ),
        (
            "-width",
            PaddedExtent {
                value: None,
                unit: PaddedUnit::Width,
                relative: true,
                word: Some(PaddedDimension::Width),
            },
        ),
        (
            "0.5width",
            PaddedExtent {
                value: Some(0.5),
                unit: PaddedUnit::Width,
                relative: false,
                word: Some(PaddedDimension::Width),
            },
        ),
        (
            "-1.5width",
            PaddedExtent {
                value: Some(-1.5),
                unit: PaddedUnit::Width,
                relative: true,
                word: Some(PaddedDimension::Width),
            },
        ),
        (
            // A signed leading-dot fraction reads as its number (rs#361).
            "-.5em",
            PaddedExtent {
                value: Some(-0.5),
                unit: PaddedUnit::Em,
                relative: true,
                word: None,
            },
        ),
        (
            "-.25 height",
            PaddedExtent {
                value: Some(-0.25),
                unit: PaddedUnit::Height,
                relative: true,
                word: Some(PaddedDimension::Height),
            },
        ),
        (
            "+.75width",
            PaddedExtent {
                value: Some(0.75),
                unit: PaddedUnit::Width,
                relative: true,
                word: Some(PaddedDimension::Width),
            },
        ),
        (
            "50%height",
            PaddedExtent {
                value: Some(50.0),
                unit: PaddedUnit::Percent,
                relative: false,
                word: Some(PaddedDimension::Height),
            },
        ),
        (
            "thin",
            PaddedExtent {
                value: None,
                unit: PaddedUnit::RuleThickness(RuleThickness::Thin),
                relative: false,
                word: None,
            },
        ),
        (
            "thickmathspace",
            PaddedExtent {
                value: None,
                unit: PaddedUnit::Named(NamedLength::ThickMathSpace),
                relative: false,
                word: None,
            },
        ),
        (
            "4mu",
            PaddedExtent {
                value: Some(4.0),
                unit: PaddedUnit::Mu,
                relative: false,
                word: None,
            },
        ),
        (
            "+2",
            PaddedExtent {
                value: Some(2.0),
                unit: PaddedUnit::Unitless,
                relative: true,
                word: None,
            },
        ),
    ];
    for (text, expected) in cases {
        let wire = json!({
            "class": "Math::Function::Mpadded",
            "fields": {"parameter_one": [symbol("x")], "options": {"width": text}}
        });
        let typed = Formula::try_from(&wire).expect("extent decodes");
        match &typed {
            Formula::PaddedBox { width, .. } => {
                assert_eq!(width.as_ref(), Some(&expected), "{text}")
            }
            other => panic!("expected PaddedBox, got {other:?}"),
        }
        let output = typed.to_wire().expect("re-encodes");
        let again = Formula::try_from(&output).expect("canonical spelling decodes");
        assert_eq!(again, typed, "{text}: canonical spelling");
    }
    // Canonical spellings: relative forms keep their sign, a pseudo-unit
    // word after a number takes a space, named lengths keep their name.
    assert_eq!(PaddedExtent::parse("+1em").unwrap().to_css(), "+1em");
    assert_eq!(PaddedExtent::parse("-1em").unwrap().to_css(), "-1em");
    assert_eq!(PaddedExtent::parse("-.5em").unwrap().to_css(), "-0.5em");
    assert_eq!(
        PaddedExtent::parse("-.25 height").unwrap().to_css(),
        "-0.25 height"
    );
    assert_eq!(
        PaddedExtent::parse("0.5width").unwrap().to_css(),
        "0.5 width"
    );
    assert_eq!(PaddedExtent::parse("-width").unwrap().to_css(), "+width");
    assert_eq!(
        PaddedExtent::parse("50%height").unwrap().to_css(),
        "50%height"
    );
    assert_eq!(PaddedExtent::parse("thin").unwrap().to_css(), "thin");
    assert_eq!(
        PaddedExtent::parse("thickmathspace").unwrap().to_css(),
        "thickmathspace"
    );
    assert_eq!(PaddedExtent::parse("4mu").unwrap().to_css(), "4mu");
    assert_eq!(PaddedExtent::parse("bogus"), None);
}

#[test]
fn authored_space_lengths_round_trip_through_named_ones() {
    // An authored em length carries as the Em variant; the writer renders it
    // as its em spelling and the named spaces keep their spellings.
    let space = logifos_model::MathSpace::Em(-0.35);
    assert_eq!(space.units(), -6.3);
    assert_eq!(space.to_css(), "-0.35em");
    assert_eq!(
        logifos_model::MathSpace::parse("0.2778em"),
        Some(logifos_model::MathSpace::Em(0.2778))
    );
    assert_eq!(
        logifos_model::MathSpace::parse("thickmathspace"),
        Some(logifos_model::MathSpace::Thick)
    );
    assert_eq!(logifos_model::MathSpace::parse("notalength"), None);
}

#[test]
fn menclose_round_trips_with_its_verbatim_notation() {
    let menclose = json!({
        "class": "Math::Function::Menclose",
        "fields": {
            "parameter_one": "circle box",
            "parameter_two": symbol("x")
        }
    });
    round_trips(&menclose);
}

#[test]
fn an_absent_menclose_notation_decodes_as_longdiv() {
    // MathML's default enclosure is the long division symbol (MathJax's
    // `longdiv` default); the wire carries the absent notation as null.
    let absent = json!({
        "class": "Math::Function::Menclose",
        "fields": {
            "parameter_one": Value::Null,
            "parameter_two": symbol("x")
        }
    });
    decodes_to(
        &absent,
        &Formula::Menclose {
            notation: "longdiv".into(),
            content: Box::new(Formula::Symbol("x".into())),
        },
        &json!({
            "class": "Math::Function::Menclose",
            "fields": {
                "parameter_one": "longdiv",
                "parameter_two": symbol("x")
            }
        }),
    );
}

#[test]
fn stack_geometry_round_trips_in_the_extension_map() {
    // The Stackrel chain has no upstream slot for the stack geometry, so
    // each level's options map carries its row's position, rule length or
    // group shift; the outermost also carries the stack alignment.
    let stack = json!({
        "class": "Math::Function::Stackrel",
        "fields": {
            "parameter_one": {
                "class": "Math::Function::Stackrel",
                "fields": {
                    "parameter_one": {
                        "class": "Math::Function::Stackrel",
                        "fields": {
                            "parameter_two": Value::Null,
                            "parameter_one": Value::Null
                        }
                    },
                    "parameter_two": {
                        "class": "Math::Function::Msline",
                        "fields": {"parameter_one": Value::Null}
                    },
                    "options": {"length": 2}
                }
            },
            "parameter_two": {
                "class": "Math::Formula",
                "fields": {"value": [symbol("1")]}
            },
            "options": {"position": 1, "stackalign": "right"}
        }
    });
    round_trips(&stack);
    // An unknown geometry key refuses instead of dropping, at the key's own
    // place in the Stackrel's options map.
    let mut unknown = stack.clone();
    unknown["fields"]["options"]["shift"] = json!(3);
    refused(
        &unknown,
        WireErrorCode::UnsupportedField,
        "/fields/options/shift",
    );
}

#[test]
fn carries_rows_cross_the_wire_as_plurimaths_scarries() {
    // A carries row is plurimath's Scarries: its carries wrap parameter_one
    // (a lone carry bare, several in a formula sequence, none null). A carry
    // with a strike or a placement is plurimath's Scarry with an options
    // map, and a placeholder is a Scarry with a null content. The row's own
    // position and location ride the Stackrel's options map.
    let stack = Formula::Stack(
        StackAlign::DecimalPoint,
        vec![StackRow::Carries {
            position: Some(2),
            location: Some(CarryLocation::W),
            cells: vec![
                CarryCell {
                    content: Some(Formula::Symbol("1".into())),
                    crossout: None,
                    location: None,
                },
                CarryCell {
                    content: Some(Formula::Symbol("2".into())),
                    crossout: Some(Crossout::Updiagonal),
                    location: Some(CarryLocation::Ne),
                },
                CarryCell {
                    content: None,
                    crossout: Some(Crossout::Horizontal),
                    location: None,
                },
                CarryCell {
                    content: None,
                    crossout: None,
                    location: None,
                },
            ],
        }],
    );
    let wire = stack.to_wire().unwrap();
    assert_eq!(
        wire["fields"]["options"],
        json!({"position": 2, "location": "w"})
    );
    let carries = &wire["fields"]["parameter_two"];
    assert_eq!(carries["class"], "Math::Function::Scarries");
    let cells = carries["fields"]["parameter_one"]["fields"]["value"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(cells.len(), 4);
    // plurimath's bare carry is the content itself.
    assert_eq!(cells[0], symbol("1"));
    assert_eq!(
        cells[1],
        json!({"class": "Math::Function::Scarry", "fields": {
            "parameter_one": symbol("2"),
            "options": {"crossout": "updiagonalstrike", "location": "ne"}
        }})
    );
    assert_eq!(
        cells[2],
        json!({"class": "Math::Function::Scarry", "fields": {
            "parameter_one": null,
            "options": {"crossout": "horizontalstrike"}
        }})
    );
    assert_eq!(
        cells[3],
        json!({"class": "Math::Function::Scarry", "fields": {"parameter_one": null}})
    );
    round_trip(&wire, &stack);

    // plurimath's own shapes: a row without carries, and a lone bare carry.
    // The chain's empty bottom Stackrel is the canonical spelling; plurimath
    // ending the stack at a null reads the same.
    let bottom = json!({"class": "Math::Function::Stackrel", "fields": {
        "parameter_two": null,
        "parameter_one": null
    }});
    let empty = Formula::Stack(
        StackAlign::DecimalPoint,
        vec![StackRow::Carries {
            position: None,
            location: None,
            cells: Vec::new(),
        }],
    );
    round_trip(
        &json!({"class": "Math::Function::Stackrel", "fields": {
            "parameter_two": {"class": "Math::Function::Scarries", "fields": {"parameter_one": null}},
            "parameter_one": bottom
        }}),
        &empty,
    );
    let lone = Formula::Stack(
        StackAlign::DecimalPoint,
        vec![StackRow::Carries {
            position: None,
            location: None,
            cells: vec![CarryCell {
                content: Some(Formula::Symbol("7".into())),
                crossout: None,
                location: None,
            }],
        }],
    );
    round_trip(
        &json!({"class": "Math::Function::Stackrel", "fields": {
            "parameter_two": {"class": "Math::Function::Scarries", "fields": {"parameter_one": symbol("7")}},
            "parameter_one": bottom
        }}),
        &lone,
    );

    // A raw array is not plurimath's wrap, a foreign carry key and a
    // misspelled strike or placement refuse, as does a row placement the
    // MathML vocabulary does not spell.
    let base = json!({"class": "Math::Function::Stackrel", "fields": {
        "parameter_two": {"class": "Math::Function::Scarries", "fields": {"parameter_one": null}},
        "parameter_one": null
    }});
    let mut raw = base.clone();
    raw["fields"]["parameter_two"]["fields"]["parameter_one"] = json!([symbol("1")]);
    refused(
        &raw,
        WireErrorCode::InvalidValue,
        "/fields/parameter_two/fields/parameter_one",
    );
    let mut foreign = base.clone();
    foreign["fields"]["parameter_two"]["fields"]["parameter_one"] = json!({"class": "Math::Function::Scarry", "fields": {
        "parameter_one": symbol("1"),
        "options": {"edition": "longdividend"}
    }});
    refused(
        &foreign,
        WireErrorCode::UnsupportedField,
        "/fields/parameter_two/fields/parameter_one/fields/options/edition",
    );
    let mut strike_list = base.clone();
    strike_list["fields"]["parameter_two"]["fields"]["parameter_one"] = json!({"class": "Math::Function::Scarry", "fields": {
        "parameter_one": symbol("1"),
        "options": {"crossout": "updiagonalstrike verticalstrike"}
    }});
    refused(
        &strike_list,
        WireErrorCode::InvalidValue,
        "/fields/parameter_two/fields/parameter_one/fields/options/crossout",
    );
    let mut placement = base.clone();
    placement["fields"]["options"] = json!({"location": "above"});
    refused(
        &placement,
        WireErrorCode::InvalidValue,
        "/fields/options/location",
    );
}

#[test]
fn long_division_crosses_the_wire_as_plurimaths_longdiv() {
    // mlongdiv is plurimath's Longdiv: the head children ride parameter_one
    // in source order, and a style other than the default rides an options
    // map the way the table's rules do.
    let division = Formula::LongDivision(Box::new(LongDivision {
        style: LongDivStyle::Stackedleftlinetop,
        children: vec![
            Formula::Symbol("12".into()),
            Formula::Stack(
                StackAlign::DecimalPoint,
                vec![StackRow::Cells {
                    position: None,
                    cells: vec![Formula::Symbol("144".into())],
                }],
            ),
        ],
    }));
    let wire = division.to_wire().unwrap();
    assert_eq!(wire["class"], "Math::Function::Longdiv");
    assert_eq!(
        wire["fields"]["options"],
        json!({"longdivstyle": "stackedleftlinetop"})
    );
    round_trip(&wire, &division);

    let plain = Formula::LongDivision(Box::new(LongDivision {
        style: LongDivStyle::Lefttop,
        children: Vec::new(),
    }));
    let plain_wire = json!({"class": "Math::Function::Longdiv", "fields": {"parameter_one": []}});
    assert_eq!(plain.to_wire().unwrap(), plain_wire);
    round_trip(&plain_wire, &plain);
    // plurimath may spell the default style out; it reads the same and the
    // canonical spelling carries no options map.
    let spelled = Formula::LongDivision(Box::new(LongDivision {
        style: LongDivStyle::Lefttop,
        children: vec![Formula::Symbol("12".into())],
    }));
    assert_eq!(
        Formula::try_from(&json!({"class": "Math::Function::Longdiv", "fields": {
            "parameter_one": [symbol("12")],
            "options": {"longdivstyle": "lefttop"}
        }}))
        .unwrap(),
        spelled
    );
    round_trip(&spelled.to_wire().unwrap(), &spelled);

    // A style the vocabulary does not spell, a foreign option key and an
    // extra field refuse.
    let mut style = wire.clone();
    style["fields"]["options"]["longdivstyle"] = json!("leftlinetop");
    refused(
        &style,
        WireErrorCode::InvalidValue,
        "/fields/options/longdivstyle",
    );
    let mut foreign = wire.clone();
    foreign["fields"]["options"]["divider"] = json!("up");
    refused(
        &foreign,
        WireErrorCode::UnsupportedField,
        "/fields/options/divider",
    );
    let mut extra = wire.clone();
    extra["fields"]["parameter_two"] = Value::Null;
    refused(
        &extra,
        WireErrorCode::UnsupportedField,
        "/fields/parameter_two",
    );
}

#[test]
fn positioned_rows_inside_a_group_carry_their_own_geometry() {
    // A group's rows have no Stackrel level of their own, so a row's
    // geometry rides an options map inside the row node; the stack
    // alignment stays the outermost Stackrel's.
    let cell = || StackRow::Cells {
        position: None,
        cells: vec![Formula::Symbol("x".into())],
    };
    let group = Formula::Stack(
        StackAlign::Right,
        vec![StackRow::Group {
            position: Some(1),
            shift: Some(-1),
            rows: vec![
                StackRow::Cells {
                    position: Some(2),
                    cells: vec![Formula::Symbol("x".into())],
                },
                StackRow::Line {
                    position: None,
                    length: Some(3),
                },
                StackRow::Carries {
                    position: None,
                    location: Some(CarryLocation::N),
                    cells: vec![CarryCell {
                        content: Some(Formula::Symbol("1".into())),
                        crossout: None,
                        location: None,
                    }],
                },
                StackRow::Group {
                    position: Some(1),
                    shift: None,
                    rows: vec![cell()],
                },
                cell(),
            ],
        }],
    );
    let wire = group.to_wire().unwrap();
    assert_eq!(
        wire["fields"]["options"],
        json!({"position": 1, "shift": -1, "stackalign": "right"})
    );
    let rows = wire["fields"]["parameter_two"]["fields"]["parameter_one"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0]["fields"]["options"], json!({"position": 2}));
    assert_eq!(rows[1]["fields"]["options"], json!({"length": 3}));
    assert_eq!(
        rows[2],
        json!({"class": "Math::Function::Scarries", "fields": {
            "parameter_one": symbol("1"),
            "options": {"location": "n"}
        }})
    );
    assert_eq!(rows[3]["fields"]["options"], json!({"position": 1}));
    assert!(rows[4]["fields"].get("options").is_none());
    round_trip(&wire, &group);

    // The stack alignment is not an inner row's to carry.
    let mut stray = wire.clone();
    stray["fields"]["parameter_two"]["fields"]["parameter_one"][0]["fields"]["options"]
        ["stackalign"] = json!("left");
    refused(
        &stray,
        WireErrorCode::UnsupportedField,
        "/fields/parameter_two/fields/parameter_one/0/fields/options/stackalign",
    );
}

#[test]
fn the_sizing_and_table_styling_hints_round_trip() {
    // The sizing hints ride the generic hint carrier both ways (rs#161):
    // the mstyle floor and the mo stretch ceiling cross as their CSS
    // spellings, a percentage included.
    let floor = Formula::Styled {
        style: logifos_model::PresentationStyle {
            script_min_size: Some(logifos_model::Length {
                value: 6.0,
                unit: logifos_model::LengthUnit::Pt,
            }),
            ..logifos_model::PresentationStyle::default()
        },
        content: Box::new(Formula::Symbol("x".into())),
    };
    let wire = floor.to_wire().unwrap();
    assert_eq!(wire["fields"]["hints"]["scriptminsize"], json!("6pt"));
    assert_eq!(
        Formula::from_wire(wire.as_object().unwrap()).unwrap(),
        floor
    );
    let ceiling = Formula::Styled {
        style: logifos_model::PresentationStyle {
            max_size: Some(logifos_model::Length {
                value: 100.0,
                unit: logifos_model::LengthUnit::Percent,
            }),
            ..logifos_model::PresentationStyle::default()
        },
        content: Box::new(Formula::Operator("(".into())),
    };
    let wire = ceiling.to_wire().unwrap();
    assert_eq!(wire["fields"]["hints"]["maxsize"], json!("100%"));
    assert_eq!(
        Formula::from_wire(wire.as_object().unwrap()).unwrap(),
        ceiling
    );

    // The table's remaining styling rides the options map both ways: the
    // row lines, the spacing lists, the authored width and the label side.
    let table = Formula::Table(
        vec![vec![Formula::Sequence(vec![Formula::Symbol("x".into())])]],
        logifos_model::TableStyle {
            row_lines: vec![logifos_model::TableLines::Solid],
            row_spacing: vec![logifos_model::Length {
                value: 8.0,
                unit: logifos_model::LengthUnit::Pt,
            }],
            column_spacing: vec![logifos_model::Length {
                value: 1.0,
                unit: logifos_model::LengthUnit::Em,
            }],
            width: Some(logifos_model::Length {
                value: 200.0,
                unit: logifos_model::LengthUnit::Px,
            }),
            side: Some(logifos_model::LabelSide::Left),
            ..logifos_model::TableStyle::default()
        },
    );
    let wire = table.to_wire().unwrap();
    let options = &wire["fields"]["options"];
    assert_eq!(options["rowlines"], json!("solid"));
    assert_eq!(options["rowspacing"], json!("8pt"));
    assert_eq!(options["columnspacing"], json!("1em"));
    assert_eq!(options["width"], json!("200px"));
    assert_eq!(options["side"], json!("left"));
    assert_eq!(
        Formula::from_wire(wire.as_object().unwrap()).unwrap(),
        table
    );
}

#[test]
fn the_render_stage_shapes_round_trip_exactly() {
    // An absolute scriptlevel crosses as the bare number and decodes back
    // (the render-stage census, rs#161).
    let level = Formula::Styled {
        style: logifos_model::PresentationStyle {
            script_level: Some(logifos_model::ScriptLevel::Absolute(0)),
            ..logifos_model::PresentationStyle::default()
        },
        content: Box::new(Formula::Style(vec![Formula::Symbol("x".into())])),
    };
    let wire = level.to_wire().unwrap();
    assert_eq!(wire["fields"]["hints"]["scriptlevel"], json!(0));
    assert_eq!(
        Formula::from_wire(wire.as_object().unwrap()).unwrap(),
        level
    );

    // A variant and a color on one node nest the dedicated carriers: the
    // FontStyle class wraps the Color, and the decode flattens the stack
    // back into one Styled.
    let combined = Formula::Styled {
        style: logifos_model::PresentationStyle {
            math_variant: Some(logifos_model::MathVariant::Italic),
            math_color: Some(logifos_model::MathColor::parse("red").unwrap()),
            ..logifos_model::PresentationStyle::default()
        },
        content: Box::new(Formula::Symbol("x".into())),
    };
    let wire = combined.to_wire().unwrap();
    assert_eq!(wire["class"], "Math::Function::FontStyle::Italic");
    assert_eq!(
        wire["fields"]["parameter_one"]["class"],
        "Math::Function::Color"
    );
    assert_eq!(wire["fields"]["parameter_two"], json!("italic"));
    assert_eq!(
        Formula::from_wire(wire.as_object().unwrap()).unwrap(),
        combined
    );

    // A cell's rowalign override rides the Td's options map and decodes
    // back as the direct wrapper the layout reads beside the node.
    let table = Formula::Table(
        vec![vec![
            Formula::Styled {
                style: logifos_model::PresentationStyle {
                    row_align: Some(logifos_model::RowAlign::Top),
                    ..logifos_model::PresentationStyle::default()
                },
                content: Box::new(Formula::Sequence(vec![Formula::Symbol("x".into())])),
            },
            Formula::Sequence(vec![Formula::Symbol("y".into())]),
        ]],
        logifos_model::TableStyle::default(),
    );
    let wire = table.to_wire().unwrap();
    let cells = &wire["fields"]["value"][0]["fields"]["parameter_one"];
    assert_eq!(
        cells[0]["fields"]["parameter_two"],
        json!({"rowalign": "top"})
    );
    assert!(cells[1]["fields"].get("parameter_two").is_none());
    assert_eq!(
        Formula::from_wire(wire.as_object().unwrap()).unwrap(),
        table
    );
}

#[test]
fn mspace_named_mathspace_lengths_decode() {
    // MathJax's length2em names for mspace extents (the corpus authors them):
    // each resolves to its em fraction; an authored numeric spelling decodes
    // as before.
    let wire = json!({
        "class": "Math::Function::Mspace",
        "fields": {
            "width": "mediummathspace",
            "height": "2em",
            "depth": "negativeverythinmathspace"
        }
    });
    let length = |value: f64| {
        Some(logifos_model::Length {
            value,
            unit: logifos_model::LengthUnit::Em,
        })
    };
    assert_eq!(
        Formula::try_from(&wire).unwrap(),
        Formula::Space(length(4.0 / 18.0), length(2.0), length(-2.0 / 18.0))
    );
    assert_eq!(
        Formula::try_from(&json!({"class": "Math::Function::Mspace", "fields": {}})).unwrap(),
        Formula::Space(None, None, None)
    );
}

#[test]
fn css_named_colors_decode() {
    // The corpus's mspace and mtable documents author CSS Color 4 named
    // colours beyond the basic sixteen (pink, burlywood, darksalmon, ...);
    // MathJax passes the keyword through, the model resolves it to hex.
    use logifos_model::{Formula, MathColor, PresentationStyle};
    for (name, hex) in [
        ("pink", "#ffc0cb"),
        ("burlywood", "#deb887"),
        ("darksalmon", "#e9967a"),
        ("darkturquoise", "#00ced1"),
        ("dodgerblue", "#1e90ff"),
        ("lightcyan", "#e0ffff"),
        ("tomato", "#ff6347"),
        ("wheat", "#f5deb3"),
        ("rebeccapurple", "#663399"),
    ] {
        assert_eq!(MathColor::parse(name), MathColor::parse(hex), "{name}");
        let wire = json!({
            "class": "Math::Function::Color",
            "fields": {
                "parameter_one": {
                    "class": "Math::Function::Text",
                    "fields": {"parameter_one": name}
                },
                "parameter_two": symbol("x"),
                "options": {"backgroundcolor": true}
            }
        });
        assert_eq!(
            Formula::try_from(&wire).unwrap(),
            Formula::Styled {
                style: PresentationStyle {
                    math_background: MathColor::parse(hex),
                    ..PresentationStyle::default()
                },
                content: Box::new(Formula::Symbol("x".into())),
            },
            "{name}"
        );
    }
    // The basic keywords keep their values.
    assert_eq!(MathColor::parse("red"), Some(MathColor::Red));
    assert_eq!(MathColor::parse("blue"), Some(MathColor::Blue));
    assert_eq!(MathColor::parse("fuchsia"), MathColor::parse("magenta"));
    assert_eq!(MathColor::parse("gray"), MathColor::parse("grey"));
}

#[test]
fn mspace_non_length_extents_decode_as_zero() {
    // MathJax's length2em draws a non-length mspace extent (a unitless
    // number, an empty or whitespace-only value) as zero rather than
    // refusing the document (rs#369; webkit-mathml tabindex-order.html).
    use logifos_model::{Formula, Length, LengthUnit};
    let zero = Some(Length {
        value: 0.0,
        unit: LengthUnit::Px,
    });
    let wire = json!({
        "class": "Math::Function::Mspace",
        "fields": {"width": "1", "height": "  ", "depth": "auto"}
    });
    assert_eq!(
        Formula::try_from(&wire).unwrap(),
        Formula::Space(zero, zero, zero)
    );
    assert_eq!(
        Formula::try_from(&json!({"class": "Math::Function::Mspace", "fields": {"width": "1px"}}))
            .unwrap(),
        Formula::Space(
            Some(Length {
                value: 1.0,
                unit: LengthUnit::Px
            }),
            None,
            None
        )
    );
}

#[test]
fn visibility_and_mathsize_spellings_decode_through_the_hint_carrier() {
    // A hidden subtree and a MathJax `mathsize` length (logifos#314): the
    // named sizes, a math unit and a bare number resolve to em of the
    // inherited size, as MathJax's length2em reads them.
    let wire = json!({"class": "Math::Formula::Styled", "fields": {
        "hints": {"visibility": "hidden", "mathsize": "1.44em"},
        "value": [symbol("x")]}});
    let typed = Formula::try_from(&wire).unwrap();
    assert_eq!(
        typed,
        Formula::Styled {
            style: logifos_model::PresentationStyle {
                visibility: Some(logifos_model::Visibility::Hidden),
                math_size: Some(logifos_model::Length {
                    value: 1.44,
                    unit: logifos_model::LengthUnit::Em,
                }),
                ..logifos_model::PresentationStyle::default()
            },
            content: Box::new(Formula::Symbol("x".into())),
        }
    );
    let encoded = typed.to_wire().unwrap();
    assert_eq!(encoded["fields"]["hints"]["visibility"], "hidden");
    assert_eq!(encoded["fields"]["hints"]["mathsize"], "1.44em");
    assert_eq!(
        Formula::from_wire(encoded.as_object().unwrap()).unwrap(),
        typed
    );
    let size_of = |spelling: &str| {
        let hint = json!({"class": "Math::Formula::Styled", "fields": {
            "hints": {"mathsize": spelling}, "value": [symbol("x")]}});
        match Formula::try_from(&hint).unwrap() {
            Formula::Styled { style, .. } => style.math_size.unwrap(),
            other => panic!("{other:?}"),
        }
    };
    let em = |value: f64| logifos_model::Length {
        value,
        unit: logifos_model::LengthUnit::Em,
    };
    assert_eq!(size_of("normal"), em(1.0));
    assert_eq!(size_of("big"), em(2.0));
    assert_eq!(size_of("small"), em(std::f64::consts::FRAC_1_SQRT_2));
    assert_eq!(size_of("20.0"), em(20.0));
    assert_eq!(size_of("5"), em(5.0));
    assert_eq!(size_of("18mu"), em(1.0));
    assert_eq!(
        size_of("24pt"),
        logifos_model::Length {
            value: 24.0,
            unit: logifos_model::LengthUnit::Pt,
        }
    );
    assert_eq!(
        size_of("150%"),
        logifos_model::Length {
            value: 150.0,
            unit: logifos_model::LengthUnit::Percent,
        }
    );
    // An unknown visibility spelling refuses typed.
    refused(
        &json!({"class": "Math::Formula::Styled", "fields": {
            "hints": {"visibility": "gone"}, "value": [symbol("x")]}}),
        WireErrorCode::InvalidValue,
        "/fields/hints/visibility",
    );
}

#[test]
fn a_hint_carrier_over_a_styled_wrapper_flattens_into_one_styled() {
    // plurimath wraps an mstyle carrying mathsize in the hint carrier, and
    // the mstyle node itself decodes to a displaystyle Styled: the decode
    // flattens the stack into one hint set instead of a nested Styled the
    // layout refuses (logifos#314).
    let wire = json!({"class": "Math::Formula::Styled", "fields": {
        "hints": {"mathsize": "1.44em"},
        "value": [{
            "class": "Math::Formula::Mstyle",
            "fields": {"value": [symbol("x")], "displaystyle": true}
        }]
    }});
    let typed = Formula::try_from(&wire).unwrap();
    assert_eq!(
        typed,
        Formula::Styled {
            style: logifos_model::PresentationStyle {
                displaystyle: Some(true),
                math_size: Some(logifos_model::Length {
                    value: 1.44,
                    unit: logifos_model::LengthUnit::Em,
                }),
                ..logifos_model::PresentationStyle::default()
            },
            content: Box::new(Formula::Symbol("x".into())),
        }
    );
    // The accent and variant carriers stacked around a styled row flatten too.
    let stacked = json!({"class": "Math::Formula::Styled", "fields": {
        "hints": {"mathsize": "2em"},
        "value": [{
            "class": "Math::Formula::Styled",
            "fields": {"hints": {"mathcolor": "red"}, "value": [symbol("x")]}
        }]
    }});
    let typed = Formula::try_from(&stacked).unwrap();
    assert_eq!(
        typed,
        Formula::Styled {
            style: logifos_model::PresentationStyle {
                math_color: logifos_model::MathColor::parse("red"),
                math_size: Some(logifos_model::Length {
                    value: 2.0,
                    unit: logifos_model::LengthUnit::Em,
                }),
                ..logifos_model::PresentationStyle::default()
            },
            content: Box::new(Formula::Symbol("x".into())),
        }
    );
}

#[test]
fn labeled_rows_split_their_label_and_the_mathjax_table_options_round_trip() {
    let td = |content: Value| json!({"class": "Math::Function::Td", "fields": {"parameter_one": [content]}});
    let wire = json!({"class": "Math::Function::Table", "fields": {
        "value": [
            {"class": "Math::Function::Mlabeledtr", "fields": {"parameter_one": [
                td(symbol("1")), td(symbol("x"))
            ]}},
            {"class": "Math::Function::Tr", "fields": {"parameter_one": [td(symbol("y"))]}}
        ],
        "options": {
            "columnalign": "left right", "rowalign": "top center",
            "rowspacing": "4pt", "columnspacing": "1em", "width": "10em",
            "side": "left", "displaystyle": "true", "columnwidth": "2em auto",
            "equalrows": "true", "equalcolumns": "false", "align": "axis -1",
            "framespacing": "1em 2em", "minlabelspacing": "2em",
            "indentalign": "left", "indentshift": "100px"
        }
    }});
    let typed = Formula::try_from(&wire).unwrap();
    let Formula::Table(rows, style) = &typed else {
        panic!("expected a table");
    };
    // The label is not a grid cell: the row keeps its one data column.
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].len(), 1);
    assert_eq!(rows[1].len(), 1);
    assert_eq!(
        style.labels,
        vec![
            Some(Formula::Sequence(vec![Formula::Symbol("1".into())])),
            None,
        ]
    );
    assert_eq!(style.displaystyle, Some(true));
    assert_eq!(
        style.column_width,
        vec![
            logifos_model::ColumnWidth::Length(logifos_model::Length {
                value: 2.0,
                unit: logifos_model::LengthUnit::Em,
            }),
            logifos_model::ColumnWidth::Auto,
        ]
    );
    assert_eq!(style.equal_rows, Some(true));
    assert_eq!(style.equal_columns, Some(false));
    assert_eq!(
        style.align,
        Some(logifos_model::TableAlign {
            vertical: logifos_model::TableVerticalAlign::Axis,
            row: Some(-1),
        })
    );
    assert_eq!(
        style.frame_spacing,
        vec![
            logifos_model::Length {
                value: 1.0,
                unit: logifos_model::LengthUnit::Em,
            },
            logifos_model::Length {
                value: 2.0,
                unit: logifos_model::LengthUnit::Em,
            },
        ]
    );
    assert_eq!(
        style.min_label_spacing,
        Some(logifos_model::Length {
            value: 2.0,
            unit: logifos_model::LengthUnit::Em,
        })
    );
    assert_eq!(style.indent_align, Some(logifos_model::IndentAlign::Left));
    assert_eq!(
        style.indent_shift,
        Some(logifos_model::Length {
            value: 100.0,
            unit: logifos_model::LengthUnit::Px,
        })
    );
    round_trips(&wire);
}

#[test]
fn rgb_and_rgba_colors_decode_and_spell() {
    use logifos_model::{Formula, MathColor, PresentationStyle};
    assert_eq!(
        MathColor::parse("rgb(0, 0, 255)"),
        Some(MathColor::Hex(0x0000ff))
    );
    assert_eq!(
        MathColor::parse("rgb(100%, 0%, 0%)"),
        Some(MathColor::Hex(0xff0000))
    );
    let blue = MathColor::parse("rgba(0, 0, 255, 0.4)").unwrap();
    assert_eq!(blue, MathColor::Rgba(0x0000ff, 102));
    assert_eq!(blue.spelling(), "rgba(0, 0, 255, 0.4)");
    assert_eq!(MathColor::parse(&blue.spelling()), Some(blue));
    assert_eq!(
        MathColor::parse("rgba(0, 0, 255, 1)"),
        Some(MathColor::Hex(0x0000ff))
    );
    assert_eq!(
        MathColor::parse("rgba(0,0,255,50%)"),
        Some(MathColor::Rgba(0x0000ff, 128))
    );
    assert_eq!(
        MathColor::parse("rgb(0 0 300)"),
        Some(MathColor::Hex(0x0000ff))
    );
    assert_eq!(MathColor::parse("rgba(0, 0, 255)"), None);
    assert_eq!(MathColor::parse("rgb(0, 0)"), None);
    // The hint carrier and the Color wrapper carry the alpha colour; an
    // unmapped hint is dropped, as MathJax leaves the fill to CSS.
    let styled = json!({"class": "Math::Formula::Styled", "fields": {
        "hints": {"mathbackground": "rgba(0, 0, 255, 0.4)"},
        "value": [symbol("x")]
    }});
    assert_eq!(
        Formula::try_from(&styled).unwrap(),
        Formula::Styled {
            style: PresentationStyle {
                math_background: Some(MathColor::Rgba(0x0000ff, 102)),
                ..PresentationStyle::default()
            },
            content: Box::new(Formula::Symbol("x".into())),
        }
    );
    let dropped = json!({"class": "Math::Formula::Styled", "fields": {
        "hints": {"mathbackground": "quagmire"},
        "value": [symbol("x")]
    }});
    assert_eq!(
        Formula::try_from(&dropped).unwrap(),
        Formula::Styled {
            style: PresentationStyle::default(),
            content: Box::new(Formula::Symbol("x".into())),
        }
    );
    let wrapped = json!({"class": "Math::Function::Color", "fields": {
        "parameter_one": {"class": "Math::Function::Text", "fields": {"parameter_one": "rgba(0, 255, 0, 0.4)"}},
        "parameter_two": symbol("x"),
        "options": {"backgroundcolor": true}
    }});
    assert_eq!(
        Formula::try_from(&wrapped).unwrap(),
        Formula::Styled {
            style: PresentationStyle {
                math_background: Some(MathColor::Rgba(0x00ff00, 102)),
                ..PresentationStyle::default()
            },
            content: Box::new(Formula::Symbol("x".into())),
        }
    );
}
