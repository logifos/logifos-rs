//! MathJax's script-versus-limits placement for the operators the
//! conversion collapses (rs#313).
//!
//! Plurimath's MathML conversion maps `<munder>`, `<mover>` and
//! `<munderover>` over an integral or a sum/product (`∫`, `∮`, `∑`, `∏`)
//! and the `<msub>`/`<msup>`/`<msubsup>` script forms to one model node
//! (`Math::Function::Int`, `Oint`, `Sum`, `Prod`; parameter one the under
//! script, parameter two the over script), so the source's placement is
//! lost: the wire decodes `Int`/`Oint` as scripts always and `Sum`/`Prod`
//! as limits always (rs#295). MathJax places them by the source element —
//! an under/over form is limits unless the base carries `movablelimits` in
//! non-display style, and a script form is always scripts — and draws the
//! integral sign as the large operator token.
//!
//! This pass walks the MathML source and the model in document order and
//! rewrites each matched operator node into the construct its source
//! element names: `Underover`/`Underset`/`Overset` for limits,
//! `PowerBase`/`Base`/`Power` for scripts, over the bare
//! `Math::Symbols::{Int,Oint,Sum,Prod}` sign. An authored `movablelimits`
//! rides a `Math::Formula::Styled` hint on the base, so the layout applies
//! MathJax's `hasMovableLimits` rule in the element's own display style
//! (which a nested `mstyle displaystyle` may override from the root's).
//!
//! The default profile is unchanged: the wire's `parse` runs this pass for
//! a MathML request whose design profile is `mathjax`, and the corpus
//! pipeline for its mathjax-profile render. When the source and the model
//! disagree on the number or order of the collapsed operators the pass
//! leaves the model untouched.

use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use crate::mathjax_source::{scan, Token};

/// The four operators whose conversion collapses the under/over and
/// script forms into one node.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Operator {
    Int,
    Oint,
    Sum,
    Prod,
}

impl Operator {
    /// The operator an `mo`/`mi` token spells.
    fn from_symbol(text: &str) -> Option<Self> {
        match text {
            "\u{222b}" => Some(Self::Int),
            "\u{222e}" => Some(Self::Oint),
            "\u{2211}" => Some(Self::Sum),
            "\u{220f}" => Some(Self::Prod),
            _ => None,
        }
    }

    /// The function class the conversion gives the operator.
    fn from_function_class(class: &str) -> Option<Self> {
        match class {
            "Math::Function::Int" => Some(Self::Int),
            "Math::Function::Oint" => Some(Self::Oint),
            "Math::Function::Sum" => Some(Self::Sum),
            "Math::Function::Prod" => Some(Self::Prod),
            _ => None,
        }
    }

    /// The bare symbol class the rewritten sign carries: the wire decodes
    /// it to the plain operator token, with the Core dictionary's large
    /// operator class and spacing.
    fn symbol_class(self) -> &'static str {
        match self {
            Self::Int => "Math::Symbols::Int",
            Self::Oint => "Math::Symbols::Oint",
            Self::Sum => "Math::Symbols::Sum",
            Self::Prod => "Math::Symbols::Prod",
        }
    }

    fn symbol_node(self) -> Value {
        json!({"class": self.symbol_class(), "fields": {"value": null}})
    }
}

/// The MathML script or limit element a source hint came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Placement {
    Under,
    Over,
    UnderOver,
    Sub,
    Sup,
    SubSup,
}

impl Placement {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "munder" => Some(Self::Under),
            "mover" => Some(Self::Over),
            "munderover" => Some(Self::UnderOver),
            "msub" => Some(Self::Sub),
            "msup" => Some(Self::Sup),
            "msubsup" => Some(Self::SubSup),
            _ => None,
        }
    }

    fn is_limits(self) -> bool {
        matches!(self, Self::Under | Self::Over | Self::UnderOver)
    }
}

/// One source script/limit element over a collapsed operator, in document
/// order.
#[derive(Clone, Copy)]
struct Hint {
    operator: Operator,
    placement: Placement,
    /// The base token's authored `movablelimits`, when it states one.
    movable_limits: Option<bool>,
}

