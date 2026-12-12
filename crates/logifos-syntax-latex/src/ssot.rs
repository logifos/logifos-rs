//! The LaTeX front door rides the ecosystem's SSOT: the `latexmath`
//! crate interprets the sealed parg artifact (`artifacts/latex.json`,
//! checksum-sealed against the Ruby grammar) and this module adapts its
//! bound model into this crate's token tree. The transformer, the
//! writer and the round-trip law stand unchanged behind the boundary;
//! refusals the SSOT produces carry its byte offset.

use crate::error::{ParseError, ParseErrorKind};
use crate::model::Token;
use serde_json::Value;
use std::sync::OnceLock;

/// The sealed artifact builds once; the parser is reusable.
fn parser() -> Result<&'static latexmath::Parser, ParseError> {
    static PARSER: OnceLock<Result<latexmath::Parser, String>> = OnceLock::new();
    PARSER
        .get_or_init(|| latexmath::Parser::new().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|message| ParseError::new(ParseErrorKind::ResourceLimit, 0, message.clone()))
}

/// The opt-in SSOT front door: `latexmath` interprets the sealed parg
/// artifact and this module adapts its bound model into the token tree.
/// Gated by the `ssot` feature while the adapter matures to parity with
/// the native scanner (logifos-rs#184).
pub fn parse(source: &str) -> Result<Vec<Token>, ParseError> {
    parse_with_limits(source, crate::parser::ParseLimits::default())
}

/// Parses within caller-selected ceilings.
pub fn parse_with_limits(
    source: &str,
    limits: crate::parser::ParseLimits,
) -> Result<Vec<Token>, ParseError> {
    let parsed = parser()?.parse(source).map_err(|error| {
        let offset = error.byte_offset().unwrap_or(0);
        ParseError::new(ParseErrorKind::MalformedLatex, offset, error.to_string())
    })?;
    let model = parsed
        .bound
        .get("model")
        .ok_or_else(|| fail(0, "the SSOT bound no model"))?;
    let mut tokens = Vec::new();
    model_node(model, &mut tokens, 0)?;
    if tokens.len() > limits.tokens {
        return Err(fail(0, "the parse exceeds its token budget"));
    }
    if token_depth(&tokens) > limits.depth {
        return Err(fail(0, "the parse exceeds its depth budget"));
    }
    Ok(tokens)
}

fn fail(offset: usize, message: impl Into<String>) -> ParseError {
    ParseError::new(ParseErrorKind::MalformedLatex, offset, message)
}

fn token_depth(tokens: &[Token]) -> usize {
    fn level(tokens: &[Token], depth: usize) -> usize {
        let mut deepest = depth;
        for token in tokens {
            deepest = deepest.max(match token {
                Token::Group(inner) => level(inner, depth + 1),
                Token::Command { args, .. } => args
                    .iter()
                    .map(|arg| level(arg, depth + 1))
                    .max()
                    .unwrap_or(depth),
                Token::Scripted { nucleus, sub, sup } => {
                    let mut deepest = level(std::slice::from_ref(nucleus), depth + 1);
                    for part in [sub, sup].into_iter().flatten() {
                        deepest = deepest.max(level(std::slice::from_ref(part), depth + 1));
                    }
                    deepest
                }
                Token::Environment { rows, .. } => rows
                    .iter()
                    .flat_map(|row| row.iter())
                    .map(|cell| level(cell, depth + 1))
                    .max()
                    .unwrap_or(depth),
                Token::Atom(_) => depth,
            });
        }
        deepest
    }
    level(tokens, 0)
}

