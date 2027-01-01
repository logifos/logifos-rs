//! MathJax's `mtable` attributes for the `mathjax` profile (rs#358).
//!
//! Plurimath's MathML conversion carries only `frame`, `rowlines` and
//! `columnlines` from an `<mtable>` element and never reads the rest of
//! MathJax's table vocabulary, nor inherits it from `<math>`/`<mstyle>`
//! ancestors. This pass walks the MathML source and the wire model in
//! document order and writes each table's effective attributes into its
//! `options` map (the keys the wire decode already reads), the per-row and
//! per-cell alignments into the cells' option maps, and removes the
//! separator cells the conversion inserts for `solid` columnlines now that
//! the layout draws the rules itself.
//!
//! Only attribute spellings the wire decode accepts are written: an
//! attribute the model cannot represent is left untouched rather than
//! refusing the document.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

/// The attributes of MathJax's `mtable` defaults that inherit from an
/// ancestor (`<math>` or `<mstyle>`) that sets them explicitly.
const INHERITED: [&str; 17] = [
    "align",
    "rowalign",
    "columnalign",
    "columnwidth",
    "width",
    "rowspacing",
    "columnspacing",
    "rowlines",
    "columnlines",
    "frame",
    "framespacing",
    "equalrows",
    "equalcolumns",
    "side",
    "minlabelspacing",
    "indentalign",
    "indentshift",
];

/// What an open element contributes to the walk.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Other,
    Table { hint: usize },
    Row { hint: usize, row: usize },
    Cell,
    Ignored,
}

struct OpenFrame {
    name: String,
    kind: Kind,
    restore: Vec<(String, Option<String>)>,
}

#[derive(Default, Clone)]
struct CellHint {
    columnalign: Option<String>,
    rowalign: Option<String>,
}

#[derive(Default)]
struct RowHint {
    labeled: bool,
    rowalign: Option<String>,
    columnalign: Option<String>,
    cells: Vec<CellHint>,
}

struct TableHint {
    /// The effective attributes: the inherited map overlaid with the
    /// table element's own explicit attributes.
    attributes: BTreeMap<String, String>,
    /// `displaystyle` is not inherited: only the table's own attribute
    /// gives its cells display style in MathJax.
    displaystyle: Option<String>,
    /// The table element's own `columnlines`, the spelling the conversion
    /// saw when it inserted separator cells.
    own_columnlines: Option<String>,
    rows: Vec<RowHint>,
}

/// Applies the source's table attributes to the model. Returns early when
/// the source and the model disagree on how many tables they carry (the
/// conversion reshaped the document) or when the source has no tables.
pub(crate) fn apply(source: &str, model: &mut Value) {
    let hints = scan_tables(source);
    if hints.is_empty() {
        return;
    }
    let mut count = 0usize;
    count_tables(model, &mut count);
    if count != hints.len() {
        return;
    }
    let mut index = 0usize;
    apply_tables(model, &hints, &mut index);
}

fn count_tables(value: &Value, count: &mut usize) {
    match value {
        Value::Array(items) => {
            for item in items {
                count_tables(item, count);
            }
        }
        Value::Object(map) => {
            if map.get("class").and_then(Value::as_str) == Some("Math::Function::Table") {
                *count += 1;
            }
            for child in map.values() {
                if child.is_object() || child.is_array() {
                    count_tables(child, count);
                }
            }
        }
        _ => {}
    }
}

fn apply_tables(value: &mut Value, hints: &[TableHint], index: &mut usize) {
    match value {
        Value::Array(items) => {
            for item in items {
                apply_tables(item, hints, index);
            }
        }
        Value::Object(map) => {
            let is_table =
                map.get("class").and_then(Value::as_str) == Some("Math::Function::Table");
            if is_table {
                let at = *index;
                *index += 1;
                if let Some(hint) = hints.get(at) {
                    apply_table(map, hint);
                }
            }
            for child in map.values_mut() {
                if child.is_object() || child.is_array() {
                    apply_tables(child, hints, index);
                }
            }
        }
        _ => {}
    }
}

