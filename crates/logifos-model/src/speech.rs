//! The spoken narration of a formula: a deterministic English reading derived
//! from the typed model, for the SVG accessibility label (rs#236), and its
//! SSML rendition with pauses and node marks (rs#265).
//!
//! The narration names the structures and operations the way a reader says
//! them aloud: fraction, roots, scripts, tables, stacks, operator words. It
//! reads the typed tree only — no notation is reconstructed or parsed — and
//! it never fails: a node without audible content (a phantom placeholder, a
//! space, an empty row) contributes nothing. One reading serves both
//! renderings: the words with the byte offsets where a node opens (a mark)
//! and a relation or binary-operator word ends (a pause).

use crate::{Formula, ScriptPair, StackRow};

/// The root node's path; a child's path is its parent's path and its index.
const ROOT: &str = "n";
/// The SSML pause after a relation or binary-operator word.
const PAUSE: &str = "200ms";

/// The spoken reading of a formula, or `None` when it has no audible content.
pub fn narrate(formula: &Formula) -> Option<String> {
    Some(read(formula, ROOT)?.words)
}

/// The SSML rendition of the narration (rs#265): the same words inside
/// `<speak>`, a `<break>` after every relation and binary-operator word, and
/// a `<mark>` at every node's first word named by the node's path (the root
/// is `n`; a child is its parent's path and its index — the ids the SVG
/// explorer's node groups use). Rate and pitch stay caller-side: no
/// `<prosody>` is emitted. The text is byte-deterministic for a formula;
/// `None` when it has no audible content.
pub fn ssml(formula: &Formula) -> Option<String> {
    let reading = read(formula, ROOT)?;
    let mut annotations = reading.annotations.clone();
    // Stable: at one offset the pause closes what precedes and the mark
    // opens what follows.
    annotations
        .sort_by_key(|(offset, annotation)| (*offset, matches!(annotation, Annotation::Mark(_))));
    let mut out = String::from(
        "<speak xmlns=\"http://www.w3.org/2001/10/synthesis\" version=\"1.1\" xml:lang=\"en\">",
    );
    let mut cursor = 0;
    for (offset, annotation) in &annotations {
        escape_into(&mut out, &reading.words[cursor..*offset]);
        match annotation {
            Annotation::Mark(path) => {
                out.push_str("<mark name=\"");
                escape_into(&mut out, path);
                out.push_str("\"/>");
            }
            Annotation::Pause => {
                out.push_str("<break time=\"");
                out.push_str(PAUSE);
                out.push_str("\"/>");
            }
        }
        cursor = *offset;
    }
    escape_into(&mut out, &reading.words[cursor..]);
    out.push_str("</speak>");
    Some(out)
}