/// How the model carries the scripts of one source element.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SlotForm {
    /// The operator node itself carries the scripts (munder, munderover,
    /// msubsup).
    Collapsed,
    /// `Math::Function::Base` around the bare sign (msub).
    Sub,
    /// `Math::Function::Power` around the bare sign (msup).
    Sup,
    /// `Math::Function::Overset` whose base is the bare sign (mover).
    Over,
}

struct Slot {
    operator: Operator,
    form: SlotForm,
}

/// Applies the source's script/limit placement to the model.
pub(crate) fn apply(source: &str, model: &mut Value) {
    let hints = scan_hints(source);
    if hints.is_empty() {
        return;
    }
    let mut slots = Vec::new();
    collect_slots(model, &mut slots);
    if slots.len() != hints.len() {
        return;
    }
    let aligned = hints.iter().zip(&slots).all(|(hint, slot)| {
        hint.operator == slot.operator
            && match hint.placement {
                Placement::Under | Placement::UnderOver | Placement::SubSup => {
                    slot.form == SlotForm::Collapsed
                }
                Placement::Sub => slot.form == SlotForm::Sub,
                Placement::Sup => slot.form == SlotForm::Sup,
                Placement::Over => slot.form == SlotForm::Over,
            }
    });
    if !aligned {
        return;
    }
    let mut index = 0usize;
    rewrite(model, &hints, &mut index);
}

/// The operator a bare sign node names: a function-class node whose script
/// slots are all empty.
fn empty_operator(node: &Value) -> Option<Operator> {
    let map = node.as_object()?;
    let operator = Operator::from_function_class(map.get("class")?.as_str()?)?;
    let fields = map.get("fields")?.as_object()?;
    let empty = ["parameter_one", "parameter_two", "parameter_three"]
        .iter()
        .all(|key| fields.get(*key).is_none_or(Value::is_null));
    empty.then_some(operator)
}

/// The slot one model node presents, before its children are walked.
fn slot_of(map: &Map<String, Value>) -> Option<Slot> {
    let class = map.get("class")?.as_str()?;
    let fields = map.get("fields")?.as_object()?;
    if let Some(operator) = Operator::from_function_class(class) {
        let carries = ["parameter_one", "parameter_two"]
            .iter()
            .any(|key| fields.get(*key).is_some_and(|value| !value.is_null()));
        return carries.then_some(Slot {
            operator,
            form: SlotForm::Collapsed,
        });
    }
    match class {
        "Math::Function::Base" | "Math::Function::Power" => {
            let operator = empty_operator(fields.get("parameter_one")?)?;
            let form = if class == "Math::Function::Base" {
                SlotForm::Sub
            } else {
                SlotForm::Sup
            };
            Some(Slot { operator, form })
        }
        "Math::Function::Overset" => {
            let operator = empty_operator(fields.get("parameter_two")?)?;
            Some(Slot {
                operator,
                form: SlotForm::Over,
            })
        }
        _ => None,
    }
}

/// The keys of a node or fields map whose values are containers, in
/// document order: the parameter slots first, then the value/rows, then
/// anything else by name (the model map's own key order is not kept).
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

fn collect_slots(value: &Value, out: &mut Vec<Slot>) {
    match value {
        Value::Array(items) => {
            for item in items {
                collect_slots(item, out);
            }
        }
        Value::Object(map) => {
            if let Some(slot) = slot_of(map) {
                out.push(slot);
            }
            for key in ordered_keys(map) {
                if let Some(child) = map.get(&key) {
                    collect_slots(child, out);
                }
            }
        }
        _ => {}
    }
}

fn rewrite(value: &mut Value, hints: &[Hint], index: &mut usize) {
    match value {
        Value::Array(items) => rewrite_row(items, hints, index),
        Value::Object(map) => {
            if let Some(slot) = slot_of(map) {
                if let Some(hint) = hints.get(*index).copied() {
                    *index += 1;
                    let (construct, body) = rewritten_slot(map, slot, hint);
                    *value = match body {
                        Some(body) => row(vec![construct, body]),
                        None => construct,
                    };
                    if let Value::Object(replacement) = value {
                        rewrite_children(replacement, hints, index);
                    }
                    return;
                }
            }
            rewrite_children(map, hints, index);
        }
        _ => {}
    }
}