fn apply_table(map: &mut Map<String, Value>, hint: &TableHint) {
    let Some(fields) = map.get_mut("fields").and_then(Value::as_object_mut) else {
        return;
    };
    // The separator repair first: removing the inserted cells restores the
    // source's own cell count, which the cell-alignment pass relies on.
    let rows_intact = repair_separators(fields, hint);
    let effective = &hint.attributes;
    let normalized: Vec<(&str, Value)> = [
        ("rowlines", normalize_lines(effective.get("rowlines"))),
        ("columnlines", normalize_lines(effective.get("columnlines"))),
        ("frame", normalize_frame(effective.get("frame"))),
        (
            "columnalign",
            normalize_words(effective.get("columnalign"), |word| {
                matches!(word, "left" | "center" | "right")
            }),
        ),
        (
            "rowalign",
            normalize_words(effective.get("rowalign"), |word| {
                matches!(word, "top" | "center" | "bottom" | "baseline")
            }),
        ),
        ("rowspacing", normalize_lengths(effective.get("rowspacing"))),
        (
            "columnspacing",
            normalize_lengths(effective.get("columnspacing")),
        ),
        ("width", normalize_length(effective.get("width"))),
        ("side", normalize_side(effective.get("side"))),
        (
            "columnwidth",
            normalize_words(effective.get("columnwidth"), column_width),
        ),
        ("equalrows", normalize_bool(effective.get("equalrows"))),
        (
            "equalcolumns",
            normalize_bool(effective.get("equalcolumns")),
        ),
        ("align", normalize_align(effective.get("align"))),
        (
            "framespacing",
            normalize_lengths(effective.get("framespacing")),
        ),
        (
            "minlabelspacing",
            normalize_length(effective.get("minlabelspacing")),
        ),
        (
            "indentalign",
            normalize_words(effective.get("indentalign"), |word| {
                matches!(word, "auto" | "left" | "center" | "right" | "id")
            }),
        ),
        (
            "indentshift",
            normalize_length(effective.get("indentshift")),
        ),
        ("displaystyle", normalize_bool(hint.displaystyle.as_ref())),
    ]
    .into_iter()
    .filter_map(|(key, value)| value.map(|value| (key, value)))
    .collect();
    if !normalized.is_empty() {
        let options = fields
            .entry("options".to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(options) = options.as_object_mut() {
            for (key, value) in normalized {
                options.insert(key.to_owned(), value);
            }
        }
    }
    if rows_intact {
        inject_cell_alignment(fields, hint, effective);
    }
}

fn column_width(word: &str) -> bool {
    matches!(word, "auto" | "fit") || logifos_model::Length::parse(word).is_some()
}

fn normalize_lines(value: Option<&String>) -> Option<Value> {
    let words: Vec<&str> = value?.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    if words
        .iter()
        .all(|word| matches!(*word, "none" | "solid" | "dashed"))
    {
        Some(Value::String(words.join(" ")))
    } else {
        None
    }
}

fn normalize_frame(value: Option<&String>) -> Option<Value> {
    match value?.trim() {
        "none" | "solid" | "dashed" => Some(Value::String(value?.trim().to_owned())),
        _ => None,
    }
}

fn normalize_words(value: Option<&String>, valid: impl Fn(&str) -> bool) -> Option<Value> {
    let words: Vec<&str> = value?.split_whitespace().collect();
    if words.is_empty() || !words.iter().all(|word| valid(word)) {
        return None;
    }
    Some(Value::String(words.join(" ")))
}

fn normalize_lengths(value: Option<&String>) -> Option<Value> {
    let words: Vec<&str> = value?.split_whitespace().collect();
    if words.is_empty()
        || !words
            .iter()
            .all(|word| logifos_model::Length::parse(word).is_some())
    {
        return None;
    }
    Some(Value::String(words.join(" ")))
}

fn normalize_length(value: Option<&String>) -> Option<Value> {
    let word = value?.trim();
    if word == "auto" {
        return None;
    }
    logifos_model::Length::parse(word).map(|_| Value::String(word.to_owned()))
}

fn normalize_side(value: Option<&String>) -> Option<Value> {
    match value?.trim() {
        "left" | "right" => Some(Value::String(value?.trim().to_owned())),
        _ => None,
    }
}

fn normalize_bool(value: Option<&String>) -> Option<Value> {
    match value?.trim() {
        value @ ("true" | "false") => Some(Value::String(value.to_owned())),
        _ => None,
    }
}

fn normalize_align(value: Option<&String>) -> Option<Value> {
    let text = value?.trim();
    logifos_model::TableAlign::parse(text).map(|_| Value::String(text.to_owned()))
}

/// The separator cells the conversion inserts for `solid` columnlines: one
/// per `solid` word, at the position after the column the word names. Its
/// insertion runs over each row's cells, padding short rows with empty
/// cells; returns the inserted positions and the row length it leaves.
fn separator_positions(parts: &[&str], cells: usize) -> (Vec<usize>, usize) {
    let mut len = cells;
    let mut positions = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        if *part == "solid" {
            if len < index + 1 {
                len = index + 1;
            }
            positions.push(index + 1);
            len += 1;
        }
    }
    (positions, len)
}

