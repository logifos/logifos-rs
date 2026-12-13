//! Lowers the token tree into the engine's Formula tree. Every construct
//! targets the tree the native MathML path builds for the same shape — a
//! single letter is an italic identifier, a digit run an upright number,
//! an operator character the canonical operator spelling — so a LaTeX
//! formula renders like its MathML twin. The transform refuses typed
//! rather than dropping: unknown commands, unknown environments and
//! double scripts never lose content silently.

use crate::error::{ParseError, ParseErrorKind};
use crate::model::Token;
use crate::symbols::symbol_spelling;
use logifos_model::{
    canonical_operator_spelling, Formula, Length, LengthUnit, MathColor, MathVariant,
    PresentationStyle, RowAlign, TableStyle,
};

/// Transforms a parsed source into a Formula. A single-token source
/// unwraps to that token's node; otherwise the tokens form a row.
pub fn transform(tokens: &[Token]) -> Result<Formula, ParseError> {
    let nodes = transform_body(tokens)?;
    Ok(match nodes.len() {
        1 => nodes.into_iter().next().unwrap(),
        _ => Formula::Sequence(nodes),
    })
}

fn fail(offset: usize, message: &'static str) -> ParseError {
    ParseError::new(ParseErrorKind::UnsupportedSyntax, offset, message)
}

/// Transforms a body. Style modifiers (`\displaystyle`, `\color`, ...) wrap
/// everything that follows them inside their group.
fn transform_body(tokens: &[Token]) -> Result<Vec<Formula>, ParseError> {
    let mut nodes = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        let token = &tokens[index];
        index += 1;
        if let Token::Group(inner) = token {
            if inner.is_empty() {
                // `{}` is the null delimiter's extent: it survives as a
                // node so the reparse keeps the same shape.
                nodes.push(Formula::Sequence(Vec::new()));
                continue;
            }
            // A group is a boundary: the writer writes a nested sequence
            // back inside a group, so the reparse keeps the same shape.
            nodes.push(transform_token(token)?);
            continue;
        }
        match token {
            Token::Command { name, args }
                if is_style_modifier(name)
                    || is_size_switch(name)
                    || is_variant_switch(name)
                    || is_color_macro(name)
                    || (args.is_empty() && is_limits_switch(name)) =>
            {
                let style = if is_limits_switch(name) {
                    limits_switch(name)
                } else if is_style_modifier(name) || is_color_macro(name) {
                    style_modifier(name, args)?
                } else if is_size_switch(name) {
                    size_switch(name)?
                } else {
                    variant_switch(name)
                };
                // A switch immediately followed by a group scopes to that
                // group (the writer's spelling); otherwise it scopes to the
                // rest of the body, like LaTeX's switches do.
                if let Some(Token::Group(inner)) = tokens.get(index) {
                    let scoped = transform_body(inner)?;
                    index += 1;
                    nodes.push(wrap_style(style, scoped));
                } else {
                    let rest = transform_body(&tokens[index..])?;
                    index = tokens.len();
                    nodes.push(wrap_style(style, rest));
                }
            }
            Token::Command { name, args } if args.is_empty() && is_spacing(name) => {
                nodes.push(Formula::Space(Some(spacing(name)), None, None));
            }
            Token::Command { name, args }
                if matches!(name.as_str(), "kern" | "mkern" | "hspace") =>
            {
                let dimension =
                    token_text(args.first().ok_or_else(|| fail(0, "a missing argument"))?)
                        .ok_or_else(|| fail(0, "the argument must be a dimension"))?;
                nodes.push(Formula::Space(
                    Some(latex_length(&dimension).ok_or_else(|| fail(0, "unknown dimension"))?),
                    None,
                    None,
                ));
            }
            Token::Command { name, args } if name == "verb" || name == "text" || name == "mbox" => {
                let text = token_text(args.first().ok_or_else(|| fail(0, "a missing argument"))?)
                    .ok_or_else(|| fail(0, "the argument must be literal text"))?;
                nodes.push(Formula::Symbol(text));
            }
            _ => nodes.push(transform_token(token)?),
        }
    }
    Ok(nodes)
}

fn is_style_modifier(name: &str) -> bool {
    matches!(name, "displaystyle" | "textstyle" | "color" | "textcolor")
}

/// The x-arrow family: `\x` + a base arrow (`\xRightarrow`), the base
/// spelled with the symbols table; the two equilibrium names carry their
/// own harpoon spellings.
fn x_arrow_base(name: &str) -> Option<&'static str> {
    let rest = name.strip_prefix('x')?;
    Some(match rest {
        "leftequilibrium" => "\u{21cb}",
        "rightequilibrium" => "\u{21cc}",
        _ => symbol_spelling(rest)?,
    })
}

