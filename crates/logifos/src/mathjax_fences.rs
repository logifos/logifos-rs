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
//! `<mfenced>`-derived `Math::Function::Fenced` node (the conversion emits
//! the same class for a plain row of stretchy fences, which carries no
//! `separators` option; MathJax's `MmlMrow` and `MmlMfenced` return
//! different TeX classes to their parent, so only the `<mfenced>` rows take
//! the hints): the delimiters as `Math::Formula::Styled` nodes with the
//! `mathvariant: normal` and `fence: true` hints the layout's mathjax
//! profile reads, and the options marker `"mathjax": true` that the wire
//! decode turns into upright separator operators. When the source and the
//! model disagree on how many `<mfenced>` elements they carry the pass
//! leaves the model untouched.
//!
//! The default profile is unchanged: the wire's `parse` runs this pass for
//! a MathML request whose design profile is `mathjax`, and the corpus
//! pipeline for its mathjax-profile render.

use std::collections::BTreeMap;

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
    if !hints.is_empty() {
        let mut count = 0usize;
        count_fences(model, &mut count);
        if count == hints.len() {
            let mut index = 0usize;
            apply_fences(model, &hints, &mut index);
        }
    }
    apply_row_fences(source, model);
}

/// One `<mrow>` the conversion folds into `Math::Function::Fenced`: its
/// first and last element children are `<mo>` delimiters. `attrs` are those
/// two elements' authored attributes (with their source start offsets for
/// pre-order pairing).
struct RowFence {
    start: usize,
    open: BTreeMap<String, String>,
    close: BTreeMap<String, String>,
}

/// The `<mrow>` rows whose first and last element children are `<mo>`
/// elements, in pre-order (sorted by the row's start offset).
fn scan_row_fences(source: &str) -> Vec<RowFence> {
    const INHERITED_KEYS: [&str; 6] = [
        "stretchy",
        "symmetric",
        "movablelimits",
        "fence",
        "maxsize",
        "minsize",
    ];
    struct Frame {
        name: String,
        attrs: BTreeMap<String, String>,
        start: usize,
        hidden: bool,
        /// The stretch attributes in effect inside this element: an
        /// `<mstyle>` or `<math>` adds its explicit ones to the inherited
        /// set (MathJax's `addInheritedAttributes`).
        inherited: BTreeMap<String, String>,
        /// Direct character data (the text of an `<mo>`).
        text: String,
        child_count: usize,
        first: Option<Child>,
        last: Option<Child>,
    }
    #[derive(Clone)]
    enum Child {
        Mo {
            attrs: BTreeMap<String, String>,
            text: String,
        },
        Other,
    }
    let mut frames: Vec<Frame> = Vec::new();
    let mut rows: Vec<RowFence> = Vec::new();
    let push_child = |frames: &mut Vec<Frame>, child: Child| {
        if let Some(parent) = frames.last_mut() {
            if parent.hidden {
                return;
            }
            parent.child_count += 1;
            if parent.first.is_none() {
                parent.first = Some(child.clone());
            }
            parent.last = Some(child);
        }
    };
    for token in scan(source) {
        match token {
            Token::Start(tag) => {
                let hidden = frames.iter().any(|frame| frame.hidden)
                    || matches!(tag.name.as_str(), "annotation" | "annotation-xml");
                let mut inherited = frames
                    .last()
                    .map(|frame| frame.inherited.clone())
                    .unwrap_or_default();
                if matches!(tag.name.as_str(), "mstyle" | "math") {
                    for key in INHERITED_KEYS {
                        if let Some(value) = tag.attrs.get(key) {
                            inherited.insert(key.to_owned(), value.clone());
                        }
                    }
                }
                let mut attrs = tag.attrs.clone();
                if tag.name == "mo" {
                    for (key, value) in &inherited {
                        attrs.entry(key.clone()).or_insert_with(|| value.clone());
                    }
                }
                let frame = Frame {
                    name: tag.name.clone(),
                    attrs,
                    start: tag.start,
                    hidden,
                    inherited,
                    text: String::new(),
                    child_count: 0,
                    first: None,
                    last: None,
                };
                if tag.self_closing {
                    if !hidden {
                        let child = if frame.name == "mo" {
                            Child::Mo {
                                attrs: frame.attrs.clone(),
                                text: String::new(),
                            }
                        } else {
                            Child::Other
                        };
                        push_child(&mut frames, child);
                    }
                    continue;
                }
                frames.push(frame);
            }
            Token::End { name, .. } => {
                let Some(position) = frames.iter().rposition(|frame| frame.name == name) else {
                    continue;
                };
                while frames.len() > position + 1 {
                    frames.pop();
                }
                let Some(frame) = frames.pop() else {
                    continue;
                };
                if frame.hidden {
                    continue;
                }
                let collapsed = logifos_model::collapse_token_text(&frame.text);
                if frame.name == "mrow" && frame.child_count >= 2 {
                    if let (
                        Some(Child::Mo {
                            attrs: open,
                            text: open_text,
                        }),
                        Some(Child::Mo {
                            attrs: close,
                            text: close_text,
                        }),
                    ) = (frame.first.clone(), frame.last.clone())
                    {
                        if !open_text.is_empty() && !close_text.is_empty() {
                            rows.push(RowFence {
                                start: frame.start,
                                open,
                                close,
                            });
                        }
                    }
                }
                let child = if frame.name == "mo" {
                    Child::Mo {
                        attrs: frame.attrs.clone(),
                        text: collapsed,
                    }
                } else {
                    Child::Other
                };
                push_child(&mut frames, child);
            }
            Token::Text(text) => {
                if let Some(frame) = frames.last_mut() {
                    if !frame.hidden {
                        frame.text.push_str(&text);
                    }
                }
            }
        }
    }
    rows.sort_by_key(|row| row.start);
    rows
}