fn is_separator(cell: &Value) -> bool {
    let Some(fields) = cell
        .as_object()
        .filter(|object| object.get("class").and_then(Value::as_str) == Some("Math::Function::Td"))
        .and_then(|object| object.get("fields"))
        .and_then(Value::as_object)
    else {
        return false;
    };
    if fields
        .get("parameter_two")
        .is_some_and(|value| !value.is_null())
    {
        return false;
    }
    let Some(children) = fields.get("parameter_one").and_then(Value::as_array) else {
        return false;
    };
    children.len() == 1
        && children[0]
            .as_object()
            .and_then(|object| object.get("class"))
            .and_then(Value::as_str)
            == Some("Math::Symbols::Paren::Vert")
}

/// Removes the conversion's columnline separator cells when every row
/// carries exactly the shape the conversion builds. Returns whether the
/// rows now match the source's own cells one to one.
fn repair_separators(fields: &mut Map<String, Value>, hint: &TableHint) -> bool {
    let parts: Vec<&str> = hint
        .own_columnlines
        .as_deref()
        .map(|text| text.split_whitespace().collect())
        .unwrap_or_default();
    let inserts = !parts.is_empty() && !parts.iter().all(|part| part.contains("none"));
    let Some(rows) = fields.get_mut("value").and_then(Value::as_array_mut) else {
        return false;
    };
    if rows.len() != hint.rows.len() {
        return false;
    }
    if inserts {
        let mut positions = Vec::with_capacity(hint.rows.len());
        let mut padded = false;
        let mut expected = Vec::with_capacity(hint.rows.len());
        for row_hint in &hint.rows {
            let source_cells = row_hint.cells.len();
            let (at, final_len) = separator_positions(&parts, source_cells);
            if final_len != source_cells + at.len() {
                padded = true;
            }
            // A labelled row's label is its first cell in the source and is
            // split out of the row by the decode, so the separator
            // positions (always at least 1) shift left by one.
            let shift = usize::from(row_hint.labeled);
            positions.push(
                at.into_iter()
                    .map(|position| position.saturating_sub(shift))
                    .collect::<Vec<_>>(),
            );
            expected.push(final_len - shift);
        }
        let mut verified = !padded;
        if verified {
            for (row, (at, final_len)) in rows.iter().zip(positions.iter().zip(&expected)) {
                let Some(cells) = row
                    .as_object()
                    .and_then(|row| row.get("fields"))
                    .and_then(Value::as_object)
                    .and_then(|fields| fields.get("parameter_one"))
                    .and_then(Value::as_array)
                else {
                    verified = false;
                    break;
                };
                if cells.len() != *final_len || !at.iter().all(|index| is_separator(&cells[*index]))
                {
                    verified = false;
                    break;
                }
            }
        }
        if !verified {
            // Leave the conversion's cells untouched; the cell alignment
            // pass cannot pair them and stays off.
            return rows.iter().zip(&hint.rows).all(|(row, row_hint)| {
                row.as_object()
                    .and_then(|row| row.get("fields"))
                    .and_then(Value::as_object)
                    .and_then(|fields| fields.get("parameter_one"))
                    .and_then(Value::as_array)
                    .is_some_and(|cells| {
                        cells.len() == row_hint.cells.len() - usize::from(row_hint.labeled)
                    })
            });
        }
        for (row, at) in rows.iter_mut().zip(&positions) {
            if let Some(cells) = row
                .as_object_mut()
                .and_then(|row| row.get_mut("fields"))
                .and_then(Value::as_object_mut)
                .and_then(|fields| fields.get_mut("parameter_one"))
                .and_then(Value::as_array_mut)
            {
                for index in at.iter().rev() {
                    cells.remove(*index);
                }
            }
        }
    }
    rows.iter().zip(&hint.rows).all(|(row, row_hint)| {
        row.as_object()
            .and_then(|row| row.get("fields"))
            .and_then(Value::as_object)
            .and_then(|fields| fields.get("parameter_one"))
            .and_then(Value::as_array)
            .is_some_and(|cells| {
                cells.len() == row_hint.cells.len() - usize::from(row_hint.labeled)
            })
    })
}