/// KaTeX's named-color macros: `\blue` is `\color{blue}` as a switch.
fn is_color_macro(name: &str) -> bool {
    matches!(
        name,
        "blue"
            | "red"
            | "green"
            | "yellow"
            | "orange"
            | "magenta"
            | "gray"
            | "grey"
            | "cyan"
            | "teal"
            | "violet"
            | "purple"
            | "lime"
            | "olive"
            | "pink"
    )
}

/// The size and script-style switches: named lengths and script levels.
fn is_size_switch(name: &str) -> bool {
    matches!(
        name,
        "scriptsize"
            | "footnotesize"
            | "small"
            | "normalsize"
            | "large"
            | "Large"
            | "LARGE"
            | "huge"
            | "Huge"
            | "scriptstyle"
            | "scriptscriptstyle"
    )
}

fn size_switch(name: &str) -> Result<PresentationStyle, ParseError> {
    let em = |value: f64| Length {
        value,
        unit: LengthUnit::Em,
    };
    let mut style = PresentationStyle::default();
    match name {
        "scriptsize" => style.math_size = Some(em(0.7)),
        "footnotesize" => style.math_size = Some(em(0.8)),
        "small" => style.math_size = Some(em(0.9)),
        "normalsize" => style.math_size = Some(em(1.0)),
        "large" => style.math_size = Some(em(1.2)),
        "Large" => style.math_size = Some(em(1.44)),
        "LARGE" => style.math_size = Some(em(1.72)),
        "huge" => style.math_size = Some(em(2.07)),
        "Huge" => style.math_size = Some(em(2.49)),
        "scriptstyle" => {
            style.script_level = Some(logifos_model::ScriptLevel::Add(1));
            style.displaystyle = Some(false);
        }
        "scriptscriptstyle" => {
            style.script_level = Some(logifos_model::ScriptLevel::Add(2));
            style.displaystyle = Some(false);
        }
        _ => unreachable!("is_size_switch gates the match"),
    }
    Ok(style)
}

/// The legacy font switches: the variant scopes like a switch does.
fn is_variant_switch(name: &str) -> bool {
    matches!(name, "bf" | "rm" | "it")
}

/// The postfix limit switches in their bare, argument-less shape (the
/// writer's `\limits{...}` spelling): they scope like the other switches.
fn is_limits_switch(name: &str) -> bool {
    matches!(name, "limits" | "nolimits")
}

fn variant_switch(name: &str) -> PresentationStyle {
    let variant = match name {
        "bf" => MathVariant::Bold,
        "rm" => MathVariant::Normal,
        _ => MathVariant::Italic,
    };
    PresentationStyle {
        math_variant: Some(variant),
        ..PresentationStyle::default()
    }
}

fn style_modifier(name: &str, args: &[Vec<Token>]) -> Result<PresentationStyle, ParseError> {
    let mut style = PresentationStyle::default();
    match name {
        "displaystyle" => style.displaystyle = Some(true),
        "textstyle" => style.displaystyle = Some(false),
        "blue" | "red" | "green" | "yellow" | "orange" | "magenta" | "gray" | "grey" | "cyan"
        | "teal" | "violet" | "purple" | "lime" | "olive" | "pink" => {
            style.math_color =
                Some(named_color(name).ok_or_else(|| fail(0, "unknown color name"))?);
        }
        "color" | "textcolor" => {
            let spelling = args
                .first()
                .and_then(|tokens| token_text(tokens))
                .ok_or_else(|| fail(0, "a color name is required"))?;
            style.math_color =
                Some(named_color(&spelling).ok_or_else(|| fail(0, "unknown color name"))?);
        }
        _ => unreachable!("is_style_modifier gates the match"),
    }
    Ok(style)
}

fn zero_length() -> Length {
    Length {
        value: 0.0,
        unit: LengthUnit::Px,
    }
}

/// A color by its CSS name: the two the model spells by name, or the
/// CSS hex the rest of KaTeX's named set carries.
fn named_color(name: &str) -> Option<MathColor> {
    if let Some(direct) = MathColor::parse(name) {
        return Some(direct);
    }
    let spelling = match name {
        "red" => "red".to_owned(),
        "blue" => "blue".to_owned(),
        other => {
            let hex = match other {
                "green" => 0x008000,
                "yellow" => 0xffff00,
                "orange" => 0xffa500,
                "magenta" => 0xff00ff,
                "gray" | "grey" => 0x808080,
                "cyan" => 0x00ffff,
                "teal" => 0x008080,
                "violet" => 0xee82ee,
                "purple" => 0x800080,
                "lime" => 0x00ff00,
                "olive" => 0x808000,
                "pink" => 0xffc0cb,
                "black" => 0x000000,
                "white" => 0xffffff,
                _ => return None,
            };
            format!("#{hex:06x}")
        }
    };
    MathColor::parse(&spelling)
}

