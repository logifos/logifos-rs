//! The spoken narration of a formula: a deterministic English reading derived
//! from the typed model, for the SVG accessibility label (rs#236).
//!
//! The narration names the structures and operations the way a reader says
//! them aloud: fraction, roots, scripts, tables, stacks, operator words. It
//! reads the typed tree only — no notation is reconstructed or parsed — and
//! it never fails: a node without audible content (a phantom placeholder, a
//! space, an empty row) contributes nothing.

use crate::{Formula, ScriptPair, StackRow};

/// The spoken reading of a formula, or `None` when it has no audible content.
pub fn narrate(formula: &Formula) -> Option<String> {
    match formula {
        Formula::Sequence(children)
        | Formula::Style(children)
        | Formula::ErrorGroup(children)
        | Formula::Padded(children) => join(children),
        Formula::Styled { content, .. } => narrate(content),
        Formula::PaddedBox { content, .. } => join(content),
        // A phantom row is invisible scaffolding; a space is silence.
        Formula::Phantom(_) | Formula::Space(..) => None,
        Formula::Fraction(numerator, denominator)
        | Formula::FractionNoBar(numerator, denominator)
        | Formula::Bevelled(numerator, denominator) => {
            let numerator = narrate(numerator)?;
            let denominator = narrate(denominator)?;
            Some(format!("{numerator} over {denominator}"))
        }
        Formula::Superscript(base, exponent) => {
            let base = narrate(base)?;
            let exponent = narrate(exponent)?;
            Some(match exponent.as_str() {
                "2" => format!("{base} squared"),
                "3" => format!("{base} cubed"),
                _ => format!("{base} to the power of {exponent}"),
            })
        }
        Formula::Subscript(base, subscript) => {
            let base = narrate(base)?;
            let subscript = narrate(subscript)?;
            Some(format!("{base} sub {subscript}"))
        }
        Formula::SubSup(base, subscript, superscript) => {
            let base = narrate(base)?;
            let subscript = narrate(subscript)?;
            let superscript = narrate(superscript)?;
            Some(format!(
                "{base} with subscript {subscript} and superscript {superscript}"
            ))
        }
        Formula::MultiScripts {
            base,
            postscripts,
            prescripts,
        } => {
            let mut reading = narrate(base)?;
            if let Some(prescripts) = prescripts {
                for pair in prescripts {
                    if let Some(words) = pair_words(pair, "prescript", "superscript") {
                        reading = format!("{words} before {reading}");
                    }
                }
            }
            for pair in postscripts {
                if let Some(words) = pair_words(pair, "subscript", "superscript") {
                    reading = format!("{reading} {words}");
                }
            }
            Some(reading)
        }
        Formula::Under(base, under) => {
            let base = narrate(base)?;
            let under = narrate(under)?;
            Some(format!("{base} with {under} below"))
        }
        Formula::Over(base, over) => {
            let base = narrate(base)?;
            let over = narrate(over)?;
            Some(format!("{base} with {over} above"))
        }
        Formula::UnderOver(base, under, over) => {
            let base = narrate(base)?;
            let under = narrate(under)?;
            let over = narrate(over)?;
            Some(format!("{base} with {under} below and {over} above"))
        }
        Formula::Sqrt(radicand) => {
            let radicand = narrate(radicand)?;
            Some(format!("the square root of {radicand}"))
        }
        Formula::Root(radicand, index) => {
            let radicand = narrate(radicand)?;
            let index = narrate(index)?;
            Some(format!("the root of {radicand} with index {index}"))
        }
        Formula::Table(rows, _) => {
            if rows.is_empty() || rows.iter().all(|row| row.is_empty()) {
                return Some("an empty matrix".into());
            }
            let columns = rows.iter().map(|row| row.len()).max().unwrap_or(0);
            let mut reading = format!(
                "a matrix with {} {} and {columns} {}",
                rows.len(),
                plural(rows.len(), "row", "rows"),
                plural(columns, "column", "columns"),
            );
            let mut row_readings = Vec::new();
            for (index, row) in rows.iter().enumerate() {
                let cells: Vec<String> = row.iter().filter_map(narrate).collect();
                row_readings.push(format!("row {}: {}", index + 1, cells.join(", ")));
            }
            reading.push_str(": ");
            reading.push_str(&row_readings.join("; "));
            Some(reading)
        }
        Formula::Stack(_, rows) => {
            let parts: Vec<String> = rows.iter().filter_map(stack_row).collect();
            if parts.is_empty() {
                None
            } else {
                Some(format!("a stack: {}", parts.join("; ")))
            }
        }
        Formula::LongDivision(division) => {
            let parts: Vec<String> = division.children.iter().filter_map(narrate).collect();
            if parts.is_empty() {
                Some("a long division".into())
            } else {
                Some(format!("a long division: {}", parts.join(", ")))
            }
        }
        Formula::MathChoice { display, .. } => narrate(display),
        Formula::LineBreak { content, .. } => content.as_deref().and_then(narrate),
        Formula::StringLiteral { text, .. } => {
            let text = text.trim();
            if text.is_empty() {
                None
            } else {
                Some(format!("quote {text} quote"))
            }
        }
        Formula::Menclose { notation, content } => {
            let content = narrate(content)?;
            Some(match notation.as_ref() {
                "box" => format!("boxed {content}"),
                "circle" => format!("circled {content}"),
                "radical" => format!("the square root of {content}"),
                "longdiv" => format!("long division of {content}"),
                other => format!("{content} enclosed with {other}"),
            })
        }
        Formula::Operator(symbol) => non_empty(spoken_operator(symbol)),
        Formula::Symbol(symbol) => non_empty(symbol.trim().to_owned()),
    }
}

fn join(children: &[Formula]) -> Option<String> {
    let parts: Vec<String> = children.iter().filter_map(narrate).collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

fn non_empty(text: String) -> Option<String> {
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn plural(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        one.to_owned()
    } else {
        many.to_owned()
    }
}

/// One multi-script pair read as words; `None` for a pair with neither side.
fn pair_words(pair: &ScriptPair, sub_word: &str, sup_word: &str) -> Option<String> {
    match (
        pair.subscript.as_deref().and_then(narrate),
        pair.superscript.as_deref().and_then(narrate),
    ) {
        (Some(sub), Some(sup)) => Some(format!("with {sub_word} {sub} and {sup_word} {sup}")),
        (Some(sub), None) => Some(format!("with {sub_word} {sub}")),
        (None, Some(sup)) => Some(format!("with {sup_word} {sup}")),
        (None, None) => None,
    }
}

fn stack_row(row: &StackRow) -> Option<String> {
    match row {
        StackRow::Cells { cells, .. } => join(cells),
        StackRow::Group { rows, .. } => {
            let parts: Vec<String> = rows.iter().filter_map(stack_row).collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join("; "))
            }
        }
        StackRow::Carries { cells, .. } => {
            let parts: Vec<String> = cells
                .iter()
                .filter_map(|cell| cell.content.as_ref().and_then(narrate))
                .collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join(" "))
            }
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
    use super::narrate;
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
}