fn inject_cell_alignment(
    fields: &mut Map<String, Value>,
    hint: &TableHint,
    effective: &BTreeMap<String, String>,
) {
    // The layout's own table-level alignment is the one the normalized
    // options carry: a list the decode would refuse is not written and the
    // layout keeps its center/baseline default.
    let aligned_words = |value: Option<&String>, valid: &dyn Fn(&str) -> bool| -> Vec<String> {
        let Some(text) = value else {
            return Vec::new();
        };
        let words: Vec<&str> = text.split_whitespace().collect();
        if !words.is_empty() && words.iter().all(|word| valid(word)) {
            words.into_iter().map(str::to_owned).collect()
        } else {
            Vec::new()
        }
    };
    let table_columns = aligned_words(effective.get("columnalign"), &|word| {
        matches!(word, "left" | "center" | "right")
    });
    let table_rows = aligned_words(effective.get("rowalign"), &|word| {
        matches!(word, "top" | "center" | "bottom" | "baseline")
    });
    let word_at = |list: &[String], index: usize, default: &str| -> String {
        list.get(index)
            .or_else(|| list.last())
            .cloned()
            .unwrap_or_else(|| default.to_owned())
    };
    let Some(rows) = fields.get_mut("value").and_then(Value::as_array_mut) else {
        return;
    };
    for (row_index, (row_value, row_hint)) in rows.iter_mut().zip(&hint.rows).enumerate() {
        // A labelled row's first hint slot is the label cell (outside the
        // grid); the model row starts at the next slot.
        let offset = usize::from(row_hint.labeled);
        let Some(cells) = row_value
            .as_object_mut()
            .and_then(|row| row.get_mut("fields"))
            .and_then(Value::as_object_mut)
            .and_then(|fields| fields.get_mut("parameter_one"))
            .and_then(Value::as_array_mut)
        else {
            continue;
        };
        if cells.len() != row_hint.cells.len() - offset {
            continue;
        }
        let default_row = word_at(&table_rows, row_index, "baseline");
        for (column, cell) in cells.iter_mut().enumerate() {
            let Some(cell_hint) = row_hint.cells.get(column + offset) else {
                continue;
            };
            let default_column = word_at(&table_columns, column, "center");
            let mut options = Map::new();
            if let Some(align) = &cell_hint.columnalign {
                if *align != default_column {
                    options.insert("columnalign".to_owned(), Value::String(align.clone()));
                }
            }
            if let Some(align) = &cell_hint.rowalign {
                if *align != default_row {
                    options.insert("rowalign".to_owned(), Value::String(align.clone()));
                }
            }
            if options.is_empty() {
                continue;
            }
            let Some(fields) = cell.as_object_mut().and_then(|cell| {
                (cell.get("class").and_then(Value::as_str) == Some("Math::Function::Td"))
                    .then(|| cell.get_mut("fields"))
                    .flatten()
                    .and_then(Value::as_object_mut)
            }) else {
                continue;
            };
            match fields
                .entry("parameter_two".to_owned())
                .or_insert(Value::Null)
            {
                Value::Null => {
                    fields.insert("parameter_two".to_owned(), Value::Object(options));
                }
                Value::Object(existing) => {
                    for (key, value) in options {
                        existing.entry(key).or_insert(value);
                    }
                }
                _ => {}
            }
        }
    }
}

// ---------------------------------------------------------------------------
// The source scanner

#[derive(Default)]
struct StartTag {
    name: String,
    attrs: BTreeMap<String, String>,
    self_closing: bool,
}

enum Token {
    Start(StartTag),
    End(String),
}

fn local_name(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_ascii_lowercase()
}