/// A child list (a row's `value`, a cell's content): a collapsed operator
/// whose absorbed `parameter_three` body is restored as its following
/// sibling, keeping the source's flat row and its TeX spacing.
fn rewrite_row(items: &mut Vec<Value>, hints: &[Hint], index: &mut usize) {
    let mut at = 0usize;
    while at < items.len() {
        let slot = items[at].as_object().and_then(slot_of);
        if let (Some(slot), Some(hint)) = (slot, hints.get(*index).copied()) {
            if slot.form == SlotForm::Collapsed
                && items[at]
                    .as_object()
                    .and_then(|map| map.get("fields"))
                    .and_then(Value::as_object)
                    .and_then(|fields| fields.get("parameter_three"))
                    .is_some_and(|body| !body.is_null())
            {
                *index += 1;
                let map = items[at].as_object().expect("a slot is an object");
                let (construct, body) = rewritten_slot(map, slot, hint);
                items[at] = construct;
                if let Some(body) = body {
                    items.insert(at + 1, body);
                }
                // The construct's own scripts, then the restored body on the
                // next iteration.
                rewrite(&mut items[at], hints, index);
                at += 1;
                continue;
            }
        }
        rewrite(&mut items[at], hints, index);
        at += 1;
    }
}

fn row(children: Vec<Value>) -> Value {
    json!({"class": "Math::Formula", "fields": {"value": children}})
}

fn rewrite_children(map: &mut Map<String, Value>, hints: &[Hint], index: &mut usize) {
    for key in ordered_keys(map) {
        if let Some(child) = map.get_mut(&key) {
            rewrite(child, hints, index);
        }
    }
}

/// The construct a source element's placement calls for, carrying the
/// scripts the conversion put on the node, and the ternary body a collapsed
/// node absorbed from its row (`parameter_three`: plurimath's
/// `organize_row`), which the caller restores as the construct's following
/// sibling.
fn rewritten_slot(map: &Map<String, Value>, slot: Slot, hint: Hint) -> (Value, Option<Value>) {
    let fields = map.get("fields").and_then(Value::as_object);
    let field = |name: &str| {
        fields
            .and_then(|fields| fields.get(name))
            .cloned()
            .unwrap_or(Value::Null)
    };
    let (lower, upper, body) = match slot.form {
        SlotForm::Collapsed => (
            field("parameter_one"),
            field("parameter_two"),
            field("parameter_three"),
        ),
        SlotForm::Sub => (field("parameter_two"), Value::Null, Value::Null),
        SlotForm::Sup => (Value::Null, field("parameter_two"), Value::Null),
        SlotForm::Over => (Value::Null, field("parameter_one"), Value::Null),
    };
    let operator = slot.operator;
    let construct = if hint.placement.is_limits() {
        let sign = operator.symbol_node();
        // MathML Core 3.2.4: an authored movablelimits overrides the
        // dictionary property; the layout reads it in the element's own
        // display style.
        let base = match hint.movable_limits {
            Some(value) => json!({
                "class": "Math::Formula::Styled",
                "fields": {"hints": {"movablelimits": value}, "value": [sign]},
            }),
            None => sign,
        };
        match (!lower.is_null(), !upper.is_null()) {
            (true, true) => json!({
                "class": "Math::Function::Underover",
                "fields": {
                    "parameter_one": base,
                    "parameter_two": lower,
                    "parameter_three": upper,
                },
            }),
            (true, false) => json!({
                "class": "Math::Function::Underset",
                "fields": {"parameter_one": lower, "parameter_two": base},
            }),
            (false, true) => {
                let mut out = Map::new();
                out.insert("parameter_one".into(), upper);
                out.insert("parameter_two".into(), base);
                if let Some(options) = fields.and_then(|fields| fields.get("options")) {
                    if !options.is_null() {
                        out.insert("options".into(), options.clone());
                    }
                }
                json!({"class": "Math::Function::Overset", "fields": out})
            }
            (false, false) => base,
        }
    } else {
        let sign = operator.symbol_node();
        match (!lower.is_null(), !upper.is_null()) {
            (true, true) => json!({
                "class": "Math::Function::PowerBase",
                "fields": {
                    "parameter_one": sign,
                    "parameter_two": lower,
                    "parameter_three": upper,
                },
            }),
            (true, false) => json!({
                "class": "Math::Function::Base",
                "fields": {"parameter_one": sign, "parameter_two": lower},
            }),
            (false, true) => json!({
                "class": "Math::Function::Power",
                "fields": {"parameter_one": sign, "parameter_two": upper},
            }),
            (false, false) => sign,
        }
    };
    (construct, (!body.is_null()).then_some(body))
}