/// A reading under construction: its words and, as byte offsets into them,
/// where a node opens or the narration pauses.
#[derive(Default)]
struct Reading {
    words: String,
    annotations: Vec<(usize, Annotation)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Annotation {
    /// The words of the node at this path begin here.
    Mark(String),
    /// A relation or binary-operator word ends here.
    Pause,
}

impl Reading {
    fn words(text: &str) -> Self {
        Self {
            words: text.to_owned(),
            annotations: Vec::new(),
        }
    }
    fn push_str(&mut self, text: &str) {
        self.words.push_str(text);
    }
    fn pause(&mut self) {
        self.annotations.push((self.words.len(), Annotation::Pause));
    }
    fn mark(&mut self, path: &str) {
        self.annotations
            .push((self.words.len(), Annotation::Mark(path.to_owned())));
    }
    /// Appends another reading after this one, its annotations remapped.
    fn append(&mut self, other: Reading) {
        let shift = self.words.len();
        self.words.push_str(&other.words);
        self.annotations.extend(
            other
                .annotations
                .into_iter()
                .map(|(offset, annotation)| (offset + shift, annotation)),
        );
    }
}

fn escape_into(out: &mut String, text: &str) {
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
}

fn child(path: &str, index: usize) -> String {
    format!("{path}/{index}")
}

/// One node's reading: its words open with the node's mark.
fn read(formula: &Formula, path: &str) -> Option<Reading> {
    let mut reading = narrated(formula, path)?;
    reading
        .annotations
        .insert(0, (0, Annotation::Mark(path.to_owned())));
    Some(reading)
}

/// The words of one node. A wrapper that is one node with its content
/// (`Styled`, `MathChoice`, `LineBreak`) reads the content in place, so the
/// content's own mark is not duplicated.
fn narrated(formula: &Formula, path: &str) -> Option<Reading> {
    match formula {
        Formula::Sequence(children)
        | Formula::Style(children)
        | Formula::ErrorGroup(children)
        | Formula::Padded(children) => join(children, path),
        Formula::Styled { content, .. } => narrated(content, path),
        Formula::PaddedBox { content, .. } => join(content, path),
        // A phantom row is invisible scaffolding; a space is silence.
        Formula::Phantom(_) | Formula::Space(..) => None,
        Formula::Fraction(numerator, denominator)
        | Formula::FractionNoBar(numerator, denominator)
        | Formula::Bevelled(numerator, denominator) => {
            let mut reading = read(numerator, &child(path, 0))?;
            reading.push_str(" over ");
            reading.append(read(denominator, &child(path, 1))?);
            Some(reading)
        }
        Formula::Superscript(base, exponent) => {
            let exponent_path = child(path, 1);
            let mut reading = read(base, &child(path, 0))?;
            let exponent = read(exponent, &exponent_path)?;
            match exponent.words.as_str() {
                // The exponent's word is the node's own: it opens with its mark.
                "2" => {
                    reading.mark(&exponent_path);
                    reading.push_str(" squared");
                }
                "3" => {
                    reading.mark(&exponent_path);
                    reading.push_str(" cubed");
                }
                _ => {
                    reading.push_str(" to the power of ");
                    reading.append(exponent);
                }
            }
            Some(reading)
        }
        Formula::Subscript(base, subscript) => {
            let mut reading = read(base, &child(path, 0))?;
            reading.push_str(" sub ");
            reading.append(read(subscript, &child(path, 1))?);
            Some(reading)
        }
        Formula::SubSup(base, subscript, superscript) => {
            let mut reading = read(base, &child(path, 0))?;
            reading.push_str(" with subscript ");
            reading.append(read(subscript, &child(path, 1))?);
            reading.push_str(" and superscript ");
            reading.append(read(superscript, &child(path, 2))?);
            Some(reading)
        }
        Formula::MultiScripts {
            base,
            postscripts,
            prescripts,
        } => {
            let mut reading = read(base, &child(path, 0))?;
            // After the base come the post-script pairs, then the pre-script pairs.
            let prescript_offset = 1 + postscripts.len();
            if let Some(prescripts) = prescripts {
                for (index, pair) in prescripts.iter().enumerate() {
                    if let Some(words) = pair_words(
                        pair,
                        "prescript",
                        "superscript",
                        &child(path, prescript_offset + index),
                    ) {
                        let mut combined = words;
                        combined.push_str(" before ");
                        combined.append(reading);
                        reading = combined;
                    }
                }
            }
            for (index, pair) in postscripts.iter().enumerate() {
                if let Some(words) =
                    pair_words(pair, "subscript", "superscript", &child(path, 1 + index))
                {
                    reading.push_str(" ");
                    reading.append(words);
                }
            }
            Some(reading)
        }
        Formula::Under(base, under) => {
            let mut reading = read(base, &child(path, 0))?;
            reading.push_str(" with ");
            reading.append(read(under, &child(path, 1))?);
            reading.push_str(" below");
            Some(reading)
        }
        Formula::Over(base, over) => {
            let mut reading = read(base, &child(path, 0))?;
            reading.push_str(" with ");
            reading.append(read(over, &child(path, 1))?);
            reading.push_str(" above");
            Some(reading)
        }
        Formula::UnderOver(base, under, over) => {
            let mut reading = read(base, &child(path, 0))?;
            reading.push_str(" with ");
            reading.append(read(under, &child(path, 1))?);
            reading.push_str(" below and ");
            reading.append(read(over, &child(path, 2))?);
            reading.push_str(" above");
            Some(reading)
        }
        Formula::Sqrt(radicand) => {
            let mut reading = Reading::words("the square root of ");
            reading.append(read(radicand, &child(path, 0))?);
            Some(reading)
        }
        Formula::Root(radicand, index) => {
            let mut reading = Reading::words("the root of ");
            reading.append(read(radicand, &child(path, 0))?);
            reading.push_str(" with index ");
            reading.append(read(index, &child(path, 1))?);
            Some(reading)
        }
        Formula::Table(rows, style) => {
            if rows.is_empty() || rows.iter().all(|row| row.is_empty()) {
                return Some(Reading::words("an empty matrix"));
            }
            let columns = rows.iter().map(|row| row.len()).max().unwrap_or(0);
            let mut reading = Reading::words(&format!(
                "a matrix with {} {} and {columns} {}",
                rows.len(),
                plural(rows.len(), "row", "rows"),
                plural(columns, "column", "columns"),
            ));
            let mut row_readings = Vec::new();
            for (index, row) in rows.iter().enumerate() {
                let row_path = child(path, index);
                let mut reading = Reading::default();
                let mut audible = false;
                // A labelled row reads its label before its cells.
                let label = style.labels.get(index).and_then(Option::as_ref);
                if let Some(part) = label.and_then(|label| read(label, &child(&row_path, 0))) {
                    reading.append(part);
                    audible = true;
                }
                let offset = usize::from(label.is_some());
                for (column, cell) in row.iter().enumerate() {
                    if let Some(part) = read(cell, &child(&row_path, column + offset)) {
                        if audible {
                            reading.push_str(", ");
                        }
                        reading.append(part);
                        audible = true;
                    }
                }
                let mut row_reading = Reading::words(&format!("row {}: ", index + 1));
                row_reading.append(reading);
                row_readings.push(row_reading);
            }
            reading.push_str(": ");
            for (index, row_reading) in row_readings.into_iter().enumerate() {
                if index > 0 {
                    reading.push_str("; ");
                }
                reading.append(row_reading);
            }
            Some(reading)
        }
        Formula::Stack(_, rows) => {
            let mut reading = Reading::words("a stack: ");
            let mut audible = false;
            for (index, row) in rows.iter().enumerate() {
                if let Some(part) = stack_row(row, &child(path, index)) {
                    if audible {
                        reading.push_str("; ");
                    }
                    reading.append(part);
                    audible = true;
                }
            }
            audible.then_some(reading)
        }
        Formula::LongDivision(division) => {
            let mut reading = Reading::words("a long division");
            let mut parts = Vec::new();
            for (index, node) in division.children.iter().enumerate() {
                if let Some(part) = read(node, &child(path, index)) {
                    parts.push(part);
                }
            }
            if parts.is_empty() {
                return Some(reading);
            }
            reading.push_str(": ");
            for (index, part) in parts.into_iter().enumerate() {
                if index > 0 {
                    reading.push_str(", ");
                }
                reading.append(part);
            }
            Some(reading)
        }
        Formula::MathChoice { display, .. } => narrated(display, path),
        Formula::LineBreak { content, .. } => content
            .as_deref()
            .and_then(|content| narrated(content, path)),
        Formula::StringLiteral { text, .. } => {
            let text = text.trim();
            if text.is_empty() {
                None
            } else {
                Some(Reading::words(&format!("quote {text} quote")))
            }
        }
        Formula::Menclose { notation, content } => {
            let content = read(content, &child(path, 0))?;
            let mut reading = Reading::default();
            match notation.as_ref() {
                "box" => {
                    reading.push_str("boxed ");
                    reading.append(content);
                }
                "circle" => {
                    reading.push_str("circled ");
                    reading.append(content);
                }
                "radical" => {
                    reading.push_str("the square root of ");
                    reading.append(content);
                }
                "longdiv" => {
                    reading.push_str("long division of ");
                    reading.append(content);
                }
                other => {
                    reading.append(content);
                    reading.push_str(" enclosed with ");
                    reading.push_str(other);
                }
            }
            Some(reading)
        }
        Formula::Operator(symbol) => operator_reading(symbol),
        Formula::Symbol(symbol) | Formula::Text(symbol) => non_empty(symbol.trim()),
    }
}

fn join(children: &[Formula], path: &str) -> Option<Reading> {
    let mut reading = Reading::default();
    let mut audible = false;
    for (index, node) in children.iter().enumerate() {
        if let Some(part) = read(node, &child(path, index)) {
            if audible {
                reading.push_str(" ");
            }
            reading.append(part);
            audible = true;
        }
    }
    audible.then_some(reading)
}

fn non_empty(text: &str) -> Option<Reading> {
    if text.is_empty() {
        None
    } else {
        Some(Reading::words(text))
    }
}

/// An operator's word, with a pause after a relation or a binary operator.
fn operator_reading(symbol: &str) -> Option<Reading> {
    let word = spoken_operator(symbol);
    if word.is_empty() {
        return None;
    }
    let mut reading = Reading::words(&word);
    if pauses_after(symbol) {
        reading.pause();
    }
    Some(reading)
}

/// Where a reader breathes: after a relation word (equals, is less than,
/// implies) and after a binary operator word (plus, times, divided by).
fn pauses_after(symbol: &str) -> bool {
    matches!(
        symbol,
        "=" | "\u{2260}"
            | "\u{2248}"
            | "\u{2261}"
            | "<"
            | ">"
            | "\u{2264}"
            | "\u{2265}"
            | "\u{2208}"
            | "\u{2209}"
            | "\u{2282}"
            | "\u{2286}"
            | "\u{2283}"
            | "\u{2287}"
            | "\u{2192}"
            | "\u{2190}"
            | "\u{21d2}"
            | "\u{21d4}"
            | "+"
            | "-"
            | "\u{2212}"
            | "\u{00b1}"
            | "\u{2213}"
            | "\u{00d7}"
            | "\u{00b7}"
            | "\u{22c5}"
            | "\u{2219}"
            | "\u{00f7}"
            | "/"
            | "\u{222a}"
            | "\u{2229}"
    )
}

fn plural(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        one.to_owned()
    } else {
        many.to_owned()
    }
}