fn decode_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find(';') else {
            out.push_str(rest);
            return out;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|dec| dec.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(character) => {
                out.push(character);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn scan(source: &str) -> Vec<Token> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let Some(rel) = source[i..].find('<') else {
            break;
        };
        i += rel;
        let rest = &source[i..];
        let after_prefix = |prefix: &str, closing: &str| -> Option<usize> {
            rest.strip_prefix(prefix).map(|after| {
                after
                    .find(closing)
                    .map_or(bytes.len(), |at| i + prefix.len() + at + closing.len())
            })
        };
        if let Some(next) = after_prefix("<!--", "-->") {
            i = next;
            continue;
        }
        if let Some(next) = after_prefix("<![CDATA[", "]]>") {
            i = next;
            continue;
        }
        if let Some(next) = after_prefix("<?", "?>") {
            i = next;
            continue;
        }
        if let Some(next) = after_prefix("<!", ">") {
            i = next;
            continue;
        }
        if let Some(after) = rest.strip_prefix("</") {
            let name_end = after
                .find(|c: char| c == '>' || c.is_ascii_whitespace())
                .unwrap_or(after.len());
            let name = local_name(&after[..name_end]);
            i = after[name_end..]
                .find('>')
                .map_or(bytes.len(), |at| i + 2 + name_end + at + 1);
            if !name.is_empty() {
                tokens.push(Token::End(name));
            }
            continue;
        }
        let after = &source[i + 1..];
        if !after
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_alphabetic())
        {
            i += 1;
            continue;
        }
        let name_len = after
            .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
            .unwrap_or(after.len());
        let name = local_name(&after[..name_len]);
        let mut j = i + 1 + name_len;
        let mut attrs = BTreeMap::new();
        let mut self_closing = false;
        loop {
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j >= bytes.len() {
                break;
            }
            if bytes[j] == b'>' {
                j += 1;
                break;
            }
            if bytes[j] == b'/' {
                if j + 1 < bytes.len() && bytes[j + 1] == b'>' {
                    self_closing = true;
                    j += 2;
                    break;
                }
                j += 1;
                continue;
            }
            let attr_start = j;
            while j < bytes.len()
                && !bytes[j].is_ascii_whitespace()
                && bytes[j] != b'='
                && bytes[j] != b'>'
                && bytes[j] != b'/'
            {
                j += 1;
            }
            let attr_name = local_name(&source[attr_start..j]);
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let mut value = String::new();
            if j < bytes.len() && bytes[j] == b'=' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'') {
                    let quote = bytes[j];
                    j += 1;
                    let value_start = j;
                    while j < bytes.len() && bytes[j] != quote {
                        j += 1;
                    }
                    value = decode_entities(&source[value_start..j.min(bytes.len())]);
                    if j < bytes.len() {
                        j += 1;
                    }
                } else {
                    let value_start = j;
                    while j < bytes.len() && !bytes[j].is_ascii_whitespace() && bytes[j] != b'>' {
                        j += 1;
                    }
                    value = decode_entities(&source[value_start..j]);
                }
            }
            if !attr_name.is_empty() {
                attrs.entry(attr_name).or_insert(value);
            }
        }
        if j <= i {
            break;
        }
        i = j;
        tokens.push(Token::Start(StartTag {
            name,
            attrs,
            self_closing,
        }));
    }
    tokens
}

struct WalkState {
    inherited: BTreeMap<String, String>,
    hints: Vec<TableHint>,
    ignored: usize,
}