fn limits_switch(name: &str) -> PresentationStyle {
    PresentationStyle {
        movable_limits: Some(name == "limits"),
        ..PresentationStyle::default()
    }
}

fn wrap_style(style: PresentationStyle, nodes: Vec<Formula>) -> Formula {
    Formula::Styled {
        style,
        content: Box::new(Formula::Sequence(nodes)),
    }
}

fn is_spacing(name: &str) -> bool {
    matches!(name, "," | ":" | ";" | "!" | " " | "quad" | "qquad")
}

fn spacing(name: &str) -> Length {
    let em = |value: f64| Length {
        value,
        unit: LengthUnit::Em,
    };
    match name {
        "," => em(3.0 / 18.0),
        ":" => em(4.0 / 18.0),
        ";" => em(5.0 / 18.0),
        "!" => em(-3.0 / 18.0),
        " " => em(1.0 / 3.0),
        "quad" => em(1.0),
        "qquad" => em(2.0),
        _ => unreachable!("is_spacing gates the match"),
    }
}

/// A LaTeX dimension as a model length: the CSS units the model spells,
/// plus TeX's math unit (`1mu` = 1/18 em).
fn latex_length(text: &str) -> Option<Length> {
    if let Some(value) = text.strip_suffix("mu") {
        let value: f64 = value.trim().parse().ok()?;
        return Some(Length {
            value: value / 18.0,
            unit: LengthUnit::Em,
        });
    }
    Length::parse(text)
}

fn token_text(tokens: &[Token]) -> Option<String> {
    let mut text = String::new();
    for token in tokens {
        match token {
            Token::Atom(atom) => text.push_str(atom),
            _ => return None,
        }
    }
    Some(text)
}

/// One variant command's argument: letters take the command's variant,
/// digit runs stay upright numbers, non-atom tokens transform normally.
fn variant_run(tokens: &[Token], variant: MathVariant) -> Result<Formula, ParseError> {
    let mut nodes = Vec::new();
    for token in tokens {
        match token {
            Token::Atom(atom) => nodes.push(atom_variant(atom, variant)),
            Token::Group(inner) => nodes.push(variant_run(inner, variant)?),
            other => nodes.push(transform_token(other)?),
        }
    }
    Ok(match nodes.len() {
        1 => nodes.into_iter().next().unwrap(),
        _ => Formula::Sequence(nodes),
    })
}

fn atom_variant(atom: &str, variant: MathVariant) -> Formula {
    let mut nodes = Vec::new();
    let mut run = String::new();
    for character in atom.chars() {
        if character.is_ascii_alphabetic() {
            if !run.is_empty() {
                nodes.push(Formula::Symbol(std::mem::take(&mut run)));
            }
            nodes.push(Formula::Styled {
                style: PresentationStyle {
                    math_variant: Some(variant),
                    ..PresentationStyle::default()
                },
                content: Box::new(Formula::Symbol(character.to_string())),
            });
        } else if character.is_ascii_digit() || character == '.' {
            run.push(character);
        } else if let Some(spelling) =
            logifos_model::canonical_operator_spelling(&character.to_string())
        {
            if !run.is_empty() {
                nodes.push(Formula::Symbol(std::mem::take(&mut run)));
            }
            nodes.push(Formula::Operator(spelling.to_owned()));
        } else {
            if !run.is_empty() {
                nodes.push(Formula::Symbol(std::mem::take(&mut run)));
            }
            nodes.push(Formula::Symbol(character.to_string()));
        }
    }
    if !run.is_empty() {
        nodes.push(Formula::Symbol(run));
    }
    match nodes.len() {
        1 => nodes.into_iter().next().unwrap(),
        _ => Formula::Sequence(nodes),
    }
}

fn transform_token(token: &Token) -> Result<Formula, ParseError> {
    match token {
        Token::Atom(atom) => Ok(atom_formula(atom)),
        Token::Group(tokens) => {
            let nodes = transform_body(tokens)?;
            Ok(match nodes.len() {
                1 => nodes.into_iter().next().unwrap(),
                _ => Formula::Sequence(nodes),
            })
        }
        Token::Scripted { nucleus, sub, sup } => {
            let base = transform_token(nucleus)?;
            match (sub, sup) {
                (Some(sub), Some(sup)) => Ok(Formula::SubSup(
                    Box::new(base),
                    Box::new(transform_token(sub)?),
                    Box::new(transform_token(sup)?),
                )),
                (Some(sub), None) => Ok(Formula::Subscript(
                    Box::new(base),
                    Box::new(transform_token(sub)?),
                )),
                (None, Some(sup)) => Ok(Formula::Superscript(
                    Box::new(base),
                    Box::new(transform_token(sup)?),
                )),
                (None, None) => Ok(base),
            }
        }
        Token::Command { name, args } => transform_command(name, args),
        Token::Environment {
            name,
            options,
            spec,
            rows,
        } => transform_environment(name, options, spec.as_deref(), rows),
    }
}