/// One multi-script pair read as words; `None` for a pair with neither side.
fn pair_words(pair: &ScriptPair, sub_word: &str, sup_word: &str, path: &str) -> Option<Reading> {
    match (
        pair.subscript
            .as_deref()
            .and_then(|side| read(side, &child(path, 0))),
        pair.superscript
            .as_deref()
            .and_then(|side| read(side, &child(path, 1))),
    ) {
        (Some(sub), Some(sup)) => {
            let mut reading = Reading::words("with ");
            reading.push_str(sub_word);
            reading.push_str(" ");
            reading.append(sub);
            reading.push_str(" and ");
            reading.push_str(sup_word);
            reading.push_str(" ");
            reading.append(sup);
            Some(reading)
        }
        (Some(sub), None) => {
            let mut reading = Reading::words("with ");
            reading.push_str(sub_word);
            reading.push_str(" ");
            reading.append(sub);
            Some(reading)
        }
        (None, Some(sup)) => {
            let mut reading = Reading::words("with ");
            reading.push_str(sup_word);
            reading.push_str(" ");
            reading.append(sup);
            Some(reading)
        }
        (None, None) => None,
    }
}

fn stack_row(row: &StackRow, path: &str) -> Option<Reading> {
    match row {
        StackRow::Cells { cells, .. } => join(cells, path),
        StackRow::Group { rows, .. } => {
            let mut reading = Reading::default();
            let mut audible = false;
            for (index, row) in rows.iter().enumerate() {
                if let Some(part) = stack_row(row, &child(path, index)) {
                    if audible {
                        reading.push_str("; ");
                    }
                    reading.append(part);
                    audible = true;
                }
            }
            audible.then_some(reading)
        }
        StackRow::Carries { cells, .. } => {
            let mut reading = Reading::default();
            let mut audible = false;
            for (index, cell) in cells.iter().enumerate() {
                if let Some(part) = cell
                    .content
                    .as_ref()
                    .and_then(|content| read(content, &child(path, index)))
                {
                    if audible {
                        reading.push_str(" ");
                    }
                    reading.append(part);
                    audible = true;
                }
            }
            audible.then_some(reading)
        }
        StackRow::Line { .. } => None,
    }
}

