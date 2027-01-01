//! MathJax's `<mfenced>` attribute defaults for the `mathjax` profile
//! (rs#393).
//!
//! Plurimath's MathML conversion reads `<mfenced>`'s `open` and `close`
//! attributes as the MathML 3 rule "when `open` is absent and `close` is
//! present there is no open delimiter" (and the mirror for `close`), while
//! MathJax 4.1.3 applies its element defaults per attribute: an absent
//! `open` is `(`, an absent `close` is `)`, an absent `separators` is `,`;
//! an authored empty value removes the delimiter. MathJax then strips
//! `[ \t\n\r]` from all three attributes, pads a short separator list by
//! repeating its last character to one separator per gap, and lays each
//! delimiter and separator out as a fake `<mo>` (the delimiters carrying
//! `fence` with the prefix/postfix form, the separators plain, all upright).
//!
//! This pass walks the MathML source and the wire model in document order
//! and writes MathJax's effective delimiters and separators into each
//! `Math::Function::Fenced` node: the delimiters as `Math::Formula::Styled`
//! nodes with the `mathvariant: normal` and `fence: true` hints the layout's
//! mathjax profile reads, and the options marker `"mathjax": true` that the
//! wire decode turns into upright separator operators. When the source and
//! the model disagree on how many fences they carry the pass leaves the
//! model untouched.
//!
//! The default profile is unchanged: the wire's `parse` runs this pass for
//! a MathML request whose design profile is `mathjax`, and the corpus
//! pipeline for its mathjax-profile render.

use serde_json::{json, Map, Value};

use crate::mathjax_source::{scan, StartTag, Token};

/// One `<mfenced>` element's MathJax-effective attributes.
struct FenceHint {
    /// The open delimiter text after the whitespace strip; empty means none.
    open: String,
    /// The close delimiter text after the whitespace strip; empty means none.
    close: String,
    /// The separator characters: whitespace stripped and padded to one per
    /// gap by repeating the last character.
    separators: String,
}

fn strip_whitespace(text: &str) -> String {
    text.chars()
        .filter(|character| !matches!(character, ' ' | '\t' | '\n' | '\r'))
        .collect()
}

/// The number of element children of the element whose start tag is at
/// `tokens[start]`, in the scanner's token stream.
fn element_children(tokens: &[Token], start: usize) -> usize {
    match &tokens[start] {
        Token::Start(tag) if tag.self_closing => return 0,
        Token::Start(_) => {}
        _ => return 0,
    }
    let mut depth = 0usize;
    let mut count = 0usize;
    for token in &tokens[start + 1..] {
        match token {
            Token::Start(tag) => {
                if depth == 0 {
                    count += 1;
                }
                if !tag.self_closing {
                    depth += 1;
                }
            }
            Token::End { .. } => {
                if depth == 0 {
                    break;
                }
                depth -= 1;
            }
            Token::Text(_) => {}
        }
    }
    count
}

/// MathJax's `MmlMfenced.addFakeNodes`: the defaults per absent attribute,
/// the `[ \t\n\r]` strip, and the separator padding that repeats the last
/// separator character to one per gap.
fn hint(tag: &StartTag, children: usize) -> FenceHint {
    let attribute = |name: &str, default: &str| {
        tag.attrs
            .get(name)
            .map_or_else(|| default.to_owned(), |value| value.clone())
    };
    let open = strip_whitespace(&attribute("open", "("));
    let close = strip_whitespace(&attribute("close", ")"));
    let separators = strip_whitespace(&attribute("separators", ","));
    let gaps = children.saturating_sub(1);
    let separators = if gaps > 0 && !separators.is_empty() {
        let mut characters: Vec<char> = separators.chars().collect();
        while characters.len() < gaps {
            let last = *characters
                .last()
                .expect("a nonempty separator list has a character");
            characters.push(last);
        }
        characters.iter().collect()
    } else {
        separators
    };
    FenceHint {
        open,
        close,
        separators,
    }
}

fn scan_fences(source: &str) -> Vec<FenceHint> {
    let tokens = scan(source);
    let mut hints = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        match token {
            Token::Start(tag) if tag.name == "mfenced" => {
                let children = element_children(&tokens, index);
                hints.push(hint(tag, children));
            }
            _ => {}
        }
    }
    hints
}

/// Applies the source's `<mfenced>` attributes to the model. Returns early
/// when the source and the model disagree on how many fences they carry.
pub(crate) fn apply(source: &str, model: &mut Value) {
    let hints = scan_fences(source);
    if hints.is_empty() {
        return;
    }
    let mut count = 0usize;
    count_fences(model, &mut count);
    if count != hints.len() {
        return;
    }
    let mut index = 0usize;
    apply_fences(model, &hints, &mut index);
}

fn count_fences(value: &Value, count: &mut usize) {
    match value {
        Value::Array(items) => {
            for item in items {
                count_fences(item, count);
            }
        }
        Value::Object(map) => {
            if map.get("class").and_then(Value::as_str) == Some("Math::Function::Fenced") {
                *count += 1;
            }
            for child in map.values() {
                if child.is_object() || child.is_array() {
                    count_fences(child, count);
                }
            }
        }
        _ => {}
    }
}