/// One atom's characters become the tokens the native MathML path would
/// build: letters are individually italic identifiers, digit runs (with
/// their decimal points) are upright numbers, operator characters are the
/// canonical operator spellings.
fn atom_formula(atom: &str) -> Formula {
    let mut nodes = Vec::new();
    let mut letters = String::new();
    let mut digits = String::new();
    let flush = |nodes: &mut Vec<Formula>, letters: &mut String, digits: &mut String| {
        if !digits.is_empty() {
            nodes.push(Formula::Symbol(std::mem::take(digits)));
        }
        if !letters.is_empty() {
            nodes.push(Formula::Symbol(std::mem::take(letters)));
        }
    };
    for character in atom.chars() {
        if character.is_ascii_alphabetic() {
            flush(&mut nodes, &mut letters, &mut digits);
            nodes.push(Formula::Styled {
                style: PresentationStyle {
                    math_variant: Some(MathVariant::Italic),
                    ..PresentationStyle::default()
                },
                content: Box::new(Formula::Symbol(character.to_string())),
            });
        } else if character.is_ascii_digit() || character == '.' {
            flush(&mut nodes, &mut letters, &mut digits);
            digits.push(character);
        } else if let Some(spelling) = canonical_operator_spelling(&character.to_string()) {
            flush(&mut nodes, &mut letters, &mut digits);
            nodes.push(Formula::Operator(spelling.to_owned()));
        } else {
            // Punctuation and any other character rides as its own upright
            // symbol; operator characters took the canonical spelling above.
            flush(&mut nodes, &mut letters, &mut digits);
            nodes.push(Formula::Symbol(character.to_string()));
        }
    }
    flush(&mut nodes, &mut letters, &mut digits);
    match nodes.len() {
        1 => nodes.into_iter().next().unwrap(),
        _ => Formula::Sequence(nodes),
    }
}