/// The spoken word of an operator symbol: the common mathematical operators
/// read as English, anything else read as the symbol itself.
fn spoken_operator(symbol: &str) -> String {
    let word = match symbol {
        "+" => "plus",
        "-" | "\u{2212}" => "minus",
        "\u{00b1}" => "plus or minus",
        "\u{2213}" => "minus or plus",
        "\u{00d7}" | "\u{00b7}" | "\u{22c5}" | "\u{2219}" => "times",
        "\u{00f7}" | "/" => "divided by",
        "=" => "equals",
        "\u{2260}" => "is not equal to",
        "\u{2248}" => "is approximately equal to",
        "\u{2261}" => "is equivalent to",
        "<" => "is less than",
        ">" => "is greater than",
        "\u{2264}" => "is less than or equal to",
        "\u{2265}" => "is greater than or equal to",
        "\u{2208}" => "is an element of",
        "\u{2209}" => "is not an element of",
        "\u{2282}" => "is a subset of",
        "\u{2286}" => "is a subset of or equal to",
        "\u{2283}" => "is a superset of",
        "\u{2287}" => "is a superset of or equal to",
        "\u{222a}" => "union",
        "\u{2229}" => "intersection",
        "\u{2211}" => "sum",
        "\u{220f}" => "product",
        "\u{222b}" => "integral",
        "\u{222c}" => "double integral",
        "\u{222d}" => "triple integral",
        "\u{222e}" => "contour integral",
        "\u{2202}" => "partial",
        "\u{2207}" => "nabla",
        "\u{221e}" => "infinity",
        "\u{2192}" => "right arrow",
        "\u{2190}" => "left arrow",
        "\u{21d2}" => "implies",
        "\u{21d4}" => "if and only if",
        "\u{2200}" => "for all",
        "\u{2203}" => "there exists",
        "\u{2205}" => "the empty set",
        "\u{2026}" | "\u{22ef}" | "\u{22ee}" | "\u{22f1}" => "ellipsis",
        "%" => "percent",
        "!" => "factorial",
        "(" => "open parenthesis",
        ")" => "close parenthesis",
        "[" => "open square bracket",
        "]" => "close square bracket",
        "{" => "open brace",
        "}" => "close brace",
        "|" => "vertical bar",
        "\u{2016}" => "double vertical bar",
        // Invisible operators (function application, invisible times, separator,
        // invisible plus) carry no spoken content.
        "\u{2061}" | "\u{2062}" | "\u{2063}" | "\u{2064}" => "",
        _ => return symbol.to_owned(),
    };
    word.to_owned()
}