/// One model node: exactly one content key names the construct.
fn model_node(value: &Value, out: &mut Vec<Token>, depth: usize) -> Result<(), ParseError> {
    if depth > 96 {
        return Err(fail(0, "the SSOT model nests too deep"));
    }
    if let Value::String(text) = value {
        out.push(Token::Atom(text.clone()));
        return Ok(());
    }
    if !value.is_object() {
        return Err(fail(0, "a model node must be an object"));
    }
    let Value::Object(map) = value else {
        unreachable!("the string case returned above")
    };
    // A chain node carries `sequence`/`expression` keys side by side;
    // flatten the whole chain in source order.
    if map.contains_key("sequence") || map.contains_key("expression") {
        let mut parts = Vec::new();
        collect_chain(value, &mut parts, depth + 1)?;
        return emit_sequence(&parts, out, depth + 1);
    }
    // Flat multi-key nodes: the text commands and the font commands
    // carry their name beside their argument.
    if let Some(name) = map.get("text").and_then(Value::as_str) {
        text_node_named(name, value, out);
        return Ok(());
    }
    if let Some(name) = map.get("fonts").and_then(Value::as_str) {
        let mut body = Vec::new();
        if let Some(inner) = value.get("intermediate_exp") {
            model_node(inner, &mut body, depth + 1)?;
        } else if let Some(inner) = value.get("first_value") {
            model_node(inner, &mut body, depth + 1)?;
        }
        out.push(Token::Command {
            name: name.to_owned(),
            args: vec![body],
        });
        return Ok(());
    }
    let skip = ["line", "column", "offset", "length"];
    let mut content = map.iter().filter(|(key, _)| !skip.contains(&key.as_str()));
    let Some((key, node)) = content.next() else {
        return Err(fail(0, "an empty model node"));
    };
    if content.next().is_some() {
        return Err(fail(0, "a model node carries more than one construct"));
    }
    match key.as_str() {
        "binary" | "binary_functions" => binary_node(node, out, depth + 1),
        "ternary_class" | "ternary_functions" => ternary_node(node, out, depth + 1),
        "unary_functions" | "unary" => unary_node(node, out, depth + 1),
        "intermediate_exp" => model_node(node, out, depth + 1),
        "fonts" => {
            // The font commands (`\mathop`, `\mathbb`): the name is the
            // node's own key, the argument rides intermediate_exp.
            let name = key.clone();
            let mut body = Vec::new();
            if let Some(inner) = node.get("intermediate_exp") {
                model_node(inner, &mut body, depth + 1)?;
            } else if let Some(inner) = node.get("first_value") {
                model_node(inner, &mut body, depth + 1)?;
            }
            out.push(Token::Command {
                name,
                args: vec![body],
            });
            Ok(())
        }
        "unicode_symbols" => {
            // Primes and friends ride HTML entity spellings.
            let spelling = string_field(node, "spelling")
                .ok_or_else(|| fail(0, "a unicode symbol without its spelling"))?;
            let decoded = decode_entity(spelling).unwrap_or_else(|| spelling.to_owned());
            out.push(Token::Atom(decoded));
            Ok(())
        }
        "symbol" => {
            // A raw-text symbol (a color name, a text argument).
            let text = node
                .get("text_list")
                .and_then(Value::as_str)
                .or_else(|| string_field(node, "spelling"))
                .ok_or_else(|| fail(0, "a symbol without its text"))?;
            out.push(Token::Atom(text.to_owned()));
            Ok(())
        }
        "power" | "base" | "power_base" => scripted_node(key, node, out, depth + 1),
        "over" | "under" => over_under_node(key, node, out, depth + 1),
        "left_right" => left_right_node(node, out, depth + 1),
        "environment" => environment_node(node, out, depth + 1),
        "text" => text_node(node, out, depth + 1),
        "symbols" => {
            let spelling = string_field(node, "spelling")
                .ok_or_else(|| fail(0, "a symbol without its spelling"))?;
            // The SSOT records the source word; the crate's table gives
            // the math spelling the transformer classifies.
            let resolved = crate::symbols::symbol_spelling(spelling)
                .map(str::to_owned)
                .unwrap_or_else(|| spelling.to_owned());
            out.push(Token::Atom(resolved));
            Ok(())
        }
        "number" | "operant" | "literal" => {
            let text = match node {
                Value::String(text) => text.clone(),
                _ => {
                    let field = if key == "literal" { "value" } else { key };
                    string_field(node, field)
                        .or_else(|| string_field(node, "value"))
                        .ok_or_else(|| fail(0, "a literal without its value"))?
                        .to_owned()
                }
            };
            out.push(Token::Atom(text));
            Ok(())
        }
        "lparen" | "rparen" => {
            let text = string_field(node, "literal")
                .ok_or_else(|| fail(0, "a bracket without its character"))?
                .to_owned();
            out.push(Token::Atom(text));
            Ok(())
        }
        "underover" | "limits" | "row_break" | "cr" | "newline" => {
            // A marker the SSOT binds no argument to: ride as an
            // argument-less command the sequence emitter attaches.
            let text = node
                .as_str()
                .or_else(|| string_field(node, "value"))
                .ok_or_else(|| fail(0, "a marker without its name"))?
                .to_owned();
            out.push(Token::Command {
                name: text,
                args: Vec::new(),
            });
            Ok(())
        }
        "braced" => {
            // A source brace group the chain walker preserved.
            let Value::Array(items) = node else {
                return Err(fail(0, "a braced group must be an array"));
            };
            let mut body = Vec::new();
            emit_sequence(items, &mut body, depth + 1)?;
            out.push(Token::Group(body));
            Ok(())
        }
        "items" => {
            let Value::Array(items) = node else {
                return Err(fail(0, "items must be an array"));
            };
            for item in items {
                model_node(item, out, depth + 1)?;
            }
            Ok(())
        }
        other => Err(fail(
            0,
            format!("the SSOT model carries an unhandled node {other:?}"),
        )),
    }
}