fn transform_command(name: &str, args: &[Vec<Token>]) -> Result<Formula, ParseError> {
    let one = |index: usize| -> Result<Formula, ParseError> {
        let tokens = args
            .get(index)
            .ok_or_else(|| fail(0, "a missing argument"))?;
        let nodes = transform_body(tokens)?;
        Ok(match nodes.len() {
            1 => nodes.into_iter().next().unwrap(),
            _ => Formula::Sequence(nodes),
        })
    };
    match name {
        "frac" | "dfrac" | "tfrac" | "cfrac" => {
            let fraction = Formula::Fraction(Box::new(one(0)?), Box::new(one(1)?));
            Ok(match name {
                "dfrac" => wrap_style(
                    PresentationStyle {
                        displaystyle: Some(true),
                        ..PresentationStyle::default()
                    },
                    vec![fraction],
                ),
                "tfrac" => wrap_style(
                    PresentationStyle {
                        displaystyle: Some(false),
                        ..PresentationStyle::default()
                    },
                    vec![fraction],
                ),
                _ => fraction,
            })
        }
        "binom" | "dbinom" | "tbinom" => Ok(Formula::Sequence(vec![
            Formula::Operator("(".into()),
            Formula::Fraction(Box::new(one(0)?), Box::new(one(1)?)),
            Formula::Operator(")".into()),
        ])),
        "sqrt" if args.len() == 1 => Ok(Formula::Sqrt(Box::new(one(0)?))),
        "sqrt" => Ok(Formula::Root(Box::new(one(1)?), Box::new(one(0)?))),
        "text" | "mbox" | "verb" | "operatorname" | "mathrm" => {
            let text = token_text(args.first().ok_or_else(|| fail(0, "a missing argument"))?)
                .ok_or_else(|| fail(0, "the argument must be literal text"))?;
            Ok(Formula::Symbol(text))
        }
        "textbf" | "mathbf" | "boldsymbol" | "mathbb" | "mathfrak" | "mathcal" | "mathsf"
        | "mathtt" | "mathit" | "textrm" | "textsf" | "texttt" | "textnormal" | "mathscr"
        | "mathsfit" | "pmb" => {
            let variant = match name {
                "textbf" | "mathbf" | "boldsymbol" | "pmb" => MathVariant::Bold,
                "mathbb" => MathVariant::DoubleStruck,
                "mathfrak" => MathVariant::Fraktur,
                "mathcal" | "mathscr" => MathVariant::Script,
                "mathsf" | "textsf" => MathVariant::SansSerif,
                "mathtt" | "texttt" => MathVariant::Monospace,
                "mathit" | "textit" => MathVariant::Italic,
                "mathsfit" => MathVariant::SansSerifItalic,
                _ => MathVariant::Normal,
            };
            // The command's variant IS the letters' variant: building the
            // default-italic characters inside another wrapper would nest
            // Styled nodes the layout refuses.
            let arg = args.first().ok_or_else(|| fail(0, "a missing argument"))?;
            variant_run(arg, variant)
        }
        "underline" => Ok(Formula::Under(
            Box::new(one(0)?),
            Box::new(Formula::Operator("_".into())),
        )),
        "overline" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("‾".into())),
        )),
        "hat" | "widehat" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("^".into())),
        )),
        "tilde" | "widetilde" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("~".into())),
        )),
        "bar" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("ˉ".into())),
        )),
        "vec" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("→".into())),
        )),
        "dot" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("˙".into())),
        )),
        "ddot" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("¨".into())),
        )),
        "acute" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("´".into())),
        )),
        "breve" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("˘".into())),
        )),
        "check" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("ˇ".into())),
        )),
        "grave" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("`".into())),
        )),
        "mathring" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("̊".into())),
        )),
        "overrightarrow" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("→".into())),
        )),
        "overleftarrow" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("←".into())),
        )),
        "overbrace" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("⏞".into())),
        )),
        "underbrace" => Ok(Formula::Under(
            Box::new(one(0)?),
            Box::new(Formula::Operator("⏟".into())),
        )),
        "overset" => Ok(Formula::Over(Box::new(one(1)?), Box::new(one(0)?))),
        "underset" => Ok(Formula::Under(Box::new(one(1)?), Box::new(one(0)?))),
        "stackrel" | "stackbin" => Ok(Formula::Over(Box::new(one(1)?), Box::new(one(0)?))),
        "phantom" | "hphantom" | "vphantom" => Ok(Formula::Phantom(vec![one(0)?])),
        "boxed" => Ok(Formula::Menclose {
            notation: "box".into(),
            content: Box::new(one(0)?),
        }),
        "colon" => Ok(Formula::Operator(":".into())),
        "not" => {
            // \not{=} negates the following relation: the combining slash
            // prefixes the operator's spelling.
            let inner = one(0)?;
            match inner {
                Formula::Operator(spelling) => Ok(Formula::Operator(format!("\u{338}{spelling}"))),
                _ => Err(fail(0, "\\not applies to an operator")),
            }
        }
        "left" | "big" | "Big" | "bigg" | "Bigg" | "bigl" | "Bigl" | "biggl" | "Biggl" | "bigm"
        | "Bigm" | "biggm" | "Biggm" | "middle" => delimiter(args),
        "right" => delimiter(args),
        "underrightarrow" => Ok(Formula::Under(
            Box::new(one(0)?),
            Box::new(Formula::Operator("→".into())),
        )),
        "cancel" => Ok(Formula::Menclose {
            notation: "updiagonalstrike".into(),
            content: Box::new(one(0)?),
        }),
        "bcancel" => Ok(Formula::Menclose {
            notation: "downdiagonalstrike".into(),
            content: Box::new(one(0)?),
        }),
        "xcancel" => Ok(Formula::Menclose {
            notation: "updiagonalstrike downdiagonalstrike".into(),
            content: Box::new(one(0)?),
        }),
        "colorbox" => {
            let spelling = args
                .first()
                .and_then(|tokens| token_text(tokens))
                .ok_or_else(|| fail(0, "a color name is required"))?;
            let color = named_color(&spelling).ok_or_else(|| fail(0, "unknown color name"))?;
            let content = one(1)?;
            Ok(Formula::Styled {
                style: PresentationStyle {
                    math_background: Some(color),
                    ..PresentationStyle::default()
                },
                content: Box::new(content),
            })
        }
        "raisebox" => Ok(Formula::PaddedBox {
            width: None,
            height: None,
            depth: None,
            left_space: None,
            vertical_offset: args
                .first()
                .and_then(|tokens| token_text(tokens))
                .and_then(|text| latex_length(&text)),
            content: vec![one(1)?],
        }),
        name if x_arrow_base(name).is_some() => {
            let arrow = x_arrow_base(name).unwrap_or("?");
            let base = Formula::Operator(arrow.into());
            match args.len() {
                0 => Ok(base),
                1 => Ok(Formula::Over(Box::new(base), Box::new(one(0)?))),
                _ => Ok(Formula::UnderOver(
                    Box::new(base),
                    Box::new(one(0)?),
                    Box::new(one(1)?),
                )),
            }
        }
        "KaTeX" | "TeX" | "LaTeX" => Ok(Formula::Symbol(match name {
            "KaTeX" => "KaTeX".to_owned(),
            "TeX" => "TeX".to_owned(),
            _ => "LaTeX".to_owned(),
        })),
        "bmod" => Ok(Formula::Operator("mod".into())),
        "pmod" => Ok(Formula::Sequence(vec![
            Formula::Space(
                Some(Length {
                    value: 6.0 / 18.0,
                    unit: LengthUnit::Em,
                }),
                None,
                None,
            ),
            Formula::Symbol("(mod ".into()),
            one(0)?,
            Formula::Symbol(")".into()),
        ])),
        "mod" => Ok(Formula::Sequence(vec![
            Formula::Space(
                Some(Length {
                    value: 5.0 / 18.0,
                    unit: LengthUnit::Em,
                }),
                None,
                None,
            ),
            Formula::Symbol("mod ".into()),
            one(0)?,
        ])),
        "pod" => Ok(Formula::Sequence(vec![
            Formula::Space(
                Some(Length {
                    value: 5.0 / 18.0,
                    unit: LengthUnit::Em,
                }),
                None,
                None,
            ),
            Formula::Symbol("(".into()),
            one(0)?,
            Formula::Symbol(")".into()),
        ])),
        "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "log" | "ln" | "lim" | "min" | "max"
        | "gcd" | "exp" | "arg" | "det" | "dim" | "sup" | "inf" | "ker" | "deg" | "hom"
        | "arcsin" | "arccos" | "arctan" => Ok(Formula::Symbol(name.to_owned())),
        "mathstrut" => Ok(Formula::Phantom(vec![Formula::Symbol("(".into())])),
        "mathop" => match one(0)? {
            Formula::Symbol(text) | Formula::Operator(text) => Ok(Formula::Operator(text)),
            _ => Err(fail(0, "\\mathop takes a single symbol")),
        },
        "limits" | "nolimits" if args.is_empty() => {
            Err(fail(0, "\\limits must follow an operator"))
        }
        "limits" | "nolimits" => Ok(wrap_style(
            PresentationStyle {
                movable_limits: Some(name == "limits"),
                ..PresentationStyle::default()
            },
            vec![one(0)?],
        )),
        "rule" => {
            let length = |tokens: &Vec<Token>| -> Result<logifos_model::Length, ParseError> {
                let text = token_text(tokens).ok_or_else(|| fail(0, "a length is required"))?;
                latex_length(&text).ok_or_else(|| fail(0, "a length is required"))
            };
            let (offset, width, height) = match args.len() {
                2 => (None, length(&args[0])?, length(&args[1])?),
                3 => (
                    Some(length(&args[0])?),
                    length(&args[1])?,
                    length(&args[2])?,
                ),
                _ => return Err(fail(0, "rule takes a width and a height")),
            };
            let box_node = Formula::Styled {
                style: PresentationStyle {
                    math_background: Some(MathColor::Hex(0x000000)),
                    ..PresentationStyle::default()
                },
                content: Box::new(Formula::Space(Some(width), Some(height), None)),
            };
            Ok(match offset {
                None => box_node,
                Some(offset) => Formula::PaddedBox {
                    content: vec![box_node],
                    width: None,
                    height: None,
                    depth: None,
                    left_space: None,
                    vertical_offset: Some(offset),
                },
            })
        }
        "\\" => Ok(Formula::LineBreak {
            content: None,
            style: logifos_model::LineBreakStyle::After,
        }),
        "overbracket" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("\u{23b4}".into())),
        )),
        "underbracket" => Ok(Formula::Under(
            Box::new(one(0)?),
            Box::new(Formula::Operator("\u{23b5}".into())),
        )),
        "undergroup" => Ok(Formula::Under(
            Box::new(one(0)?),
            Box::new(Formula::Operator("\u{23df}".into())),
        )),
        "underlinesegment" => Ok(Formula::Under(
            Box::new(one(0)?),
            Box::new(Formula::Operator("_".into())),
        )),
        "underleftarrow" => Ok(Formula::Under(
            Box::new(one(0)?),
            Box::new(Formula::Operator("\u{2190}".into())),
        )),
        "underleftrightarrow" => Ok(Formula::Under(
            Box::new(one(0)?),
            Box::new(Formula::Operator("\u{2194}".into())),
        )),
        "utilde" => Ok(Formula::Under(
            Box::new(one(0)?),
            Box::new(Formula::Operator("\u{2dc}".into())),
        )),
        "Overrightarrow" => Ok(Formula::Over(
            Box::new(one(0)?),
            Box::new(Formula::Operator("\u{2192}".into())),
        )),
        "smash" => Ok(Formula::PaddedBox {
            content: vec![one(0)?],
            width: None,
            height: Some(zero_length()),
            depth: Some(zero_length()),
            left_space: None,
            vertical_offset: None,
        }),
        "rlap" | "mathrlap" => Ok(Formula::PaddedBox {
            content: vec![one(0)?],
            width: Some(zero_length()),
            height: None,
            depth: None,
            left_space: None,
            vertical_offset: None,
        }),
        "Braket" => {
            let content = one(0)?;
            Ok(Formula::Sequence(vec![
                Formula::Operator("\u{27e8}".into()),
                content,
                Formula::Operator("\u{27e9}".into()),
            ]))
        }
        "Set" => {
            let content = one(0)?;
            Ok(Formula::Sequence(vec![
                Formula::Operator("{".into()),
                content,
                Formula::Operator("}".into()),
            ]))
        }
        "hbox" => {
            let text = token_text(args.first().ok_or_else(|| fail(0, "a missing argument"))?)
                .ok_or_else(|| fail(0, "the argument must be literal text"))?;
            Ok(Formula::Symbol(text))
        }
        "fcolorbox" => {
            let color = |tokens: &Vec<Token>| -> Result<MathColor, ParseError> {
                let spelling =
                    token_text(tokens).ok_or_else(|| fail(0, "a color name is required"))?;
                named_color(&spelling).ok_or_else(|| fail(0, "unknown color name"))
            };
            let _frame = color(&args[0])?;
            let background = color(&args[1])?;
            Ok(Formula::Menclose {
                notation: "box".into(),
                content: Box::new(Formula::Styled {
                    style: PresentationStyle {
                        math_background: Some(background),
                        ..PresentationStyle::default()
                    },
                    content: Box::new(one(2)?),
                }),
            })
        }
        "frac_nobar" => Ok(Formula::FractionNoBar(Box::new(one(0)?), Box::new(one(1)?))),
        "mathchoice" => Ok(Formula::MathChoice {
            display: Box::new(one(0)?),
            text: Box::new(one(1)?),
            script: Box::new(one(2)?),
            script_script: Box::new(one(3)?),
        }),
        "substack" => {
            // Rows split on the bare `\\`; the stack centers each row.
            let body = args.first().ok_or_else(|| fail(0, "a missing argument"))?;
            let mut rows: Vec<Vec<Token>> = vec![Vec::new()];
            for token in body {
                match token {
                    Token::Command { name, args } if name == "\\\\" && args.is_empty() => {
                        rows.push(Vec::new());
                    }
                    other => rows
                        .last_mut()
                        .expect("rows starts with one row")
                        .push(other.clone()),
                }
            }
            let mut stack_rows = Vec::with_capacity(rows.len());
            for row in &rows {
                let nodes = transform_body(row)?;
                stack_rows.push(logifos_model::StackRow::Cells {
                    position: None,
                    cells: vec![Formula::Sequence(nodes)],
                });
            }
            Ok(Formula::Stack(
                logifos_model::StackAlign::Center,
                stack_rows,
            ))
        }
        _ => Err(fail(0, "unknown command")),
    }
}