#[cfg(test)]
mod tests {
    use super::{narrate, ssml};
    use crate::{Formula, ScriptPair, StackAlign, StackRow, TableStyle};

    fn text(value: &str) -> Box<Formula> {
        Box::new(Formula::Symbol(value.into()))
    }
    fn symbol(value: &str) -> Formula {
        Formula::Symbol(value.into())
    }
    fn operator(value: &str) -> Formula {
        Formula::Operator(value.into())
    }

    #[test]
    fn a_row_reads_its_operators_as_words() {
        let row = Formula::Sequence(vec![
            symbol("x"),
            operator("+"),
            symbol("1"),
            operator("="),
            symbol("2"),
        ]);
        assert_eq!(narrate(&row).as_deref(), Some("x plus 1 equals 2"));
    }

    #[test]
    fn a_fraction_reads_over_and_its_children_in_order() {
        let fraction = Formula::Fraction(
            Box::new(Formula::Sequence(vec![
                symbol("x"),
                operator("+"),
                symbol("1"),
            ])),
            text("2"),
        );
        assert_eq!(narrate(&fraction).as_deref(), Some("x plus 1 over 2"));
    }

    #[test]
    fn roots_read_square_and_indexed() {
        assert_eq!(
            narrate(&Formula::Sqrt(text("x"))).as_deref(),
            Some("the square root of x")
        );
        assert_eq!(
            narrate(&Formula::Root(text("x"), text("3"))).as_deref(),
            Some("the root of x with index 3")
        );
    }