// ---------------------------------------------------------------------------
// The source hint scan

/// One source element: its local name, attributes and child elements;
/// character data directly inside is joined into `text`.
struct Node {
    name: String,
    attrs: BTreeMap<String, String>,
    children: Vec<Node>,
    text: String,
}

impl Node {
    fn new(name: &str, attrs: BTreeMap<String, String>) -> Self {
        Self {
            name: name.to_owned(),
            attrs,
            children: Vec::new(),
            text: String::new(),
        }
    }
}

fn build_tree(tokens: &[Token]) -> Node {
    let mut root = Node::new("", BTreeMap::new());
    let mut stack: Vec<Node> = Vec::new();
    for token in tokens {
        match token {
            Token::Start(tag) => {
                let element = Node::new(&tag.name, tag.attrs.clone());
                if tag.self_closing {
                    match stack.last_mut() {
                        Some(parent) => parent.children.push(element),
                        None => root.children.push(element),
                    }
                } else {
                    stack.push(element);
                }
            }
            Token::End { name, .. } => {
                let Some(position) = stack.iter().rposition(|element| element.name == *name) else {
                    continue;
                };
                while stack.len() > position {
                    let done = stack.pop().expect("position is an open element");
                    match stack.last_mut() {
                        Some(parent) => parent.children.push(done),
                        None => root.children.push(done),
                    }
                }
            }
            Token::Text(text) => match stack.last_mut() {
                Some(current) => current.text.push_str(text),
                None => root.text.push_str(text),
            },
        }
    }
    while let Some(done) = stack.pop() {
        match stack.last_mut() {
            Some(parent) => parent.children.push(done),
            None => root.children.push(done),
        }
    }
    root
}

fn scan_hints(source: &str) -> Vec<Hint> {
    let tree = build_tree(&scan(source));
    let mut hints = Vec::new();
    walk_hints(&tree, &mut hints);
    hints
}

fn walk_hints(element: &Node, hints: &mut Vec<Hint>) {
    // MathJax renders no annotation content, and the conversion keeps none
    // of it as operator nodes.
    if matches!(element.name.as_str(), "annotation" | "annotation-xml") {
        return;
    }
    if let Some(placement) = Placement::parse(&element.name) {
        if let Some((operator, movable_limits)) = base_operator(element) {
            hints.push(Hint {
                operator,
                placement,
                movable_limits,
            });
        }
    }
    for child in &element.children {
        walk_hints(child, hints);
    }
}

/// The base child of a script/limit element, when it is an operator token:
/// the conversion collapses the element into the operator's node only then.
fn base_operator(element: &Node) -> Option<(Operator, Option<bool>)> {
    operator_token(element.children.first()?)
}