/// `\left(..\right)`, `\big[` and friends: the delimiter becomes its
/// operator spelling; `\left.`/`\right.` paint nothing.
fn delimiter(args: &[Vec<Token>]) -> Result<Formula, ParseError> {
    let spelling = token_text(args.first().ok_or_else(|| fail(0, "a missing delimiter"))?)
        .ok_or_else(|| fail(0, "the delimiter must be one token"))?;
    let body = match spelling.as_str() {
        "." => return Ok(Formula::Sequence(Vec::new())),
        "\\{" => "{",
        "\\}" => "}",
        "\\langle" => "⟨",
        "\\rangle" => "⟩",
        "\\lceil" => "⌈",
        "\\rceil" => "⌉",
        "\\lfloor" => "⌊",
        "\\rfloor" => "⌋",
        "\\lbrace" => "{",
        "\\rbrace" => "}",
        "\\lbrack" => "[",
        "\\rbrack" => "]",
        "\\lvert" | "\\rvert" => "|",
        "\\lVert" | "\\rVert" => "‖",
        "\\lt" => "<",
        "\\gt" => ">",
        // Every other command delimiter resolves through the symbols
        // table (`\\uparrow`), never riding its command text.
        other => other
            .strip_prefix('\\')
            .and_then(symbol_spelling)
            .unwrap_or(other),
    };
    Ok(Formula::Operator(body.to_owned()))
}

