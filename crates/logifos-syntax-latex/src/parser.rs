//! The math-mode tokenizer and parser: a source string becomes a token
//! tree. The parser knows commands' argument shapes (how many group
//! arguments each takes, which take a token instead), scripts attach to the
//! preceding nucleus, and `\begin`/`\end` environments capture their bodies
//! with rows split on `\\` and cells on `&`.

use crate::error::{ParseError, ParseErrorKind};
use crate::model::Token;

/// Hard ceilings a parse runs under.
#[derive(Debug, Clone, Copy)]
pub struct ParseLimits {
    /// Maximum nesting depth of groups and scripts.
    pub depth: usize,
    /// Maximum token count in one parse.
    pub tokens: usize,
}

impl Default for ParseLimits {
    fn default() -> Self {
        Self {
            depth: 64,
            tokens: 50_000,
        }
    }
}

/// Commands taking one braced group argument.
const ONE_GROUP: &[&str] = &[
    "text",
    "mathrm",
    "mathbf",
    "mathit",
    "mathsf",
    "mathtt",
    "mathbb",
    "mathfrak",
    "mathcal",
    "boldsymbol",
    "operatorname",
    "textbf",
    "textit",
    "textrm",
    "underline",
    "overline",
    "hat",
    "widehat",
    "tilde",
    "widetilde",
    "bar",
    "vec",
    "dot",
    "ddot",
    "overbrace",
    "underbrace",
    "overrightarrow",
    "overleftarrow",
    "phantom",
    "hphantom",
    "vphantom",
    "color",
    "textcolor",
    "boxed",
    "substack",
    "not",
    "big",
    "Big",
    "bigg",
    "Bigg",
    "bigl",
    "Bigl",
    "biggl",
    "Biggl",
    "bigr",
    "Bigr",
    "biggr",
    "Biggr",
    "bigm",
    "Bigm",
    "biggm",
    "Biggm",
    "left",
    "right",
    "middle",
    "mbox",
    "verb",
    "pmb",
    "mathsfit",
    "mathop",
    "overbracket",
    "underbracket",
    "undergroup",
    "underlinesegment",
    "underleftarrow",
    "underleftrightarrow",
    "utilde",
    "Overrightarrow",
    "mathscr",
    "Braket",
    "Set",
    "hbox",
    "smash",
    "rlap",
    "mathrlap",
];

/// Commands taking two braced group arguments.
const TWO_GROUPS: &[&str] = &[
    "frac",
    "dfrac",
    "tfrac",
    "cfrac",
    "binom",
    "dbinom",
    "tbinom",
    "genfrac",
    "overbrace",
    "underbrace",
    "prescript",
    "raisebox",
    "overset",
    "underset",
    "stackrel",
    "stackbin",
    "fcolorbox",
];

/// Commands taking four braced group arguments.
const FOUR_GROUPS: &[&str] = &["mathchoice"];

/// The x-arrow family: `[`below`]{above}` scripts on a base arrow.
const X_ARROWS: &[&str] = &[
    "xrightarrow",
    "xleftarrow",
    "xleftrightarrow",
    "xRightarrow",
    "xLeftarrow",
    "xLeftrightarrow",
    "xhookrightarrow",
    "xhookleftarrow",
    "xrightleftharpoons",
    "xleftrightharpoons",
    "xrightleftarrows",
    "xtwoheadrightarrow",
    "xtwoheadleftarrow",
    "xmapsto",
    "xleftequilibrium",
    "xrightequilibrium",
];

/// Commands whose (first) argument is a single token, braced or not.
const ONE_TOKEN: &[&str] = &[
    "sqrt", "acute", "breve", "check", "grave", "mathring", "prime",
];

struct Parser<'a> {
    bytes: &'a [u8],
    source: &'a str,
    offset: usize,
    limits: ParseLimits,
    tokens: usize,
}

/// Parses a math-mode source into a token tree.
pub fn parse(source: &str) -> Result<Vec<Token>, ParseError> {
    parse_with_limits(source, ParseLimits::default())
}

/// Parses within caller-selected ceilings.
pub fn parse_with_limits(source: &str, limits: ParseLimits) -> Result<Vec<Token>, ParseError> {
    let mut parser = Parser {
        bytes: source.as_bytes(),
        source,
        offset: 0,
        limits,
        tokens: 0,
    };
    let tokens = parser.parse_body(None)?;
    if parser.offset < parser.bytes.len() {
        return Err(parser.fail(ParseErrorKind::MalformedLatex, "unbalanced group"));
    }
    Ok(tokens)
}