/// The Styled-hint map of a row-fence delimiter's authored stretch attributes;
/// `None` when it authors none of them.
fn row_delimiter_hints(attrs: &BTreeMap<String, String>) -> Option<Value> {
    let mut hints = Map::new();
    for key in ["stretchy", "symmetric", "movablelimits", "fence"] {
        if let Some(value) = attrs.get(key) {
            let flag = match value.trim().to_ascii_lowercase().as_str() {
                "true" => true,
                "false" => false,
                _ => continue,
            };
            hints.insert(key.to_owned(), json!(flag));
        }
    }
    for key in ["maxsize", "minsize"] {
        if let Some(value) = attrs.get(key) {
            let trimmed = value.trim();
            if logifos_model::Length::parse(trimmed).is_some() {
                hints.insert(key.to_owned(), json!(trimmed));
            }
        }
    }
    if hints.is_empty() {
        None
    } else {
        Some(Value::Object(hints))
    }
}

/// Wraps a delimiter node in a Styled node carrying the hints.
fn styled_delimiter(delimiter: Value, hints: Value) -> Value {
    json!({
        "class": "Math::Formula::Styled",
        "fields": {
            "hints": hints,
            "value": [delimiter],
        },
    })
}

/// Applies the authored attributes of `<mrow>`-fence `<mo>` delimiters to
/// the conversion's row-derived `Fenced` nodes (those without the `<mfenced>`
/// `separators` option), in document order when the counts agree.
fn apply_row_fences(source: &str, model: &mut Value) {
    let rows = scan_row_fences(source);
    let mut count = 0usize;
    count_row_fences(model, &mut count);
    if rows.is_empty() || count != rows.len() {
        return;
    }
    let mut index = 0usize;
    apply_row_fences_walk(model, &rows, &mut index);
}

fn count_row_fences(value: &Value, count: &mut usize) {
    match value {
        Value::Array(items) => {
            for item in items {
                count_row_fences(item, count);
            }
        }
        Value::Object(map) => {
            let row_fenced = map.get("class").and_then(Value::as_str)
                == Some("Math::Function::Fenced")
                && !is_mfenced(map);
            if row_fenced {
                *count += 1;
            }
            for child in map.values() {
                if child.is_object() || child.is_array() {
                    count_row_fences(child, count);
                }
            }
        }
        _ => {}
    }
}