fn operator_token(element: &Node) -> Option<(Operator, Option<bool>)> {
    match element.name.as_str() {
        "mo" | "mi" => {
            // Plurimath resolves a token whose text is the operator around
            // spaces only: its token encoder keeps non-space whitespace as
            // numeric entities, so a newline or tab never trims.
            let operator = Operator::from_symbol(element.text.trim_matches(' '))?;
            let movable_limits = element.attrs.get("movablelimits").and_then(|value| {
                match value.trim().to_ascii_lowercase().as_str() {
                    "true" => Some(true),
                    "false" => Some(false),
                    _ => None,
                }
            });
            Some((operator, movable_limits))
        }
        // A single-child row or style over the operator: the conversion
        // unwraps it to the operator itself.
        "mrow" | "mstyle" if element.children.len() == 1 && element.text.trim().is_empty() => {
            operator_token(&element.children[0])
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn number(value: &str) -> Value {
        json!({"class": "Math::Number", "fields": {"value": value}})
    }

    fn symbol(value: &str) -> Value {
        json!({"class": "Math::Symbols::Symbol", "fields": {"value": value}})
    }

    fn function(class: &str, lower: Value, upper: Value) -> Value {
        json!({
            "class": class,
            "fields": {
                "parameter_one": lower,
                "parameter_two": upper,
                "parameter_three": null,
            },
        })
    }

    fn formula(children: Vec<Value>) -> Value {
        json!({"class": "Math::Formula", "fields": {"value": children}})
    }

    #[test]
    fn an_underover_integral_becomes_its_limits_construct() {
        let source = r#"<math display="block"><munderover><mo>&#x222B;</mo><mi>a</mi><mi>b</mi></munderover></math>"#;
        let mut model = formula(vec![function(
            "Math::Function::Int",
            symbol("a"),
            symbol("b"),
        )]);
        apply(source, &mut model);
        let node = &model["fields"]["value"][0];
        assert_eq!(node["class"], json!("Math::Function::Underover"));
        assert_eq!(node["fields"]["parameter_one"], Operator::Int.symbol_node());
        assert_eq!(node["fields"]["parameter_two"], symbol("a"));
        assert_eq!(node["fields"]["parameter_three"], symbol("b"));
    }

    #[test]
    fn an_underover_oint_becomes_its_limits_construct() {
        let source = r#"<math display="block"><munderover><mo>&#x222E;</mo><mn>0</mn><mn>1</mn></munderover></math>"#;
        let mut model = formula(vec![function(
            "Math::Function::Oint",
            number("0"),
            number("1"),
        )]);
        apply(source, &mut model);
        let node = &model["fields"]["value"][0];
        assert_eq!(node["class"], json!("Math::Function::Underover"));
        assert_eq!(
            node["fields"]["parameter_one"],
            Operator::Oint.symbol_node()
        );
    }

    #[test]
    fn a_script_form_integral_stays_scripts() {
        let source = r#"<math display="block"><msubsup><mo>&#x222B;</mo><mi>a</mi><mi>b</mi></msubsup></math>"#;
        let mut model = formula(vec![function(
            "Math::Function::Int",
            symbol("a"),
            symbol("b"),
        )]);
        apply(source, &mut model);
        let node = &model["fields"]["value"][0];
        assert_eq!(node["class"], json!("Math::Function::PowerBase"));
        assert_eq!(node["fields"]["parameter_one"], Operator::Int.symbol_node());
        assert_eq!(node["fields"]["parameter_two"], symbol("a"));
        assert_eq!(node["fields"]["parameter_three"], symbol("b"));
    }

    #[test]
    fn a_script_form_sum_becomes_scripts() {
        let source = r#"<math display="block"><msubsup><mo>&#x2211;</mo><mn>0</mn><mn>1</mn></msubsup></math>"#;
        let mut model = formula(vec![function(
            "Math::Function::Sum",
            number("0"),
            number("1"),
        )]);
        apply(source, &mut model);
        let node = &model["fields"]["value"][0];
        assert_eq!(node["class"], json!("Math::Function::PowerBase"));
        assert_eq!(node["fields"]["parameter_one"], Operator::Sum.symbol_node());
        assert_eq!(node["fields"]["parameter_two"], number("0"));
        assert_eq!(node["fields"]["parameter_three"], number("1"));
    }

    #[test]
    fn a_munder_integral_becomes_underset() {
        let source = r#"<math><munder><mo>&#x222B;</mo><mn>0</mn></munder></math>"#;
        let mut model = formula(vec![function(
            "Math::Function::Int",
            number("0"),
            Value::Null,
        )]);
        apply(source, &mut model);
        let node = &model["fields"]["value"][0];
        assert_eq!(node["class"], json!("Math::Function::Underset"));
        assert_eq!(node["fields"]["parameter_one"], number("0"));
        assert_eq!(node["fields"]["parameter_two"], Operator::Int.symbol_node());
    }

    #[test]
    fn a_mover_integral_becomes_overset_and_keeps_its_options() {
        let source = r#"<math><mover accent="true"><mo>&#x222B;</mo><mn>0</mn></mover></math>"#;
        let mut model = formula(vec![json!({
            "class": "Math::Function::Overset",
            "fields": {
                "parameter_one": number("0"),
                "parameter_two": function("Math::Function::Int", Value::Null, Value::Null),
                "options": {"accent": true},
            },
        })]);
        apply(source, &mut model);
        let node = &model["fields"]["value"][0];
        assert_eq!(node["class"], json!("Math::Function::Overset"));
        assert_eq!(node["fields"]["parameter_one"], number("0"));
        assert_eq!(node["fields"]["parameter_two"], Operator::Int.symbol_node());
        assert_eq!(node["fields"]["options"], json!({"accent": true}));
    }

    #[test]
    fn an_authored_movablelimits_rides_the_base() {
        let source = r#"<math><munderover><mo movablelimits="false">&#x2211;</mo><mn>0</mn><mn>1</mn></munderover></math>"#;
        let mut model = formula(vec![function(
            "Math::Function::Sum",
            number("0"),
            number("1"),
        )]);
        apply(source, &mut model);
        let node = &model["fields"]["value"][0];
        assert_eq!(node["class"], json!("Math::Function::Underover"));
        assert_eq!(
            node["fields"]["parameter_one"],
            json!({
                "class": "Math::Formula::Styled",
                "fields": {
                    "hints": {"movablelimits": false},
                    "value": [Operator::Sum.symbol_node()],
                },
            })
        );
    }

    #[test]
    fn a_single_child_row_over_the_operator_is_the_base() {
        let source = r#"<math><munderover><mrow><mo>&#x222B;</mo></mrow><mn>0</mn><mn>1</mn></munderover></math>"#;
        let mut model = formula(vec![function(
            "Math::Function::Int",
            number("0"),
            number("1"),
        )]);
        apply(source, &mut model);
        assert_eq!(
            model["fields"]["value"][0]["class"],
            json!("Math::Function::Underover")
        );
    }

    #[test]
    fn an_identifier_operator_is_a_base_too() {
        // The conversion maps `<mi>∫</mi>` to the same Int node as `<mo>∫</mo>`.
        let source = r#"<math display="block"><munderover><mi>&#x222B;</mi><mn>0</mn><mn>1</mn></munderover></math>"#;
        let mut model = formula(vec![function(
            "Math::Function::Int",
            number("0"),
            number("1"),
        )]);
        apply(source, &mut model);
        assert_eq!(
            model["fields"]["value"][0]["class"],
            json!("Math::Function::Underover")
        );
    }

    #[test]
    fn annotation_content_is_not_scanned() {
        let source = r#"<math><semantics><munderover><mo>&#x222B;</mo><mn>0</mn><mn>1</mn></munderover><annotation><munderover><mo>&#x222B;</mo><mn>0</mn><mn>1</mn></munderover></annotation></semantics></math>"#;
        let mut model = formula(vec![function(
            "Math::Function::Int",
            number("0"),
            number("1"),
        )]);
        apply(source, &mut model);
        assert_eq!(
            model["fields"]["value"][0]["class"],
            json!("Math::Function::Underover")
        );
    }

    #[test]
    fn a_bare_integral_does_not_shift_the_alignment() {
        let source = r#"<math><mo>&#x222B;</mo><munderover><mo>&#x222B;</mo><mn>0</mn><mn>1</mn></munderover></math>"#;
        let bare = function("Math::Function::Int", Value::Null, Value::Null);
        let mut model = formula(vec![
            bare.clone(),
            function("Math::Function::Int", number("0"), number("1")),
        ]);
        apply(source, &mut model);
        assert_eq!(model["fields"]["value"][0], bare);
        assert_eq!(
            model["fields"]["value"][1]["class"],
            json!("Math::Function::Underover")
        );
    }

    #[test]
    fn script_wrappers_rewrite_their_sign() {
        let source = r#"<math><msub><mo>&#x222B;</mo><mn>0</mn></msub><msup><mo>&#x2211;</mo><mn>2</mn></msup></math>"#;
        let mut model = formula(vec![
            json!({"class": "Math::Function::Base", "fields": {
                "parameter_one": function("Math::Function::Int", Value::Null, Value::Null),
                "parameter_two": number("0"),
            }}),
            json!({"class": "Math::Function::Power", "fields": {
                "parameter_one": function("Math::Function::Sum", Value::Null, Value::Null),
                "parameter_two": number("2"),
            }}),
        ]);
        apply(source, &mut model);
        assert_eq!(
            model["fields"]["value"][0],
            json!({"class": "Math::Function::Base", "fields": {
                "parameter_one": Operator::Int.symbol_node(),
                "parameter_two": number("0"),
            }})
        );
        assert_eq!(
            model["fields"]["value"][1],
            json!({"class": "Math::Function::Power", "fields": {
                "parameter_one": Operator::Sum.symbol_node(),
                "parameter_two": number("2"),
            }})
        );
    }

    #[test]
    fn nested_operators_keep_document_order() {
        let source = r#"<math display="block"><munderover><mo>&#x222B;</mo><msubsup><mo>&#x222B;</mo><mi>a</mi><mi>b</mi></msubsup><mi>c</mi></munderover></math>"#;
        let inner = function("Math::Function::Int", symbol("a"), symbol("b"));
        let mut model = formula(vec![function("Math::Function::Int", inner, symbol("c"))]);
        apply(source, &mut model);
        let outer = &model["fields"]["value"][0];
        assert_eq!(outer["class"], json!("Math::Function::Underover"));
        let lower = &outer["fields"]["parameter_two"];
        assert_eq!(lower["class"], json!("Math::Function::PowerBase"));
        assert_eq!(
            lower["fields"]["parameter_one"],
            Operator::Int.symbol_node()
        );
        assert_eq!(lower["fields"]["parameter_two"], symbol("a"));
        assert_eq!(lower["fields"]["parameter_three"], symbol("b"));
        assert_eq!(outer["fields"]["parameter_three"], symbol("c"));
    }

    #[test]
    fn a_model_that_disagrees_with_the_source_is_left_untouched() {
        let source = r#"<math display="block"><munderover><mo>&#x222B;</mo><mn>0</mn><mn>1</mn></munderover></math>"#;
        // No collapsed node in the model: the count disagrees.
        let mut bare = formula(vec![function(
            "Math::Function::Int",
            Value::Null,
            Value::Null,
        )]);
        let original = bare.clone();
        apply(source, &mut bare);
        assert_eq!(bare, original);
        // A class disagreement leaves the model untouched too.
        let mut wrong = formula(vec![function(
            "Math::Function::Sum",
            number("0"),
            number("1"),
        )]);
        let original = wrong.clone();
        apply(source, &mut wrong);
        assert_eq!(wrong, original);
    }

    #[test]
    fn an_absorbed_body_stays_the_constructs_sibling() {
        // Plurimath's organize_row absorbs the next row value into a
        // collapsed ternary's parameter_three; the rewrite restores it as
        // the construct's following sibling, so the flat row's order and
        // spacing are unchanged.
        let source = r#"<math><mrow><munderover><mo>&#x222B;</mo><mn>0</mn><mn>1</mn></munderover><mo>=</mo><mi>x</mi></mrow></math>"#;
        let equal = json!({"class": "Math::Symbols::Equal", "fields": {"value": null}});
        let mut model = formula(vec![json!({
            "class": "Math::Function::Int",
            "fields": {
                "parameter_one": number("0"),
                "parameter_two": number("1"),
                "parameter_three": equal,
            },
        })]);
        apply(source, &mut model);
        let row = &model["fields"]["value"];
        assert_eq!(row[0]["class"], json!("Math::Function::Underover"));
        assert_eq!(row[1], equal);
        assert_eq!(row.as_array().unwrap().len(), 2);
        // A script form keeps the body as the sibling of its scripts too.
        let source = r#"<math><mrow><msubsup><mo>&#x2211;</mo><mn>0</mn><mn>1</mn></msubsup><mo>=</mo></mrow></math>"#;
        let mut model = formula(vec![json!({
            "class": "Math::Function::Sum",
            "fields": {
                "parameter_one": number("0"),
                "parameter_two": number("1"),
                "parameter_three": equal,
            },
        })]);
        apply(source, &mut model);
        let row = &model["fields"]["value"];
        assert_eq!(row[0]["class"], json!("Math::Function::PowerBase"));
        assert_eq!(row[1], equal);
        assert_eq!(row.as_array().unwrap().len(), 2);
    }

    #[test]
    fn an_absorbed_body_in_a_parameter_slot_becomes_a_row() {
        // When the collapsed node is not a direct element of a child list
        // (e.g. the numerator of a fraction), the construct and its body
        // become an explicit row in that slot.
        let source = r#"<math><mfrac><mrow><munderover><mo>&#x222B;</mo><mn>0</mn><mn>1</mn></munderover><mo>=</mo></mrow><mn>2</mn></mfrac></math>"#;
        let equal = json!({"class": "Math::Symbols::Equal", "fields": {"value": null}});
        let mut model = json!({
            "class": "Math::Formula",
            "fields": {"value": [{
                "class": "Math::Function::Frac",
                "fields": {
                    "parameter_one": {
                        "class": "Math::Function::Int",
                        "fields": {
                            "parameter_one": number("0"),
                            "parameter_two": number("1"),
                            "parameter_three": equal,
                        },
                    },
                    "parameter_two": number("2"),
                },
            }]},
        });
        apply(source, &mut model);
        let numerator = &model["fields"]["value"][0]["fields"]["parameter_one"];
        assert_eq!(numerator["class"], json!("Math::Formula"));
        assert_eq!(
            numerator["fields"]["value"][0]["class"],
            json!("Math::Function::Underover")
        );
        assert_eq!(numerator["fields"]["value"][1], equal);
    }

    #[test]
    fn a_newline_in_the_operator_token_is_not_a_collapsed_base() {
        // Plurimath keeps non-space whitespace as numeric entities, so a
        // token with a newline never resolves and the conversion leaves an
        // Underover with a Symbol base: the scanner must claim no hint, or
        // the count would disagree with the model.
        let source =
            "<math><munderover><mo>&#x2211;\n</mo><mn>0</mn><mn>1</mn></munderover></math>";
        let mut model = formula(vec![json!({
            "class": "Math::Function::Underover",
            "fields": {
                "parameter_one": {
                    "class": "Math::Symbols::Symbol",
                    "fields": {"value": "&#xa;  &#x2211;&#xa;  "},
                },
                "parameter_two": number("0"),
                "parameter_three": number("1"),
            },
        })]);
        let original = model.clone();
        apply(source, &mut model);
        assert_eq!(model, original);
    }

    #[test]
    fn a_nested_operator_in_the_absorbed_body_is_rewritten_too() {
        let source = r#"<math><mrow><munderover><mo>&#x222B;</mo><mn>0</mn><mn>1</mn></munderover><munderover><mo>&#x2211;</mo><mi>a</mi><mi>b</mi></munderover></mrow></math>"#;
        let mut model = formula(vec![json!({
            "class": "Math::Function::Int",
            "fields": {
                "parameter_one": number("0"),
                "parameter_two": number("1"),
                "parameter_three": function("Math::Function::Sum", symbol("a"), symbol("b")),
            },
        })]);
        apply(source, &mut model);
        let row = &model["fields"]["value"];
        assert_eq!(row[0]["class"], json!("Math::Function::Underover"));
        let body = &row[1];
        assert_eq!(body["class"], json!("Math::Function::Underover"));
        assert_eq!(body["fields"]["parameter_one"], Operator::Sum.symbol_node());
        assert_eq!(body["fields"]["parameter_two"], symbol("a"));
        assert_eq!(body["fields"]["parameter_three"], symbol("b"));
    }
}