/// `sequence`/`expression` lean right; gather every node in source order.
fn collect_chain(value: &Value, parts: &mut Vec<Value>, depth: usize) -> Result<(), ParseError> {
    if depth > 96 {
        return Err(fail(0, "the SSOT chain nests too deep"));
    }
    let Value::Object(map) = value else {
        parts.push(value.clone());
        return Ok(());
    };
    let sequence = map.get("sequence").cloned();
    let expression = map.get("expression").cloned();
    match (sequence, expression) {
        // A chain link: the node rides "sequence", the rest "expression".
        (Some(node), Some(rest)) => {
            collect_chain(&node, parts, depth + 1)?;
            collect_chain(&rest, parts, depth + 1)
        }
        // A lone node.
        (Some(node), None) => collect_chain(&node, parts, depth + 1),
        // A braced group: keep the boundary.
        (None, Some(inner)) => {
            let mut group = Vec::new();
            collect_chain(&inner, &mut group, depth + 1)?;
            parts.push(serde_json::json!({ "braced": group }));
            Ok(())
        }
        (None, None) => {
            parts.push(value.clone());
            Ok(())
        }
    }
}

/// Emit a flattened run, attaching argument-less markers to the node
/// that follows (the SSOT's overbrace/underbrace/limits family).
fn emit_sequence(parts: &[Value], out: &mut Vec<Token>, depth: usize) -> Result<(), ParseError> {
    let mut index = 0;
    while index < parts.len() {
        let part = &parts[index];
        let marker = marker_name(part);
        if let Some(name) = marker {
            // The marker takes the next sibling as its one argument.
            if let Some(next) = parts.get(index + 1) {
                let mut body = Vec::new();
                model_node(next, &mut body, depth + 1)?;
                index += 1;
                out.push(Token::Command {
                    name,
                    args: vec![body],
                });
            } else {
                out.push(Token::Command {
                    name,
                    args: Vec::new(),
                });
            }
        } else {
            model_node(part, out, depth + 1)?;
        }
        index += 1;
    }
    Ok(())
}

fn marker_name(value: &Value) -> Option<String> {
    let Value::Object(map) = value else {
        return None;
    };
    let key = map.keys().next()?;
    if matches!(key.as_str(), "underover" | "limits" | "newline") {
        return map
            .get(key)?
            .as_str()
            .map(str::to_owned)
            .or(Some(key.clone()));
    }
    // A symbol the crate's table does not resolve is a command awaiting
    // its argument (`\underline{x}` rides as a bare word plus a sibling).
    if key == "symbols" {
        let spelling = map.get(key)?.get("spelling")?.as_str()?;
        // Single characters are atoms; only an unresolved word is a
        // command awaiting its argument.
        if spelling.chars().count() > 1 && crate::symbols::symbol_spelling(spelling).is_none() {
            return Some(spelling.to_owned());
        }
    }
    None
}

fn string_field<'a>(value: &'a Value, field: &str) -> Option<&'a str> {
    value.get(field)?.as_str()
}