fn apply_fences(value: &mut Value, hints: &[FenceHint], index: &mut usize) {
    match value {
        Value::Array(items) => {
            for item in items {
                apply_fences(item, hints, index);
            }
        }
        Value::Object(map) => {
            let is_fenced =
                map.get("class").and_then(Value::as_str) == Some("Math::Function::Fenced");
            if is_fenced {
                let at = *index;
                *index += 1;
                if let Some(hint) = hints.get(at) {
                    apply_fence(map, hint);
                }
            }
            for child in map.values_mut() {
                if child.is_object() || child.is_array() {
                    apply_fences(child, hints, index);
                }
            }
        }
        _ => {}
    }
}

fn apply_fence(map: &mut Map<String, Value>, hint: &FenceHint) {
    let Some(fields) = map.get_mut("fields").and_then(Value::as_object_mut) else {
        return;
    };
    fields.insert("parameter_one".into(), delimiter(&hint.open));
    fields.insert("parameter_three".into(), delimiter(&hint.close));
    fields.insert(
        "options".into(),
        json!({"separators": hint.separators, "mathjax": true}),
    );
}

/// A MathJax fake delimiter: an upright `<mo>` with the `fence` attribute,
/// as a `Math::Formula::Styled` node whose hints the wire decode reads.
fn delimiter(text: &str) -> Value {
    if text.is_empty() {
        return Value::Null;
    }
    json!({
        "class": "Math::Formula::Styled",
        "fields": {
            "hints": {"mathvariant": "normal", "fence": true},
            "value": [{"class": "Math::Symbols::Symbol", "fields": {"value": text}}],
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fenced(open: Value, children: Vec<Value>, close: Value, separators: Value) -> Value {
        json!({
            "class": "Math::Function::Fenced",
            "fields": {
                "parameter_one": open,
                "parameter_two": children,
                "parameter_three": close,
                "options": {"separators": separators},
            },
        })
    }

    fn symbol(value: &str) -> Value {
        json!({"class": "Math::Symbols::Symbol", "fields": {"value": value}})
    }

    fn formula(children: Vec<Value>) -> Value {
        json!({"class": "Math::Formula", "fields": {"value": children}})
    }

    fn delimiter_text(node: &Value) -> &str {
        node["fields"]["value"][0]["fields"]["value"]
            .as_str()
            .expect("a styled delimiter carries its text")
    }

    #[test]
    fn absent_open_and_close_take_the_mathjax_defaults() {
        // The conversion leaves the open delimiter null when only close is
        // authored; MathJax defaults the absent open to "(".
        let source = r#"<math><mfenced close="]"><mi>x</mi></mfenced></math>"#;
        let mut model = formula(vec![fenced(
            Value::Null,
            vec![symbol("x")],
            symbol("]"),
            json!(","),
        )]);
        apply(source, &mut model);
        let fields = &model["fields"]["value"][0]["fields"];
        assert_eq!(
            fields["parameter_one"]["fields"]["hints"]["fence"],
            json!(true)
        );
        assert_eq!(
            fields["parameter_one"]["fields"]["hints"]["mathvariant"],
            json!("normal")
        );
        assert_eq!(delimiter_text(&fields["parameter_one"]), "(");
        assert_eq!(delimiter_text(&fields["parameter_three"]), "]");
        assert_eq!(
            fields["options"],
            json!({"separators": ",", "mathjax": true})
        );
    }

    #[test]
    fn whitespace_is_stripped_and_separators_repeat_their_last_character() {
        let source = r#"<math><mfenced open="[ " close=" ]" separators=";+"><mi>a</mi><mi>b</mi><mi>c</mi><mi>d</mi></mfenced></math>"#;
        let mut model = formula(vec![fenced(
            symbol("["),
            vec![symbol("a"), symbol("b"), symbol("c"), symbol("d")],
            symbol("]"),
            json!(";+"),
        )]);
        apply(source, &mut model);
        let fields = &model["fields"]["value"][0]["fields"];
        assert_eq!(delimiter_text(&fields["parameter_one"]), "[");
        assert_eq!(delimiter_text(&fields["parameter_three"]), "]");
        // Three gaps from ";+": the last character repeats (MathJax does not
        // cycle back to the first).
        assert_eq!(
            fields["options"],
            json!({"separators": ";++", "mathjax": true})
        );
    }

    #[test]
    fn an_empty_authored_delimiter_is_removed() {
        let source = r#"<math><mfenced open="" close=" " separators="  "><mi>x</mi><mi>y</mi></mfenced></math>"#;
        let mut model = formula(vec![fenced(
            symbol("("),
            vec![symbol("x"), symbol("y")],
            symbol(")"),
            json!(","),
        )]);
        apply(source, &mut model);
        let fields = &model["fields"]["value"][0]["fields"];
        assert!(fields["parameter_one"].is_null());
        assert!(fields["parameter_three"].is_null());
        assert_eq!(
            fields["options"],
            json!({"separators": "", "mathjax": true})
        );
    }

    #[test]
    fn a_count_mismatch_leaves_the_model_untouched() {
        // Two fences in the source, one in the model: the conversion
        // reshaped the document, so nothing is written.
        let source = r#"<math><mfenced><mi>x</mi></mfenced><mfenced><mi>y</mi></mfenced></math>"#;
        let mut model = formula(vec![fenced(
            Value::Null,
            vec![symbol("x")],
            Value::Null,
            json!(","),
        )]);
        let before = model.clone();
        apply(source, &mut model);
        assert_eq!(model, before);
    }
}