fn apply_row_fences_walk(value: &mut Value, rows: &[RowFence], index: &mut usize) {
    match value {
        Value::Array(items) => {
            for item in items {
                apply_row_fences_walk(item, rows, index);
            }
        }
        Value::Object(map) => {
            let row_fenced = map.get("class").and_then(Value::as_str)
                == Some("Math::Function::Fenced")
                && !is_mfenced(map);
            if row_fenced {
                let at = *index;
                *index += 1;
                if let Some(row) = rows.get(at) {
                    if let Some(fields) = map.get_mut("fields").and_then(Value::as_object_mut) {
                        for (name, attrs) in [
                            ("parameter_one", &row.open),
                            ("parameter_three", &row.close),
                        ] {
                            if let Some(hints) = row_delimiter_hints(attrs) {
                                if let Some(delimiter) = fields.get(name).cloned() {
                                    if !delimiter.is_null() {
                                        fields.insert(
                                            name.to_owned(),
                                            styled_delimiter(delimiter, hints),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // The delimiter nodes are leaves; descend the content in the
            // parameter order of the ordered walk (`parameter_two`).
            for child in map.values_mut() {
                if child.is_object() || child.is_array() {
                    apply_row_fences_walk(child, rows, index);
                }
            }
        }
        _ => {}
    }
}

/// Whether a model node is a converted `<mfenced>`: Plurimath's MathML
/// conversion emits `Math::Function::Fenced` both for `<mfenced>` and for a
/// plain row of stretchy fence operators, and only the former carries the
/// `separators` option (the element's separator list, defaulting to `,`).
/// MathJax keeps the two apart: `MmlMfenced.setTeXclass` returns its close
/// delimiter to the enclosing row, while a plain `MmlMrow` returns itself
/// with the Inner class.
fn is_mfenced(map: &Map<String, Value>) -> bool {
    map.get("class").and_then(Value::as_str) == Some("Math::Function::Fenced")
        && map
            .get("fields")
            .and_then(Value::as_object)
            .and_then(|fields| fields.get("options"))
            .and_then(Value::as_object)
            .is_some_and(|options| options.contains_key("separators"))
}

fn count_fences(value: &Value, count: &mut usize) {
    match value {
        Value::Array(items) => {
            for item in items {
                count_fences(item, count);
            }
        }
        Value::Object(map) => {
            if is_mfenced(map) {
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
            let is_fenced = is_mfenced(map);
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
    fn a_row_derived_fence_is_not_an_mfenced() {
        // Plurimath emits `Math::Function::Fenced` for a plain row of
        // stretchy fences too (no `separators` option). MathJax's
        // `MmlMrow` returns itself (Inner), not the close delimiter
        // `MmlMfenced` returns, so only the `<mfenced>` row takes hints.
        let source = r#"<math><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow><mfenced><mi>y</mi></mfenced></math>"#;
        let row_fence = json!({
            "class": "Math::Function::Fenced",
            "fields": {
                "parameter_one": symbol("("),
                "parameter_two": [symbol("x")],
                "parameter_three": symbol(")"),
                "options": {},
            },
        });
        let mut model = formula(vec![
            row_fence.clone(),
            fenced(symbol("("), vec![symbol("y")], symbol(")"), json!(",")),
        ]);
        apply(source, &mut model);
        let children = model["fields"]["value"].as_array().unwrap();
        assert_eq!(children[0], row_fence);
        let fields = &children[1]["fields"];
        assert_eq!(
            fields["parameter_one"]["fields"]["hints"]["fence"],
            json!(true)
        );
        assert_eq!(delimiter_text(&fields["parameter_one"]), "(");
        assert_eq!(delimiter_text(&fields["parameter_three"]), ")");
        assert_eq!(
            fields["options"],
            json!({"separators": ",", "mathjax": true})
        );
    }

    #[test]
    fn row_fence_delimiters_take_their_stretch_limits() {
        let source = r#"<math><mrow><mo maxsize="100%">(</mo><mi>x</mi><mo minsize="2em">)</mo></mrow></math>"#;
        let mut row_fence = json!({
            "class": "Math::Function::Fenced",
            "fields": {
                "parameter_one": {"class": "Math::Symbols::Paren::Lround", "fields": {"value": null}},
                "parameter_two": [symbol("x")],
                "parameter_three": {"class": "Math::Symbols::Paren::Rround", "fields": {"value": null}},
                "options": {},
            },
        });
        let mut model = formula(vec![row_fence.take()]);
        apply(source, &mut model);
        let fields = &model["fields"]["value"][0]["fields"];
        assert_eq!(
            fields["parameter_one"]["fields"]["hints"],
            json!({"maxsize": "100%"})
        );
        assert_eq!(
            fields["parameter_three"]["fields"]["hints"],
            json!({"minsize": "2em"})
        );
        assert!(fields["options"].as_object().unwrap().is_empty());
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