/// `\frac`-family and the root form: a command with one or two groups.
fn binary_node(node: &Value, out: &mut Vec<Token>, depth: usize) -> Result<(), ParseError> {
    let (name, first, second, third) = match node {
        Value::Object(map) => {
            let mut inner = map.iter();
            let Some((head_key, head)) = inner.next() else {
                return Err(fail(0, "an empty binary node"));
            };
            let first = map.get("first_value");
            let second = map.get("second_value");
            let third = map.get("third_value");
            if head_key == "binary" {
                // The command rides a nested literal.
                let literal = string_field(head, "value")
                    .or_else(|| string_field(head, "literal"))
                    .ok_or_else(|| fail(0, "a binary without its command"))?;
                (literal.to_owned(), first, second, third)
            } else {
                // The root form names itself "root"; the scanner's
                // convention spells the construct `sqrt`.
                let name = if head_key == "root" {
                    "sqrt"
                } else {
                    head_key.as_str()
                };
                (name.to_owned(), first, second, third)
            }
        }
        _ => return Err(fail(0, "a binary node must be an object")),
    };
    let mut args = Vec::new();
    if first.is_none() && second.is_none() {
        if let Some(inner) = node.get("intermediate_exp") {
            let mut body = Vec::new();
            model_node(inner, &mut body, depth + 1)?;
            args.push(body);
            out.push(Token::Command { name, args });
            return Ok(());
        }
        // A bare command in a sequence (`\lim`): the transformer's
        // function-name and symbol arms resolve it.
        out.push(Token::Command { name, args });
        return Ok(());
    }
    match (first, second, third) {
        (Some(first), Some(second), third) => {
            let mut head = Vec::new();
            if let Some(inner) = first
                .get("expression")
                .filter(|_| first.get("lparen").is_some())
            {
                model_node(inner, &mut head, depth + 1)?;
            } else {
                model_node(first, &mut head, depth + 1)?;
            }
            args.push(head);
            let mut tail = Vec::new();
            model_node(second, &mut tail, depth + 1)?;
            args.push(tail);
            if let Some(extra) = third {
                let mut tail = Vec::new();
                model_node(extra, &mut tail, depth + 1)?;
                args.push(tail);
            }
        }
        (Some(only), None, None) => {
            let mut head = Vec::new();
            model_node(only, &mut head, depth + 1)?;
            args.push(head);
        }
        _ => return Err(fail(0, "a binary without its argument shape")),
    }
    out.push(Token::Command { name, args });
    Ok(())
}

/// The big-operator form: `\sum_{i=1}^{n} x` carries the operator, its
/// two scripts and the trailing operand.
fn ternary_node(node: &Value, out: &mut Vec<Token>, depth: usize) -> Result<(), ParseError> {
    let name = node
        .get("ternary_functions")
        .and_then(Value::as_str)
        .or_else(|| {
            node.get("binary")
                .and_then(|b| b.get("literal"))
                .and_then(Value::as_str)
        })
        .ok_or_else(|| fail(0, "a ternary without its operator"))?;
    let resolved = crate::symbols::symbol_spelling(name)
        .map(str::to_owned)
        .unwrap_or_else(|| name.to_owned());
    let nucleus = Box::new(Token::Atom(resolved));
    let mut sub = None;
    let mut sup = None;
    if let Some(subscript) = node.get("subscript") {
        let mut tokens = Vec::new();
        model_node(subscript, &mut tokens, depth + 1)?;
        sub = Some(Box::new(collapse(tokens)));
    }
    if let Some(supscript) = node.get("supscript") {
        let mut tokens = Vec::new();
        model_node(supscript, &mut tokens, depth + 1)?;
        sup = Some(Box::new(collapse(tokens)));
    }
    if sub.is_some() || sup.is_some() {
        out.push(Token::Scripted { nucleus, sub, sup });
    } else {
        out.push(*nucleus);
    }
    if let Some(third) = node.get("third_value") {
        model_node(third, out, depth + 1)?;
    }
    Ok(())
}

