//! The spoken narration of a formula: a deterministic English reading derived
//! from the typed model, for the SVG accessibility label (rs#236), and its
//! SSML rendition with pauses and node marks (rs#265). The readings follow
//! MathJax 4.1.3's ClearSpeak rules (SRE 5, `clearspeak` default style) for
//! the constructs the model carries: fractions, roots, powers, functions and
//! their arguments, operator names, multiplication, sets and intervals,
//! integrals, sums and matrices (rs#364). A Euro Braille transcription
//! (`braille`) ports SRE's `euro` character tables and structural spelling.
//!
//! The narration names the structures and operations the way a reader says
//! them aloud. It reads the typed tree only — no notation is reconstructed or
//! parsed — and it never fails: a node without audible content (a phantom
//! placeholder, a space, an empty row) contributes nothing. One reading
//! serves both renderings: the words with the byte offsets where a node opens
//! (a mark), a relation or binary-operator word ends (a pause), and a
//! single-letter Latin identifier sits (a `<say-as interpret-as="character">`
//! span, as SRE wraps it).

use crate::{Formula, ScriptPair, StackRow, TableStyle};

/// The root node's path; a child's path is its parent's path and its index.
const ROOT: &str = "n";
/// SRE's short pause (a relation or binary-operator word, a structural
/// boundary).
const SHORT_PAUSE: &str = "250ms";
/// SRE's long pause (after a matrix's dimension heading).
const LONG_PAUSE: &str = "750ms";

/// The spoken reading of a formula, or `None` when it has no audible content.
pub fn narrate(formula: &Formula) -> Option<String> {
    Some(read(formula, ROOT)?.words)
}

/// The SSML rendition of the narration (rs#265): the same words inside
/// `<speak>`, a `<break>` after every relation and binary-operator word, a
/// `<mark>` at every node's first word named by the node's path (the root
/// is `n`; a child is its parent's path and its index — the ids the SVG
/// explorer's node groups use), and a `<say-as interpret-as="character">`
/// around every single-letter Latin identifier (the SRE speech markup's
/// character hint). Rate and pitch stay caller-side: no `<prosody>` is
/// emitted. The text is byte-deterministic for a formula; `None` when it has
/// no audible content.
pub fn ssml(formula: &Formula) -> Option<String> {
    let reading = read(formula, ROOT)?;
    ssml_document(&reading)
}