impl<'a> Parser<'a> {
    fn fail(&self, kind: ParseErrorKind, message: &'static str) -> ParseError {
        ParseError::new(kind, self.offset, message)
    }

    fn charge(&mut self) -> Result<(), ParseError> {
        self.tokens += 1;
        if self.tokens > self.limits.tokens {
            return Err(self.fail(ParseErrorKind::ResourceLimit, "token limit exceeded"));
        }
        Ok(())
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.offset).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let byte = self.peek();
        if byte.is_some() {
            self.offset += 1;
        }
        byte
    }

    fn skip_spaces(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.offset += 1;
        }
    }

    fn read_name(&mut self) -> String {
        let start = self.offset;
        while matches!(self.peek(), Some(b) if b.is_ascii_alphabetic()) {
            self.offset += 1;
        }
        if self.offset == start {
            // A single non-letter command character: `\{`, `\}`, `\,`, `\\`.
            self.offset += 1;
        }
        self.source[start..self.offset].to_owned()
    }

    fn read_group(&mut self) -> Result<Vec<Token>, ParseError> {
        self.skip_spaces();
        if self.peek() == Some(b'{') {
            self.offset += 1;
            let tokens = self.parse_body(Some(b'}'))?;
            self.offset += 1; // the closing brace
            Ok(tokens)
        } else {
            let token = self.parse_plain_token()?;
            Ok(vec![token])
        }
    }

    fn read_optional_bracket(&mut self) -> Result<Option<String>, ParseError> {
        self.skip_spaces();
        if self.peek() != Some(b'[') {
            return Ok(None);
        }
        self.offset += 1;
        let start = self.offset;
        while let Some(byte) = self.peek() {
            if byte == b']' {
                let text = self.source[start..self.offset].to_owned();
                self.offset += 1;
                return Ok(Some(text));
            }
            self.offset += 1;
        }
        Err(self.fail(ParseErrorKind::MalformedLatex, "unclosed bracket"))
    }

    fn read_braced_text(&mut self) -> Result<String, ParseError> {
        self.skip_spaces();
        if self.peek() != Some(b'{') {
            return Err(self.fail(
                ParseErrorKind::MalformedLatex,
                "a braced argument is required here",
            ));
        }
        self.offset += 1;
        let start = self.offset;
        let mut depth = 1;
        while let Some(byte) = self.bump() {
            match byte {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(self.source[start..self.offset - 1].to_owned());
                    }
                }
                _ => {}
            }
        }
        Err(self.fail(ParseErrorKind::MalformedLatex, "unclosed group"))
    }

    /// One LaTeX dimension: an optional sign, digits with an optional
    /// decimal point, and a unit (`em`, `ex`, `px`, `pt`, `mu`).
    fn read_dimension(&mut self) -> Result<String, ParseError> {
        self.skip_spaces();
        let start = self.offset;
        if matches!(self.peek(), Some(b'-') | Some(b'+')) {
            self.offset += 1;
        }
        while matches!(self.peek(), Some(b) if b.is_ascii_digit() || b == b'.') {
            self.offset += 1;
        }
        for unit in ["em", "ex", "px", "pt", "mu"] {
            if self.source[self.offset..].starts_with(unit) {
                self.offset += unit.len();
                let text = self.source[start..self.offset].to_owned();
                if text.len() > unit.len() {
                    return Ok(text);
                }
                self.offset = start;
                return Err(self.fail(ParseErrorKind::MalformedLatex, "a dimension is required"));
            }
        }
        self.offset = start;
        Err(self.fail(ParseErrorKind::MalformedLatex, "a dimension is required"))
    }

    /// Parses tokens until the closer (an unmatched `}` at this depth) or
    /// the end of source.
    fn parse_body(&mut self, closer: Option<u8>) -> Result<Vec<Token>, ParseError> {
        let tokens = self.parse_body_tokens(closer)?;
        Ok(brace_infix(tokens))
    }

    fn parse_body_tokens(&mut self, closer: Option<u8>) -> Result<Vec<Token>, ParseError> {
        let mut tokens = Vec::new();
        loop {
            self.skip_spaces();
            let Some(byte) = self.peek() else {
                if closer.is_some() {
                    return Err(self.fail(ParseErrorKind::MalformedLatex, "unclosed group"));
                }
                return Ok(tokens);
            };
            if Some(byte) == closer {
                return Ok(tokens);
            }
            let token = self.parse_token()?;
            // LaTeX's postfix limit switches bind the token before them:
            // the scripts that follow attach to the switch and ride to
            // that token (`\lim\limits_{i}`).
            let switch = match &token {
                Token::Command { name, args } if args.is_empty() => match name.as_str() {
                    "limits" | "nolimits" => Some(name.clone()),
                    _ => None,
                },
                Token::Scripted { nucleus, .. } => match nucleus.as_ref() {
                    Token::Command { name, args } if args.is_empty() => match name.as_str() {
                        "limits" | "nolimits" => Some(name.clone()),
                        _ => None,
                    },
                    _ => None,
                },
                _ => None,
            };
            if let Some(name) = switch {
                if let Some(previous) = tokens.pop() {
                    let bound = Token::Command {
                        name,
                        args: vec![vec![previous]],
                    };
                    let rebound = match token {
                        Token::Scripted {
                            nucleus: _,
                            sub,
                            sup,
                        } => Token::Scripted {
                            nucleus: Box::new(bound),
                            sub,
                            sup,
                        },
                        _ => bound,
                    };
                    tokens.push(rebound);
                    continue;
                }
            }
            tokens.push(token);
        }
    }

    fn parse_token(&mut self) -> Result<Token, ParseError> {
        let token = self.parse_plain_token()?;
        self.maybe_scripts(token)
    }

    /// One token with no script binding: a single-token script argument
    /// must not swallow the scripts that follow it (`x_i^2` is msubsup).
    fn parse_plain_token(&mut self) -> Result<Token, ParseError> {
        self.charge()?;
        let byte = self
            .bump()
            .ok_or_else(|| self.fail(ParseErrorKind::MalformedLatex, "unexpected end of source"))?;
        let token = match byte {
            b'{' => {
                let tokens = self.parse_body(Some(b'}'))?;
                self.offset += 1; // the closing brace
                Token::Group(tokens)
            }
            b'}' => {
                return Err(self.fail(ParseErrorKind::MalformedLatex, "unmatched closing brace"));
            }
            b'^' | b'_' => {
                return Err(self.fail(ParseErrorKind::MalformedLatex, "a script with no nucleus"));
            }
            b'\\' => self.parse_command()?,
            b if b >= 0x80 => {
                // One UTF-8 character per atom: the source is a &str and
                // the bytes walk must not split its multi-byte encoding.
                let rest = &self.source[self.offset - 1..];
                let character = rest
                    .chars()
                    .next()
                    .ok_or_else(|| self.fail(ParseErrorKind::MalformedLatex, "invalid utf-8"))?;
                self.offset += character.len_utf8() - 1;
                Token::Atom(character.to_string())
            }
            other => Token::Atom((other as char).to_string()),
        };
        Ok(token)
    }

    fn parse_command(&mut self) -> Result<Token, ParseError> {
        let name = self.read_name();
        match name.as_str() {
            "begin" | "end" => {
                let environment = self.read_braced_text()?;
                if name == "end" {
                    return Ok(Token::Command {
                        name,
                        args: vec![vec![Token::Atom(environment)]],
                    });
                }
                self.parse_environment(&environment)
            }
            "sqrt" => {
                let degree = self.read_optional_bracket()?;
                self.skip_spaces();
                let radicand = if self.peek() == Some(b'\\') {
                    self.offset += 1;
                    let inner = self.read_name();
                    vec![Token::Atom(format!("\\{inner}"))]
                } else {
                    self.read_group()?
                };
                let mut args = Vec::new();
                if let Some(degree) = degree {
                    // The index is tokens, not raw text: `\sqrt[\small 3]`.
                    args.push(crate::parse(&degree)?);
                }
                args.push(radicand);
                Ok(Token::Command {
                    name: "sqrt".into(),
                    args,
                })
            }
            _ => self.parse_command_args(name),
        }
    }

    fn parse_environment(&mut self, opened: &str) -> Result<Token, ParseError> {
        let options = {
            let mut options = Vec::new();
            while let Some(option) = self.read_optional_bracket()? {
                options.push(option);
            }
            options
        };
        let spec = if matches!(opened, "array" | "array*" | "alignat" | "alignat*") {
            Some(self.read_braced_text()?)
        } else {
            None
        };
        let mut rows = Vec::new();
        let mut row: Vec<Vec<Token>> = vec![Vec::new()];
        loop {
            self.skip_spaces();
            let Some(byte) = self.peek() else {
                return Err(self.fail(
                    ParseErrorKind::MalformedLatex,
                    "the environment never closes",
                ));
            };
            if byte == b'\\' && matches!(self.bytes.get(self.offset + 1), Some(b'\\')) {
                self.offset += 2;
                rows.push(std::mem::take(&mut row));
                row = vec![Vec::new()];
                continue;
            }
            if byte == b'&' {
                self.offset += 1;
                row.push(Vec::new());
                continue;
            }
            if byte == b'\\' {
                self.offset += 1;
                let name = self.read_name();
                if name == "end" {
                    self.skip_spaces();
                    let closing = self.read_braced_text()?;
                    if closing != *opened {
                        return Err(self.fail(
                            ParseErrorKind::MalformedLatex,
                            "the closing environment name differs",
                        ));
                    }
                    if rows.iter().any(|r| !r.is_empty()) || row.iter().any(|c| !c.is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    }
                    if rows.is_empty() {
                        rows = vec![row];
                    }
                    return Ok(Token::Environment {
                        name: closing.to_owned(),
                        options,
                        spec,
                        rows,
                    });
                }
                let token = self.parse_command_args(name)?;
                row.last_mut().unwrap().push(token);
                continue;
            }
            let token = self.parse_token()?;
            row.last_mut().unwrap().push(token);
        }
    }

    /// Parses one already-named command's arguments and classifies it: a
    /// known symbol resolves to its spelling, delimiter commands capture
    /// one raw token, arity-carrying commands capture their groups, and an
    /// unknown argument-less command rides as-is for the transformer.
    fn parse_command_args(&mut self, name: String) -> Result<Token, ParseError> {
        if matches!(name.as_str(), "text" | "mbox") {
            let text = self.read_braced_text()?;
            return Ok(Token::Command {
                name,
                args: vec![vec![Token::Atom(text)]],
            });
        }
        if name == "verb" {
            // \verb|...|: the delimiter is the next character, the content
            // runs verbatim to the next occurrence.
            let delimiter = self.bump().ok_or_else(|| {
                self.fail(ParseErrorKind::MalformedLatex, "verb needs a delimiter")
            })?;
            let start = self.offset;
            while let Some(byte) = self.peek() {
                if byte == delimiter {
                    let text = self.source[start..self.offset].to_owned();
                    self.offset += 1;
                    return Ok(Token::Command {
                        name,
                        args: vec![vec![Token::Atom(text)]],
                    });
                }
                self.offset += 1;
            }
            return Err(self.fail(ParseErrorKind::MalformedLatex, "unclosed verb"));
        }
        // The x-arrows take an optional below-script and one above-script.
        if X_ARROWS.contains(&name.as_str()) {
            let mut args = Vec::new();
            if let Some(below) = self.read_optional_bracket()? {
                // The below-script is tokens, not raw text.
                args.push(crate::parse(&below)?);
            }
            self.skip_spaces();
            if self.peek() == Some(b'{') {
                args.push(self.read_group()?);
            }
            return Ok(Token::Command { name, args });
        }
        // \rule[raise]{width}{height}: braced dimensions, the raise
        // optional.
        if name == "rule" {
            let mut args = Vec::new();
            if let Some(raise) = self.read_optional_bracket()? {
                args.push(vec![Token::Atom(raise)]);
            }
            args.push(vec![Token::Atom(self.read_braced_text()?)]);
            args.push(vec![Token::Atom(self.read_braced_text()?)]);
            return Ok(Token::Command { name, args });
        }
        // Dimension commands read one raw dimension argument (braced or
        // bare): `-1.5em`, `0.7em`.
        if matches!(name.as_str(), "kern" | "mkern" | "hspace") {
            let dimension = self.read_dimension()?;
            return Ok(Token::Command {
                name,
                args: vec![vec![Token::Atom(dimension)]],
            });
        }
        match name.as_str() {
            "left" | "right" | "middle" | "big" | "Big" | "bigg" | "Bigg" | "bigl" | "Bigl"
            | "biggl" | "Biggl" | "bigr" | "Bigr" | "biggr" | "Biggr" | "bigm" | "Bigm"
            | "biggm" | "Biggm" => {
                self.skip_spaces();
                if self.peek() == Some(b'\\') {
                    self.offset += 1;
                    let delimiter = format!("\\{}", self.read_name());
                    Ok(Token::Command {
                        name,
                        args: vec![vec![Token::Atom(delimiter)]],
                    })
                } else {
                    let delimiter = self.bump().ok_or_else(|| {
                        self.fail(ParseErrorKind::MalformedLatex, "a delimiter is required")
                    })?;
                    Ok(Token::Command {
                        name,
                        args: vec![vec![Token::Atom((delimiter as char).to_string())]],
                    })
                }
            }
            _ if ONE_GROUP.contains(&name.as_str()) => Ok(Token::Command {
                args: vec![self.read_group()?],
                name,
            }),
            _ if TWO_GROUPS.contains(&name.as_str()) => {
                let args = vec![self.read_group()?, self.read_group()?];
                Ok(Token::Command { name, args })
            }
            _ if FOUR_GROUPS.contains(&name.as_str()) => {
                let args = vec![
                    self.read_group()?,
                    self.read_group()?,
                    self.read_group()?,
                    self.read_group()?,
                ];
                Ok(Token::Command { name, args })
            }
            _ if ONE_TOKEN.contains(&name.as_str()) => {
                self.skip_spaces();
                let args = if self.peek() == Some(b'\\') {
                    self.offset += 1;
                    let inner = self.read_name();
                    vec![vec![Token::Atom(format!("\\{inner}"))]]
                } else {
                    vec![self.read_group()?]
                };
                Ok(Token::Command { name, args })
            }
            "{" | "}" | "$" | "%" | "#" | "&" | "_" => Ok(Token::Atom(name)),
            _ => {
                if let Some(spelling) = crate::symbols::symbol_spelling(&name) {
                    return Ok(Token::Atom(spelling.to_owned()));
                }
                Ok(Token::Command {
                    name,
                    args: Vec::new(),
                })
            }
        }
    }

    fn maybe_scripts(&mut self, nucleus: Token) -> Result<Token, ParseError> {
        self.skip_spaces();
        let mut sub = None;
        let mut sup = None;
        loop {
            match self.peek() {
                Some(b'_') => {
                    self.offset += 1;
                    if sub.is_some() {
                        return Err(self.fail(ParseErrorKind::MalformedLatex, "double subscript"));
                    }
                    let tokens = self.read_group()?;
                    sub = Some(Box::new(collapse(tokens)));
                }
                Some(b'^') => {
                    self.offset += 1;
                    if sup.is_some() {
                        return Err(self.fail(ParseErrorKind::MalformedLatex, "double superscript"));
                    }
                    let tokens = self.read_group()?;
                    sup = Some(Box::new(collapse(tokens)));
                }
                _ => break,
            }
            self.skip_spaces();
        }
        if sub.is_none() && sup.is_none() {
            return Ok(nucleus);
        }
        Ok(Token::Scripted {
            nucleus: Box::new(nucleus),
            sub,
            sup,
        })
    }
}