/// The `\left(a\right)^2` wrapper: the nucleus rides one object-valued
/// key, the script a sibling value.
fn over_under_node(
    key: &str,
    node: &Value,
    out: &mut Vec<Token>,
    depth: usize,
) -> Result<(), ParseError> {
    let Value::Object(map) = node else {
        return Err(fail(0, "an over/under node must be an object"));
    };
    let mut nucleus_value = None;
    let mut script_value = None;
    for (name, value) in map {
        if value.is_object() && nucleus_value.is_none() {
            nucleus_value = Some((name.clone(), value.clone()));
        } else if script_value.is_none() {
            script_value = Some((name.clone(), value.clone()));
        }
    }
    let (nucleus_key, nucleus) =
        nucleus_value.ok_or_else(|| fail(0, "an over/under without its nucleus"))?;
    let mut head = Vec::new();
    model_node(
        &serde_json::json!({ nucleus_key: nucleus }),
        &mut head,
        depth + 1,
    )?;
    let nucleus = Box::new(collapse(head));
    let mut script = None;
    if let Some((script_key, value)) = script_value {
        let mut tokens = Vec::new();
        model_node(
            &serde_json::json!({ script_key: value }),
            &mut tokens,
            depth + 1,
        )?;
        script = Some(Box::new(collapse(tokens)));
    }
    match (script, key == "over") {
        (None, _) => out.push(*nucleus),
        (Some(script), true) => out.push(Token::Scripted {
            nucleus,
            sub: None,
            sup: Some(script),
        }),
        (Some(script), false) => out.push(Token::Scripted {
            nucleus,
            sub: Some(script),
            sup: None,
        }),
    }
    Ok(())
}

/// The accent and wrapper family: `\bar`, `\hat`, `\cancel` — one
/// command with one argument.
fn unary_node(node: &Value, out: &mut Vec<Token>, depth: usize) -> Result<(), ParseError> {
    let name = node
        .get("unary")
        .and_then(Value::as_str)
        .ok_or_else(|| fail(0, "a unary without its command"))?
        .to_owned();
    let mut body = Vec::new();
    if let Some(first) = node.get("first_value") {
        model_node(first, &mut body, depth + 1)?;
    } else if let Some(inner) = node.get("intermediate_exp") {
        model_node(inner, &mut body, depth + 1)?;
    }
    out.push(Token::Command {
        name,
        args: vec![body],
    });
    Ok(())
}

/// `&#x27;`-style entity spellings decode to their characters.
fn decode_entity(spelling: &str) -> Option<String> {
    let hex = spelling.strip_prefix("&#x")?.strip_suffix(';')?;
    let code = u32::from_str_radix(hex, 16).ok()?;
    char::from_u32(code).map(|c| c.to_string())
}

/// Scripted nuclei: `power` carries a superscript, `base` a subscript,
/// `power_base` both.
fn scripted_node(
    key: &str,
    node: &Value,
    out: &mut Vec<Token>,
    depth: usize,
) -> Result<(), ParseError> {
    let Value::Object(map) = node else {
        return Err(fail(0, "a scripted node must be an object"));
    };
    let mut nucleus = None;
    for (name, value) in map {
        if name == "subscript" || name == "supscript" {
            continue;
        }
        if nucleus.is_none() {
            nucleus = Some(serde_json::json!({ name: value.clone() }));
        }
    }
    let nucleus = &nucleus.ok_or_else(|| fail(0, "a script without its nucleus"))?;
    let mut nucleus_tokens = Vec::new();
    model_node(nucleus, &mut nucleus_tokens, depth + 1)?;
    let nucleus = Box::new(collapse(nucleus_tokens));
    let mut sub = None;
    let mut sup = None;
    if let Some(subscript) = map.get("subscript") {
        let mut tokens = Vec::new();
        model_node(subscript, &mut tokens, depth + 1)?;
        sub = Some(Box::new(collapse(tokens)));
    }
    if let Some(supscript) = map.get("supscript") {
        let mut tokens = Vec::new();
        model_node(supscript, &mut tokens, depth + 1)?;
        sup = Some(Box::new(collapse(tokens)));
    }
    let _ = key;
    if sub.is_none() && sup.is_none() {
        out.push(*nucleus);
        return Ok(());
    }
    out.push(Token::Scripted { nucleus, sub, sup });
    Ok(())
}

fn collapse(tokens: Vec<Token>) -> Token {
    if tokens.len() == 1 {
        tokens.into_iter().next().unwrap()
    } else {
        Token::Group(tokens)
    }
}

