//! MathJax's `mfrac` attributes for the `mathjax` profile (rs#360).
//!
//! Plurimath's MathML conversion keeps an `<mfrac>`'s `linethickness`
//! spelling and `bevelled` flag but drops `numalign` and `denomalign`, and
//! never inherits `numalign`, `denomalign` or `linethickness` from `<math>`
//! or `<mstyle>` ancestors. This pass walks the MathML source and the wire
//! model in document order and writes each fraction's effective attributes
//! as hints on its Frac node (the same `Math::Formula::Styled` carrier the
//! layout already reads `numalign`/`denomalign` from).
//!
//! Only attribute spellings the wire decode accepts are written: an
//! attribute the model cannot represent is left untouched rather than
//! refusing the document.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::mathjax_source::{scan, Token};

/// The `mfrac` defaults MathJax inherits from an ancestor (`<math>` or
/// `<mstyle>`) that sets them explicitly.
const INHERITED: [&str; 3] = ["numalign", "denomalign", "linethickness"];

fn non_empty(value: Option<&String>) -> Option<String> {
    value
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// Whether a spelling is one the wire decode accepts for the attribute; an
/// unreadable spelling is ignored, as MathML ignores an invalid attribute
/// value, so an inherited value (or none) applies instead.
fn valid_spelling(name: &str, spelling: &str) -> bool {
    match name {
        "numalign" | "denomalign" => logifos_model::ColumnAlign::parse(spelling).is_some(),
        "linethickness" => logifos_model::FractionRule::parse(spelling).is_some(),
        _ => false,
    }
}

/// Applies the source's fraction attributes to the model. Returns early when
/// the source and the model disagree on how many fractions they carry (the
/// conversion reshaped the document) or when the source has no fractions.
pub(crate) fn apply(source: &str, model: &mut Value) {
    let hints = scan_fractions(source);
    if hints.is_empty() {
        return;
    }
    let mut count = 0usize;
    count_fractions(model, &mut count);
    if count != hints.len() {
        return;
    }
    let mut index = 0usize;
    apply_fractions(model, &hints, &mut index);
}

fn count_fractions(value: &Value, count: &mut usize) {
    match value {
        Value::Array(items) => {
            for item in items {
                count_fractions(item, count);
            }
        }
        Value::Object(map) => {
            if map.get("class").and_then(Value::as_str) == Some("Math::Function::Frac") {
                *count += 1;
            }
            for key in ordered_keys(map) {
                if let Some(child) = map.get(&key) {
                    count_fractions(child, count);
                }
            }
        }
        _ => {}
    }
}

fn apply_fractions(value: &mut Value, hints: &[BTreeMap<String, String>], index: &mut usize) {
    match value {
        Value::Array(items) => {
            for item in items {
                apply_fractions(item, hints, index);
            }
        }
        Value::Object(map) => {
            let class = map.get("class").and_then(Value::as_str).map(str::to_owned);
            match class.as_deref() {
                Some("Math::Formula::Styled") => {
                    // A Styled wrapper over a single Frac carries the hints
                    // itself: the wire decode refuses a Styled inside a
                    // Styled.
                    let single_frac = map
                        .get("fields")
                        .and_then(Value::as_object)
                        .and_then(|fields| fields.get("value"))
                        .and_then(Value::as_array)
                        .is_some_and(|content| {
                            content.len() == 1
                                && content[0].get("class").and_then(Value::as_str)
                                    == Some("Math::Function::Frac")
                        });
                    if single_frac {
                        let at = *index;
                        *index += 1;
                        if let Some(frac) = map
                            .get_mut("fields")
                            .and_then(Value::as_object_mut)
                            .and_then(|fields| fields.get_mut("value"))
                            .and_then(Value::as_array_mut)
                            .and_then(|content| content.get_mut(0))
                            .and_then(Value::as_object_mut)
                        {
                            for key in ordered_keys(frac) {
                                if let Some(child) = frac.get_mut(&key) {
                                    apply_fractions(child, hints, index);
                                }
                            }
                        }
                        if let Some(hint) = hints.get(at) {
                            if !hint.is_empty() {
                                merge_hints(map, hint);
                            }
                        }
                        return;
                    }
                }
                Some("Math::Function::Frac") => {
                    let at = *index;
                    *index += 1;
                    for key in ordered_keys(map) {
                        if let Some(child) = map.get_mut(&key) {
                            apply_fractions(child, hints, index);
                        }
                    }
                    if let Some(hint) = hints.get(at) {
                        if !hint.is_empty() {
                            wrap_hints(value, hint);
                        }
                    }
                    return;
                }
                _ => {}
            }
            for key in ordered_keys(map) {
                if let Some(child) = map.get_mut(&key) {
                    apply_fractions(child, hints, index);
                }
            }
        }
        _ => {}
    }
}

/// The model map's key order is not kept; the child slots are walked in
/// document order by their field-name rank.
fn ordered_keys(map: &Map<String, Value>) -> Vec<String> {
    let rank = |key: &str| match key {
        "parameter_one" => 0,
        "parameter_two" => 1,
        "parameter_three" => 2,
        "parameter_four" => 3,
        "value" => 4,
        _ => 5,
    };
    let mut keys: Vec<&String> = map
        .iter()
        .filter(|(_, value)| value.is_object() || value.is_array())
        .map(|(key, _)| key)
        .collect();
    keys.sort_by(|left, right| rank(left).cmp(&rank(right)).then(left.cmp(right)));
    keys.into_iter().cloned().collect()
}

/// The hint entries an authored attribute map contributes: only spellings
/// the wire decode accepts (an unreadable value is dropped, as MathML
/// ignores an invalid attribute).
fn hint_entries(hints: &BTreeMap<String, String>) -> Map<String, Value> {
    let mut entries = Map::new();
    for (key, spelling) in hints {
        if valid_spelling(key, spelling) {
            entries.insert(key.clone(), Value::String(spelling.clone()));
        }
    }
    entries
}

/// Wraps the fraction node in place in the wire's hint carrier.
fn wrap_hints(value: &mut Value, hints: &BTreeMap<String, String>) {
    let entries = hint_entries(hints);
    if entries.is_empty() {
        return;
    }
    let original = value.take();
    *value = serde_json::json!({
        "class": "Math::Formula::Styled",
        "fields": {"hints": Value::Object(entries), "value": [original]},
    });
}

/// Merges the hints into an existing Styled wrapper's hint map.
fn merge_hints(map: &mut Map<String, Value>, hints: &BTreeMap<String, String>) {
    let entries = hint_entries(hints);
    if entries.is_empty() {
        return;
    }
    let Some(fields) = map.get_mut("fields").and_then(Value::as_object_mut) else {
        return;
    };
    if !matches!(fields.get("hints"), Some(Value::Object(_))) {
        fields.insert("hints".to_owned(), Value::Object(Map::new()));
    }
    if let Some(existing) = fields.get_mut("hints").and_then(Value::as_object_mut) {
        for (key, value) in entries {
            existing.insert(key, value);
        }
    }
}

/// One source element's effective `mfrac` attributes in document order.
fn scan_fractions(source: &str) -> Vec<BTreeMap<String, String>> {
    struct Frame {
        restore: Vec<(String, Option<String>)>,
        closes_ignored: bool,
    }
    let mut inherited: BTreeMap<String, String> = BTreeMap::new();
    let mut hints: Vec<BTreeMap<String, String>> = Vec::new();
    let mut stack: Vec<Frame> = Vec::new();
    for token in scan(source) {
        match token {
            Token::Start(tag) => {
                // An annotation's content is not rendered: skip it like the
                // table pass does.
                if stack.iter().any(|frame| frame.closes_ignored) {
                    if !tag.self_closing {
                        stack.push(Frame {
                            restore: Vec::new(),
                            closes_ignored: false,
                        });
                    }
                    continue;
                }
                if tag.name == "annotation" || tag.name == "annotation-xml" {
                    if !tag.self_closing {
                        stack.push(Frame {
                            restore: Vec::new(),
                            closes_ignored: true,
                        });
                    }
                    continue;
                }
                let mut restore = Vec::new();
                match tag.name.as_str() {
                    "math" | "mstyle" => {
                        for name in INHERITED {
                            if let Some(value) = non_empty(tag.attrs.get(name))
                                .filter(|value| valid_spelling(name, value))
                            {
                                let old = inherited.insert(name.to_owned(), value);
                                restore.push((name.to_owned(), old));
                            }
                        }
                    }
                    "mfrac" | "mfraction" => {
                        let mut effective = BTreeMap::new();
                        for name in INHERITED {
                            if let Some(value) = non_empty(tag.attrs.get(name))
                                .filter(|value| valid_spelling(name, value))
                            {
                                effective.insert(name.to_owned(), value);
                            } else if let Some(value) = inherited.get(name) {
                                effective.insert(name.to_owned(), value.clone());
                            }
                        }
                        hints.push(effective);
                    }
                    _ => {}
                }
                if tag.self_closing {
                    undo(&mut inherited, restore);
                } else {
                    stack.push(Frame {
                        restore,
                        closes_ignored: false,
                    });
                }
            }
            Token::End { .. } => {
                if let Some(frame) = stack.pop() {
                    undo(&mut inherited, frame.restore);
                }
            }
            Token::Text(_) => {}
        }
    }
    hints
}

fn undo(inherited: &mut BTreeMap<String, String>, restore: Vec<(String, Option<String>)>) {
    for (name, old) in restore.into_iter().rev() {
        match old {
            Some(value) => {
                inherited.insert(name, value);
            }
            None => {
                inherited.remove(&name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn symbol(text: &str) -> Value {
        json!({"class": "Math::Symbols::Symbol", "fields": {"value": text}})
    }

    fn fraction(options: Option<Value>) -> Value {
        let mut fields = Map::new();
        fields.insert("parameter_one".into(), symbol("1"));
        fields.insert("parameter_two".into(), symbol("2"));
        if let Some(options) = options {
            fields.insert("options".into(), options);
        }
        json!({"class": "Math::Function::Frac", "fields": fields})
    }

    fn model(fractions: Vec<Value>) -> Value {
        json!({"class": "Math::Formula", "fields": {"value": fractions}})
    }

    #[test]
    fn fraction_attributes_ride_the_styled_hint_carrier() {
        let source = concat!(
            "<math numalign=\"left\">",
            "<mfrac linethickness=\"thick\"><mn>1</mn><mn>2</mn></mfrac>",
            "<mfrac linethickness=\"0\" denomalign=\"right\"><mn>3</mn><mn>4</mn></mfrac>",
            "</math>"
        );
        let mut model = model(vec![
            fraction(None),
            fraction(Some(json!({"linethickness": "0"}))),
        ]);
        apply(source, &mut model);
        let first = &model["fields"]["value"][0];
        assert_eq!(first["class"], json!("Math::Formula::Styled"));
        assert_eq!(first["fields"]["hints"]["numalign"], json!("left"));
        assert_eq!(first["fields"]["hints"]["linethickness"], json!("thick"));
        assert_eq!(
            first["fields"]["value"][0]["class"],
            json!("Math::Function::Frac")
        );
        // The second fraction inherits numalign from <math> and keeps the
        // conversion's own options under the wrapper.
        let second = &model["fields"]["value"][1];
        assert_eq!(second["fields"]["hints"]["numalign"], json!("left"));
        assert_eq!(second["fields"]["hints"]["denomalign"], json!("right"));
        assert_eq!(
            second["fields"]["value"][0]["fields"]["options"]["linethickness"],
            json!("0")
        );
        // The hinted model decodes: a ruleless fraction accepts the hints.
        logifos_model::Formula::from_wire(model.as_object().unwrap()).unwrap();
    }

    #[test]
    fn own_attributes_win_and_unreadable_spellings_are_dropped() {
        let source = concat!(
            "<math><mstyle denomalign=\"right\" linethickness=\"thin\">",
            "<mfrac linethickness=\"verythick\" numalign=\"top\"><mn>1</mn><mn>2</mn></mfrac>",
            "</mstyle></math>"
        );
        let mut model = model(vec![fraction(None)]);
        apply(source, &mut model);
        let hints = &model["fields"]["value"][0]["fields"]["hints"];
        assert_eq!(hints["denomalign"], json!("right"));
        assert_eq!(hints["linethickness"], json!("thin"));
        assert!(hints.get("numalign").is_none());
    }

    #[test]
    fn a_count_mismatch_leaves_the_model_untouched() {
        let source = "<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>";
        let mut model = model(vec![fraction(None), fraction(None)]);
        let before = model.clone();
        apply(source, &mut model);
        assert_eq!(model, before);
    }

    #[test]
    fn hints_merge_into_an_enclosing_styled_wrapper() {
        let source = "<math><mfrac numalign=\"left\"><mn>1</mn><mn>2</mn></mfrac></math>";
        let styled = json!({
            "class": "Math::Formula::Styled",
            "fields": {"hints": {"mathcolor": "red"}, "value": [fraction(None)]},
        });
        let mut model = model(vec![styled]);
        apply(source, &mut model);
        let wrapped = &model["fields"]["value"][0];
        assert_eq!(wrapped["class"], json!("Math::Formula::Styled"));
        assert_eq!(wrapped["fields"]["hints"]["mathcolor"], json!("red"));
        assert_eq!(wrapped["fields"]["hints"]["numalign"], json!("left"));
    }
}