/// `{a \brace b}` and `{a \brack b}`: the TeX infix that fences a
/// fraction with braces or brackets. The body splits into the opening
/// fence, a plain fraction of what stood before and after the infix, and
/// the closing fence.
fn brace_infix(tokens: Vec<Token>) -> Vec<Token> {
    let index = tokens.iter().position(|token| {
        matches!(
            token,
            Token::Command { name, args }
                if args.is_empty()
                    && matches!(name.as_str(), "brace" | "brack" | "atop" | "above")
        )
    });
    let Some(index) = index else {
        return tokens;
    };
    let fence = match &tokens[index] {
        Token::Command { name, .. } => name.clone(),
        _ => unreachable!("position found the command"),
    };
    let numerator = tokens[..index].to_vec();
    let denominator = tokens[index + 1..].to_vec();
    if matches!(fence.as_str(), "atop" | "above") {
        // The ruleless fraction. `\above` takes a dimension the model
        // does not carry; it rides off the denominator's front.
        let denominator = strip_leading_dimension(denominator);
        return vec![Token::Command {
            name: "frac_nobar".to_owned(),
            args: vec![numerator, denominator],
        }];
    }
    let (open, close) = if fence == "brace" {
        ("{", "}")
    } else {
        ("[", "]")
    };
    vec![
        Token::Atom(open.to_owned()),
        Token::Command {
            name: "frac".to_owned(),
            args: vec![numerator, denominator],
        },
        Token::Atom(close.to_owned()),
    ]
}

/// `\above 1pt`: the infix's dimension argument rides as one atom.
fn strip_leading_dimension(mut tokens: Vec<Token>) -> Vec<Token> {
    let leading = matches!(
        tokens.first(),
        Some(Token::Atom(text)) if text.chars().next().is_some_and(|c| c.is_ascii_digit())
    );
    if leading {
        tokens.remove(0);
    }
    tokens
}
fn collapse(tokens: Vec<Token>) -> Token {
    if tokens.len() == 1 {
        tokens.into_iter().next().unwrap()
    } else {
        Token::Group(tokens)
    }
}