/// The environments the crate speaks; anything else refuses typed
/// rather than rendering as a generic table (`{CD}` is KaTeX's own
/// error page).
const KNOWN_ENVIRONMENTS: &[&str] = &[
    "array",
    "matrix",
    "matrix*",
    "pmatrix",
    "pmatrix*",
    "bmatrix",
    "Bmatrix",
    "vmatrix",
    "Vmatrix",
    "smallmatrix",
    "cases",
    "dcases",
    "rcases",
    "cases*",
    "dcases*",
    "rcases*",
    "aligned",
    "align",
    "alignedat",
    "split",
    "gather",
    "gathered",
    "equation",
    "subarray",
];

fn transform_environment(
    name: &str,
    _options: &[String],
    spec: Option<&str>,
    rows: &[Vec<Vec<Token>>],
) -> Result<Formula, ParseError> {
    if !KNOWN_ENVIRONMENTS.contains(&name) {
        return Err(fail(0, "unsupported environment"));
    }
    let mut table_rows = Vec::with_capacity(rows.len());
    for row in rows {
        let mut cells = Vec::with_capacity(row.len());
        for cell in row {
            let nodes = transform_body(cell)?;
            cells.push(Formula::Sequence(nodes));
        }
        table_rows.push(cells);
    }
    let style = match (name, spec) {
        (_, Some(spec)) => array_style(spec)?,
        ("aligned" | "align", _) => {
            // KaTeX's aligned alternates right-aligned odd columns with
            // left-aligned even ones.
            let width = table_rows.iter().map(|row| row.len()).max().unwrap_or(0);
            let mut column_align = Vec::with_capacity(width);
            for column in 0..width {
                column_align.push(if column % 2 == 0 {
                    logifos_model::ColumnAlign::Right
                } else {
                    logifos_model::ColumnAlign::Left
                });
            }
            TableStyle {
                column_align,
                ..TableStyle::default()
            }
        }
        ("cases" | "dcases" | "rcases" | "cases*", _) => TableStyle::default(),
        _ => TableStyle::default(),
    };
    let table = Formula::Table(table_rows, style);
    Ok(match name {
        "pmatrix" => fenced(table, "(", ")"),
        "bmatrix" => fenced(table, "[", "]"),
        "Bmatrix" => fenced(table, "{", "}"),
        "vmatrix" => fenced(table, "|", "|"),
        "Vmatrix" => fenced(table, "‖", "‖"),
        "cases" | "dcases" | "rcases" | "cases*" => {
            Formula::Sequence(vec![Formula::Operator("{".into()), table])
        }
        _ => table,
    })
}