fn non_empty(value: &Option<&String>) -> Option<String> {
    value
        .map(|text| text.trim())
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

fn list_words(value: Option<&String>) -> Vec<String> {
    value
        .map(|text| text.split_whitespace().map(str::to_owned).collect())
        .unwrap_or_default()
}

fn word_at(list: &[String], index: usize, default: &str) -> String {
    list.get(index)
        .or_else(|| list.last())
        .cloned()
        .unwrap_or_else(|| default.to_owned())
}

/// The effective alignment of the cell being entered: its own attributes,
/// else the row's, else the table's lists (MathJax shifts the lists per
/// cell and repeats the last entry; a labelled row's first cell is the
/// side slot).
fn enter_cell(
    state: &mut WalkState,
    hint: usize,
    row: usize,
    attrs: &BTreeMap<String, String>,
) -> String {
    let table_attrs = state.hints[hint].attributes.clone();
    let row_hint = &state.hints[hint].rows[row];
    let row_labeled = row_hint.labeled;
    let row_rowalign = row_hint.rowalign.clone();
    let row_columnalign = row_hint.columnalign.clone();
    let cell_index = row_hint.cells.len();
    let table_column_list = list_words(table_attrs.get("columnalign"));
    let table_row_list = list_words(table_attrs.get("rowalign"));
    let mut row_columns = if row_columnalign.is_some() {
        list_words(row_columnalign.as_ref())
    } else {
        table_column_list
    };
    if row_labeled {
        let side = table_attrs
            .get("side")
            .map(|text| text.trim().to_owned())
            .filter(|text| text == "left" || text == "right")
            .unwrap_or_else(|| "right".to_owned());
        row_columns.insert(0, side);
    }
    let own_column = non_empty(&attrs.get("columnalign"))
        .filter(|word| matches!(word.as_str(), "left" | "center" | "right"));
    let own_row = non_empty(&attrs.get("rowalign"))
        .filter(|word| matches!(word.as_str(), "top" | "center" | "bottom" | "baseline"));
    let cell_column = own_column.unwrap_or_else(|| {
        let word = word_at(&row_columns, cell_index, "center");
        if matches!(word.as_str(), "left" | "center" | "right") {
            word
        } else {
            "center".to_owned()
        }
    });
    let row_effective_row = row_rowalign
        .filter(|word| matches!(word.as_str(), "top" | "center" | "bottom" | "baseline"))
        .unwrap_or_else(|| {
            let word = word_at(&table_row_list, row, "baseline");
            if matches!(word.as_str(), "top" | "center" | "bottom" | "baseline") {
                word
            } else {
                "baseline".to_owned()
            }
        });
    let cell_row = own_row
        .filter(|word| matches!(word.as_str(), "top" | "center" | "bottom" | "baseline"))
        .unwrap_or(row_effective_row);
    state.hints[hint].rows[row].cells.push(CellHint {
        columnalign: Some(cell_column.clone()),
        rowalign: Some(cell_row.clone()),
    });
    cell_column
}

fn scan_tables(source: &str) -> Vec<TableHint> {
    let tokens = scan(source);
    let mut state = WalkState {
        inherited: BTreeMap::new(),
        hints: Vec::new(),
        ignored: 0,
    };
    let mut stack: Vec<OpenFrame> = Vec::new();
    for token in tokens {
        match token {
            Token::Start(tag) => {
                let mut restore: Vec<(String, Option<String>)> = Vec::new();
                let mut kind = Kind::Other;
                if state.ignored > 0 {
                    if tag.name == "annotation" || tag.name == "annotation-xml" {
                        state.ignored += 1;
                        kind = Kind::Ignored;
                    }
                    if !tag.self_closing {
                        stack.push(OpenFrame {
                            name: tag.name,
                            kind,
                            restore,
                        });
                    } else if kind == Kind::Ignored {
                        state.ignored -= 1;
                    }
                    continue;
                }
                // A child element directly inside a row is a cell: MathJax
                // wraps any non-mtd child of an mtr in an mtd.
                let in_row = matches!(stack.last().map(|frame| frame.kind), Some(Kind::Row { .. }));
                let mut entered_cell = false;
                if in_row {
                    if let Some(Kind::Row { hint, row }) = stack.last().map(|frame| frame.kind) {
                        let own = if tag.name == "mtd" {
                            tag.attrs.clone()
                        } else {
                            BTreeMap::new()
                        };
                        let column = enter_cell(&mut state, hint, row, &own);
                        restore.push((
                            "columnalign".to_owned(),
                            state.inherited.insert("columnalign".to_owned(), column),
                        ));
                        let row_align = state.hints[hint].rows[row]
                            .cells
                            .last()
                            .and_then(|cell| cell.rowalign.clone())
                            .unwrap_or_else(|| "baseline".to_owned());
                        restore.push((
                            "rowalign".to_owned(),
                            state.inherited.insert("rowalign".to_owned(), row_align),
                        ));
                    }
                    kind = Kind::Cell;
                    entered_cell = true;
                }
                match tag.name.as_str() {
                    "annotation" | "annotation-xml" if !entered_cell => {
                        state.ignored += 1;
                        kind = Kind::Ignored;
                    }
                    "math" | "mstyle" if !entered_cell || tag.name == "mstyle" => {
                        for name in INHERITED {
                            if let Some(value) = non_empty(&tag.attrs.get(name)) {
                                let old = state.inherited.insert(name.to_owned(), value);
                                restore.push((name.to_owned(), old));
                            }
                        }
                    }
                    "mtable" => {
                        let mut attributes = BTreeMap::new();
                        for name in INHERITED {
                            // MathJax drops an mtable's own indentalign and
                            // indentshift (it inherits them from the math
                            // root only).
                            if name == "indentalign" || name == "indentshift" {
                                if let Some(value) = state.inherited.get(name) {
                                    attributes.insert(name.to_owned(), value.clone());
                                }
                                continue;
                            }
                            if let Some(value) = non_empty(&tag.attrs.get(name)) {
                                attributes.insert(name.to_owned(), value);
                            } else if let Some(value) = state.inherited.get(name) {
                                attributes.insert(name.to_owned(), value.clone());
                            }
                        }
                        let hint = state.hints.len();
                        let own_columnlines = non_empty(&tag.attrs.get("columnlines"));
                        state.hints.push(TableHint {
                            attributes,
                            displaystyle: non_empty(&tag.attrs.get("displaystyle")),
                            own_columnlines,
                            rows: Vec::new(),
                        });
                        kind = Kind::Table { hint };
                    }
                    "mtr" | "mlabeledtr" => {
                        if let Some(Kind::Table { hint }) = stack.last().map(|frame| frame.kind) {
                            let row = state.hints[hint].rows.len();
                            state.hints[hint].rows.push(RowHint {
                                labeled: tag.name == "mlabeledtr",
                                rowalign: non_empty(&tag.attrs.get("rowalign")),
                                columnalign: non_empty(&tag.attrs.get("columnalign")),
                                cells: Vec::new(),
                            });
                            kind = Kind::Row { hint, row };
                        }
                    }
                    _ => {}
                }
                if tag.self_closing {
                    for (name, old) in restore.into_iter().rev() {
                        match old {
                            Some(value) => {
                                state.inherited.insert(name, value);
                            }
                            None => {
                                state.inherited.remove(&name);
                            }
                        }
                    }
                    if kind == Kind::Ignored {
                        state.ignored -= 1;
                    }
                } else {
                    stack.push(OpenFrame {
                        name: tag.name,
                        kind,
                        restore,
                    });
                }
            }
            Token::End(name) => {
                while let Some(frame) = stack.pop() {
                    for (key, old) in frame.restore.into_iter().rev() {
                        match old {
                            Some(value) => {
                                state.inherited.insert(key, value);
                            }
                            None => {
                                state.inherited.remove(&key);
                            }
                        }
                    }
                    if frame.kind == Kind::Ignored {
                        state.ignored = state.ignored.saturating_sub(1);
                    }
                    if frame.name == name {
                        break;
                    }
                }
            }
        }
    }
    state.hints
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    pub(super) fn cell(value: &str) -> Value {
        json!({"class": "Math::Function::Td", "fields": {
            "parameter_one": [{"class": "Math::Number", "fields": {"value": value}}],
            "parameter_two": null
        }})
    }

    fn separator() -> Value {
        json!({"class": "Math::Function::Td", "fields": {
            "parameter_one": [{"class": "Math::Symbols::Paren::Vert", "fields": {"value": null}}],
            "parameter_two": null
        }})
    }

    pub(super) fn table_model(rows: Vec<Vec<Value>>) -> Value {
        let rows: Vec<Value> = rows
            .into_iter()
            .map(|cells| json!({"class": "Math::Function::Tr", "fields": {"parameter_one": cells}}))
            .collect();
        json!({"class": "Math::Formula", "fields": {"value": [{
            "class": "Math::Function::Table",
            "fields": {"value": rows, "open_paren": null, "close_paren": null, "options": {}}
        }]}})
    }

    fn table_of(model: &Value) -> &Value {
        &model["fields"]["value"][0]
    }

    pub(super) fn options_of(model: &Value) -> &Map<String, Value> {
        table_of(model)["fields"]["options"]
            .as_object()
            .expect("table options")
    }

    #[test]
    fn inherits_the_table_vocabulary_from_math_and_mstyle() {
        let source = r#"<math frame="solid"><mstyle rowspacing="2em"><mtable rowspacing="3pt" columnspacing="1em"><mtr><mtd>1</mtd></mtr><mtr><mtd>2</mtd></mtr></mtable></mstyle></math>"#;
        let mut model = table_model(vec![vec![cell("1")], vec![cell("2")]]);
        apply(source, &mut model);
        let options = options_of(&model);
        assert_eq!(options.get("frame"), Some(&json!("solid")));
        // The table's own rowspacing wins over the mstyle's inherited value.
        assert_eq!(options.get("rowspacing"), Some(&json!("3pt")));
        assert_eq!(options.get("columnspacing"), Some(&json!("1em")));
    }

    #[test]
    fn displaystyle_is_the_tables_own_attribute_only() {
        let mut inherited = table_model(vec![vec![cell("1")]]);
        apply(
            r#"<math displaystyle="true"><mtable><mtr><mtd>1</mtd></mtr></mtable></math>"#,
            &mut inherited,
        );
        assert_eq!(options_of(&inherited).get("displaystyle"), None);
        let mut own = table_model(vec![vec![cell("1")]]);
        apply(
            r#"<math><mtable displaystyle="true"><mtr><mtd>1</mtd></mtr></mtable></math>"#,
            &mut own,
        );
        assert_eq!(options_of(&own).get("displaystyle"), Some(&json!("true")));
    }

    #[test]
    fn removes_the_columnlines_separator_cells() {
        let source = r#"<math><mtable columnlines="solid"><mtr><mtd>1</mtd><mtd>2</mtd></mtr></mtable></math>"#;
        let mut model = table_model(vec![vec![cell("1"), separator(), cell("2")]]);
        apply(source, &mut model);
        let cells = table_of(&model)["fields"]["value"][0]["fields"]["parameter_one"]
            .as_array()
            .unwrap();
        assert_eq!(cells.len(), 2);
        assert_eq!(cells[0], cell("1"));
        assert_eq!(cells[1], cell("2"));
        assert_eq!(options_of(&model).get("columnlines"), Some(&json!("solid")));
    }

    #[test]
    fn inherited_columnlines_draw_without_touching_the_cells() {
        let source = r#"<math columnlines="solid"><mtable><mtr><mtd>1</mtd><mtd>2</mtd></mtr></mtable></math>"#;
        let mut model = table_model(vec![vec![cell("1"), cell("2")]]);
        apply(source, &mut model);
        assert_eq!(options_of(&model).get("columnlines"), Some(&json!("solid")));
        let cells = table_of(&model)["fields"]["value"][0]["fields"]["parameter_one"]
            .as_array()
            .unwrap();
        assert_eq!(cells.len(), 2);
    }

    #[test]
    fn cell_alignments_that_override_their_column_or_row_ride_the_cell() {
        let source = r#"<math><mtable columnalign="right center"><mtr><mtd>1</mtd><mtd columnalign="left">2</mtd></mtr><mtr rowalign="top"><mtd>3</mtd><mtd>4</mtd></mtr></mtable></math>"#;
        let mut model = table_model(vec![vec![cell("1"), cell("2")], vec![cell("3"), cell("4")]]);
        apply(source, &mut model);
        let options = options_of(&model);
        assert_eq!(options.get("columnalign"), Some(&json!("right center")));
        let rows = table_of(&model)["fields"]["value"].as_array().unwrap();
        let cell_of = |row: usize, column: usize| -> &Value {
            &rows[row]["fields"]["parameter_one"][column]["fields"]["parameter_two"]
        };
        // Column 0 is right, its cell follows the table; column 1 is
        // center but its first-row cell asks for left.
        assert!(cell_of(0, 0).is_null());
        assert_eq!(cell_of(0, 1), &json!({"columnalign": "left"}));
        // The second row asks for top alignment on every cell.
        assert_eq!(cell_of(1, 0), &json!({"rowalign": "top"}));
        assert_eq!(cell_of(1, 1), &json!({"rowalign": "top"}));
    }

    #[test]
    fn a_row_columnalign_list_shifts_per_cell() {
        let source = r#"<math><mtable><mtr columnalign="left center right"><mtd>1</mtd><mtd>2</mtd><mtd>3</mtd></mtr></mtable></math>"#;
        let mut model = table_model(vec![vec![cell("1"), cell("2"), cell("3")]]);
        apply(source, &mut model);
        let row = &table_of(&model)["fields"]["value"][0];
        let cells = row["fields"]["parameter_one"].as_array().unwrap();
        assert_eq!(
            cells[0]["fields"]["parameter_two"],
            json!({"columnalign": "left"})
        );
        assert!(cells[1]["fields"]["parameter_two"].is_null());
        assert_eq!(
            cells[2]["fields"]["parameter_two"],
            json!({"columnalign": "right"})
        );
    }

    #[test]
    fn unrepresentable_spellings_are_left_unwritten() {
        let source = r#"<math><mtable columnalign="top" rowalign="left" width="auto" side="leftoverlap"><mtr><mtd>1</mtd></mtr></mtable></math>"#;
        let mut model = table_model(vec![vec![cell("1")]]);
        apply(source, &mut model);
        let options = options_of(&model);
        for key in ["columnalign", "rowalign", "width", "side"] {
            assert_eq!(options.get(key), None, "{key}");
        }
    }

    #[test]
    fn a_side_mismatch_leaves_the_model_untouched() {
        let source = r#"<math><mtable><mtr><mtd>1</mtd></mtr></mtable><mtable><mtr><mtd>2</mtd></mtr></mtable></math>"#;
        let mut model = table_model(vec![vec![cell("1")]]);
        let before = model.clone();
        apply(source, &mut model);
        assert_eq!(model, before);
    }
}

#[cfg(test)]
mod indentation_tests {
    use super::apply;
    use super::tests::{cell, options_of, table_model};
    use serde_json::json;

    #[test]
    fn indentation_inherits_from_math_and_ignores_the_tables_own() {
        let inherited = r#"<math display="block" indentalign="left" indentshift="100px"><mtable indentalign="right" indentshift="50px"><mtr><mtd>1</mtd></mtr></mtable></math>"#;
        let mut model = table_model(vec![vec![cell("1")]]);
        apply(inherited, &mut model);
        let options = options_of(&model);
        assert_eq!(options.get("indentalign"), Some(&json!("left")));
        assert_eq!(options.get("indentshift"), Some(&json!("100px")));
        let own = r#"<math display="block"><mtable indentalign="right" indentshift="50px"><mtr><mtd>1</mtd></mtr></mtable></math>"#;
        let mut model = table_model(vec![vec![cell("1")]]);
        apply(own, &mut model);
        let options = options_of(&model);
        assert_eq!(options.get("indentalign"), None);
        assert_eq!(options.get("indentshift"), None);
    }
}