/// `\left`/`\right` pairs: the delimiters ride as their commands.
fn left_right_node(node: &Value, out: &mut Vec<Token>, depth: usize) -> Result<(), ParseError> {
    let _ = (string_field(node, "left"), string_field(node, "right"));
    let open = node
        .get("left_paren")
        .and_then(|p| p.get("literal"))
        .and_then(Value::as_str)
        .unwrap_or(".");
    let close = node
        .get("right_paren")
        .and_then(|p| p.get("literal"))
        .and_then(Value::as_str)
        .unwrap_or(".");
    let command = vec![Token::Atom(open.to_owned())];
    out.push(Token::Command {
        name: "left".to_owned(),
        args: vec![command],
    });
    if let Some(body) = node.get("expression") {
        let mut body_tokens = Vec::new();
        model_node(body, &mut body_tokens, depth + 1)?;
        out.extend(body_tokens);
    }
    let tail = vec![Token::Atom(close.to_owned())];
    out.push(Token::Command {
        name: "right".to_owned(),
        args: vec![tail],
    });
    Ok(())
}

/// Environments: the name, the optional column spec from `args`, and the
/// table split on `&` cells and `\\` rows.
fn environment_node(node: &Value, out: &mut Vec<Token>, depth: usize) -> Result<(), ParseError> {
    let name = string_field(node, "environment")
        .map(str::to_owned)
        .or_else(|| {
            node.get("environment")
                .and_then(|e| e.get("literal"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .or_else(|| {
            node.get("environment")
                .and_then(|e| e.as_object())
                .and_then(|m| m.get("binary"))
                .and_then(|b| b.get("value"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .ok_or_else(|| fail(0, "an environment without its name"))?;
    let mut spec = None;
    if let Some(args) = node.get("args") {
        let mut letters = Vec::new();
        model_node(args, &mut letters, depth + 1)?;
        let mut text = String::new();
        for token in letters {
            if let Token::Atom(atom) = token {
                text.push_str(&atom);
            }
        }
        if !text.is_empty() {
            spec = Some(text);
        }
    }
    let mut rows: Vec<Vec<Vec<Token>>> = vec![vec![Vec::new()]];
    if let Some(table) = node.get("table_data") {
        let mut flat = Vec::new();
        model_node(table, &mut flat, depth + 1)?;
        for token in flat {
            let boundary = match &token {
                Token::Atom(atom) if atom == "&" => Some(false),
                Token::Command { name, args } if name == "\\\\" && args.is_empty() => Some(true),
                _ => None,
            };
            match boundary {
                Some(true) => rows.push(vec![Vec::new()]),
                Some(false) => rows.last_mut().unwrap().push(Vec::new()),
                None => rows.last_mut().unwrap().last_mut().unwrap().push(token),
            }
        }
    }
    if rows.len() == 1 && rows[0].len() == 1 && rows[0][0].is_empty() {
        rows = vec![Vec::new()];
    }
    let _ = depth;
    out.push(Token::Environment {
        name,
        options: Vec::new(),
        spec,
        rows: std::mem::take(&mut rows),
    });
    Ok(())
}

/// `\text`-family: the raw text argument the transformer carries verbatim.
fn text_node(node: &Value, out: &mut Vec<Token>, depth: usize) -> Result<(), ParseError> {
    let _ = depth;
    let name = string_field(node, "text").unwrap_or("text").to_owned();
    text_node_named(&name, node, out);
    Ok(())
}

fn text_node_named(name: &str, node: &Value, out: &mut Vec<Token>) {
    let mut body = Vec::new();
    if let Some(first) = node.get("first_value") {
        if let Some(list) = first.get("text_list") {
            if let Some(text) = list.as_str() {
                body.push(Token::Atom(text.to_owned()));
            } else if let Some(items) = list.as_array() {
                for item in items {
                    if let Some(text) = item.as_str() {
                        body.push(Token::Atom(text.to_owned()));
                    }
                }
            }
        }
    }
    if body.is_empty() {
        body.push(Token::Atom(String::new()));
    }
    out.push(Token::Command {
        name: name.to_owned(),
        args: vec![body],
    });
}