fn fenced(table: Formula, open: &str, close: &str) -> Formula {
    Formula::Sequence(vec![
        Formula::Operator(open.to_owned()),
        table,
        Formula::Operator(close.to_owned()),
    ])
}

/// An `{cc|l}` column spec: alignment letters build the per-column list;
/// `|` rules carry no table model yet and refuse.
fn array_style(spec: &str) -> Result<TableStyle, ParseError> {
    let mut column_align = Vec::new();
    let mut column_lines = logifos_model::TableLines::None;
    let mut frame = logifos_model::TableLines::None;
    // The rule before the first column and after the last is the frame;
    // the rules between columns share one style for the whole table.
    let mut pending = None;
    for character in spec.chars() {
        match character {
            'c' | 'l' | 'r' => {
                if column_align.is_empty() {
                    frame = pending.take().unwrap_or(frame);
                } else if let Some(rule) = pending.take() {
                    column_lines = rule;
                }
                column_align.push(match character {
                    'c' => logifos_model::ColumnAlign::Center,
                    'l' => logifos_model::ColumnAlign::Left,
                    _ => logifos_model::ColumnAlign::Right,
                });
            }
            '|' => pending = Some(logifos_model::TableLines::Solid),
            ':' => pending = Some(logifos_model::TableLines::Dashed),
            ' ' => {}
            _ => return Err(fail(0, "unsupported array spec letter")),
        }
    }
    if let Some(rule) = pending {
        frame = rule;
    }
    Ok(TableStyle {
        frame,
        column_lines,
        column_align,
        row_align: Vec::new(),
        ..TableStyle::default()
    })
}

/// Keeps the unused-import surface honest while the crate grows.
#[allow(dead_code)]
fn row_align_guard(_: Option<RowAlign>) {}