fn ssml_document(reading: &Reading) -> Option<String> {
    let mut events: Vec<(usize, u8, Event<'_>)> = Vec::new();
    for (offset, annotation) in &reading.annotations {
        match annotation {
            Annotation::Mark(path) => events.push((*offset, 2, Event::Mark(path))),
            Annotation::Pause(duration) => events.push((*offset, 1, Event::Pause(duration))),
        }
    }
    for &(start, end) in &reading.characters {
        events.push((start, 3, Event::SayAsOpen));
        events.push((end, 0, Event::SayAsClose));
    }
    // Stable: at one offset the character span closes, the pause closes what
    // precedes, the mark opens what follows, and the span opens.
    events.sort_by_key(|(offset, rank, _)| (*offset, *rank));
    let mut out = String::from(
        "<speak xmlns=\"http://www.w3.org/2001/10/synthesis\" version=\"1.1\" xml:lang=\"en\">",
    );
    let mut cursor = 0;
    for (offset, _, event) in &events {
        escape_into(&mut out, &reading.words[cursor..*offset]);
        match event {
            Event::Mark(path) => {
                out.push_str("<mark name=\"");
                escape_into(&mut out, path);
                out.push_str("\"/>");
            }
            Event::Pause(duration) => {
                out.push_str("<break time=\"");
                out.push_str(duration);
                out.push_str("\"/>");
            }
            Event::SayAsOpen => {
                out.push_str("<say-as interpret-as=\"character\">");
            }
            Event::SayAsClose => out.push_str("</say-as>"),
        }
        cursor = *offset;
    }
    escape_into(&mut out, &reading.words[cursor..]);
    out.push_str("</speak>");
    Some(out)
}

/// A reading under construction: its words and, as byte offsets into them,
/// where a node opens, the narration pauses, or a character span sits.
#[derive(Default)]
struct Reading {
    words: String,
    annotations: Vec<(usize, Annotation)>,
    /// Byte spans of single-letter identifiers (the SSML character hint).
    characters: Vec<(usize, usize)>,
}

enum Event<'a> {
    SayAsClose,
    Pause(&'a str),
    Mark(&'a str),
    SayAsOpen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Annotation {
    /// The words of the node at this path begin here.
    Mark(String),
    /// A relation or binary-operator word (or a structural boundary) ends
    /// here.
    Pause(&'static str),
}

impl Reading {
    fn words(text: &str) -> Self {
        Self {
            words: text.to_owned(),
            annotations: Vec::new(),
            characters: Vec::new(),
        }
    }
    fn push(&mut self, text: &str) {
        self.words.push_str(text);
    }
    /// Appends one spoken token: a single ASCII letter is recorded as a
    /// character hint.
    fn token(&mut self, text: &str) {
        let start = self.words.len();
        self.words.push_str(text);
        let end = self.words.len();
        if text.len() == 1 && text.as_bytes()[0].is_ascii_alphabetic() {
            self.characters.push((start, end));
        }
    }
    fn pause(&mut self) {
        self.annotations
            .push((self.words.len(), Annotation::Pause(SHORT_PAUSE)));
    }
    fn pause_long(&mut self) {
        self.annotations
            .push((self.words.len(), Annotation::Pause(LONG_PAUSE)));
    }
    fn mark(&mut self, path: &str) {
        self.annotations
            .push((self.words.len(), Annotation::Mark(path.to_owned())));
    }
    /// Prepends marks at the current start (outermost first).
    fn prepend_marks(&mut self, marks: &[String]) {
        for path in marks.iter().rev() {
            self.annotations
                .insert(0, (0, Annotation::Mark(path.clone())));
        }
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
        self.characters.extend(
            other
                .characters
                .into_iter()
                .map(|(start, end)| (start + shift, end + shift)),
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

fn child_path(path: &str, index: usize) -> String {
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

/// Whether a node contributes no audible words (a phantom, a space, an
/// invisible operator, an empty row).
fn is_silent(formula: &Formula) -> bool {
    match formula {
        Formula::Phantom(_) | Formula::Space(..) => true,
        Formula::Symbol(text) | Formula::Text(text) | Formula::Operator(text) => {
            let trimmed = text.trim();
            trimmed.is_empty() || is_invisible_operator(trimmed)
        }
        Formula::Sequence(children)
        | Formula::Style(children)
        | Formula::ErrorGroup(children)
        | Formula::Padded(children) => children.iter().all(is_silent),
        Formula::PaddedBox { content, .. } => content.iter().all(is_silent),
        Formula::Styled { content, .. } => is_silent(content),
        Formula::MathChoice { display, .. } => is_silent(display),
        Formula::LineBreak { content, .. } => content.as_deref().is_none_or(is_silent),
        Formula::Fraction(numerator, denominator)
        | Formula::FractionNoBar(numerator, denominator)
        | Formula::Bevelled(numerator, denominator) => {
            is_silent(numerator) || is_silent(denominator)
        }
        Formula::Sqrt(radicand) => is_silent(radicand),
        Formula::Root(radicand, index) => is_silent(radicand) || is_silent(index),
        Formula::Superscript(base, exponent) | Formula::Subscript(base, exponent) => {
            is_silent(base) || is_silent(exponent)
        }
        Formula::SubSup(base, subscript, superscript) => {
            is_silent(base) || is_silent(subscript) || is_silent(superscript)
        }
        _ => false,
    }
}

fn is_invisible_operator(symbol: &str) -> bool {
    matches!(symbol, "\u{2061}" | "\u{2062}" | "\u{2063}" | "\u{2064}")
}

/// A node's words. A wrapper that is one node with its content (`Styled`,
/// `MathChoice`, `LineBreak`) reads the content in place, so the content's
/// own mark is not duplicated.
fn narrated(formula: &Formula, path: &str) -> Option<Reading> {
    if let Some(node) = bigop_node(formula, path) {
        return Some(compose_bigop(&node, None, false));
    }
    match formula {
        Formula::Sequence(children)
        | Formula::Style(children)
        | Formula::ErrorGroup(children)
        | Formula::Padded(children) => sequence_reading(children, path),
        Formula::Styled { content, .. } => narrated(content, path),
        Formula::PaddedBox { content, .. } => sequence_reading(content, path),
        // A phantom row is invisible scaffolding; a space is silence.
        Formula::Phantom(_) | Formula::Space(..) => None,
        Formula::Fraction(numerator, denominator)
        | Formula::FractionNoBar(numerator, denominator)
        | Formula::Bevelled(numerator, denominator) => {
            fraction_reading(numerator, denominator, path)
        }
        Formula::Superscript(base, exponent) => superscript_reading(base, exponent, path),
        Formula::Subscript(base, subscript) => subscript_reading(base, subscript, path),
        Formula::SubSup(base, subscript, superscript) => {
            subsup_reading(base, subscript, superscript, path)
        }
        Formula::MultiScripts {
            base,
            postscripts,
            prescripts,
        } => multiscripts_reading(base, postscripts, prescripts.as_deref(), path),
        Formula::Under(base, under) => under_reading(base, under, path),
        Formula::Over(base, over) => over_reading(base, over, path),
        Formula::UnderOver(base, under, over) => underover_reading(base, under, over, path),
        Formula::Sqrt(radicand) => sqrt_reading(radicand, path),
        Formula::Root(radicand, index) => root_reading(radicand, index, path),
        Formula::Table(rows, style) => table_reading(rows, style, None, path),
        Formula::Stack(_, rows) => stack_reading(rows, path),
        Formula::LongDivision(division) => long_division_reading(division, path),
        Formula::MathChoice { display, .. } => narrated(display, path),
        Formula::LineBreak { content, .. } => content
            .as_deref()
            .and_then(|content| narrated(content, path)),
        // SRE reads a string literal's content without its quote characters.
        Formula::StringLiteral { text, .. } => {
            let text = text.trim();
            if text.is_empty() {
                None
            } else {
                Some(Reading::words(text))
            }
        }
        Formula::Menclose { notation, content } => enclosure_reading(notation, content, path),
        Formula::Operator(symbol) => operator_reading(symbol, ReadMode::Normal),
        Formula::Symbol(symbol) | Formula::Text(symbol) => symbol_reading(symbol),
    }
}

// ---------------------------------------------------------------------------
// The sequence scanner: fences, function application, big operators and the
// implicit joins between adjacent operands.
// ---------------------------------------------------------------------------

/// One significant node of a flattened row, with the wrapper marks that open
/// immediately before it (outermost first).
struct Token<'a> {
    formula: &'a Formula,
    path: String,
    marks: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OperandKind {
    Plain,
    Number,
    Fenced,
    VulgarFraction,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReadMode {
    Normal,
    /// A set-builder's binding (SRE reads `∈` as "in" there).
    SetBinding,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FenceKind {
    Paren,
    Bracket,
    Brace,
    Bar,
    DoubleBar,
    Floor,
    Ceil,
}

fn fence_kind(symbol: &str) -> Option<(FenceKind, bool)> {
    Some(match symbol {
        "(" => (FenceKind::Paren, true),
        ")" => (FenceKind::Paren, false),
        "[" => (FenceKind::Bracket, true),
        "]" => (FenceKind::Bracket, false),
        "{" => (FenceKind::Brace, true),
        "}" => (FenceKind::Brace, false),
        "|" => (FenceKind::Bar, true),
        "\u{2016}" => (FenceKind::DoubleBar, true),
        "\u{230a}" => (FenceKind::Floor, true),
        "\u{230b}" => (FenceKind::Floor, false),
        "\u{2308}" => (FenceKind::Ceil, true),
        "\u{2309}" => (FenceKind::Ceil, false),
        _ => return None,
    })
}

fn token_operator<'a>(token: &'a Token<'a>) -> Option<&'a str> {
    match token.formula {
        Formula::Operator(symbol) => Some(symbol.as_str()),
        _ => None,
    }
}

fn is_glue(token: &Token, symbol: &str) -> bool {
    token_operator(token) == Some(symbol)
}

fn opens_fence(token: &Token) -> Option<FenceKind> {
    let symbol = token_operator(token)?;
    let (kind, is_open) = fence_kind(symbol)?;
    is_open.then_some(kind)
}

fn expand_children<'a>(
    children: &'a [Formula],
    path: &str,
    marks: &mut Vec<String>,
    tokens: &mut Vec<Token<'a>>,
) {
    for (index, child) in children.iter().enumerate() {
        expand_node(child, child_path(path, index), marks, tokens);
    }
}

fn expand_node<'a>(
    node: &'a Formula,
    path: String,
    marks: &mut Vec<String>,
    tokens: &mut Vec<Token<'a>>,
) {
    match node {
        Formula::Sequence(children)
        | Formula::Style(children)
        | Formula::ErrorGroup(children)
        | Formula::Padded(children) => {
            if is_silent(node) {
                return;
            }
            marks.push(path.clone());
            expand_children(children, &path, marks, tokens);
        }
        Formula::PaddedBox { content, .. } => {
            if is_silent(node) {
                return;
            }
            marks.push(path.clone());
            expand_children(content, &path, marks, tokens);
        }
        Formula::Styled { content, .. } => expand_node(content, path, marks, tokens),
        Formula::MathChoice { display, .. } => expand_node(display, path, marks, tokens),
        Formula::LineBreak {
            content: Some(content),
            ..
        } => expand_node(content, path, marks, tokens),
        Formula::LineBreak { content: None, .. } => {}
        _ => tokens.push(Token {
            formula: node,
            path,
            marks: std::mem::take(marks),
        }),
    }
}

/// The marks opening at a token: pending marks, its wrapper marks and its
/// own path, outermost first.
fn start_marks(pending: &mut Vec<String>, token: &Token) -> Vec<String> {
    let mut marks = std::mem::take(pending);
    marks.extend(token.marks.iter().cloned());
    marks.push(token.path.clone());
    marks
}

fn token_marks(token: &Token) -> Vec<String> {
    let mut marks = token.marks.clone();
    marks.push(token.path.clone());
    marks
}

fn sequence_reading(children: &[Formula], path: &str) -> Option<Reading> {
    let mut tokens = Vec::new();
    let mut marks = Vec::new();
    expand_children(children, path, &mut marks, &mut tokens);
    read_tokens(&tokens, 0, tokens.len(), ReadMode::Normal)
}

fn is_invisible_token(token: &Token) -> bool {
    token_operator(token).is_some_and(is_invisible_operator)
}

fn significant_indices(tokens: &[Token], lo: usize, hi: usize) -> Vec<usize> {
    (lo..hi)
        .filter(|&index| !is_silent(tokens[index].formula) && !is_invisible_token(&tokens[index]))
        .collect()
}

fn next_significant(tokens: &[Token], from: usize, hi: usize) -> Option<usize> {
    (from..hi).find(|&index| !is_silent(tokens[index].formula))
}

fn join_operand(
    out: &mut Reading,
    audible: &mut bool,
    last: &mut Option<OperandKind>,
    reading: Reading,
    kind: OperandKind,
) {
    if *audible {
        let separator = match *last {
            Some(OperandKind::Number) if kind == OperandKind::VulgarFraction => " and ",
            Some(previous) if previous == OperandKind::Fenced || kind == OperandKind::Fenced => {
                " times "
            }
            _ => " ",
        };
        out.push(separator);
    }
    out.append(reading);
    *audible = true;
    *last = Some(kind);
}

fn read_tokens(tokens: &[Token], lo: usize, hi: usize, mode: ReadMode) -> Option<Reading> {
    let mut out = Reading::default();
    let mut audible = false;
    let mut pending: Vec<String> = Vec::new();
    let mut last: Option<OperandKind> = None;
    let mut index = lo;
    while index < hi {
        let token = &tokens[index];
        if is_silent(token.formula) || is_invisible_token(token) {
            pending.extend(token.marks.iter().cloned());
            index += 1;
            continue;
        }
        // A fence group spans this token to its matching close.
        if let Some(kind) = opens_fence(token) {
            if let Some(close) = find_close(tokens, index, hi, kind) {
                if let Some((reading, operand)) =
                    fence_reading(tokens, index, close, kind, &mut pending, mode)
                {
                    join_operand(&mut out, &mut audible, &mut last, reading, operand);
                }
                pending.extend(tokens[close].marks.iter().cloned());
                index = close + 1;
                continue;
            }
        }
        // A big operator (or a limit function) takes the rest of the row as
        // its body.
        if let Some(big) = bigop_reading(tokens, index, hi, &mut pending, mode) {
            join_operand(&mut out, &mut audible, &mut last, big, OperandKind::Plain);
            index = hi;
            continue;
        }
        // Function application: a function name with its argument.
        if let Some((reading, next)) = function_application(tokens, index, hi, &mut pending, mode) {
            join_operand(
                &mut out,
                &mut audible,
                &mut last,
                reading,
                OperandKind::Plain,
            );
            index = next;
            continue;
        }
        // Unary minus reads "negative"; binary minus "minus".
        if let Some(symbol) = token_operator(token) {
            if matches!(symbol, "-" | "\u{2212}") && last.is_none() {
                let mut reading = Reading::words("negative");
                let marks = start_marks(&mut pending, token);
                reading.prepend_marks(&marks);
                if audible {
                    out.push(" ");
                }
                out.append(reading);
                audible = true;
                index += 1;
                continue;
            }
        }
        let marks = start_marks(&mut pending, token);
        let Some(mut reading) = narrated_leaf(token, mode) else {
            index += 1;
            continue;
        };
        reading.prepend_marks(&marks);
        if token_operator(token).is_some() {
            if audible {
                out.push(" ");
            }
            out.append(reading);
            audible = true;
            last = None;
            index += 1;
            continue;
        }
        let operand = if is_negative_number_token(token) || is_number_token(token) {
            OperandKind::Number
        } else if is_vulgar_fraction(token.formula) {
            OperandKind::VulgarFraction
        } else {
            OperandKind::Plain
        };
        join_operand(&mut out, &mut audible, &mut last, reading, operand);
        index += 1;
    }
    audible.then_some(out)
}

/// The reading of one non-structural token: operators use the operator
/// table (and the set-binding mode's `∈`), everything else its own reading.
fn narrated_leaf(token: &Token, mode: ReadMode) -> Option<Reading> {
    match token.formula {
        Formula::Operator(symbol) => operator_reading(symbol, mode),
        _ => narrated(token.formula, &token.path),
    }
}

fn is_number_token(token: &Token) -> bool {
    match token.formula {
        Formula::Symbol(text) | Formula::Text(text) => is_number_literal(text.trim()),
        _ => false,
    }
}

fn is_negative_number_token(token: &Token) -> bool {
    match token.formula {
        Formula::Sequence(children) => {
            let significant: Vec<&Formula> =
                children.iter().filter(|child| !is_silent(child)).collect();
            matches!(
                significant.as_slice(),
                [Formula::Operator(sign), rest]
                    if matches!(sign.as_str(), "-" | "\u{2212}")
                        && literal_integer(rest).is_some()
            )
        }
        _ => false,
    }
}

fn is_vulgar_fraction(formula: &Formula) -> bool {
    match formula {
        Formula::Fraction(numerator, denominator)
        | Formula::FractionNoBar(numerator, denominator)
        | Formula::Bevelled(numerator, denominator) => {
            vulgar_reading(numerator, denominator).is_some()
        }
        _ => false,
    }
}

fn find_close(tokens: &[Token], open: usize, hi: usize, kind: FenceKind) -> Option<usize> {
    let mut stack = vec![kind];
    let brace_group = kind == FenceKind::Brace;
    let start = open + 1;
    for (offset, token) in tokens[start.min(hi)..hi].iter().enumerate() {
        let index = start + offset;
        let Some(symbol) = token_operator(token) else {
            continue;
        };
        let Some((fence, is_open)) = fence_kind(symbol) else {
            continue;
        };
        let bar_like = matches!(fence, FenceKind::Bar | FenceKind::DoubleBar);
        // A vertical bar directly inside a brace group is the set-builder
        // separator, not a fence.
        if brace_group && bar_like && is_open && stack.len() == 1 {
            continue;
        }
        if let Some(&top) = stack.last() {
            let closes = if bar_like && top == fence {
                true
            } else if is_open {
                false
            } else if top == fence {
                true
            } else {
                // A mixed interval bracket pair (`[a,b)`, `(a,b]`).
                matches!(
                    (top, fence),
                    (
                        FenceKind::Paren | FenceKind::Bracket,
                        FenceKind::Paren | FenceKind::Bracket
                    )
                )
            };
            if closes {
                stack.pop();
                if stack.is_empty() {
                    return Some(index);
                }
                continue;
            }
        }
        if is_open {
            stack.push(fence);
        }
    }
    None
}

fn fence_reading(
    tokens: &[Token],
    open: usize,
    close: usize,
    kind: FenceKind,
    pending: &mut Vec<String>,
    mode: ReadMode,
) -> Option<(Reading, OperandKind)> {
    let open_token = &tokens[open];
    let close_token = &tokens[close];
    let significant = significant_indices(tokens, open + 1, close);

    // A fenced table is a matrix (or a determinant between vertical bars);
    // the fence words are not spoken.
    if significant.len() == 1 {
        if let Formula::Table(rows, style) = tokens[significant[0]].formula {
            if kind == FenceKind::Bar {
                let mut marks = std::mem::take(pending);
                marks.extend(open_token.marks.iter().cloned());
                marks.push(open_token.path.clone());
                let mut reading = Reading::words("the determinant of ");
                let mut table =
                    table_reading(rows, style, Some(kind), &tokens[significant[0]].path)?;
                table.prepend_marks(&token_marks(&tokens[significant[0]]));
                reading.append(table);
                reading.prepend_marks(&marks);
                return Some((reading, OperandKind::Plain));
            }
            if matches!(kind, FenceKind::Paren | FenceKind::Bracket) {
                let mut marks = std::mem::take(pending);
                marks.extend(open_token.marks.iter().cloned());
                marks.push(open_token.path.clone());
                let mut reading =
                    table_reading(rows, style, Some(kind), &tokens[significant[0]].path)?;
                reading.prepend_marks(&marks);
                return Some((reading, OperandKind::Plain));
            }
        }
    }

    match kind {
        FenceKind::Bar | FenceKind::DoubleBar | FenceKind::Floor | FenceKind::Ceil => {
            let mut marks = std::mem::take(pending);
            marks.extend(open_token.marks.iter().cloned());
            marks.push(open_token.path.clone());
            let content = read_tokens(tokens, open + 1, close, mode)?;
            let prefix = match kind {
                FenceKind::Bar => "the absolute value of ",
                FenceKind::DoubleBar => "the metric of ",
                FenceKind::Floor => "floor of ",
                _ => "ceiling of ",
            };
            let mut reading = Reading::words(prefix);
            reading.append(content);
            reading.prepend_marks(&marks);
            Some((reading, OperandKind::Fenced))
        }
        FenceKind::Brace => {
            let mut marks = std::mem::take(pending);
            marks.extend(open_token.marks.iter().cloned());
            marks.push(open_token.path.clone());
            let mut reading = if let Some(separator) = set_separator(tokens, open + 1, close) {
                let binding = read_tokens(tokens, open + 1, separator, ReadMode::SetBinding)?;
                let condition = read_tokens(tokens, separator + 1, close, mode)?;
                let mut reading = Reading::words("the set of all ");
                reading.append(binding);
                reading.push(" such that ");
                reading.append(condition);
                reading
            } else {
                let content = read_tokens(tokens, open + 1, close, mode)?;
                let mut reading = Reading::words("the set ");
                reading.append(content);
                reading
            };
            reading.prepend_marks(&marks);
            Some((reading, OperandKind::Fenced))
        }
        FenceKind::Paren | FenceKind::Bracket => {
            if let Some((comma, lower_inf, upper_inf)) = interval_shape(tokens, open, close, kind) {
                let open_included = token_operator(open_token) == Some("[");
                let close_included = token_operator(close_token) == Some("]");
                let mut marks = std::mem::take(pending);
                marks.extend(open_token.marks.iter().cloned());
                marks.push(open_token.path.clone());
                let lower = read_tokens(tokens, open + 1, comma, mode)?;
                let upper = read_tokens(tokens, comma + 1, close, mode)?;
                let mut reading = Reading::words("the interval from ");
                reading.append(lower);
                reading.push(" to ");
                reading.append(upper);
                reading.pause();
                if lower_inf && upper_inf {
                    // "the interval from negative infinity to infinity"
                } else if lower_inf {
                    let upper = read_tokens(tokens, comma + 1, close, mode)?;
                    reading.push(if close_included {
                        " including "
                    } else {
                        " not including "
                    });
                    reading.append(upper);
                } else if upper_inf {
                    let lower = read_tokens(tokens, open + 1, comma, mode)?;
                    reading.push(if open_included {
                        " including "
                    } else {
                        " not including "
                    });
                    reading.append(lower);
                } else {
                    match (open_included, close_included) {
                        (true, true) => {
                            let lower = read_tokens(tokens, open + 1, comma, mode)?;
                            let upper = read_tokens(tokens, comma + 1, close, mode)?;
                            reading.push(" including ");
                            reading.append(lower);
                            reading.push(" and ");
                            reading.append(upper);
                        }
                        (false, false) => {
                            let lower = read_tokens(tokens, open + 1, comma, mode)?;
                            let upper = read_tokens(tokens, comma + 1, close, mode)?;
                            reading.push(" not including ");
                            reading.append(lower);
                            reading.push(" or ");
                            reading.append(upper);
                        }
                        (true, false) => {
                            let lower = read_tokens(tokens, open + 1, comma, mode)?;
                            let upper = read_tokens(tokens, comma + 1, close, mode)?;
                            reading.push(" including ");
                            reading.append(lower);
                            reading.pause();
                            reading.push(" but not including ");
                            reading.append(upper);
                        }
                        (false, true) => {
                            let lower = read_tokens(tokens, open + 1, comma, mode)?;
                            let upper = read_tokens(tokens, comma + 1, close, mode)?;
                            reading.push(" not including ");
                            reading.append(lower);
                            reading.pause();
                            reading.push(" but including ");
                            reading.append(upper);
                        }
                    }
                }
                reading.prepend_marks(&marks);
                return Some((reading, OperandKind::Fenced));
            }
            if range_simple(tokens, open + 1, close) {
                let mut content = read_tokens(tokens, open + 1, close, mode)?;
                // The parentheses drop out, so the content keeps any wrapper
                // marks that opened on them, not the fence node's own path.
                let mut marks = std::mem::take(pending);
                marks.extend(open_token.marks.iter().cloned());
                content.prepend_marks(&marks);
                return Some((content, OperandKind::Fenced));
            }
            let mut marks = std::mem::take(pending);
            marks.extend(open_token.marks.iter().cloned());
            marks.push(open_token.path.clone());
            let content = read_tokens(tokens, open + 1, close, mode)?;
            let (open_word, close_word) = if kind == FenceKind::Paren {
                ("open paren", "close paren")
            } else {
                ("open bracket", "close bracket")
            };
            let mut reading = Reading::words(open_word);
            reading.push(" ");
            reading.append(content);
            reading.push(" ");
            reading.mark(&close_token.path);
            reading.push(close_word);
            reading.prepend_marks(&marks);
            Some((reading, OperandKind::Fenced))
        }
    }
}

/// Whether a paren or bracket group is an interval: a top-level comma with
/// operands on both sides, and either mixed brackets (`[a,b)`, `(a,b]`) or
/// both parentheses with an infinite endpoint (`(0,∞)`, `(-∞,∞)`), the
/// shape SRE's `interval` roles annotate.
fn interval_shape(
    tokens: &[Token],
    open: usize,
    close: usize,
    kind: FenceKind,
) -> Option<(usize, bool, bool)> {
    let open_symbol = token_operator(&tokens[open])?;
    let close_symbol = token_operator(&tokens[close])?;
    let open_included = open_symbol == "[";
    let close_included = close_symbol == "]";
    let comma = top_level_comma(tokens, open + 1, close)?;
    if significant_indices(tokens, open + 1, comma).is_empty()
        || significant_indices(tokens, comma + 1, close).is_empty()
    {
        return None;
    }
    let lower_inf = range_infinity(tokens, open + 1, comma);
    let upper_inf = range_infinity(tokens, comma + 1, close);
    let mixed = open_included != close_included;
    let paren_infinite =
        kind == FenceKind::Paren && !open_included && !close_included && (lower_inf || upper_inf);
    (mixed || paren_infinite).then_some((comma, lower_inf, upper_inf))
}

fn top_level_comma(tokens: &[Token], lo: usize, hi: usize) -> Option<usize> {
    let mut stack: Vec<FenceKind> = Vec::new();
    let mut comma = None;
    for (offset, token) in tokens[lo.min(hi)..hi].iter().enumerate() {
        let index = lo + offset;
        if is_silent(token.formula) || is_invisible_token(token) {
            continue;
        }
        if let Some(symbol) = token_operator(token) {
            if let Some((kind, is_open)) = fence_kind(symbol) {
                let bar_like = matches!(kind, FenceKind::Bar | FenceKind::DoubleBar);
                if is_open && !(bar_like && stack.last() == Some(&kind)) {
                    stack.push(kind);
                } else if stack.last() == Some(&kind) {
                    stack.pop();
                }
                continue;
            }
            if stack.is_empty() && symbol == "," {
                if comma.is_some() {
                    return None;
                }
                comma = Some(index);
            }
        }
    }
    if stack.is_empty() {
        comma
    } else {
        None
    }
}

fn range_infinity(tokens: &[Token], lo: usize, hi: usize) -> bool {
    let significant = significant_indices(tokens, lo, hi);
    match significant.as_slice() {
        [index] => token_is_infinity(&tokens[*index]),
        [sign, value] => {
            matches!(token_operator(&tokens[*sign]), Some("-") | Some("\u{2212}"))
                && token_is_infinity(&tokens[*value])
        }
        _ => false,
    }
}

fn token_is_infinity(token: &Token) -> bool {
    let text = match token.formula {
        Formula::Operator(symbol) | Formula::Symbol(symbol) | Formula::Text(symbol) => {
            symbol.trim()
        }
        _ => return false,
    };
    text == "\u{221e}"
}

/// The top-level set-builder separator inside a brace group: `|`, `∣` or
/// `:`.
fn set_separator(tokens: &[Token], lo: usize, hi: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, token) in tokens[lo.min(hi)..hi].iter().enumerate() {
        let index = lo + offset;
        let Some(symbol) = token_operator(token) else {
            continue;
        };
        if let Some((kind, is_open)) = fence_kind(symbol) {
            if matches!(kind, FenceKind::Bar | FenceKind::DoubleBar) && depth == 0 {
                return Some(index);
            }
            if is_open {
                depth += 1;
            } else {
                depth = depth.saturating_sub(1);
            }
            continue;
        }
        if depth == 0 && matches!(symbol, "\u{2223}" | ":") {
            return Some(index);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Function application.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum FunctionClass {
    /// `sin x` for a simple argument, "the sine of ..." otherwise.
    Prefix,
    /// `hyperbolic sine of x` always.
    Hyperbolic,
    /// `l n x` unparenthesized simple, `l n of ...` otherwise.
    Ln,
    /// `max of x` (no article).
    Limit,
    /// `determinant A` simple, "the determinant of ..." complex.
    Determinant,
    /// The simple function letters f, g, h, F, G, H: always "of".
    SimpleFunction,
    /// A single letter or Greek letter: "of" when an application glue or a
    /// simple parenthesized argument marks it a function.
    AnyLetter,
}

struct FunctionSpec {
    word: &'static str,
    class: FunctionClass,
}

fn function_spec(name: &str) -> Option<FunctionSpec> {
    let entry = |word, class| Some(FunctionSpec { word, class });
    match name {
        "sin" => entry("sine", FunctionClass::Prefix),
        "cos" => entry("cosine", FunctionClass::Prefix),
        "tan" => entry("tangent", FunctionClass::Prefix),
        "cot" => entry("cotangent", FunctionClass::Prefix),
        "sec" => entry("secant", FunctionClass::Prefix),
        "csc" => entry("cosecant", FunctionClass::Prefix),
        "arcsin" => entry("arc sine", FunctionClass::Prefix),
        "arccos" => entry("arc cosine", FunctionClass::Prefix),
        "arctan" => entry("arc tangent", FunctionClass::Prefix),
        "arccot" => entry("arc cotangent", FunctionClass::Prefix),
        "arcsec" => entry("arc secant", FunctionClass::Prefix),
        "arccsc" => entry("arc cosecant", FunctionClass::Prefix),
        "sinh" => entry("hyperbolic sine", FunctionClass::Hyperbolic),
        "cosh" => entry("hyperbolic cosine", FunctionClass::Hyperbolic),
        "tanh" => entry("hyperbolic tangent", FunctionClass::Hyperbolic),
        "coth" => entry("hyperbolic cotangent", FunctionClass::Hyperbolic),
        "sech" => entry("hyperbolic secant", FunctionClass::Hyperbolic),
        "csch" => entry("hyperbolic cosecant", FunctionClass::Hyperbolic),
        "arsinh" | "arcsinh" => entry("area hyperbolic sine", FunctionClass::Hyperbolic),
        "arcosh" | "arccosh" => entry("area hyperbolic cosine", FunctionClass::Hyperbolic),
        "artanh" | "arctanh" => entry("area hyperbolic tangent", FunctionClass::Hyperbolic),
        "arcoth" | "arccoth" => entry("area hyperbolic cotangent", FunctionClass::Hyperbolic),
        "arsech" | "arcsech" => entry("area hyperbolic secant", FunctionClass::Hyperbolic),
        "arcsch" | "arccsch" => entry("area hyperbolic cosecant", FunctionClass::Hyperbolic),
        "log" => entry("log", FunctionClass::Prefix),
        "ln" => entry("l n", FunctionClass::Ln),
        "lg" => entry("log base 10", FunctionClass::Prefix),
        "exp" => entry("exp", FunctionClass::Prefix),
        "gcd" => entry("gcd", FunctionClass::Prefix),
        "lcm" => entry("lcm", FunctionClass::Prefix),
        "arg" => entry("arg", FunctionClass::Prefix),
        "im" => entry("imaginary", FunctionClass::Prefix),
        "re" => entry("real", FunctionClass::Prefix),
        "mod" => entry("mod", FunctionClass::Prefix),
        "lim" => entry("lim", FunctionClass::Limit),
        "liminf" => entry("liminf", FunctionClass::Limit),
        "limsup" => entry("limsup", FunctionClass::Limit),
        "max" => entry("max", FunctionClass::Limit),
        "min" => entry("min", FunctionClass::Limit),
        "sup" => entry("sup", FunctionClass::Limit),
        "inf" => entry("inf", FunctionClass::Limit),
        "det" => entry("determinant", FunctionClass::Determinant),
        "deg" => entry("degree", FunctionClass::Prefix),
        "dim" => entry("dimension", FunctionClass::Prefix),
        "hom" => entry("hom", FunctionClass::Prefix),
        "ker" => entry("kernel", FunctionClass::Prefix),
        "tr" => entry("trace", FunctionClass::Prefix),
        "pr" => entry("probability", FunctionClass::Prefix),
        _ => None,
    }
}

fn function_word(name: &str) -> Option<String> {
    if let Some(spec) = function_spec(name) {
        return Some(spec.word.to_owned());
    }
    let lower = name.to_ascii_lowercase();
    if lower != name {
        if let Some(spec) = function_spec(&lower) {
            return Some(spec.word.to_owned());
        }
    }
    None
}

/// The name and class of a function-name symbol: a named function, a simple
/// function letter, any single Latin letter, or a single Greek letter.
fn name_spec(symbol: &str) -> Option<(String, FunctionClass)> {
    if let Some(spec) = function_spec(symbol) {
        return Some((spec.word.to_owned(), spec.class));
    }
    let lower = symbol.to_ascii_lowercase();
    if lower != symbol {
        if let Some(spec) = function_spec(&lower) {
            return Some((spec.word.to_owned(), spec.class));
        }
    }
    if symbol.chars().count() == 1 {
        let character = symbol.chars().next()?;
        if character.is_ascii_alphabetic() {
            let class = if matches!(character, 'f' | 'g' | 'h' | 'F' | 'G' | 'H') {
                FunctionClass::SimpleFunction
            } else {
                FunctionClass::AnyLetter
            };
            return Some((symbol.to_owned(), class));
        }
        if character.is_alphabetic() {
            let word = symbol_name(symbol)?;
            return Some((word.to_owned(), FunctionClass::AnyLetter));
        }
    }
    None
}

enum FunctionDecoration {
    Plain,
    Inverse,
    Power(Formula),
    LogBase(Formula),
    Primes(usize),
}

struct FunctionName {
    word: String,
    class: FunctionClass,
    decoration: FunctionDecoration,
    /// The token index after the name node and its primes.
    end: usize,
}

fn function_name(tokens: &[Token], index: usize, hi: usize) -> Option<FunctionName> {
    let (word, class, decoration) = match tokens[index].formula {
        Formula::Symbol(symbol) => {
            let (word, class) = name_spec(symbol.trim())?;
            (word, class, FunctionDecoration::Plain)
        }
        Formula::Superscript(base, exponent) => {
            let Formula::Symbol(symbol) = base.as_ref() else {
                return None;
            };
            let (word, class) = name_spec(symbol.trim())?;
            let decoration = if negative_integer(exponent) == Some(1) {
                FunctionDecoration::Inverse
            } else {
                FunctionDecoration::Power((**exponent).clone())
            };
            (word, class, decoration)
        }
        Formula::Subscript(base, subscript) => {
            let Formula::Symbol(symbol) = base.as_ref() else {
                return None;
            };
            let symbol = symbol.trim();
            if symbol != "log" && symbol != "lg" {
                return None;
            }
            let (word, class) = name_spec(symbol)?;
            (
                word,
                class,
                FunctionDecoration::LogBase((**subscript).clone()),
            )
        }
        _ => return None,
    };
    let mut primes = 0usize;
    let mut end = index + 1;
    while end < hi {
        if let Formula::Operator(symbol) = tokens[end].formula {
            if matches!(symbol.as_str(), "\u{2032}" | "'") {
                primes += 1;
                end += 1;
                continue;
            }
        }
        break;
    }
    let decoration = if primes > 0 {
        match decoration {
            FunctionDecoration::Plain => FunctionDecoration::Primes(primes),
            other => other,
        }
    } else {
        decoration
    };
    Some(FunctionName {
        word,
        class,
        decoration,
        end,
    })
}

struct Application {
    name: FunctionName,
    arg_start: usize,
    arg_end: usize,
    fenced: bool,
    arg_simple: bool,
    next: usize,
}

fn starts_operand(formula: &Formula) -> bool {
    match formula {
        Formula::Symbol(text) | Formula::Text(text) => !text.trim().is_empty(),
        Formula::Operator(symbol) => matches!(fence_kind(symbol), Some((_, true))),
        Formula::Phantom(_) | Formula::Space(..) => false,
        _ => true,
    }
}

fn named_function(class: FunctionClass) -> bool {
    !matches!(
        class,
        FunctionClass::SimpleFunction | FunctionClass::AnyLetter
    )
}

fn application_bounds(tokens: &[Token], index: usize, hi: usize) -> Option<Application> {
    let name = function_name(tokens, index, hi)?;
    let k = next_significant(tokens, name.end, hi)?;
    let glued = is_glue(&tokens[k], "\u{2061}");
    let a = if glued {
        next_significant(tokens, k + 1, hi)?
    } else {
        k
    };
    if let Some(kind) = opens_fence(&tokens[a]) {
        if let Some(close) = find_close(tokens, a, hi, kind) {
            let simple = range_simple(tokens, a + 1, close);
            let paren_group = matches!(kind, FenceKind::Paren | FenceKind::Bracket);
            let applies = match name.class {
                FunctionClass::SimpleFunction => glued || paren_group,
                FunctionClass::AnyLetter => glued || (paren_group && simple),
                _ => true,
            };
            if !applies {
                return None;
            }
            return Some(Application {
                name,
                arg_start: a,
                arg_end: close + 1,
                fenced: true,
                arg_simple: simple,
                next: close + 1,
            });
        }
    }
    if glued {
        let simple = simple_formula(tokens[a].formula);
        return Some(Application {
            name,
            arg_start: a,
            arg_end: a + 1,
            fenced: false,
            arg_simple: simple,
            next: a + 1,
        });
    }
    if named_function(name.class) && starts_operand(tokens[a].formula) {
        let simple = simple_formula(tokens[a].formula);
        return Some(Application {
            name,
            arg_start: a,
            arg_end: a + 1,
            fenced: false,
            arg_simple: simple,
            next: a + 1,
        });
    }
    None
}

fn function_application(
    tokens: &[Token],
    index: usize,
    hi: usize,
    pending: &mut Vec<String>,
    mode: ReadMode,
) -> Option<(Reading, usize)> {
    let application = application_bounds(tokens, index, hi)?;
    let name_token = &tokens[index];
    let name_path = name_token.path.clone();
    let name_marks = start_marks(pending, name_token);
    let arg = application_argument(tokens, &application, mode)?;
    let complex = !application.arg_simple;
    let mut body = Reading::default();
    match &application.name.decoration {
        FunctionDecoration::LogBase(subscript) => {
            body.push("the log base ");
            body.append(read(subscript, &child_path(&name_path, 1))?);
            body.push(" of");
            if complex {
                body.pause();
            }
            body.push(" ");
            body.append(arg);
        }
        FunctionDecoration::Inverse => {
            if matches!(
                application.name.class,
                FunctionClass::SimpleFunction | FunctionClass::AnyLetter
            ) {
                body.push(&application.name.word);
                body.push(" inverse of");
            } else {
                body.push("the inverse ");
                body.push(&application.name.word);
                body.push(" of");
            }
            if complex {
                body.pause();
            }
            body.push(" ");
            body.append(arg);
        }
        decoration => {
            let mut word = Reading::default();
            if matches!(
                tokens[index].formula,
                Formula::Superscript(..) | Formula::Subscript(..)
            ) {
                word.mark(&child_path(&name_path, 0));
            }
            word.push(&application.name.word);
            match decoration {
                FunctionDecoration::Power(exponent) => {
                    let suffix = superscript_suffix(exponent, &child_path(&name_path, 1))?;
                    word.append(suffix);
                }
                FunctionDecoration::Primes(count) => {
                    for _ in 0..*count {
                        word.push(" prime");
                    }
                }
                _ => {}
            }
            match application.name.class {
                FunctionClass::Prefix => {
                    if complex {
                        body.push("the ");
                        body.append(word);
                        body.push(" of");
                        body.pause();
                        body.push(" ");
                    } else {
                        body.append(word);
                        body.push(" ");
                    }
                }
                FunctionClass::Hyperbolic => {
                    if complex {
                        body.push("the ");
                        body.append(word);
                        body.push(" of");
                        body.pause();
                        body.push(" ");
                    } else {
                        body.append(word);
                        body.push(" of ");
                    }
                }
                FunctionClass::Ln => {
                    if complex || application.fenced {
                        body.append(word);
                        body.push(" of");
                        if complex {
                            body.pause();
                        }
                        body.push(" ");
                    } else {
                        body.append(word);
                        body.push(" ");
                    }
                }
                FunctionClass::Limit => {
                    body.append(word);
                    body.push(" of");
                    if complex {
                        body.pause();
                    }
                    body.push(" ");
                }
                FunctionClass::Determinant => {
                    if complex {
                        body.push("the ");
                        body.append(word);
                        body.push(" of ");
                    } else {
                        body.append(word);
                        body.push(" ");
                    }
                }
                FunctionClass::SimpleFunction => {
                    let primes = matches!(decoration, FunctionDecoration::Primes(_));
                    body.append(word);
                    if primes && !complex {
                        body.push(" ");
                    } else {
                        body.push(" of");
                        if complex {
                            body.pause();
                        }
                        body.push(" ");
                    }
                }
                FunctionClass::AnyLetter => {
                    body.append(word);
                    body.push(" of");
                    if complex {
                        body.pause();
                    }
                    body.push(" ");
                }
            }
            body.append(arg);
        }
    }
    body.prepend_marks(&name_marks);
    Some((body, application.next))
}

fn application_argument(
    tokens: &[Token],
    application: &Application,
    mode: ReadMode,
) -> Option<Reading> {
    if application.fenced {
        let open = application.arg_start;
        let close = application.arg_end - 1;
        let kind = opens_fence(&tokens[open])?;
        if matches!(kind, FenceKind::Paren | FenceKind::Bracket) && application.arg_simple {
            let mut content = read_tokens(tokens, open + 1, close, mode)?;
            let mut marks = Vec::new();
            marks.extend(tokens[open].marks.iter().cloned());
            content.prepend_marks(&marks);
            return Some(content);
        }
        let mut pending = Vec::new();
        return fence_reading(tokens, open, close, kind, &mut pending, mode).map(|(r, _)| r);
    }
    let token = &tokens[application.arg_start];
    let mut reading = narrated(token.formula, &token.path)?;
    reading.prepend_marks(&token_marks(token));
    Some(reading)
}

// ---------------------------------------------------------------------------
// Big operators: sums, products, integrals, unions and limit functions.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum BigOpKind {
    Sum,
    Product,
    Integral(IntegralKind),
    Union,
    Intersection,
    Limit(&'static str),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IntegralKind {
    Single,
    Double,
    Triple,
    Contour,
}

struct BigOpNode {
    kind: BigOpKind,
    lower: Option<(Formula, String)>,
    upper: Option<(Formula, String)>,
    base_path: Option<String>,
}

fn bigop_sign_kind(formula: &Formula) -> Option<BigOpKind> {
    match formula {
        Formula::Operator(symbol) => Some(match symbol.as_str() {
            "\u{2211}" => BigOpKind::Sum,
            "\u{220f}" => BigOpKind::Product,
            "\u{222b}" => BigOpKind::Integral(IntegralKind::Single),
            "\u{222c}" => BigOpKind::Integral(IntegralKind::Double),
            "\u{222d}" => BigOpKind::Integral(IntegralKind::Triple),
            "\u{222e}" => BigOpKind::Integral(IntegralKind::Contour),
            "\u{22c3}" => BigOpKind::Union,
            "\u{22c2}" => BigOpKind::Intersection,
            _ => return None,
        }),
        Formula::Symbol(symbol) => Some(match symbol.trim() {
            "lim" => BigOpKind::Limit("lim"),
            "max" => BigOpKind::Limit("max"),
            "min" => BigOpKind::Limit("min"),
            "sup" => BigOpKind::Limit("sup"),
            "inf" => BigOpKind::Limit("inf"),
            "liminf" => BigOpKind::Limit("liminf"),
            "limsup" => BigOpKind::Limit("limsup"),
            _ => return None,
        }),
        _ => None,
    }
}

fn bigop_node(formula: &Formula, path: &str) -> Option<BigOpNode> {
    let limits =
        |base: &Formula, lower: Option<(&Formula, usize)>, upper: Option<(&Formula, usize)>| {
            let kind = bigop_sign_kind(base)?;
            let lower = lower.map(|(node, index)| ((*node).clone(), child_path(path, index)));
            let upper = upper.map(|(node, index)| ((*node).clone(), child_path(path, index)));
            Some(BigOpNode {
                kind,
                lower,
                upper,
                base_path: Some(child_path(path, 0)),
            })
        };
    match formula {
        Formula::Under(base, lower) => limits(base, Some((lower, 1)), None),
        Formula::Over(base, upper) => limits(base, None, Some((upper, 1))),
        Formula::UnderOver(base, lower, upper) => limits(base, Some((lower, 1)), Some((upper, 2))),
        Formula::Subscript(base, lower) => limits(base, Some((lower, 1)), None),
        Formula::Superscript(base, upper) => limits(base, None, Some((upper, 1))),
        Formula::SubSup(base, lower, upper) => limits(base, Some((lower, 1)), Some((upper, 2))),
        _ => {
            let kind = bigop_sign_kind(formula)?;
            Some(BigOpNode {
                kind,
                lower: None,
                upper: None,
                base_path: None,
            })
        }
    }
}

fn bigop_heading(kind: BigOpKind) -> String {
    match kind {
        BigOpKind::Sum => "sum".into(),
        BigOpKind::Product => "product".into(),
        BigOpKind::Integral(IntegralKind::Single) => "integral".into(),
        BigOpKind::Integral(IntegralKind::Double) => "double integral".into(),
        BigOpKind::Integral(IntegralKind::Triple) => "triple integral".into(),
        BigOpKind::Integral(IntegralKind::Contour) => "contour integral".into(),
        BigOpKind::Union => "union".into(),
        BigOpKind::Intersection => "intersection".into(),
        BigOpKind::Limit(word) => word.into(),
    }
}

fn bigop_reading(
    tokens: &[Token],
    index: usize,
    hi: usize,
    pending: &mut Vec<String>,
    mode: ReadMode,
) -> Option<Reading> {
    let token = &tokens[index];
    let node = bigop_node(token.formula, &token.path)?;
    let body = read_tokens(tokens, index + 1, hi, mode);
    let marks = start_marks(pending, token);
    let mut reading = compose_bigop(&node, body, true);
    reading.prepend_marks(&marks);
    Some(reading)
}

/// The heading and limits of a big operator, with its body when one follows:
/// "the sum from i equals 1 to n of i", "lim over x right arrow 0 of f of x",
/// or without a body "sum from i equals 1 to n" (SRE drops the article).
fn compose_bigop(node: &BigOpNode, body: Option<Reading>, allow_article: bool) -> Reading {
    let limit_kind = matches!(node.kind, BigOpKind::Limit(_));
    let mut reading = Reading::default();
    if allow_article && !limit_kind && body.is_some() {
        reading.push("the ");
    }
    if let Some(base_path) = &node.base_path {
        reading.mark(base_path);
    }
    reading.push(&bigop_heading(node.kind));
    let lower = node
        .lower
        .as_ref()
        .and_then(|(formula, path)| read(formula, path));
    let upper = node
        .upper
        .as_ref()
        .and_then(|(formula, path)| read(formula, path));
    let has_limits = lower.is_some() || upper.is_some();
    match (lower, upper) {
        (Some(lower), Some(upper)) => {
            if limit_kind {
                reading.push(" over ");
                reading.append(lower);
                reading.push(" and ");
                reading.append(upper);
            } else {
                reading.push(" from ");
                reading.append(lower);
                reading.push(" to ");
                reading.append(upper);
            }
        }
        (Some(lower), None) => {
            reading.push(" over ");
            reading.append(lower);
        }
        (None, Some(upper)) => {
            reading.push(" under ");
            reading.append(upper);
        }
        (None, None) => {}
    }
    if let Some(body) = body {
        if has_limits {
            reading.pause();
        }
        reading.push(" of ");
        reading.append(body);
    }
    reading
}

// ---------------------------------------------------------------------------
// Fractions, roots, scripts and accents.
// ---------------------------------------------------------------------------

fn fraction_reading(numerator: &Formula, denominator: &Formula, path: &str) -> Option<Reading> {
    let num_path = child_path(path, 0);
    let den_path = child_path(path, 1);
    if let Some((num_word, den_word)) = vulgar_reading(numerator, denominator) {
        let mut reading = Reading::default();
        reading.mark(&num_path);
        reading.push(&num_word);
        reading.mark(&den_path);
        reading.push(" ");
        reading.push(&den_word);
        return Some(reading);
    }
    let num = read(numerator, &num_path)?;
    let den = read(denominator, &den_path)?;
    if simple_formula(numerator) && simple_formula(denominator) {
        let mut reading = num;
        reading.push(" over ");
        reading.append(den);
        Some(reading)
    } else {
        let mut reading = Reading::words("the fraction with numerator ");
        reading.append(num);
        reading.pause();
        reading.push(" and denominator ");
        reading.append(den);
        Some(reading)
    }
}

/// The word pair of a ClearSpeak vulgar fraction: a numerator in 1..=19 over
/// a denominator word in 1..=10 ("one half", "three fourths", "two oneths").
fn vulgar_reading(numerator: &Formula, denominator: &Formula) -> Option<(String, String)> {
    let num = literal_integer(numerator)?;
    let den = literal_integer(denominator)?;
    if !(1..=19).contains(&num) || !(1..=10).contains(&den) {
        return None;
    }
    let num_word = number_word(num)?;
    let den_word = match den {
        1 => "oneth",
        2 => {
            if num == 1 {
                "half"
            } else {
                "halves"
            }
        }
        3 => "third",
        4 => "fourth",
        5 => "fifth",
        6 => "sixth",
        7 => "seventh",
        8 => "eighth",
        9 => "ninth",
        _ => "tenth",
    };
    let den_word = if num == 1 || den == 2 {
        den_word.to_owned()
    } else {
        format!("{den_word}s")
    };
    Some((num_word.to_owned(), den_word))
}

fn number_word(number: u32) -> Option<&'static str> {
    Some(match number {
        1 => "one",
        2 => "two",
        3 => "three",
        4 => "four",
        5 => "five",
        6 => "six",
        7 => "seven",
        8 => "eight",
        9 => "nine",
        10 => "ten",
        11 => "eleven",
        12 => "twelve",
        13 => "thirteen",
        14 => "fourteen",
        15 => "fifteen",
        16 => "sixteen",
        17 => "seventeen",
        18 => "eighteen",
        19 => "nineteen",
        _ => return None,
    })
}

fn ordinal_word(number: u32) -> String {
    match number {
        0 => "0".into(),
        1 => "first".into(),
        2 => "second".into(),
        3 => "third".into(),
        4 => "fourth".into(),
        5 => "fifth".into(),
        6 => "sixth".into(),
        7 => "seventh".into(),
        8 => "eighth".into(),
        9 => "ninth".into(),
        10 => "tenth".into(),
        n => numeric_ordinal(n),
    }
}

fn numeric_ordinal(number: u32) -> String {
    let last_two = number % 100;
    let suffix = if (11..=13).contains(&last_two) {
        "th"
    } else {
        match number % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        }
    };
    format!("{number}{suffix}")
}

/// The suffix a superscript adds after its base: ` squared`, ` cubed`,
/// ` to the n-th power`, ` to the negative 2 power` or
/// ` raised to the <expression> power`.
fn superscript_suffix(exponent: &Formula, exp_path: &str) -> Option<Reading> {
    if let Some(number) = literal_integer(exponent) {
        let mut reading = Reading::default();
        reading.mark(exp_path);
        match number {
            2 => reading.push(" squared"),
            3 => reading.push(" cubed"),
            _ => {
                reading.push(" to the ");
                reading.push(&ordinal_word(number));
                reading.push(" power");
            }
        }
        return Some(reading);
    }
    if let Some(number) = negative_integer(exponent) {
        let mut reading = Reading::default();
        reading.mark(exp_path);
        reading.push(&format!(" to the negative {number} power"));
        return Some(reading);
    }
    if let Some(word) = single_letter_word(exponent) {
        let mut reading = Reading::default();
        reading.mark(exp_path);
        reading.push(&format!(" to the {word}-th power"));
        return Some(reading);
    }
    let exp = read(exponent, exp_path)?;
    let mut reading = Reading::words(" raised to the ");
    reading.append(exp);
    reading.push(" power");
    Some(reading)
}

fn superscript_reading(base: &Formula, exponent: &Formula, path: &str) -> Option<Reading> {
    let mut reading = read(base, &child_path(path, 0))?;
    let suffix = superscript_suffix(exponent, &child_path(path, 1))?;
    reading.append(suffix);
    Some(reading)
}

fn subscript_reading(base: &Formula, subscript: &Formula, path: &str) -> Option<Reading> {
    let mut reading = read(base, &child_path(path, 0))?;
    reading.push(" sub ");
    reading.append(read(subscript, &child_path(path, 1))?);
    Some(reading)
}

fn subsup_reading(
    base: &Formula,
    subscript: &Formula,
    superscript: &Formula,
    path: &str,
) -> Option<Reading> {
    let mut reading = read(base, &child_path(path, 0))?;
    reading.push(" sub ");
    reading.append(read(subscript, &child_path(path, 1))?);
    reading.append(superscript_suffix(superscript, &child_path(path, 2))?);
    Some(reading)
}

fn sqrt_reading(radicand: &Formula, path: &str) -> Option<Reading> {
    let mut reading = Reading::words("the square root of ");
    reading.append(read(radicand, &child_path(path, 0))?);
    Some(reading)
}

fn root_reading(radicand: &Formula, index: &Formula, path: &str) -> Option<Reading> {
    let radicand = read(radicand, &child_path(path, 0))?;
    let index_path = child_path(path, 1);
    let words = if literal_integer(index) == Some(3) {
        Some("cube".to_owned())
    } else {
        ordinal_expression(index)
    };
    if let Some(words) = words {
        let mut reading = Reading::words("the ");
        reading.mark(&index_path);
        reading.push(&words);
        reading.push(" root of ");
        reading.append(radicand);
        return Some(reading);
    }
    let mut reading = Reading::words("the root of ");
    reading.append(radicand);
    reading.push(" with index ");
    reading.append(read(index, &index_path)?);
    Some(reading)
}

/// The ordinal spelling SRE gives a root index or exponent: numbers worded
/// to ten and suffixed after ("fourth", "the 21st"), single letters as
/// "n-th", and a compound expression by each part ("n-th plus first").
fn ordinal_expression(formula: &Formula) -> Option<String> {
    if let Some(number) = literal_integer(formula) {
        return Some(ordinal_word(number));
    }
    if let Some(number) = negative_integer(formula) {
        return Some(format!("negative {number}"));
    }
    if let Some(word) = single_letter_word(formula) {
        return Some(format!("{word}-th"));
    }
    if let Formula::Sequence(children) = formula {
        let mut words = String::new();
        let mut audible = false;
        for child in children {
            if is_silent(child) {
                continue;
            }
            let piece = if let Some(symbol) = operator_symbol(child) {
                spoken_operator(symbol, ReadMode::Normal)
            } else {
                ordinal_expression(child)?
            };
            if audible {
                words.push(' ');
            }
            words.push_str(&piece);
            audible = true;
        }
        if audible {
            return Some(words);
        }
    }
    None
}

fn accent_word(symbol: &str) -> Option<&'static str> {
    Some(match symbol {
        "^" => "hat",
        "\u{00af}" => "bar",
        "\u{2192}" => "right arrow",
        "\u{02d9}" => "dot above",
        "\u{00a8}" => "two dots",
        "~" => "tilde",
        "\u{02d8}" => "breve",
        "\u{02da}" => "ring above",
        "\u{2032}" => "prime",
        "\u{2033}" => "double prime",
        "\u{23de}" => "top brace",
        "\u{23df}" => "bottom brace",
        "_" => "bar",
        _ => return None,
    })
}

/// The accent content of an over/under node: either a single accent
/// operator, or a row that opens with an accent operator followed by its
/// limit ("bottom brace n").
fn accent_content(formula: &Formula) -> Option<(&'static str, Option<&Formula>)> {
    if let Formula::Operator(symbol) = formula {
        return accent_word(symbol).map(|word| (word, None));
    }
    if let Formula::Sequence(children) = formula {
        let significant: Vec<&Formula> =
            children.iter().filter(|child| !is_silent(child)).collect();
        if let [Formula::Operator(symbol), rest] = significant.as_slice() {
            if let Some(word) = accent_word(symbol) {
                return Some((word, Some(*rest)));
            }
        }
    }
    None
}

fn over_reading(base: &Formula, over: &Formula, path: &str) -> Option<Reading> {
    if let Some((word, limit)) = accent_content(over) {
        let mut reading = read(base, &child_path(path, 0))?;
        match limit {
            None => {
                reading.push(" ");
                reading.push(word);
            }
            Some(limit) => {
                reading.push(" with ");
                reading.push(word);
                reading.push(" ");
                reading.append(read(limit, &child_path(path, 1))?);
                reading.push(" above");
            }
        }
        return Some(reading);
    }
    let mut reading = read(base, &child_path(path, 0))?;
    reading.push(" with ");
    reading.append(read(over, &child_path(path, 1))?);
    reading.push(" above");
    Some(reading)
}

fn under_reading(base: &Formula, under: &Formula, path: &str) -> Option<Reading> {
    if let Some((word, limit)) = accent_content(under) {
        let mut reading = read(base, &child_path(path, 0))?;
        reading.push(" with ");
        reading.push(word);
        match limit {
            None => reading.push(" below"),
            Some(limit) => {
                reading.push(" ");
                reading.append(read(limit, &child_path(path, 1))?);
                reading.push(" below");
            }
        }
        return Some(reading);
    }
    let mut reading = read(base, &child_path(path, 0))?;
    reading.push(" with ");
    reading.append(read(under, &child_path(path, 1))?);
    reading.push(" below");
    Some(reading)
}

fn underover_reading(
    base: &Formula,
    under: &Formula,
    over: &Formula,
    path: &str,
) -> Option<Reading> {
    let mut reading = read(base, &child_path(path, 0))?;
    reading.push(" with ");
    reading.append(read(under, &child_path(path, 1))?);
    reading.push(" below and ");
    reading.append(read(over, &child_path(path, 2))?);
    reading.push(" above");
    Some(reading)
}

// ---------------------------------------------------------------------------
// Tables and matrices.
// ---------------------------------------------------------------------------

fn table_reading(
    rows: &[Vec<Formula>],
    style: &TableStyle,
    fenced: Option<FenceKind>,
    path: &str,
) -> Option<Reading> {
    if rows.is_empty() || rows.iter().all(|row| row.is_empty()) {
        return Some(Reading::words("an empty matrix"));
    }
    let row_count = rows.len();
    let columns = rows.iter().map(|row| row.len()).max().unwrap_or(0);
    let all_simple = rows.iter().all(|row| row.iter().all(simple_formula));
    let cell_readings = |row_index: usize| -> (Option<Reading>, Vec<Option<Reading>>) {
        let row_path = child_path(path, row_index);
        let label = style.labels.get(row_index).and_then(Option::as_ref);
        let label_reading = label.and_then(|label| read(label, &child_path(&row_path, 0)));
        let offset = usize::from(label.is_some());
        let cells = rows[row_index]
            .iter()
            .enumerate()
            .map(|(column, cell)| read(cell, &child_path(&row_path, column + offset)))
            .collect();
        (label_reading, cells)
    };
    match fenced {
        Some(_) => {
            if row_count == 1 && columns == 1 {
                let (label, cells) = cell_readings(0);
                let mut reading = Reading::words("the 1 by 1 matrix with entry ");
                if let Some(label) = label {
                    reading.append(label);
                    reading.push(" ");
                }
                if let Some(cell) = cells.into_iter().next().flatten() {
                    reading.append(cell);
                }
                return Some(reading);
            }
            if row_count == 1 {
                let mut reading = Reading::words("the 1 by ");
                reading.push(&columns.to_string());
                reading.push(" row matrix");
                let cells = cell_readings(0).1;
                for cell in cells.into_iter().flatten() {
                    reading.push(" ");
                    reading.append(cell);
                }
                return Some(reading);
            }
            if columns == 1 {
                let mut reading = Reading::words("the ");
                reading.push(&row_count.to_string());
                reading.push(" by 1 column matrix");
                for row_index in 0..row_count {
                    let (label, cells) = cell_readings(row_index);
                    if let Some(label) = label {
                        reading.push(" ");
                        reading.append(label);
                    }
                    if let Some(cell) = cells.into_iter().next().flatten() {
                        reading.push(" ");
                        reading.append(cell);
                    }
                }
                return Some(reading);
            }
            let mut reading = Reading::words("the ");
            reading.push(&row_count.to_string());
            reading.push(" by ");
            reading.push(&columns.to_string());
            reading.push(" matrix");
            reading.pause_long();
            for row_index in 0..row_count {
                let (label, cells) = cell_readings(row_index);
                reading.push(" Row ");
                reading.push(&(row_index + 1).to_string());
                reading.push(": ");
                if let Some(label) = label {
                    reading.append(label);
                    reading.push(" ");
                }
                let mut first = true;
                for (column, cell) in cells.into_iter().enumerate() {
                    let Some(cell) = cell else {
                        continue;
                    };
                    if !first {
                        reading.push(" ");
                    }
                    if !all_simple {
                        reading.push("Column ");
                        reading.push(&(column + 1).to_string());
                        reading.push(", ");
                    }
                    reading.append(cell);
                    first = false;
                    if column + 1 < columns {
                        reading.pause();
                    }
                }
            }
            Some(reading)
        }
        None => {
            let mut reading = Reading::words("");
            reading.push(&row_count.to_string());
            reading.push(" ");
            reading.push(&plural(row_count, "line", "lines"));
            for row_index in 0..row_count {
                let (label, cells) = cell_readings(row_index);
                reading.push(" Line ");
                reading.push(&(row_index + 1).to_string());
                reading.push(": ");
                if let Some(label) = label {
                    reading.append(label);
                    reading.push(" ");
                }
                let mut first = true;
                for cell in cells.into_iter().flatten() {
                    if !first {
                        reading.push(" ");
                    }
                    reading.append(cell);
                    first = false;
                }
            }
            Some(reading)
        }
    }
}

fn plural(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        one.to_owned()
    } else {
        many.to_owned()
    }
}

// ---------------------------------------------------------------------------
// Multi-scripts, stacks, long division, enclosures.
// ---------------------------------------------------------------------------

fn multiscripts_reading(
    base: &Formula,
    postscripts: &[ScriptPair],
    prescripts: Option<&[ScriptPair]>,
    path: &str,
) -> Option<Reading> {
    let mut reading = read(base, &child_path(path, 0))?;
    let prescript_offset = 1 + postscripts.len();
    if let Some(prescripts) = prescripts {
        for (index, pair) in prescripts.iter().enumerate() {
            if let Some(words) = pair_words(
                pair,
                "prescript",
                "superscript",
                &child_path(path, prescript_offset + index),
            ) {
                let mut combined = words;
                combined.push(" before ");
                combined.append(reading);
                reading = combined;
            }
        }
    }
    for (index, pair) in postscripts.iter().enumerate() {
        if let Some(words) = pair_words(
            pair,
            "subscript",
            "superscript",
            &child_path(path, 1 + index),
        ) {
            reading.push(" ");
            reading.append(words);
        }
    }
    Some(reading)
}

/// One multi-script pair read as words; `None` for a pair with neither side.
fn pair_words(pair: &ScriptPair, sub_word: &str, sup_word: &str, path: &str) -> Option<Reading> {
    match (
        pair.subscript
            .as_deref()
            .and_then(|side| read(side, &child_path(path, 0))),
        pair.superscript
            .as_deref()
            .and_then(|side| read(side, &child_path(path, 1))),
    ) {
        (Some(sub), Some(sup)) => {
            let mut reading = Reading::words("with ");
            reading.push(sub_word);
            reading.push(" ");
            reading.append(sub);
            reading.push(" and ");
            reading.push(sup_word);
            reading.push(" ");
            reading.append(sup);
            Some(reading)
        }
        (Some(sub), None) => {
            let mut reading = Reading::words("with ");
            reading.push(sub_word);
            reading.push(" ");
            reading.append(sub);
            Some(reading)
        }
        (None, Some(sup)) => {
            let mut reading = Reading::words("with ");
            reading.push(sup_word);
            reading.push(" ");
            reading.append(sup);
            Some(reading)
        }
        (None, None) => None,
    }
}

fn stack_reading(rows: &[StackRow], path: &str) -> Option<Reading> {
    let mut reading = Reading::words("a stack: ");
    let mut audible = false;
    for (index, row) in rows.iter().enumerate() {
        if let Some(part) = stack_row(row, &child_path(path, index)) {
            if audible {
                reading.push("; ");
            }
            reading.append(part);
            audible = true;
        }
    }
    audible.then_some(reading)
}

fn stack_row(row: &StackRow, path: &str) -> Option<Reading> {
    match row {
        StackRow::Cells { cells, .. } => join(cells, path),
        StackRow::Group { rows, .. } => {
            let mut reading = Reading::default();
            let mut audible = false;
            for (index, row) in rows.iter().enumerate() {
                if let Some(part) = stack_row(row, &child_path(path, index)) {
                    if audible {
                        reading.push("; ");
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
                    .and_then(|content| read(content, &child_path(path, index)))
                {
                    if audible {
                        reading.push(" ");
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

fn long_division_reading(division: &crate::LongDivision, path: &str) -> Option<Reading> {
    let mut reading = Reading::words("a long division");
    let mut parts = Vec::new();
    for (index, node) in division.children.iter().enumerate() {
        if let Some(part) = read(node, &child_path(path, index)) {
            parts.push(part);
        }
    }
    if parts.is_empty() {
        return Some(reading);
    }
    reading.push(": ");
    for (index, part) in parts.into_iter().enumerate() {
        if index > 0 {
            reading.push(", ");
        }
        reading.append(part);
    }
    Some(reading)
}

fn join(children: &[Formula], path: &str) -> Option<Reading> {
    let mut reading = Reading::default();
    let mut audible = false;
    for (index, node) in children.iter().enumerate() {
        if let Some(part) = read(node, &child_path(path, index)) {
            if audible {
                reading.push(" ");
            }
            reading.append(part);
            audible = true;
        }
    }
    audible.then_some(reading)
}

fn enclosure_reading(notation: &str, content: &Formula, path: &str) -> Option<Reading> {
    let content = read(content, &child_path(path, 0))?;
    let notation = notation.trim();
    if notation.is_empty() {
        return Some(content);
    }
    let mut reading = Reading::default();
    if notation.split_whitespace().any(|word| {
        matches!(
            word,
            "updiagonalstrike" | "downdiagonalstrike" | "horizontalstrike" | "verticalstrike"
        )
    }) {
        reading.push("crossed out ");
        reading.append(content);
        return Some(reading);
    }
    reading.push("enclosed with ");
    reading.push(notation);
    reading.push(" ");
    reading.append(content);
    Some(reading)
}

// ---------------------------------------------------------------------------
// Symbols and operators.
// ---------------------------------------------------------------------------

fn symbol_reading(text: &str) -> Option<Reading> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(word) = function_word(trimmed) {
        let mut reading = Reading::default();
        reading.token(&word);
        return Some(reading);
    }
    if let Some(word) = symbol_name(trimmed) {
        let mut reading = Reading::default();
        reading.token(word);
        return Some(reading);
    }
    let mut reading = Reading::default();
    reading.token(trimmed);
    Some(reading)
}

/// The spoken name of a single Greek letter or symbol character (SRE's
/// English mathmap).
fn symbol_name(symbol: &str) -> Option<&'static str> {
    Some(match symbol {
        "\u{3b1}" => "alpha",
        "\u{3b2}" => "beta",
        "\u{3b3}" => "gamma",
        "\u{3b4}" => "delta",
        "\u{3b5}" | "\u{3f5}" => "epsilon",
        "\u{3b6}" => "zeta",
        "\u{3b7}" => "eta",
        "\u{3b8}" | "\u{3d1}" => "theta",
        "\u{3b9}" => "iota",
        "\u{3ba}" | "\u{3f0}" => "kappa",
        "\u{3bb}" => "lamda",
        "\u{3bc}" => "mu",
        "\u{3bd}" => "nu",
        "\u{3be}" => "xi",
        "\u{3bf}" => "omicron",
        "\u{3c0}" | "\u{3d6}" => "pi",
        "\u{3c1}" | "\u{3f1}" => "rho",
        "\u{3c2}" => "final sigma",
        "\u{3c3}" => "sigma",
        "\u{3c4}" => "tau",
        "\u{3c5}" => "upsilon",
        "\u{3c6}" | "\u{3d5}" => "phi",
        "\u{3c7}" => "chi",
        "\u{3c8}" => "psi",
        "\u{3c9}" => "omega",
        "\u{391}" => "Alpha",
        "\u{392}" => "Beta",
        "\u{393}" => "Gamma",
        "\u{394}" => "triangle",
        "\u{395}" => "Epsilon",
        "\u{396}" => "Zeta",
        "\u{397}" => "Eta",
        "\u{398}" => "Theta",
        "\u{399}" => "Iota",
        "\u{39a}" => "Kappa",
        "\u{39b}" => "Lamda",
        "\u{39c}" => "Mu",
        "\u{39d}" => "Nu",
        "\u{39e}" => "Xi",
        "\u{39f}" => "Omicron",
        "\u{3a0}" => "Pi",
        "\u{3a1}" => "Rho",
        "\u{3a3}" => "Sigma",
        "\u{3a4}" => "Tau",
        "\u{3a5}" => "Upsilon",
        "\u{3a6}" => "Phi",
        "\u{3a7}" => "Chi",
        "\u{3a8}" => "Psi",
        "\u{3a9}" => "Omega",
        "\u{2202}" => "partial differential",
        "\u{2207}" => "nabla",
        "\u{221e}" => "infinity",
        "\u{2205}" => "empty set",
        "\u{00b0}" => "degree",
        "\u{2032}" | "'" => "prime",
        "\u{2033}" => "double prime",
        "\u{210f}" => "h bar",
        "\u{2135}" => "first transfinite cardinal",
        "\u{2026}" | "\u{22ef}" => "dot dot dot",
        "\u{22ee}" => "vertical ellipsis",
        "\u{22f1}" => "down right diagonal ellipsis",
        "\u{2218}" => "composed with",
        "\u{2225}" => "parallel to",
        "\u{22a5}" => "up tack",
        _ => return None,
    })
}

/// An operator's word, with a pause after a relation or a binary operator.
fn operator_reading(symbol: &str, mode: ReadMode) -> Option<Reading> {
    let word = spoken_operator(symbol, mode);
    if word.is_empty() {
        return None;
    }
    let mut reading = Reading::words(&word);
    if mode == ReadMode::Normal && pauses_after(symbol) {
        reading.pause();
    }
    Some(reading)
}

fn operator_symbol(formula: &Formula) -> Option<&str> {
    match formula {
        Formula::Operator(symbol) => Some(symbol.as_str()),
        _ => None,
    }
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
            | "\u{228a}"
            | "\u{228b}"
            | "\u{2284}"
            | "\u{2192}"
            | "\u{2190}"
            | "\u{21d2}"
            | "\u{21d4}"
            | "\u{21a6}"
            | "\u{221d}"
            | "+"
            | "-"
            | "\u{2212}"
            | "\u{00b1}"
            | "\u{2213}"
            | "\u{00d7}"
            | "\u{00b7}"
            | "\u{22c5}"
            | "\u{00f7}"
            | "/"
            | "\u{222a}"
            | "\u{2229}"
            | "\u{2216}"
    )
}

/// The spoken word of an operator symbol: the common mathematical operators
/// read as English (SRE's English clearspeak symbol names), anything else
/// read as the symbol itself.
fn spoken_operator(symbol: &str, mode: ReadMode) -> String {
    if mode == ReadMode::SetBinding {
        match symbol {
            "\u{2208}" => return "in".into(),
            "\u{2209}" => return "not in".into(),
            _ => {}
        }
    }
    let word = match symbol {
        "+" => "plus",
        "-" | "\u{2212}" => "minus",
        "\u{00b1}" => "plus or minus",
        "\u{2213}" => "minus or plus",
        "\u{00d7}" | "\u{00b7}" | "\u{22c5}" => "times",
        "\u{2219}" => "bullet",
        "\u{00f7}" | "/" => "divided by",
        "=" => "equals",
        "\u{2260}" => "is not equal to",
        "\u{2248}" => "almost equals",
        "\u{2261}" => "is identical to",
        "<" => "is less than",
        ">" => "is greater than",
        "\u{2264}" => "is less than or equal to",
        "\u{2265}" => "is greater than or equal to",
        "\u{2208}" => "is a member of",
        "\u{2209}" => "is not a member of",
        "\u{2282}" => "subset of",
        "\u{2286}" => "subset of or equal to",
        "\u{2283}" => "superset of",
        "\u{2287}" => "superset of or equal to",
        "\u{228a}" => "subset of or not equals",
        "\u{228b}" => "superset of or not equals",
        "\u{2284}" => "not a subset of",
        "\u{222a}" => "union",
        "\u{2229}" => "intersection",
        "\u{2216}" => "set minus",
        "\u{2211}" => "sum",
        "\u{220f}" => "product",
        "\u{222b}" => "integral",
        "\u{222c}" => "double integral",
        "\u{222d}" => "triple integral",
        "\u{222e}" => "contour integral",
        "\u{2202}" => "partial differential",
        "\u{2207}" => "nabla",
        "\u{221e}" => "infinity",
        "\u{2192}" => "right arrow",
        "\u{2190}" => "left arrow",
        "\u{21d2}" => "right double arrow",
        "\u{21d4}" => "left right double arrow",
        "\u{21a6}" => "maps to",
        "\u{2200}" => "for all",
        "\u{2203}" => "there exists",
        "\u{2205}" => "empty set",
        "\u{2026}" | "\u{22ef}" => "dot dot dot",
        "\u{22ee}" => "vertical ellipsis",
        "\u{22f1}" => "down right diagonal ellipsis",
        "%" => "percent",
        "!" => "factorial",
        "*" => "asterisk",
        "(" => "open paren",
        ")" => "close paren",
        "[" => "open bracket",
        "]" => "close bracket",
        "{" => "open brace",
        "}" => "close brace",
        "|" | "\u{2223}" => "vertical bar",
        "\u{2016}" => "double vertical bar",
        "\u{2225}" => "parallel to",
        "\u{22a5}" => "up tack",
        "\u{221d}" => "proportional to",
        "\u{2218}" => "composed with",
        "," => "comma",
        "." => "period",
        ":" => "colon",
        ";" => "semicolon",
        "?" => "question mark",
        "'" | "\u{2032}" => "prime",
        "\u{2033}" => "double prime",
        "\u{00b0}" => "degree",
        "\"" => "quotation mark",
        // Invisible operators (function application, invisible times, separator,
        // invisible plus) carry no spoken content.
        "\u{2061}" | "\u{2062}" | "\u{2063}" | "\u{2064}" => "",
        _ => return symbol.to_owned(),
    };
    word.to_owned()
}

// ---------------------------------------------------------------------------
// Simple operands: SRE's `clearspeak:simple` annotation.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum AtomClass {
    /// An identifier letter.
    El,
    /// A number literal or a vulgar fraction.
    Sl,
}

fn plain_symbol(formula: &Formula) -> Option<&str> {
    match formula {
        Formula::Symbol(text) | Formula::Text(text) => Some(text.trim()),
        Formula::Styled { content, .. } => plain_symbol(content),
        Formula::Sequence(children) => {
            let mut found = None;
            for child in children {
                if is_silent(child) {
                    continue;
                }
                if found.is_some() {
                    return None;
                }
                found = plain_symbol(child);
                found?;
            }
            found
        }
        _ => None,
    }
}

fn literal_integer(formula: &Formula) -> Option<u32> {
    let text = plain_symbol(formula)?;
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn is_number_literal(text: &str) -> bool {
    let mut digits = false;
    let mut dots = 0;
    for character in text.chars() {
        if character.is_ascii_digit() {
            digits = true;
        } else if character == '.' && dots == 0 {
            dots += 1;
        } else {
            return false;
        }
    }
    digits
}

fn negative_integer(formula: &Formula) -> Option<u32> {
    if let Some(text) = plain_symbol(formula) {
        if let Some(rest) = text.strip_prefix('-') {
            if !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit()) {
                return rest.parse().ok();
            }
        }
    }
    if let Formula::Sequence(children) = formula {
        let significant: Vec<&Formula> =
            children.iter().filter(|child| !is_silent(child)).collect();
        if let [Formula::Operator(sign), rest] = significant.as_slice() {
            if matches!(sign.as_str(), "-" | "\u{2212}") {
                return literal_integer(rest);
            }
        }
    }
    None
}

fn single_letter_word(formula: &Formula) -> Option<String> {
    let text = plain_symbol(formula)?;
    if text.chars().count() != 1 {
        return None;
    }
    let character = text.chars().next()?;
    if !character.is_alphabetic() {
        return None;
    }
    if character.is_ascii_alphabetic() {
        Some(text.to_owned())
    } else {
        symbol_name(text).map(str::to_owned)
    }
}

fn subscript_simple(base: &Formula, subscript: &Formula) -> bool {
    let base_text = match plain_symbol(base) {
        Some(text) if text.chars().count() == 1 => text,
        _ => return false,
    };
    if !base_text.chars().next().is_some_and(|c| c.is_alphabetic()) {
        return false;
    }
    if literal_integer(subscript).is_some() {
        return true;
    }
    // SRE also annotates an implicit product of integers and identifiers as
    // simple; the typed model only carries that as a plain row.
    if let Formula::Sequence(children) = subscript {
        let significant: Vec<&Formula> = children.iter().filter(|c| !is_silent(c)).collect();
        if significant.is_empty() {
            return false;
        }
        return significant.iter().all(|child| {
            literal_integer(child).is_some()
                || plain_symbol(child).is_some_and(|text| {
                    text.chars().count() == 1
                        && text.chars().next().is_some_and(|c| c.is_alphabetic())
                })
        });
    }
    false
}

fn simple_formula(formula: &Formula) -> bool {
    match formula {
        Formula::Symbol(text) | Formula::Text(text) => {
            let trimmed = text.trim();
            is_number_literal(trimmed)
                || (trimmed.chars().count() == 1
                    && trimmed.chars().next().is_some_and(|c| c.is_alphabetic()))
        }
        Formula::Fraction(numerator, denominator)
        | Formula::FractionNoBar(numerator, denominator)
        | Formula::Bevelled(numerator, denominator) => {
            vulgar_reading(numerator, denominator).is_some()
        }
        Formula::Subscript(base, subscript) => subscript_simple(base, subscript),
        Formula::Styled { content, .. } => simple_formula(content),
        Formula::PaddedBox { content, .. } => simple_range_of_children(content),
        Formula::Sequence(children)
        | Formula::Style(children)
        | Formula::ErrorGroup(children)
        | Formula::Padded(children) => simple_range_of_children(children),
        _ => false,
    }
}

fn simple_range_of_children(children: &[Formula]) -> bool {
    let mut tokens = Vec::new();
    let mut marks = Vec::new();
    expand_children(children, "", &mut marks, &mut tokens);
    range_simple(&tokens, 0, tokens.len())
}

fn token_atom_class(token: &Token) -> Option<AtomClass> {
    if is_vulgar_fraction(token.formula) {
        return Some(AtomClass::Sl);
    }
    match token.formula {
        Formula::Symbol(text) | Formula::Text(text) => {
            let trimmed = text.trim();
            if is_number_literal(trimmed) {
                Some(AtomClass::Sl)
            } else if trimmed.chars().count() == 1
                && trimmed.chars().next().is_some_and(|c| c.is_alphabetic())
            {
                Some(AtomClass::El)
            } else {
                None
            }
        }
        Formula::Subscript(base, subscript) => {
            subscript_simple(base, subscript).then_some(AtomClass::El)
        }
        _ => None,
    }
}

fn range_simple(tokens: &[Token], lo: usize, hi: usize) -> bool {
    let mut atoms: Vec<AtomClass> = Vec::new();
    let mut index = lo;
    let mut first = true;
    while index < hi {
        let token = &tokens[index];
        if is_silent(token.formula) || is_invisible_token(token) {
            index += 1;
            continue;
        }
        if let Some(symbol) = token_operator(token) {
            if first && matches!(symbol, "-" | "\u{2212}") {
                first = false;
                index += 1;
                continue;
            }
            return false;
        }
        first = false;
        if let Some(application) = application_bounds(tokens, index, hi) {
            if !application.arg_simple {
                return false;
            }
            atoms.push(AtomClass::El);
            index = application.next;
            continue;
        }
        match token_atom_class(token) {
            Some(class) => {
                atoms.push(class);
                index += 1;
            }
            None => return false,
        }
    }
    matches!(
        atoms.as_slice(),
        [_] | [_, AtomClass::El] | [AtomClass::Sl, AtomClass::El, AtomClass::El]
    )
}

// ---------------------------------------------------------------------------
// Euro Braille (SRE 5's `euro` braille code, MathJax 4.1.3's braille output).
// ---------------------------------------------------------------------------

/// The Euro Braille transcription of a formula, or `None` when it has no
/// transcribable content (rs#364). The cells come from SRE's `euro`
/// character tables; structural words follow the SRE transcriber's spelling
/// of the corresponding construct (`frac`, `sqrt`, scripts, matrix
/// environments), and symbols SRE's euro table has no cell for are spelled
/// as their command (`\le`, `\ne`, `\theta`, ...), as SRE transcribes a TeX
/// source. A model carries no source syntax, so source-only details (thin
/// spaces, `\left`, the spelling variant of a symbol) do not appear.
pub fn braille(formula: &Formula) -> Option<String> {
    let mut out = BrailleOut::default();
    transcript(formula, &mut out);
    (!out.text.is_empty()).then_some(out.text)
}

#[derive(Default)]
struct BrailleOut {
    text: String,
    /// The previous token was a command (⡌ + name): a following letter or
    /// command takes a blank cell before it, as SRE's transcriber spaces
    /// commands from letters.
    last_command: bool,
    /// The previous token was a structural marker (`^`, `_`, `{`, `}`): the
    /// next character takes no operator space.
    last_special: bool,
}

impl BrailleOut {
    fn blank(&mut self) {
        self.text.push('\u{2800}');
    }
    fn command(&mut self, name: &str) {
        if self.last_special {
            self.last_special = false;
        } else if self.last_command {
            self.blank();
        }
        self.text.push('\u{284c}');
        for character in name.chars() {
            if let Some(cell) = euro_cell(character) {
                self.text.push(cell);
            }
        }
        self.last_command = true;
    }
    fn character(&mut self, character: char) {
        let Some(cell) = euro_cell(character) else {
            return;
        };
        if character.is_ascii_alphanumeric() {
            if self.last_command {
                self.blank();
                self.last_command = false;
            } else if self.last_special {
                self.last_special = false;
            }
            self.text.push(cell);
        } else if matches!(character, '^' | '_' | '{' | '}') {
            self.last_special = true;
            self.last_command = false;
            self.text.push(cell);
        } else if matches!(character, '+' | '-' | '=' | '<' | '>' | ':' | '/' | '%') {
            if self.last_special {
                self.last_special = false;
            } else {
                self.blank();
            }
            self.text.push(cell);
            self.last_command = false;
        } else {
            if self.last_special {
                self.last_special = false;
            }
            self.text.push(cell);
            self.last_command = false;
        }
    }
    /// The `\\` row break: two command-signs, then the next letter is spaced.
    fn row_break(&mut self) {
        if self.last_special {
            self.last_special = false;
        } else if self.last_command {
            self.blank();
        }
        self.text.push('\u{284c}');
        self.text.push('\u{284c}');
        self.last_command = true;
    }
}

fn transcript(formula: &Formula, out: &mut BrailleOut) {
    match formula {
        Formula::Sequence(children)
        | Formula::Style(children)
        | Formula::ErrorGroup(children)
        | Formula::Padded(children) => transcript_children(children, out),
        Formula::Styled { content, .. } => transcript(content, out),
        Formula::PaddedBox { content, .. } => transcript_children(content, out),
        Formula::Phantom(_) | Formula::Space(..) => {}
        Formula::Fraction(numerator, denominator)
        | Formula::FractionNoBar(numerator, denominator)
        | Formula::Bevelled(numerator, denominator) => {
            out.command("frac");
            out.character('{');
            transcript(numerator, out);
            out.character('}');
            out.character('{');
            transcript(denominator, out);
            out.character('}');
        }
        Formula::Under(base, lower) if bigop_sign_kind(base).is_some() => {
            transcript(base, out);
            script(out, '_', lower);
        }
        Formula::Over(base, upper) if bigop_sign_kind(base).is_some() => {
            transcript(base, out);
            script(out, '^', upper);
        }
        Formula::UnderOver(base, lower, upper) if bigop_sign_kind(base).is_some() => {
            transcript(base, out);
            script(out, '_', lower);
            script(out, '^', upper);
        }
        Formula::Superscript(base, exponent) if bigop_sign_kind(base).is_some() => {
            transcript(base, out);
            script(out, '^', exponent);
        }
        Formula::Subscript(base, subscript) if bigop_sign_kind(base).is_some() => {
            transcript(base, out);
            script(out, '_', subscript);
        }
        Formula::SubSup(base, lower, upper) if bigop_sign_kind(base).is_some() => {
            transcript(base, out);
            script(out, '_', lower);
            script(out, '^', upper);
        }
        Formula::Superscript(base, exponent) => {
            transcript(base, out);
            script(out, '^', exponent);
        }
        Formula::Subscript(base, subscript) => {
            transcript(base, out);
            script(out, '_', subscript);
        }
        Formula::SubSup(base, subscript, superscript) => {
            transcript(base, out);
            script(out, '_', subscript);
            script(out, '^', superscript);
        }
        Formula::MultiScripts {
            base,
            postscripts,
            prescripts,
        } => {
            if let Some(prescripts) = prescripts {
                for pair in prescripts {
                    if let Some(subscript) = &pair.subscript {
                        script(out, '_', subscript);
                    }
                    if let Some(superscript) = &pair.superscript {
                        script(out, '^', superscript);
                    }
                }
            }
            transcript(base, out);
            for pair in postscripts {
                if let Some(subscript) = &pair.subscript {
                    script(out, '_', subscript);
                }
                if let Some(superscript) = &pair.superscript {
                    script(out, '^', superscript);
                }
            }
        }
        Formula::Sqrt(radicand) => {
            out.command("sqrt");
            out.character('{');
            transcript(radicand, out);
            out.character('}');
        }
        Formula::Root(radicand, index) => {
            out.command("sqrt");
            out.character('[');
            transcript(index, out);
            out.character(']');
            out.character('{');
            transcript(radicand, out);
            out.character('}');
        }
        Formula::Under(base, under) => {
            if let Some(command) = accent_command(under) {
                out.command(command);
                out.character('{');
                transcript(base, out);
                out.character('}');
            } else {
                transcript(base, out);
                transcript(under, out);
            }
        }
        Formula::Over(base, over) => {
            if let Some(command) = accent_command(over) {
                out.command(command);
                out.character('{');
                transcript(base, out);
                out.character('}');
            } else {
                transcript(base, out);
                transcript(over, out);
            }
        }
        Formula::UnderOver(base, under, over) => {
            transcript(base, out);
            transcript(under, out);
            transcript(over, out);
        }
        Formula::Table(rows, _) => braille_table(rows, "matrix", out),
        Formula::Stack(_, rows) => {
            for row in rows {
                match row {
                    StackRow::Cells { cells, .. } => transcript_children(cells, out),
                    StackRow::Group { rows, .. } => {
                        for row in rows {
                            if let StackRow::Cells { cells, .. } = row {
                                transcript_children(cells, out);
                            }
                        }
                    }
                    StackRow::Carries { cells, .. } => {
                        for cell in cells {
                            if let Some(content) = &cell.content {
                                transcript(content, out);
                            }
                        }
                    }
                    StackRow::Line { .. } => {}
                }
            }
        }
        Formula::LongDivision(division) => transcript_children(&division.children, out),
        Formula::MathChoice { display, .. } => transcript(display, out),
        Formula::LineBreak { content, .. } => {
            if let Some(content) = content {
                transcript(content, out);
            }
        }
        Formula::StringLiteral { text, .. } => {
            for character in text.trim().chars() {
                out.character(character);
            }
        }
        Formula::Menclose { content, .. } => transcript(content, out),
        Formula::Operator(symbol) => transcript_operator(symbol, out),
        Formula::Symbol(symbol) | Formula::Text(symbol) => transcript_word(symbol, out),
    }
}

fn script(out: &mut BrailleOut, marker: char, content: &Formula) {
    out.character(marker);
    if single_script_token(content) {
        transcript(content, out);
    } else {
        out.character('{');
        transcript(content, out);
        out.character('}');
    }
}

fn single_script_token(formula: &Formula) -> bool {
    match formula {
        Formula::Symbol(text) | Formula::Text(text) => text.trim().chars().count() == 1,
        Formula::Styled { content, .. } => single_script_token(content),
        _ => false,
    }
}

fn transcript_children(children: &[Formula], out: &mut BrailleOut) {
    let mut index = 0;
    while index < children.len() {
        if let Some((env, close)) = matrix_environment(children, index) {
            braille_table_from(&children[index + 1], env, out);
            index = close + 1;
            continue;
        }
        transcript(&children[index], out);
        index += 1;
    }
}

/// A fenced table inside a row: the open fence, the table, and its matching
/// close become the environment SRE's TeX spelling names.
fn matrix_environment(children: &[Formula], index: usize) -> Option<(&'static str, usize)> {
    let Formula::Operator(open) = &children[index] else {
        return None;
    };
    let (kind, is_open) = fence_kind(open)?;
    if !is_open {
        return None;
    }
    let env = match kind {
        FenceKind::Paren => "pmatrix",
        FenceKind::Bracket => "bmatrix",
        FenceKind::Bar => "vmatrix",
        FenceKind::DoubleBar => "Vmatrix",
        FenceKind::Brace => "Bmatrix",
        _ => return None,
    };
    if !matches!(children.get(index + 1), Some(Formula::Table(..))) {
        return None;
    }
    let Some(Formula::Operator(close)) = children.get(index + 2) else {
        return None;
    };
    let close_kind = fence_kind(close)?;
    let close_matches = close_kind.0 == kind
        && (!close_kind.1 || matches!(kind, FenceKind::Bar | FenceKind::DoubleBar));
    close_matches.then_some((env, index + 2))
}

fn braille_table_from(formula: &Formula, env: &str, out: &mut BrailleOut) {
    if let Formula::Table(rows, _) = formula {
        braille_table(rows, env, out);
    }
}

fn braille_table(rows: &[Vec<Formula>], env: &str, out: &mut BrailleOut) {
    out.command("begin");
    out.character('{');
    for character in env.chars() {
        out.character(character);
    }
    out.character('}');
    for (row_index, row) in rows.iter().enumerate() {
        if row_index > 0 {
            out.row_break();
        }
        for (column_index, cell) in row.iter().enumerate() {
            if column_index > 0 {
                out.character('&');
            }
            transcript(cell, out);
        }
    }
    out.command("end");
    out.character('{');
    for character in env.chars() {
        out.character(character);
    }
    out.character('}');
}

fn accent_command(formula: &Formula) -> Option<&'static str> {
    let symbol = match formula {
        Formula::Operator(symbol) => symbol.as_str(),
        Formula::Sequence(children) => {
            let significant: Vec<&Formula> =
                children.iter().filter(|child| !is_silent(child)).collect();
            match significant.as_slice() {
                [Formula::Operator(symbol)] => symbol.as_str(),
                _ => return None,
            }
        }
        _ => return None,
    };
    match symbol {
        "^" => Some("hat"),
        "\u{00af}" => Some("bar"),
        "\u{2192}" => Some("vec"),
        "\u{02d9}" => Some("dot"),
        "\u{00a8}" => Some("ddot"),
        "~" => Some("tilde"),
        "\u{02d8}" => Some("breve"),
        "\u{02da}" => Some("ring"),
        "\u{23de}" => Some("overbrace"),
        "\u{23df}" => Some("underbrace"),
        "_" => Some("underline"),
        _ => None,
    }
}

fn transcript_word(text: &str, out: &mut BrailleOut) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return;
    }
    if function_word(trimmed).is_some() {
        // A named function is the command of its name (SRE's TeX spelling).
        let lower = trimmed.to_ascii_lowercase();
        if function_spec(&lower).is_some() {
            out.command(&lower);
            return;
        }
    }
    if let Some(command) = symbol_command(trimmed) {
        out.command(command);
        return;
    }
    // Greek letters and other single symbols with a command spelling.
    if trimmed.chars().count() == 1 {
        if let Some(command) = char_command(trimmed) {
            out.command(command);
            return;
        }
    }
    for character in trimmed.chars() {
        out.character(character);
    }
}

fn transcript_operator(symbol: &str, out: &mut BrailleOut) {
    if is_invisible_operator(symbol) {
        return;
    }
    if symbol == "\u{00b7}" || symbol == "\u{22c5}" {
        // SRE's euro transcriber maps \cdot to "*": the asterisk cell.
        out.character('*');
        return;
    }
    if let Some(command) = symbol_command(symbol) {
        out.command(command);
        return;
    }
    if symbol.chars().count() == 1 {
        if let Some(command) = char_command(symbol) {
            out.command(command);
            return;
        }
    }
    for character in symbol.chars() {
        out.character(character);
    }
}

fn symbol_command(symbol: &str) -> Option<&'static str> {
    Some(match symbol {
        "\u{2264}" => "le",
        "\u{2265}" => "ge",
        "\u{2260}" => "ne",
        "\u{2248}" => "approx",
        "\u{2261}" => "equiv",
        "\u{2208}" => "in",
        "\u{2209}" => "notin",
        "\u{2282}" => "subset",
        "\u{2286}" => "subseteq",
        "\u{2283}" => "supset",
        "\u{2287}" => "supseteq",
        "\u{228a}" => "subsetneq",
        "\u{228b}" => "supsetneq",
        "\u{2284}" => "nsubset",
        "\u{222a}" => "cup",
        "\u{2229}" => "cap",
        "\u{2216}" => "setminus",
        "\u{2205}" => "emptyset",
        "\u{221e}" => "infty",
        "\u{2192}" => "to",
        "\u{2190}" => "leftarrow",
        "\u{21d2}" => "Rightarrow",
        "\u{21d4}" => "Leftrightarrow",
        "\u{21a6}" => "mapsto",
        "\u{2202}" => "partial",
        "\u{2207}" => "nabla",
        "\u{00b1}" => "pm",
        "\u{2213}" => "mp",
        "\u{00d7}" => "times",
        "\u{00f7}" => "div",
        "\u{2211}" => "sum",
        "\u{220f}" => "prod",
        "\u{222b}" => "int",
        "\u{222c}" => "iint",
        "\u{222d}" => "iiint",
        "\u{222e}" => "oint",
        "\u{22c3}" => "bigcup",
        "\u{22c2}" => "bigcap",
        "\u{2026}" => "ldots",
        "\u{22ef}" => "cdots",
        "\u{22ee}" => "vdots",
        "\u{22f1}" => "ddots",
        "\u{221d}" => "propto",
        "\u{22a5}" => "perp",
        "\u{2225}" => "parallel",
        "\u{2200}" => "forall",
        "\u{2203}" => "exists",
        "\u{2032}" | "'" => "prime",
        "\u{2218}" => "circ",
        "\u{2220}" => "angle",
        "\u{210f}" => "hbar",
        "\u{2135}" => "aleph",
        _ => return None,
    })
}

fn char_command(symbol: &str) -> Option<&'static str> {
    Some(match symbol {
        "\u{3b1}" => "alpha",
        "\u{3b2}" => "beta",
        "\u{3b3}" => "gamma",
        "\u{3b4}" => "delta",
        "\u{3b5}" | "\u{3f5}" => "epsilon",
        "\u{3b6}" => "zeta",
        "\u{3b7}" => "eta",
        "\u{3b8}" => "theta",
        "\u{3b9}" => "iota",
        "\u{3ba}" => "kappa",
        "\u{3bb}" => "lambda",
        "\u{3bc}" => "mu",
        "\u{3bd}" => "nu",
        "\u{3be}" => "xi",
        "\u{3bf}" => "omicron",
        "\u{3c0}" => "pi",
        "\u{3c1}" => "rho",
        "\u{3c2}" => "varsigma",
        "\u{3c3}" => "sigma",
        "\u{3c4}" => "tau",
        "\u{3c5}" => "upsilon",
        "\u{3c6}" => "phi",
        "\u{3c7}" => "chi",
        "\u{3c8}" => "psi",
        "\u{3c9}" => "omega",
        "\u{3d1}" => "vartheta",
        "\u{3d5}" => "varphi",
        "\u{3d6}" => "varpi",
        "\u{3f0}" => "varkappa",
        "\u{3f1}" => "varrho",
        "\u{393}" => "Gamma",
        "\u{394}" => "Delta",
        "\u{398}" => "Theta",
        "\u{39b}" => "Lambda",
        "\u{39e}" => "Xi",
        "\u{3a0}" => "Pi",
        "\u{3a3}" => "Sigma",
        "\u{3a5}" => "Upsilon",
        "\u{3a6}" => "Phi",
        "\u{3a8}" => "Psi",
        "\u{3a9}" => "Omega",
        _ => return None,
    })
}

/// SRE's `euro` character table: ASCII printable, Euro Braille's math
/// symbols, and the 8-dot Greek letters of its `euro/characters/Greek`
/// map (lowercase with the upper-dot cell, uppercase with the upper cell).
fn euro_cell(character: char) -> Option<char> {
    Some(match character {
        ' ' => '\u{2800}',
        '!' => '\u{2810}',
        '"' => '\u{2808}',
        '#' => '\u{283c}',
        '$' => '\u{2828}',
        '%' => '\u{283f}',
        '&' => '\u{282f}',
        '\'' => '\u{2820}',
        '(' => '\u{2826}',
        ')' => '\u{2834}',
        '*' => '\u{2814}',
        '+' => '\u{2816}',
        ',' => '\u{2802}',
        '-' => '\u{2824}',
        '.' => '\u{2804}',
        '/' => '\u{2832}',
        '0' => '\u{282c}',
        '1' => '\u{2821}',
        '2' => '\u{2823}',
        '3' => '\u{2829}',
        '4' => '\u{2839}',
        '5' => '\u{2831}',
        '6' => '\u{282b}',
        '7' => '\u{283b}',
        '8' => '\u{2833}',
        '9' => '\u{282a}',
        ':' => '\u{2812}',
        ';' => '\u{2806}',
        '<' => '\u{2830}',
        '=' => '\u{2836}',
        '>' => '\u{2818}',
        '?' => '\u{2822}',
        '@' => '\u{285c}',
        '[' => '\u{2877}',
        '\\' => '\u{284c}',
        ']' => '\u{287e}',
        '^' => '\u{286e}',
        '_' => '\u{2878}',
        '`' => '\u{281c}',
        '{' => '\u{2837}',
        '|' => '\u{280c}',
        '}' => '\u{283e}',
        '~' => '\u{282e}',
        '\u{00b0}' => '\u{28b8}',
        '\u{00b1}' => '\u{28d6}',
        '\u{00b7}' => '\u{2844}',
        '\u{00d7}' => '\u{288e}',
        '\u{00f7}' => '\u{28f3}',
        '\u{2013}' => '\u{28a4}',
        '\u{2014}' => '\u{2824}',
        '\u{2026}' => '\u{2886}',
        '\u{20ac}' => '\u{2858}',
        '\u{2219}' => '\u{2888}',
        '\u{221a}' => '\u{2869}',
        '\u{221e}' => '\u{28ee}',
        '\u{2229}' => '\u{28d0}',
        '\u{2248}' => '\u{28d4}',
        '\u{2261}' => '\u{28b6}',
        '\u{2264}' => '\u{28b0}',
        '\u{2265}' => '\u{2898}',
        'a'..='z' => euro_letter(character)?,
        'A'..='Z' => {
            char::from_u32(u32::from(euro_letter(character.to_ascii_lowercase())?) | 0x40)?
        }
        _ => return None,
    })
}

fn euro_letter(lowercase: char) -> Option<char> {
    Some(match lowercase {
        'a' => '\u{2801}',
        'b' => '\u{2803}',
        'c' => '\u{2809}',
        'd' => '\u{2819}',
        'e' => '\u{2811}',
        'f' => '\u{280b}',
        'g' => '\u{281b}',
        'h' => '\u{2813}',
        'i' => '\u{280a}',
        'j' => '\u{281a}',
        'k' => '\u{2805}',
        'l' => '\u{2807}',
        'm' => '\u{280d}',
        'n' => '\u{281d}',
        'o' => '\u{2815}',
        'p' => '\u{280f}',
        'q' => '\u{281f}',
        'r' => '\u{2817}',
        's' => '\u{280e}',
        't' => '\u{281e}',
        'u' => '\u{2825}',
        'v' => '\u{2827}',
        'w' => '\u{283a}',
        'x' => '\u{282d}',
        'y' => '\u{283d}',
        'z' => '\u{2835}',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{braille, narrate, ssml};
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
    fn row(children: Vec<Formula>) -> Formula {
        Formula::Sequence(children)
    }
    fn frac(numerator: Formula, denominator: Formula) -> Formula {
        Formula::Fraction(Box::new(numerator), Box::new(denominator))
    }
    fn sup(base: Formula, exponent: Formula) -> Formula {
        Formula::Superscript(Box::new(base), Box::new(exponent))
    }
    fn sub(base: Formula, subscript: Formula) -> Formula {
        Formula::Subscript(Box::new(base), Box::new(subscript))
    }
    fn subsup(base: Formula, subscript: Formula, superscript: Formula) -> Formula {
        Formula::SubSup(Box::new(base), Box::new(subscript), Box::new(superscript))
    }
    fn sqrt(radicand: Formula) -> Formula {
        Formula::Sqrt(Box::new(radicand))
    }
    fn root(radicand: Formula, index: Formula) -> Formula {
        Formula::Root(Box::new(radicand), Box::new(index))
    }
    fn under(base: Formula, under: Formula) -> Formula {
        Formula::Under(Box::new(base), Box::new(under))
    }
    fn over(base: Formula, over: Formula) -> Formula {
        Formula::Over(Box::new(base), Box::new(over))
    }
    fn underover(base: Formula, under: Formula, over: Formula) -> Formula {
        Formula::UnderOver(Box::new(base), Box::new(under), Box::new(over))
    }
    fn table(rows: Vec<Vec<Formula>>) -> Formula {
        Formula::Table(rows, TableStyle::default())
    }
    fn fenced(open: &str, content: Vec<Formula>, close: &str) -> Formula {
        let mut children = vec![operator(open)];
        children.extend(content);
        children.push(operator(close));
        row(children)
    }
    fn matrix(open: &str, close: &str, rows: Vec<Vec<Formula>>) -> Formula {
        row(vec![operator(open), table(rows), operator(close)])
    }
    fn plain(formula: &Formula) -> String {
        narrate(formula).unwrap_or_default()
    }

    #[test]
    fn a_row_reads_its_operators_as_words() {
        let row = row(vec![
            symbol("x"),
            operator("+"),
            symbol("1"),
            operator("="),
            symbol("2"),
        ]);
        assert_eq!(plain(&row), "x plus 1 equals 2");
    }

    #[test]
    fn operator_words_follow_the_clearspeak_symbol_table() {
        let cases = [
            (symbol("x"), operator("\u{2212}"), symbol("y"), "x minus y"),
            (
                symbol("a"),
                operator("\u{2260}"),
                symbol("b"),
                "a is not equal to b",
            ),
            (
                symbol("a"),
                operator("\u{2248}"),
                symbol("b"),
                "a almost equals b",
            ),
            (
                symbol("a"),
                operator("\u{2261}"),
                symbol("b"),
                "a is identical to b",
            ),
            (
                symbol("a"),
                operator("\u{2264}"),
                symbol("b"),
                "a is less than or equal to b",
            ),
            (
                symbol("a"),
                operator("\u{2265}"),
                symbol("b"),
                "a is greater than or equal to b",
            ),
            (
                symbol("x"),
                operator("\u{2208}"),
                symbol("A"),
                "x is a member of A",
            ),
            (
                symbol("x"),
                operator("\u{2209}"),
                symbol("A"),
                "x is not a member of A",
            ),
            (symbol("A"), operator("\u{222a}"), symbol("B"), "A union B"),
            (
                symbol("A"),
                operator("\u{2229}"),
                symbol("B"),
                "A intersection B",
            ),
            (
                symbol("A"),
                operator("\u{2282}"),
                symbol("B"),
                "A subset of B",
            ),
            (
                symbol("A"),
                operator("\u{2286}"),
                symbol("B"),
                "A subset of or equal to B",
            ),
            (
                symbol("A"),
                operator("\u{2283}"),
                symbol("B"),
                "A superset of B",
            ),
            (
                symbol("A"),
                operator("\u{2287}"),
                symbol("B"),
                "A superset of or equal to B",
            ),
            (
                symbol("A"),
                operator("\u{2284}"),
                symbol("B"),
                "A not a subset of B",
            ),
            (
                symbol("A"),
                operator("\u{2216}"),
                symbol("B"),
                "A set minus B",
            ),
            (
                symbol("p"),
                operator("\u{21d2}"),
                symbol("q"),
                "p right double arrow q",
            ),
            (
                symbol("p"),
                operator("\u{21d4}"),
                symbol("q"),
                "p left right double arrow q",
            ),
            (
                symbol("x"),
                operator("\u{2192}"),
                symbol("0"),
                "x right arrow 0",
            ),
            (symbol("x"), operator(","), symbol("y"), "x comma y"),
            (symbol("f"), operator(":"), symbol("A"), "f colon A"),
            (
                symbol("a"),
                operator("\u{00b1}"),
                symbol("b"),
                "a plus or minus b",
            ),
            (
                symbol("a"),
                operator("\u{00f7}"),
                symbol("b"),
                "a divided by b",
            ),
        ];
        for (left, op, right, expected) in cases {
            let formula = row(vec![left, op, right]);
            assert_eq!(plain(&formula), expected);
        }
        assert_eq!(plain(&row(vec![symbol("n"), operator("!")])), "n factorial");
        assert_eq!(plain(&row(vec![symbol("5"), operator("%")])), "5 percent");
        assert_eq!(plain(&operator("*")), "asterisk");
        assert_eq!(plain(&symbol("\u{2205}")), "empty set");
        assert_eq!(plain(&symbol("\u{221e}")), "infinity");
    }

    #[test]
    fn greek_letters_read_by_name() {
        let theta = row(vec![
            symbol("\u{3b8}"),
            operator("+"),
            symbol("\u{3b1}"),
            operator("+"),
            symbol("\u{3c0}"),
            operator("+"),
            symbol("\u{393}"),
        ]);
        assert_eq!(plain(&theta), "theta plus alpha plus pi plus Gamma");
        assert_eq!(
            plain(&row(vec![
                symbol("\u{3a9}"),
                operator(","),
                symbol("\u{3a3}"),
                operator(","),
                symbol("\u{394}"),
            ])),
            "Omega comma Sigma comma triangle"
        );
        assert_eq!(plain(&operator("\u{2202}")), "partial differential");
        assert_eq!(plain(&operator("\u{2207}")), "nabla");
    }

    #[test]
    fn fractions_read_over_when_simple_and_with_numerator_and_denominator_otherwise() {
        assert_eq!(plain(&frac(symbol("x"), symbol("y"))), "x over y");
        assert_eq!(plain(&frac(symbol("x"), symbol("2"))), "x over 2");
        assert_eq!(plain(&frac(symbol("2"), symbol("x"))), "2 over x");
        assert_eq!(
            plain(&frac(row(vec![symbol("a"), symbol("b")]), symbol("c"))),
            "a b over c"
        );
        assert_eq!(
            plain(&frac(row(vec![operator("-"), symbol("x")]), symbol("y"))),
            "negative x over y"
        );
        assert_eq!(
            plain(&frac(
                row(vec![symbol("x"), operator("+"), symbol("1")]),
                symbol("2")
            )),
            "the fraction with numerator x plus 1 and denominator 2"
        );
        assert_eq!(
            plain(&frac(
                symbol("a"),
                row(vec![symbol("b"), operator("+"), symbol("c")])
            )),
            "the fraction with numerator a and denominator b plus c"
        );
        assert_eq!(
            plain(&frac(
                row(vec![symbol("a"), operator("+"), symbol("b")]),
                row(vec![symbol("c"), operator("+"), symbol("d")])
            )),
            "the fraction with numerator a plus b and denominator c plus d"
        );
        assert_eq!(
            plain(&frac(symbol("a"), frac(symbol("b"), symbol("c")))),
            "the fraction with numerator a and denominator b over c"
        );
        assert_eq!(
            plain(&frac(sup(symbol("x"), symbol("2")), symbol("3"))),
            "the fraction with numerator x squared and denominator 3"
        );
        assert_eq!(
            plain(&frac(
                fenced("(", vec![symbol("x"), operator("+"), symbol("1")], ")"),
                symbol("2")
            )),
            "the fraction with numerator open paren x plus 1 close paren and denominator 2"
        );
    }

    #[test]
    fn small_numeric_fractions_read_as_vulgar_words() {
        assert_eq!(plain(&frac(symbol("1"), symbol("2"))), "one half");
        assert_eq!(plain(&frac(symbol("1"), symbol("3"))), "one third");
        assert_eq!(plain(&frac(symbol("2"), symbol("3"))), "two thirds");
        assert_eq!(plain(&frac(symbol("3"), symbol("4"))), "three fourths");
        assert_eq!(plain(&frac(symbol("5"), symbol("2"))), "five halves");
        assert_eq!(plain(&frac(symbol("11"), symbol("2"))), "eleven halves");
        assert_eq!(plain(&frac(symbol("2"), symbol("1"))), "two oneths");
        assert_eq!(plain(&frac(symbol("9"), symbol("10"))), "nine tenths");
        // Outside the small-integer range the fraction reads with "over".
        assert_eq!(plain(&frac(symbol("1"), symbol("11"))), "1 over 11");
        assert_eq!(plain(&frac(symbol("20"), symbol("2"))), "20 over 2");
        assert_eq!(plain(&frac(symbol("0"), symbol("2"))), "0 over 2");
        assert_eq!(plain(&frac(symbol("100"), symbol("3"))), "100 over 3");
    }

    #[test]
    fn mixed_numbers_read_and() {
        let mixed = row(vec![symbol("2"), frac(symbol("1"), symbol("2"))]);
        assert_eq!(plain(&mixed), "2 and one half");
        let negative = row(vec![
            operator("-"),
            symbol("1"),
            frac(symbol("1"), symbol("2")),
        ]);
        assert_eq!(plain(&negative), "negative 1 and one half");
    }

    #[test]
    fn roots_read_square_cube_and_ordinal_index() {
        assert_eq!(plain(&sqrt(symbol("x"))), "the square root of x");
        assert_eq!(
            plain(&sqrt(row(vec![symbol("x"), operator("+"), symbol("1")]))),
            "the square root of x plus 1"
        );
        assert_eq!(
            plain(&root(symbol("x"), symbol("2"))),
            "the second root of x"
        );
        assert_eq!(plain(&root(symbol("x"), symbol("3"))), "the cube root of x");
        assert_eq!(
            plain(&root(symbol("x"), symbol("4"))),
            "the fourth root of x"
        );
        assert_eq!(
            plain(&root(symbol("x"), symbol("5"))),
            "the fifth root of x"
        );
        assert_eq!(
            plain(&root(symbol("x"), symbol("10"))),
            "the tenth root of x"
        );
        assert_eq!(
            plain(&root(symbol("x"), symbol("12"))),
            "the 12th root of x"
        );
        assert_eq!(
            plain(&root(symbol("x"), symbol("21"))),
            "the 21st root of x"
        );
        assert_eq!(plain(&root(symbol("x"), symbol("n"))), "the n-th root of x");
        assert_eq!(
            plain(&root(
                symbol("x"),
                row(vec![symbol("n"), operator("+"), symbol("1")])
            )),
            "the n-th plus first root of x"
        );
    }

    #[test]
    fn scripts_read_squared_cubed_ordinal_powers_and_raised_to() {
        assert_eq!(plain(&sup(symbol("x"), symbol("2"))), "x squared");
        assert_eq!(plain(&sup(symbol("x"), symbol("3"))), "x cubed");
        assert_eq!(
            plain(&sup(symbol("x"), symbol("1"))),
            "x to the first power"
        );
        assert_eq!(plain(&sup(symbol("x"), symbol("0"))), "x to the 0 power");
        assert_eq!(
            plain(&sup(symbol("x"), symbol("4"))),
            "x to the fourth power"
        );
        assert_eq!(
            plain(&sup(symbol("x"), symbol("10"))),
            "x to the tenth power"
        );
        assert_eq!(
            plain(&sup(symbol("x"), symbol("11"))),
            "x to the 11th power"
        );
        assert_eq!(
            plain(&sup(symbol("x"), symbol("21"))),
            "x to the 21st power"
        );
        assert_eq!(plain(&sup(symbol("x"), symbol("n"))), "x to the n-th power");
        assert_eq!(plain(&sup(symbol("x"), symbol("i"))), "x to the i-th power");
        assert_eq!(
            plain(&sup(symbol("x"), row(vec![operator("-"), symbol("1")]))),
            "x to the negative 1 power"
        );
        assert_eq!(
            plain(&sup(symbol("x"), row(vec![operator("-"), symbol("n")]))),
            "x raised to the negative n power"
        );
        assert_eq!(
            plain(&sup(
                symbol("x"),
                row(vec![symbol("n"), operator("+"), symbol("1")])
            )),
            "x raised to the n plus 1 power"
        );
        assert_eq!(
            plain(&sup(symbol("x"), frac(symbol("1"), symbol("2")))),
            "x raised to the one half power"
        );
        assert_eq!(
            plain(&sup(symbol("x"), frac(symbol("1"), symbol("n")))),
            "x raised to the 1 over n power"
        );
        assert_eq!(
            plain(&sup(symbol("x"), frac(symbol("3"), symbol("4")))),
            "x raised to the three fourths power"
        );
        assert_eq!(
            plain(&sup(
                fenced("(", vec![symbol("x"), operator("+"), symbol("1")], ")"),
                symbol("3")
            )),
            "open paren x plus 1 close paren cubed"
        );
        assert_eq!(
            plain(&sup(symbol("x"), row(vec![symbol("2"), symbol("n")]))),
            "x raised to the 2 n power"
        );
    }

    #[test]
    fn subscripts_and_combined_scripts_read_sub_and_the_power_phrase() {
        assert_eq!(plain(&sub(symbol("a"), symbol("n"))), "a sub n");
        assert_eq!(plain(&sub(symbol("a"), symbol("1"))), "a sub 1");
        assert_eq!(
            plain(&sub(
                symbol("a"),
                row(vec![symbol("i"), operator("+"), symbol("1")])
            )),
            "a sub i plus 1"
        );
        assert_eq!(
            plain(&sub(symbol("a"), row(vec![operator("-"), symbol("1")]))),
            "a sub negative 1"
        );
        assert_eq!(
            plain(&subsup(symbol("x"), symbol("i"), symbol("2"))),
            "x sub i squared"
        );
        assert_eq!(
            plain(&subsup(symbol("x"), symbol("i"), symbol("n"))),
            "x sub i to the n-th power"
        );
        assert_eq!(
            plain(&subsup(
                symbol("x"),
                symbol("i"),
                row(vec![operator("-"), symbol("1")])
            )),
            "x sub i to the negative 1 power"
        );
        // A power applied to a subscript reads the same as SubSup.
        assert_eq!(
            plain(&sup(sub(symbol("x"), symbol("i")), symbol("2"))),
            "x sub i squared"
        );
    }

    #[test]
    fn function_application_reads_clearspeak_names_and_arguments() {
        let apply = |name: &str, arg: Formula| row(vec![symbol(name), operator("\u{2061}"), arg]);
        assert_eq!(plain(&apply("sin", symbol("x"))), "sine x");
        assert!(
            plain(&fenced("(", vec![], ")")).is_empty(),
            "empty parens have no reading"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("sin"),
                operator("("),
                symbol("x"),
                operator(")")
            ])),
            "sine x"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("sin"),
                operator("("),
                symbol("x"),
                operator("+"),
                symbol("1"),
                operator(")")
            ])),
            "the sine of open paren x plus 1 close paren"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("cos"),
                operator("\u{2061}"),
                symbol("\u{3b8}")
            ])),
            "cosine theta"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("sin"),
                operator("\u{2061}"),
                sup(symbol("x"), symbol("2"))
            ])),
            "the sine of x squared"
        );
        assert_eq!(
            plain(&row(vec![
                sup(symbol("sin"), symbol("2")),
                operator("\u{2061}"),
                symbol("x")
            ])),
            "sine squared x"
        );
        assert_eq!(
            plain(&row(vec![
                sup(symbol("sin"), symbol("2")),
                operator("\u{2061}"),
                fenced("(", vec![symbol("x"), operator("+"), symbol("1")], ")")
            ])),
            "the sine squared of open paren x plus 1 close paren"
        );
        assert_eq!(
            plain(&row(vec![
                sup(symbol("sin"), row(vec![operator("-"), symbol("1")])),
                operator("\u{2061}"),
                symbol("x")
            ])),
            "the inverse sine of x"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("sinh"),
                operator("\u{2061}"),
                symbol("x")
            ])),
            "hyperbolic sine of x"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("sinh"),
                operator("("),
                symbol("x"),
                operator(")")
            ])),
            "hyperbolic sine of x"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("sinh"),
                operator("("),
                symbol("x"),
                operator("+"),
                symbol("1"),
                operator(")")
            ])),
            "the hyperbolic sine of open paren x plus 1 close paren"
        );
        assert_eq!(plain(&apply("exp", symbol("x"))), "exp x");
        assert_eq!(
            plain(&row(vec![
                symbol("exp"),
                operator("("),
                symbol("x"),
                operator("+"),
                symbol("1"),
                operator(")")
            ])),
            "the exp of open paren x plus 1 close paren"
        );
        assert_eq!(plain(&apply("ln", symbol("x"))), "l n x");
        assert_eq!(
            plain(&row(vec![
                symbol("ln"),
                operator("("),
                symbol("x"),
                operator(")")
            ])),
            "l n of x"
        );
        assert_eq!(plain(&apply("log", symbol("x"))), "log x");
        assert_eq!(
            plain(&row(vec![
                symbol("log"),
                operator("("),
                symbol("x"),
                operator(")")
            ])),
            "log x"
        );
        assert_eq!(
            plain(&row(vec![
                sub(symbol("log"), symbol("2")),
                operator("\u{2061}"),
                symbol("x")
            ])),
            "the log base 2 of x"
        );
        assert_eq!(
            plain(&row(vec![
                sub(symbol("log"), symbol("2")),
                operator("("),
                symbol("x"),
                operator("+"),
                symbol("1"),
                operator(")")
            ])),
            "the log base 2 of open paren x plus 1 close paren"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("det"),
                operator("("),
                symbol("A"),
                operator(")")
            ])),
            "determinant A"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("det"),
                operator("("),
                symbol("A"),
                operator("+"),
                symbol("B"),
                operator(")")
            ])),
            "the determinant of open paren A plus B close paren"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("gcd"),
                operator("("),
                symbol("a"),
                operator(","),
                symbol("b"),
                operator(")")
            ])),
            "the gcd of open paren a comma b close paren"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("max"),
                operator("("),
                symbol("a"),
                operator(","),
                symbol("b"),
                operator(")")
            ])),
            "max of open paren a comma b close paren"
        );
        assert_eq!(
            plain(&row(vec![symbol("sin"), operator("+"), symbol("cos")])),
            "sine plus cosine"
        );
    }

    #[test]
    fn simple_function_letters_take_of_applications() {
        let call =
            |name: &str, arg: Formula| row(vec![symbol(name), operator("("), arg, operator(")")]);
        assert_eq!(plain(&call("f", symbol("x"))), "f of x");
        assert_eq!(
            plain(&call(
                "f",
                row(vec![symbol("x"), operator("+"), symbol("1")])
            )),
            "f of open paren x plus 1 close paren"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("f"),
                operator("("),
                symbol("g"),
                operator("("),
                symbol("x"),
                operator(")"),
                operator(")")
            ])),
            "f of g of x"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("f"),
                operator("("),
                symbol("x"),
                operator(","),
                symbol("y"),
                operator(")")
            ])),
            "f of open paren x comma y close paren"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("f"),
                operator("("),
                frac(symbol("1"), symbol("2")),
                operator(")")
            ])),
            "f of one half"
        );
        assert_eq!(
            plain(&row(vec![
                sup(symbol("f"), row(vec![operator("-"), symbol("1")])),
                operator("("),
                symbol("x"),
                operator(")")
            ])),
            "f inverse of x"
        );
        assert_eq!(
            plain(&row(vec![
                sup(symbol("f"), symbol("2")),
                operator("("),
                symbol("x"),
                operator(")")
            ])),
            "f squared of x"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("f"),
                operator("\u{2032}"),
                operator("("),
                symbol("x"),
                operator(")")
            ])),
            "f prime x"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("f"),
                operator("\u{2032}"),
                operator("\u{2032}"),
                operator("("),
                symbol("x"),
                operator(")")
            ])),
            "f prime prime x"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("g"),
                operator("("),
                symbol("x"),
                operator("+"),
                symbol("1"),
                operator(")")
            ])),
            "g of open paren x plus 1 close paren"
        );
        // A plain letter with a simple parenthesized argument is an
        // application; a complex argument makes it multiplication.
        assert_eq!(plain(&call("a", symbol("b"))), "a of b");
        assert_eq!(plain(&call("c", symbol("2"))), "c of 2");
        assert_eq!(
            plain(&row(vec![
                symbol("\u{3b8}"),
                operator("("),
                symbol("x"),
                operator(")")
            ])),
            "theta of x"
        );
        assert_eq!(
            plain(&call(
                "a",
                row(vec![symbol("b"), operator("+"), symbol("c")])
            )),
            "a times open paren b plus c close paren"
        );
    }

    #[test]
    fn multiplication_reads_implicitly_spaced_identifiers_and_times_for_fenced_operands() {
        assert_eq!(plain(&row(vec![symbol("a"), symbol("b")])), "a b");
        assert_eq!(
            plain(&row(vec![symbol("x"), operator("\u{2062}"), symbol("y")])),
            "x y"
        );
        assert_eq!(plain(&row(vec![symbol("2"), symbol("x")])), "2 x");
        assert_eq!(
            plain(&row(vec![symbol("2"), symbol("x"), symbol("y")])),
            "2 x y"
        );
        assert_eq!(
            plain(&row(vec![symbol("a"), operator("\u{00d7}"), symbol("b")])),
            "a times b"
        );
        assert_eq!(
            plain(&row(vec![symbol("a"), operator("\u{22c5}"), symbol("b")])),
            "a times b"
        );
        assert_eq!(
            plain(&row(vec![
                operator("("),
                symbol("a"),
                operator(")"),
                operator("("),
                symbol("b"),
                operator(")")
            ])),
            "a times b"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("2"),
                operator("("),
                symbol("x"),
                operator(")")
            ])),
            "2 times x"
        );
        assert_eq!(
            plain(&row(vec![
                symbol("2"),
                operator("("),
                symbol("x"),
                operator("+"),
                symbol("1"),
                operator(")")
            ])),
            "2 times open paren x plus 1 close paren"
        );
        assert_eq!(
            plain(&row(vec![
                operator("("),
                symbol("x"),
                operator("+"),
                symbol("1"),
                operator(")"),
                symbol("y")
            ])),
            "open paren x plus 1 close paren times y"
        );
        assert_eq!(
            plain(&row(vec![
                operator("("),
                symbol("x"),
                operator("+"),
                symbol("1"),
                operator(")"),
                operator("("),
                symbol("x"),
                operator("-"),
                symbol("1"),
                operator(")")
            ])),
            "open paren x plus 1 close paren times open paren x minus 1 close paren"
        );
    }

    #[test]
    fn fences_drop_around_simple_content_and_name_the_other_brackets() {
        assert_eq!(plain(&fenced("(", vec![symbol("x")], ")")), "x");
        assert_eq!(plain(&fenced("(", vec![symbol("2")], ")")), "2");
        assert_eq!(
            plain(&fenced("(", vec![frac(symbol("1"), symbol("2"))], ")")),
            "one half"
        );
        assert_eq!(plain(&fenced("[", vec![symbol("x")], "]")), "x");
        assert_eq!(
            plain(&fenced(
                "(",
                vec![symbol("x"), operator("+"), symbol("1")],
                ")"
            )),
            "open paren x plus 1 close paren"
        );
        assert_eq!(
            plain(&fenced(
                "[",
                vec![symbol("x"), operator("+"), symbol("1")],
                "]"
            )),
            "open bracket x plus 1 close bracket"
        );
        assert_eq!(
            plain(&fenced("|", vec![symbol("x")], "|")),
            "the absolute value of x"
        );
        assert_eq!(
            plain(&fenced(
                "|",
                vec![symbol("x"), operator("+"), symbol("1")],
                "|"
            )),
            "the absolute value of x plus 1"
        );
        assert_eq!(
            plain(&fenced("\u{2016}", vec![symbol("x")], "\u{2016}")),
            "the metric of x"
        );
        assert_eq!(
            plain(&fenced("\u{230a}", vec![symbol("x")], "\u{230b}")),
            "floor of x"
        );
        assert_eq!(
            plain(&fenced("\u{2308}", vec![symbol("x")], "\u{2309}")),
            "ceiling of x"
        );
        assert_eq!(
            plain(&row(vec![
                operator("-"),
                operator("("),
                symbol("x"),
                operator("+"),
                symbol("1"),
                operator(")")
            ])),
            "negative open paren x plus 1 close paren"
        );
        assert_eq!(plain(&row(vec![operator("-"), symbol("x")])), "negative x");
        assert_eq!(plain(&row(vec![operator("-"), symbol("2")])), "negative 2");
        assert_eq!(
            plain(&fenced("(", vec![operator("-"), symbol("x")], ")")),
            "negative x"
        );
    }

    #[test]
    fn sets_and_intervals_read_clearspeak_words() {
        let set_builder = |binding: Vec<Formula>, condition: Vec<Formula>| {
            let mut children = vec![operator("{")];
            children.extend(binding);
            children.push(operator("|"));
            children.extend(condition);
            children.push(operator("}"));
            row(children)
        };
        assert_eq!(
            plain(&set_builder(
                vec![symbol("x")],
                vec![symbol("x"), operator(">"), symbol("0")]
            )),
            "the set of all x such that x is greater than 0"
        );
        assert_eq!(
            plain(&set_builder(
                vec![symbol("x"), operator("\u{2208}"), symbol("R")],
                vec![symbol("x"), operator(">"), symbol("0")]
            )),
            "the set of all x in R such that x is greater than 0"
        );
        assert_eq!(
            plain(&set_builder(
                vec![symbol("x")],
                vec![symbol("x"), operator("\u{2264}"), symbol("1")]
            )),
            "the set of all x such that x is less than or equal to 1"
        );
        let colon = row(vec![
            operator("{"),
            symbol("n"),
            operator("\u{2208}"),
            symbol("N"),
            operator(":"),
            symbol("n"),
            operator("<"),
            symbol("5"),
            operator("}"),
        ]);
        assert_eq!(
            plain(&colon),
            "the set of all n in N such that n is less than 5"
        );
        assert_eq!(plain(&fenced("{", vec![symbol("x")], "}")), "the set x");
        assert_eq!(
            plain(&fenced(
                "{",
                vec![
                    symbol("1"),
                    operator(","),
                    symbol("2"),
                    operator(","),
                    symbol("3")
                ],
                "}"
            )),
            "the set 1 comma 2 comma 3"
        );
        assert_eq!(
            plain(&row(vec![
                operator("["),
                symbol("a"),
                operator(","),
                symbol("b"),
                operator(")")
            ])),
            "the interval from a to b including a but not including b"
        );
        assert_eq!(
            plain(&row(vec![
                operator("("),
                symbol("a"),
                operator(","),
                symbol("b"),
                operator("]")
            ])),
            "the interval from a to b not including a but including b"
        );
        assert_eq!(
            plain(&row(vec![
                operator("("),
                symbol("0"),
                operator(","),
                operator("\u{221e}"),
                operator(")")
            ])),
            "the interval from 0 to infinity not including 0"
        );
        assert_eq!(
            plain(&row(vec![
                operator("["),
                symbol("0"),
                operator(","),
                operator("\u{221e}"),
                operator(")")
            ])),
            "the interval from 0 to infinity including 0"
        );
        assert_eq!(
            plain(&row(vec![
                operator("("),
                operator("-"),
                operator("\u{221e}"),
                operator(","),
                operator("\u{221e}"),
                operator(")")
            ])),
            "the interval from negative infinity to infinity"
        );
        // Balanced fences without an interval reading stay ordinary fences.
        assert_eq!(
            plain(&row(vec![
                operator("("),
                symbol("a"),
                operator(","),
                symbol("b"),
                operator(")")
            ])),
            "open paren a comma b close paren"
        );
        assert_eq!(
            plain(&row(vec![symbol("x"), operator("\u{2208}"), symbol("A")])),
            "x is a member of A"
        );
    }

    #[test]
    fn integrals_and_sums_read_their_limits_and_body() {
        let integral = |limits: Option<(Option<Formula>, Option<Formula>)>,
                        body: Option<Formula>| {
            let sign = operator("\u{222b}");
            let operator_node = match limits {
                None => sign,
                Some((lower, upper)) => match (lower, upper) {
                    (Some(lower), Some(upper)) => subsup(sign, lower, upper),
                    (Some(lower), None) => sub(sign, lower),
                    (None, Some(upper)) => sup(sign, upper),
                    (None, None) => sign,
                },
            };
            match body {
                Some(body) => row(vec![operator_node, body]),
                None => operator_node,
            }
        };
        assert_eq!(
            plain(&integral(
                None,
                Some(row(vec![symbol("x"), symbol("d"), symbol("x")]))
            )),
            "the integral of x d x"
        );
        assert_eq!(
            plain(&integral(
                Some((Some(symbol("0")), Some(symbol("1")))),
                Some(row(vec![symbol("x"), symbol("d"), symbol("x")]))
            )),
            "the integral from 0 to 1 of x d x"
        );
        assert_eq!(
            plain(&integral(
                Some((Some(symbol("a")), Some(symbol("b")))),
                Some(symbol("f"))
            )),
            "the integral from a to b of f"
        );
        assert_eq!(
            plain(&integral(
                Some((Some(symbol("D")), None)),
                Some(symbol("f"))
            )),
            "the integral over D of f"
        );
        assert_eq!(
            plain(&integral(
                Some((None, Some(symbol("b")))),
                Some(symbol("f"))
            )),
            "the integral under b of f"
        );
        assert_eq!(
            plain(&integral(
                Some((Some(symbol("0")), Some(symbol("1")))),
                None
            )),
            "integral from 0 to 1"
        );
        assert_eq!(
            plain(&row(vec![
                operator("\u{222c}"),
                symbol("f"),
                symbol("d"),
                symbol("x")
            ])),
            "the double integral of f d x"
        );
        assert_eq!(
            plain(&row(vec![
                operator("\u{222d}"),
                symbol("f"),
                symbol("d"),
                symbol("x")
            ])),
            "the triple integral of f d x"
        );
        assert_eq!(
            plain(&row(vec![
                sub(operator("\u{222e}"), symbol("C")),
                symbol("f"),
                symbol("d"),
                symbol("z")
            ])),
            "the contour integral over C of f d z"
        );
        let sum = |limits: Option<(Option<Formula>, Option<Formula>)>, body: Option<Formula>| {
            let sign = operator("\u{2211}");
            let node = match limits {
                None => sign,
                Some((lower, upper)) => match (lower, upper) {
                    (Some(lower), Some(upper)) => underover(sign, lower, upper),
                    (Some(lower), None) => under(sign, lower),
                    (None, Some(upper)) => over(sign, upper),
                    (None, None) => sign,
                },
            };
            match body {
                Some(body) => row(vec![node, body]),
                None => node,
            }
        };
        assert_eq!(
            plain(&sum(
                Some((
                    Some(row(vec![symbol("i"), operator("="), symbol("1")])),
                    Some(symbol("n"))
                )),
                Some(symbol("i"))
            )),
            "the sum from i equals 1 to n of i"
        );
        assert_eq!(
            plain(&sum(Some((Some(symbol("i")), None)), Some(symbol("i")))),
            "the sum over i of i"
        );
        assert_eq!(
            plain(&sum(Some((None, Some(symbol("n")))), Some(symbol("i")))),
            "the sum under n of i"
        );
        assert_eq!(
            plain(&sum(
                Some((
                    Some(row(vec![symbol("i"), operator("="), symbol("1")])),
                    Some(symbol("n"))
                )),
                None
            )),
            "sum from i equals 1 to n"
        );
        assert_eq!(
            plain(&row(vec![
                underover(
                    operator("\u{220f}"),
                    row(vec![symbol("i"), operator("="), symbol("1")]),
                    symbol("n")
                ),
                symbol("i")
            ])),
            "the product from i equals 1 to n of i"
        );
        assert_eq!(
            plain(&row(vec![
                underover(
                    operator("\u{22c3}"),
                    row(vec![symbol("i"), operator("="), symbol("1")]),
                    symbol("n")
                ),
                sub(symbol("A"), symbol("i"))
            ])),
            "the union from i equals 1 to n of A sub i"
        );
    }

    #[test]
    fn limits_read_over_the_bound_and_of_the_body() {
        assert_eq!(
            plain(&row(vec![
                under(
                    symbol("lim"),
                    row(vec![symbol("x"), operator("\u{2192}"), symbol("0")])
                ),
                row(vec![symbol("f"), operator("("), symbol("x"), operator(")")])
            ])),
            "lim over x right arrow 0 of f of x"
        );
        assert_eq!(
            plain(&row(vec![
                under(
                    symbol("lim"),
                    row(vec![
                        symbol("n"),
                        operator("\u{2192}"),
                        operator("\u{221e}")
                    ])
                ),
                sub(symbol("a"), symbol("n"))
            ])),
            "lim over n right arrow infinity of a sub n"
        );
        assert_eq!(
            plain(&row(vec![symbol("lim"), operator("\u{2061}"), symbol("x")])),
            "lim of x"
        );
        assert_eq!(
            plain(&row(vec![under(symbol("max"), symbol("x")), symbol("f")])),
            "max over x of f"
        );
        assert_eq!(
            plain(&row(vec![symbol("max"), operator("\u{2061}"), symbol("x")])),
            "max of x"
        );
        assert_eq!(
            plain(&row(vec![
                under(
                    symbol("lim"),
                    row(vec![symbol("x"), operator("\u{2192}"), symbol("0")])
                ),
                frac(
                    row(vec![symbol("sin"), operator("\u{2061}"), symbol("x")]),
                    symbol("x")
                )
            ])),
            "lim over x right arrow 0 of sine x over x"
        );
    }

    #[test]
    fn tables_read_matrices_vectors_and_lines() {
        let cell = |value: &str| row(vec![symbol(value)]);
        assert_eq!(
            plain(&table(vec![
                vec![cell("a"), cell("b")],
                vec![cell("c"), cell("d")],
            ])),
            "2 lines Line 1: a b Line 2: c d"
        );
        assert_eq!(plain(&table(Vec::new())), "an empty matrix");
        assert_eq!(
            plain(&matrix(
                "[",
                "]",
                vec![vec![cell("a"), cell("b")], vec![cell("c"), cell("d")]]
            )),
            "the 2 by 2 matrix Row 1: a b Row 2: c d"
        );
        assert_eq!(
            plain(&matrix(
                "(",
                ")",
                vec![vec![cell("a"), cell("b")], vec![cell("c"), cell("d")]]
            )),
            "the 2 by 2 matrix Row 1: a b Row 2: c d"
        );
        assert_eq!(
            plain(&matrix("[", "]", vec![vec![cell("a")]])),
            "the 1 by 1 matrix with entry a"
        );
        assert_eq!(
            plain(&matrix(
                "[",
                "]",
                vec![vec![cell("1"), cell("2"), cell("3")]]
            )),
            "the 1 by 3 row matrix 1 2 3"
        );
        assert_eq!(
            plain(&matrix(
                "[",
                "]",
                vec![vec![cell("1")], vec![cell("2")], vec![cell("3")]]
            )),
            "the 3 by 1 column matrix 1 2 3"
        );
        assert_eq!(
            plain(&matrix(
                "[",
                "]",
                vec![
                    vec![
                        row(vec![symbol("x"), operator("+"), symbol("1")]),
                        cell("y")
                    ],
                    vec![cell("0"), cell("1")]
                ]
            )),
            "the 2 by 2 matrix Row 1: Column 1, x plus 1 Column 2, y Row 2: Column 1, 0 Column 2, 1"
        );
        assert_eq!(
            plain(&matrix(
                "|",
                "|",
                vec![vec![cell("a"), cell("b")], vec![cell("c"), cell("d")]]
            )),
            "the determinant of the 2 by 2 matrix Row 1: a b Row 2: c d"
        );
    }

    #[test]
    fn accents_and_over_under_read_postfix_and_below() {
        assert_eq!(plain(&over(symbol("x"), operator("^"))), "x hat");
        assert_eq!(plain(&over(symbol("x"), operator("\u{00af}"))), "x bar");
        assert_eq!(
            plain(&over(symbol("x"), operator("\u{2192}"))),
            "x right arrow"
        );
        assert_eq!(
            plain(&over(symbol("x"), operator("\u{02d9}"))),
            "x dot above"
        );
        assert_eq!(
            plain(&over(symbol("x"), operator("\u{00a8}"))),
            "x two dots"
        );
        assert_eq!(plain(&over(symbol("x"), operator("~"))), "x tilde");
        assert_eq!(plain(&over(symbol("x"), operator("\u{02d8}"))), "x breve");
        assert_eq!(
            plain(&over(symbol("x"), operator("\u{02da}"))),
            "x ring above"
        );
        assert_eq!(
            plain(&over(
                row(vec![symbol("x"), operator("+"), symbol("1")]),
                operator("^")
            )),
            "x plus 1 hat"
        );
        assert_eq!(
            plain(&under(symbol("x"), operator("_"))),
            "x with bar below"
        );
        assert_eq!(
            plain(&under(
                row(vec![symbol("a"), operator("+"), symbol("b")]),
                operator("\u{23df}")
            )),
            "a plus b with bottom brace below"
        );
        assert_eq!(
            plain(&over(
                row(vec![symbol("a"), operator("+"), symbol("b")]),
                operator("\u{23de}")
            )),
            "a plus b top brace"
        );
        assert_eq!(
            plain(&under(
                row(vec![symbol("a"), operator("+"), symbol("b")]),
                row(vec![operator("\u{23df}"), symbol("n")])
            )),
            "a plus b with bottom brace n below"
        );
        assert_eq!(
            plain(&over(
                row(vec![symbol("a"), operator("+"), symbol("b")]),
                row(vec![operator("\u{23de}"), symbol("n")])
            )),
            "a plus b with top brace n above"
        );
        assert_eq!(plain(&under(symbol("x"), symbol("y"))), "x with y below");
        assert_eq!(plain(&over(symbol("x"), symbol("y"))), "x with y above");
        assert_eq!(
            plain(&underover(symbol("x"), symbol("y"), symbol("z"))),
            "x with y below and z above"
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
            plain(&formula),
            "with prescript c and superscript d before X with subscript a and superscript b"
        );
    }

    #[test]
    fn phantoms_and_spaces_are_silent() {
        let row_formula = row(vec![
            symbol("a"),
            Formula::Phantom(vec![operator("+"), symbol("b")]),
            Formula::Space(None, None, None),
            symbol("c"),
        ]);
        assert_eq!(plain(&row_formula), "a c");
        assert_eq!(narrate(&Formula::Phantom(vec![symbol("x")])), None);
        assert_eq!(narrate(&row(vec![])), None);
    }

    #[test]
    fn an_enclosure_reads_its_notation() {
        let enclosed = Formula::Menclose {
            notation: "box".into(),
            content: Box::new(row(vec![symbol("x"), operator("+"), symbol("y")])),
        };
        assert_eq!(plain(&enclosed), "enclosed with box x plus y");
        let crossed = Formula::Menclose {
            notation: "updiagonalstrike".into(),
            content: Box::new(symbol("x")),
        };
        assert_eq!(plain(&crossed), "crossed out x");
    }

    #[test]
    fn a_string_literal_reads_its_text() {
        let literal = Formula::StringLiteral {
            text: "yes".into(),
            left_quote: None,
            right_quote: None,
        };
        assert_eq!(plain(&literal), "yes");
        assert_eq!(
            plain(&Formula::StringLiteral {
                text: "  ".into(),
                left_quote: None,
                right_quote: None,
            }),
            ""
        );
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
        assert_eq!(plain(&stack), "a stack: 12; plus 3; 15");
    }

    fn stripped(ssml: &str) -> String {
        let mut words = String::new();
        let mut inside_tag = false;
        for character in ssml.chars() {
            match character {
                '<' => inside_tag = true,
                '>' => inside_tag = false,
                _ if !inside_tag => words.push(character),
                _ => {}
            }
        }
        words
    }

    const SPEAK: &str =
        "<speak xmlns=\"http://www.w3.org/2001/10/synthesis\" version=\"1.1\" xml:lang=\"en\">";

    #[test]
    fn ssml_wraps_the_words_with_pauses_at_operators_and_marks_per_node() {
        let formula = row(vec![
            symbol("x"),
            operator("+"),
            symbol("1"),
            operator("="),
            symbol("2"),
        ]);
        assert_eq!(
            ssml(&formula).as_deref(),
            Some(format!(
                "{SPEAK}<mark name=\"n\"/><mark name=\"n/0\"/><say-as interpret-as=\"character\">x</say-as> <mark name=\"n/1\"/>plus<break time=\"250ms\"/> <mark name=\"n/2\"/>1 <mark name=\"n/3\"/>equals<break time=\"250ms\"/> <mark name=\"n/4\"/>2</speak>"
            ).as_str())
        );
        assert_eq!(
            stripped(&ssml(&formula).unwrap()),
            narrate(&formula).unwrap()
        );
        assert_eq!(ssml(&formula), ssml(&formula), "deterministic");
    }

    #[test]
    fn ssml_marks_the_words_a_node_absorbs_and_escapes_its_text() {
        assert_eq!(
            ssml(&sup(symbol("x"), symbol("2"))).as_deref(),
            Some(format!(
                "{SPEAK}<mark name=\"n\"/><mark name=\"n/0\"/><say-as interpret-as=\"character\">x</say-as><mark name=\"n/1\"/> squared</speak>"
            ).as_str())
        );
        assert_eq!(
            ssml(&operator("<")).as_deref(),
            Some(
                format!("{SPEAK}<mark name=\"n\"/>is less than<break time=\"250ms\"/></speak>")
                    .as_str()
            ),
            "a relation pauses; the word itself needs no escape"
        );
        assert_eq!(
            ssml(&operator("*")).as_deref(),
            Some(format!("{SPEAK}<mark name=\"n\"/>asterisk</speak>").as_str()),
            "an operator that is neither relation nor binary does not pause"
        );
        assert_eq!(
            ssml(&symbol("a&b")).as_deref(),
            Some(format!("{SPEAK}<mark name=\"n\"/>a&amp;b</speak>").as_str())
        );
        assert_eq!(ssml(&Formula::Phantom(vec![symbol("x")])), None);
    }

    #[test]
    fn ssml_marks_a_matrix_heading_with_the_long_pause_and_cells_with_short_ones() {
        let formula = matrix(
            "[",
            "]",
            vec![
                vec![symbol("a"), symbol("b")],
                vec![symbol("c"), symbol("d")],
            ],
        );
        let rendered = ssml(&formula).unwrap();
        assert!(
            rendered.contains("the 2 by 2 matrix<break time=\"750ms\"/>"),
            "{rendered}"
        );
        assert!(rendered.contains("Row 1: "), "{rendered}");
        assert_eq!(stripped(&rendered), narrate(&formula).unwrap());
    }

    #[test]
    fn ssml_pauses_after_an_integrals_limits_and_a_structured_function_argument() {
        let integral = row(vec![
            subsup(operator("\u{222b}"), symbol("0"), symbol("1")),
            row(vec![symbol("x"), symbol("d"), symbol("x")]),
        ]);
        let rendered = ssml(&integral).unwrap();
        assert!(
            rendered.contains("1<break time=\"250ms\"/> of "),
            "{rendered}"
        );
        assert_eq!(stripped(&rendered), narrate(&integral).unwrap());
        let sine = row(vec![
            symbol("sin"),
            operator("("),
            symbol("x"),
            operator("+"),
            symbol("1"),
            operator(")"),
        ]);
        let rendered = ssml(&sine).unwrap();
        assert!(
            rendered.contains("the sine of<break time=\"250ms\"/> "),
            "{rendered}"
        );
        assert_eq!(stripped(&rendered), narrate(&sine).unwrap());
    }

    #[test]
    fn euro_braille_matches_mathjax_4_1_3_for_the_constructs_it_spells() {
        // Every right-hand side is the braille label MathJax 4.1.3 emits
        // (SRE 5's euro braille code) for the corresponding TeX source.
        let cases: Vec<(&str, Formula, &str)> = vec![
            (
                "frac",
                frac(symbol("x"), symbol("y")),
                "\u{284c}\u{280b}\u{2817}\u{2801}\u{2809}\u{2837}\u{282d}\u{283e}\u{2837}\u{283d}\u{283e}",
            ),
            (
                "frac-sum",
                frac(row(vec![symbol("x"), operator("+"), symbol("1")]), symbol("2")),
                "\u{284c}\u{280b}\u{2817}\u{2801}\u{2809}\u{2837}\u{282d}\u{2800}\u{2816}\u{2821}\u{283e}\u{2837}\u{2823}\u{283e}",
            ),
            (
                "frac-half",
                frac(symbol("1"), symbol("2")),
                "\u{284c}\u{280b}\u{2817}\u{2801}\u{2809}\u{2837}\u{2821}\u{283e}\u{2837}\u{2823}\u{283e}",
            ),
            (
                "sqrt",
                sqrt(symbol("x")),
                "\u{284c}\u{280e}\u{281f}\u{2817}\u{281e}\u{2837}\u{282d}\u{283e}",
            ),
            (
                "root",
                root(symbol("x"), symbol("3")),
                "\u{284c}\u{280e}\u{281f}\u{2817}\u{281e}\u{2877}\u{2829}\u{287e}\u{2837}\u{282d}\u{283e}",
            ),
            ("pow", sup(symbol("x"), symbol("2")), "\u{282d}\u{286e}\u{2823}"),
            ("pow-n", sup(symbol("x"), symbol("n")), "\u{282d}\u{286e}\u{281d}"),
            (
                "pow-compound",
                sup(symbol("x"), row(vec![symbol("n"), operator("+"), symbol("1")])),
                "\u{282d}\u{286e}\u{2837}\u{281d}\u{2800}\u{2816}\u{2821}\u{283e}",
            ),
            ("sub", sub(symbol("x"), symbol("1")), "\u{282d}\u{2878}\u{2821}"),
            (
                "sub-compound",
                sub(symbol("x"), row(vec![symbol("i"), operator("+"), symbol("1")])),
                "\u{282d}\u{2878}\u{2837}\u{280a}\u{2800}\u{2816}\u{2821}\u{283e}",
            ),
            (
                "subsup",
                subsup(symbol("x"), symbol("i"), symbol("2")),
                "\u{282d}\u{2878}\u{280a}\u{286e}\u{2823}",
            ),
            (
                "sin-x",
                row(vec![symbol("sin"), operator("\u{2061}"), symbol("x")]),
                "\u{284c}\u{280e}\u{280a}\u{281d}\u{2800}\u{282d}",
            ),
            (
                "sin-paren",
                row(vec![symbol("sin"), operator("("), symbol("x"), operator(")")]),
                "\u{284c}\u{280e}\u{280a}\u{281d}\u{2826}\u{282d}\u{2834}",
            ),
            (
                "f-paren",
                row(vec![symbol("f"), operator("("), symbol("x"), operator(")")]),
                "\u{280b}\u{2826}\u{282d}\u{2834}",
            ),
            (
                "f-paren-two",
                row(vec![
                    symbol("f"),
                    operator("("),
                    symbol("x"),
                    operator(","),
                    symbol("y"),
                    operator(")"),
                ]),
                "\u{280b}\u{2826}\u{282d}\u{2802}\u{283d}\u{2834}",
            ),
            (
                "alpha-plus-beta",
                row(vec![operator("\u{3b1}"), operator("+"), operator("\u{3b2}")]),
                "\u{284c}\u{2801}\u{2807}\u{280f}\u{2813}\u{2801}\u{2800}\u{2816}\u{284c}\u{2803}\u{2811}\u{281e}\u{2801}",
            ),
            (
                "theta-le-pi",
                row(vec![
                    operator("\u{3b8}"),
                    operator("\u{2264}"),
                    operator("\u{3c0}"),
                ]),
                "\u{284c}\u{281e}\u{2813}\u{2811}\u{281e}\u{2801}\u{2800}\u{284c}\u{2807}\u{2811}\u{2800}\u{284c}\u{280f}\u{280a}",
            ),
            (
                "equals",
                row(vec![symbol("x"), operator("="), symbol("y")]),
                "\u{282d}\u{2800}\u{2836}\u{283d}",
            ),
            (
                "ne",
                row(vec![symbol("a"), operator("\u{2260}"), symbol("b")]),
                "\u{2801}\u{284c}\u{281d}\u{2811}\u{2800}\u{2803}",
            ),
            (
                "le",
                row(vec![symbol("a"), operator("\u{2264}"), symbol("b")]),
                "\u{2801}\u{284c}\u{2807}\u{2811}\u{2800}\u{2803}",
            ),
            (
                "times",
                row(vec![symbol("a"), operator("\u{00d7}"), symbol("b")]),
                "\u{2801}\u{284c}\u{281e}\u{280a}\u{280d}\u{2811}\u{280e}\u{2800}\u{2803}",
            ),
            (
                "cdot",
                row(vec![symbol("a"), operator("\u{00b7}"), symbol("b")]),
                "\u{2801}\u{2814}\u{2803}",
            ),
            (
                "parens",
                row(vec![
                    operator("("),
                    symbol("x"),
                    operator("+"),
                    symbol("1"),
                    operator(")"),
                    operator("("),
                    symbol("x"),
                    operator("-"),
                    symbol("1"),
                    operator(")"),
                ]),
                "\u{2826}\u{282d}\u{2800}\u{2816}\u{2821}\u{2834}\u{2826}\u{282d}\u{2800}\u{2824}\u{2821}\u{2834}",
            ),
            (
                "in",
                row(vec![symbol("x"), operator("\u{2208}"), symbol("A")]),
                "\u{282d}\u{284c}\u{280a}\u{281d}\u{2800}\u{2841}",
            ),
            (
                "cup",
                row(vec![symbol("A"), operator("\u{222a}"), symbol("B")]),
                "\u{2841}\u{284c}\u{2809}\u{2825}\u{280f}\u{2800}\u{2843}",
            ),
            (
                "emptyset",
                symbol("\u{2205}"),
                "\u{284c}\u{2811}\u{280d}\u{280f}\u{281e}\u{283d}\u{280e}\u{2811}\u{281e}",
            ),
            (
                "infinity",
                symbol("\u{221e}"),
                "\u{284c}\u{280a}\u{281d}\u{280b}\u{281e}\u{283d}",
            ),
            (
                "sum",
                row(vec![
                    underover(
                        operator("\u{2211}"),
                        row(vec![symbol("i"), operator("="), symbol("1")]),
                        symbol("n"),
                    ),
                    symbol("i"),
                ]),
                "\u{284c}\u{280e}\u{2825}\u{280d}\u{2878}\u{2837}\u{280a}\u{2800}\u{2836}\u{2821}\u{283e}\u{286e}\u{281d}\u{280a}",
            ),
            (
                "prod",
                row(vec![
                    underover(
                        operator("\u{220f}"),
                        row(vec![symbol("i"), operator("="), symbol("1")]),
                        symbol("n"),
                    ),
                    symbol("i"),
                ]),
                "\u{284c}\u{280f}\u{2817}\u{2815}\u{2819}\u{2878}\u{2837}\u{280a}\u{2800}\u{2836}\u{2821}\u{283e}\u{286e}\u{281d}\u{280a}",
            ),
            (
                "log-base",
                row(vec![
                    sub(symbol("log"), symbol("2")),
                    operator("\u{2061}"),
                    symbol("x"),
                ]),
                "\u{284c}\u{2807}\u{2815}\u{281b}\u{2878}\u{2823}\u{282d}",
            ),
            (
                "ln",
                row(vec![symbol("ln"), operator("\u{2061}"), symbol("x")]),
                "\u{284c}\u{2807}\u{281d}\u{2800}\u{282d}",
            ),
            (
                "pmatrix",
                matrix(
                    "(",
                    ")",
                    vec![
                        vec![row(vec![symbol("a")]), row(vec![symbol("b")])],
                        vec![row(vec![symbol("c")]), row(vec![symbol("d")])],
                    ],
                ),
                "\u{284c}\u{2803}\u{2811}\u{281b}\u{280a}\u{281d}\u{2837}\u{280f}\u{280d}\u{2801}\u{281e}\u{2817}\u{280a}\u{282d}\u{283e}\u{2801}\u{282f}\u{2803}\u{284c}\u{284c}\u{2800}\u{2809}\u{282f}\u{2819}\u{284c}\u{2811}\u{281d}\u{2819}\u{2837}\u{280f}\u{280d}\u{2801}\u{281e}\u{2817}\u{280a}\u{282d}\u{283e}",
            ),
            (
                "abs",
                fenced("|", vec![symbol("x")], "|"),
                "\u{280c}\u{282d}\u{280c}",
            ),
            (
                "negative",
                row(vec![operator("-"), symbol("x")]),
                "\u{2800}\u{2824}\u{282d}",
            ),
            (
                "two-x",
                row(vec![symbol("2"), symbol("x")]),
                "\u{2823}\u{282d}",
            ),
        ];
        for (name, formula, expected) in cases {
            assert_eq!(
                braille(&formula).as_deref(),
                Some(expected),
                "euro braille fixture {name}"
            );
        }
        assert_eq!(braille(&row(vec![])), None);
        assert_eq!(braille(&Formula::Phantom(vec![symbol("x")])), None);
    }
}