    #[test]
    fn scripts_read_squared_cubed_and_general() {
        assert_eq!(
            narrate(&Formula::Superscript(text("x"), text("2"))).as_deref(),
            Some("x squared")
        );
        assert_eq!(
            narrate(&Formula::Superscript(text("x"), text("3"))).as_deref(),
            Some("x cubed")
        );
        assert_eq!(
            narrate(&Formula::Superscript(text("x"), text("n"))).as_deref(),
            Some("x to the power of n")
        );
        assert_eq!(
            narrate(&Formula::Subscript(text("a"), text("n"))).as_deref(),
            Some("a sub n")
        );
        assert_eq!(
            narrate(&Formula::SubSup(text("x"), text("i"), text("2"))).as_deref(),
            Some("x with subscript i and superscript 2")
        );
    }

    #[test]
    fn multiscripts_read_their_pairs() {
        let formula = Formula::MultiScripts {
            base: text("X"),
            postscripts: vec![ScriptPair {
                subscript: Some(text("a")),
                superscript: Some(text("b")),
            }],
            prescripts: Some(vec![ScriptPair {
                subscript: Some(text("c")),
                superscript: Some(text("d")),
            }]),
        };
        assert_eq!(
            narrate(&formula).as_deref(),
            Some("with prescript c and superscript d before X with subscript a and superscript b")
        );
    }

    #[test]
    fn limits_read_below_and_above() {
        assert_eq!(
            narrate(&Formula::Under(text("lim"), text("n"))).as_deref(),
            Some("lim with n below")
        );
        assert_eq!(
            narrate(&Formula::Over(text("x"), Box::new(operator("\u{2192}")))).as_deref(),
            Some("x with right arrow above")
        );
        assert_eq!(
            narrate(&Formula::UnderOver(
                Box::new(operator("\u{2211}")),
                text("i"),
                text("n")
            ))
            .as_deref(),
            Some("sum with i below and n above")
        );
    }

    #[test]
    fn a_table_names_its_shape_and_rows() {
        let table = Formula::Table(
            vec![
                vec![symbol("a"), symbol("b")],
                vec![symbol("c"), symbol("d")],
            ],
            TableStyle::default(),
        );
        assert_eq!(
            narrate(&table).as_deref(),
            Some("a matrix with 2 rows and 2 columns: row 1: a, b; row 2: c, d")
        );
        assert_eq!(
            narrate(&Formula::Table(Vec::new(), TableStyle::default())).as_deref(),
            Some("an empty matrix")
        );
    }

    #[test]
    fn phantoms_and_spaces_are_silent() {
        let row = Formula::Sequence(vec![
            symbol("a"),
            Formula::Phantom(vec![operator("+"), symbol("b")]),
            Formula::Space(None, None, None),
            symbol("c"),
        ]);
        assert_eq!(narrate(&row).as_deref(), Some("a c"));
        assert_eq!(narrate(&Formula::Phantom(vec![symbol("x")])), None);
        assert_eq!(narrate(&Formula::Sequence(Vec::new())), None);
    }

    #[test]
    fn an_enclosure_reads_its_notation() {
        let enclosed = Formula::Menclose {
            notation: "box".into(),
            content: Box::new(Formula::Sequence(vec![
                symbol("x"),
                operator("+"),
                symbol("y"),
            ])),
        };
        assert_eq!(narrate(&enclosed).as_deref(), Some("boxed x plus y"));
    }

    #[test]
    fn a_string_literal_is_quoted_and_an_unknown_operator_is_spoken_as_written() {
        let literal = Formula::StringLiteral {
            text: "yes".into(),
            left_quote: None,
            right_quote: None,
        };
        assert_eq!(narrate(&literal).as_deref(), Some("quote yes quote"));
        assert_eq!(narrate(&operator("*")).as_deref(), Some("*"));
        let application = Formula::Sequence(vec![symbol("sin"), operator("\u{2061}"), symbol("x")]);
        assert_eq!(narrate(&application).as_deref(), Some("sin x"));
    }

    #[test]
    fn a_stack_reads_its_rows() {
        let stack = Formula::Stack(
            StackAlign::DecimalPoint,
            vec![
                StackRow::Cells {
                    position: None,
                    cells: vec![symbol("12")],
                },
                StackRow::Cells {
                    position: None,
                    cells: vec![operator("+"), symbol("3")],
                },
                StackRow::Line {
                    position: None,
                    length: None,
                },
                StackRow::Cells {
                    position: None,
                    cells: vec![symbol("15")],
                },
            ],
        );
        assert_eq!(narrate(&stack).as_deref(), Some("a stack: 12; plus 3; 15"));
    }

    #[test]
    fn ssml_wraps_the_words_with_pauses_at_operators_and_marks_per_node() {
        let row = Formula::Sequence(vec![
            symbol("x"),
            operator("+"),
            symbol("1"),
            operator("="),
            symbol("2"),
        ]);
        assert_eq!(
            ssml(&row).as_deref(),
            Some(concat!(
                "<speak xmlns=\"http://www.w3.org/2001/10/synthesis\" version=\"1.1\" xml:lang=\"en\">",
                "<mark name=\"n\"/><mark name=\"n/0\"/>x <mark name=\"n/1\"/>plus<break time=\"200ms\"/> ",
                "<mark name=\"n/2\"/>1 <mark name=\"n/3\"/>equals<break time=\"200ms\"/> <mark name=\"n/4\"/>2",
                "</speak>",
            ))
        );
        // The words inside the markup are the plain narration.
        let mut stripped = String::new();
        let mut inside_tag = false;
        for character in ssml(&row).unwrap().chars() {
            match character {
                '<' => inside_tag = true,
                '>' => inside_tag = false,
                _ if !inside_tag => stripped.push(character),
                _ => {}
            }
        }
        assert_eq!(stripped, narrate(&row).unwrap());
        assert_eq!(ssml(&row), ssml(&row), "deterministic");
    }

    #[test]
    fn ssml_marks_the_words_a_node_absorbs_and_escapes_its_text() {
        assert_eq!(
            ssml(&Formula::Superscript(text("x"), text("2"))).as_deref(),
            Some(concat!(
                "<speak xmlns=\"http://www.w3.org/2001/10/synthesis\" version=\"1.1\" xml:lang=\"en\">",
                "<mark name=\"n\"/><mark name=\"n/0\"/>x<mark name=\"n/1\"/> squared",
                "</speak>",
            ))
        );
        assert_eq!(
            ssml(&operator("<")).as_deref(),
            Some(concat!(
                "<speak xmlns=\"http://www.w3.org/2001/10/synthesis\" version=\"1.1\" xml:lang=\"en\">",
                "<mark name=\"n\"/>is less than<break time=\"200ms\"/>",
                "</speak>",
            )),
            "a relation pauses; the word itself needs no escape"
        );
        assert_eq!(
            ssml(&operator("*")).as_deref(),
            Some(concat!(
                "<speak xmlns=\"http://www.w3.org/2001/10/synthesis\" version=\"1.1\" xml:lang=\"en\">",
                "<mark name=\"n\"/>*",
                "</speak>",
            )),
            "an operator that is neither relation nor binary does not pause"
        );
        assert_eq!(
            ssml(&symbol("a&b")).as_deref(),
            Some(concat!(
                "<speak xmlns=\"http://www.w3.org/2001/10/synthesis\" version=\"1.1\" xml:lang=\"en\">",
                "<mark name=\"n\"/>a&amp;b",
                "</speak>",
            ))
        );
        assert_eq!(ssml(&Formula::Phantom(vec![symbol("x")])), None);
    }
}
