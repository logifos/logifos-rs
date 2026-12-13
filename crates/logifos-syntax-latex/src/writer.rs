//! Writes a Formula tree as canonical LaTeX: the inverse of the
//! transformer, so `parse(transform(source))` written back re-parses to the
//! same tree. Constructs LaTeX cannot faithfully re-express refuse typed,
//! the same discipline the MathML writer keeps.

use crate::error::{WriteError, WriteErrorKind};
use logifos_model::{Formula, Length, LengthUnit, MathVariant};

/// Canonical operator spellings with their LaTeX spellings. Punctuation and
/// ASCII forms resolve in `simple_operator` first; this table carries the
/// symbol vocabulary that arrives as an operator spelling. An empty LaTeX
/// side writes nothing (an invisible operator paints nothing).
static OPERATORS: &[(&str, &str)] = &[
    ("mod", "\\bmod "),
    ("α", "\\alpha "),
    ("β", "\\beta "),
    ("γ", "\\gamma "),
    ("δ", "\\delta "),
    ("ε", "\\varepsilon "),
    ("ϵ", "\\epsilon "),
    ("ζ", "\\zeta "),
    ("η", "\\eta "),
    ("θ", "\\theta "),
    ("ϑ", "\\vartheta "),
    ("ι", "\\iota "),
    ("κ", "\\kappa "),
    ("λ", "\\lambda "),
    ("μ", "\\mu "),
    ("ν", "\\nu "),
    ("ξ", "\\xi "),
    ("π", "\\pi "),
    ("ϖ", "\\varpi "),
    ("ρ", "\\rho "),
    ("ϱ", "\\varrho "),
    ("σ", "\\sigma "),
    ("ς", "\\varsigma "),
    ("τ", "\\tau "),
    ("υ", "\\upsilon "),
    ("ϕ", "\\phi "),
    ("φ", "\\varphi "),
    ("χ", "\\chi "),
    ("ψ", "\\psi "),
    ("ω", "\\omega "),
    ("Γ", "\\Gamma "),
    ("Δ", "\\Delta "),
    ("Θ", "\\Theta "),
    ("Λ", "\\Lambda "),
    ("Ξ", "\\Xi "),
    ("Π", "\\Pi "),
    ("Σ", "\\Sigma "),
    ("Υ", "\\Upsilon "),
    ("Φ", "\\Phi "),
    ("Ψ", "\\Psi "),
    ("Ω", "\\Omega "),
    ("∞", "\\infty "),
    ("−", "-"),
    ("∗", "\\ast "),
    ("∘", "\\circ "),
    ("∧", "\\wedge "),
    ("∨", "\\vee "),
    ("∼", "\\sim "),
    ("≃", "\\simeq "),
    ("≅", "\\cong "),
    ("≈", "\\approx "),
    ("≍", "\\asymp "),
    ("≠", "\\ne "),
    ("≡", "\\equiv "),
    ("≤", "\\le "),
    ("≥", "\\ge "),
    ("⊂", "\\subset "),
    ("⊃", "\\supset "),
    ("⊆", "\\subseteq "),
    ("⊇", "\\supseteq "),
    ("⊕", "\\oplus "),
    ("⊖", "\\ominus "),
    ("⊗", "\\otimes "),
    ("⊙", "\\odot "),
    ("⊘", "\\oslash "),
    ("∓", "\\mp "),
    ("±", "\\pm "),
    ("×", "\\times "),
    ("÷", "\\div "),
    ("⋅", "\\cdot "),
    ("←", "\\leftarrow "),
    ("→", "\\rightarrow "),
    ("↔", "\\leftrightarrow "),
    ("⇐", "\\Leftarrow "),
    ("⇒", "\\Rightarrow "),
    ("⇔", "\\Leftrightarrow "),
    ("↦", "\\mapsto "),
    ("↩", "\\hookleftarrow "),
    ("↪", "\\hookrightarrow "),
    ("⇌", "\\rightleftharpoons "),
    ("↑", "\\uparrow "),
    ("↓", "\\downarrow "),
    ("↕", "\\updownarrow "),
    ("⇑", "\\Uparrow "),
    ("⇓", "\\Downarrow "),
    ("⇕", "\\Updownarrow "),
    ("↖", "\\nwarrow "),
    ("↗", "\\nearrow "),
    ("↘", "\\searrow "),
    ("↙", "\\swarrow "),
    ("∀", "\\forall "),
    ("∂", "\\partial "),
    ("∃", "\\exists "),
    ("∇", "\\nabla "),
    ("∈", "\\in "),
    ("∉", "\\notin "),
    ("∋", "\\ni "),
    ("∏", "\\prod "),
    ("∑", "\\sum "),
    ("∫", "\\int "),
    ("∮", "\\oint "),
    ("∖", "\\setminus "),
    ("∅", "\\emptyset "),
    ("⊥", "\\perp "),
    ("∥", "\\parallel "),
    ("∠", "\\angle "),
    ("∩", "\\cap "),
    ("∪", "\\cup "),
    ("⊢", "\\vdash "),
    ("⊣", "\\dashv "),
    ("⊨", "\\models "),
    ("⋁", "\\bigvee "),
    ("⋀", "\\bigwedge "),
    ("⨁", "\\bigoplus "),
    ("⨂", "\\bigotimes "),
    ("⨄", "\\bigcup "),
    ("⋂", "\\bigcap "),
    ("⌈", "\\lceil "),
    ("⌉", "\\rceil "),
    ("⌊", "\\lfloor "),
    ("⌋", "\\rfloor "),
    ("⟨", "\\langle "),
    ("⟩", "\\rangle "),
    ("…", "\\ldots "),
    ("⋯", "\\cdots "),
    ("⋮", "\\vdots "),
    ("⋱", "\\ddots "),
    ("⏞", "\\overbrace "),
    ("⏟", "\\underbrace "),
    ("′", "\\prime "),
    ("⁡", ""),
];

/// The x-arrow commands, by their base arrow's spelling.
fn x_arrow_command(spelling: &str) -> Option<&'static str> {
    match spelling {
        "→" => Some("\\xrightarrow"),
        "←" => Some("\\xleftarrow"),
        "↔" => Some("\\xleftrightarrow"),
        "⇒" => Some("\\xRightarrow"),
        "⇐" => Some("\\xLeftarrow"),
        "⇔" => Some("\\xLeftrightarrow"),
        "↪" => Some("\\xhookrightarrow"),
        "↩" => Some("\\xhookleftarrow"),
        "⇌" => Some("\\xrightleftharpoons"),
        "⇋" => Some("\\xleftrightharpoons"),
        "⇄" => Some("\\xrightleftarrows"),
        "↠" => Some("\\xtwoheadrightarrow"),
        "↦" => Some("\\xmapsto"),
        _ => None,
    }
}

fn operator_latex(spelling: &str) -> Option<String> {
    if let Some((_, latex)) = OPERATORS
        .iter()
        .find(|(canonical, _)| *canonical == spelling)
    {
        return Some((*latex).to_owned());
    }
    // Every symbol command the parser resolves spells back: the symbols
    // table read in reverse.
    crate::symbols::SYMBOLS
        .iter()
        .find(|(_, resolved)| *resolved == spelling)
        .map(|(command, _)| format!("\\{command} "))
}

/// Writes a Formula tree as canonical LaTeX.
pub fn write(formula: &Formula) -> Result<String, WriteError> {
    let mut out = String::new();
    write_node(formula, &mut out)?;
    Ok(out)
}

fn push_group(inner: &Formula, out: &mut String) -> Result<(), WriteError> {
    out.push('{');
    write_node(inner, out)?;
    out.push('}');
    Ok(())
}

fn write_node(formula: &Formula, out: &mut String) -> Result<(), WriteError> {
    match formula {
        Formula::Symbol(text) => {
            if text.chars().any(|character| character.is_alphabetic()) {
                // The parser reads a \text argument raw: the characters
                // write verbatim, escaping would corrupt them.
                out.push_str("\\text{");
                out.push_str(text);
                out.push('}');
            } else {
                out.push_str(&symbol_latex(text));
            }
        }
        Formula::Operator(spelling) => {
            if let Some(latex) = simple_operator(spelling) {
                out.push_str(latex);
                return Ok(());
            }
            let latex = operator_latex(spelling).ok_or_else(|| {
                WriteError::new(
                    WriteErrorKind::UnsupportedConstruct,
                    "the operator has no LaTeX spelling",
                )
            })?;
            out.push_str(&latex);
        }
        Formula::Sequence(children) | Formula::Style(children) => {
            // An empty row must still occupy a group on the wire: a null
            // delimiter's extent vanishes otherwise.
            if children.is_empty() {
                out.push_str("{}");
                return Ok(());
            }
            for child in children {
                // A nested sequence is a boundary the source had (a
                // \binom, a scoped group): it writes inside a group so
                // the reparse keeps the same tree shape.
                if matches!(child, Formula::Sequence(_)) {
                    out.push('{');
                    write_node(child, out)?;
                    out.push('}');
                } else {
                    write_node(child, out)?;
                }
            }
        }
        Formula::Styled { style, content } => write_styled(style, content, out)?,
        Formula::Fraction(a, b) | Formula::Bevelled(a, b) => {
            out.push_str("\\frac");
            push_group(a, out)?;
            push_group(b, out)?;
        }
        Formula::Sqrt(radicand) => {
            out.push_str("\\sqrt");
            push_group(radicand, out)?;
        }
        Formula::Root(radicand, index) => {
            out.push_str("\\sqrt[");
            write_node(index, out)?;
            out.push(']');
            push_group(radicand, out)?;
        }
        Formula::Superscript(a, b) => {
            write_nucleus(a, out);
            out.push_str("^{");
            write_node(b, out)?;
            out.push('}');
        }
        Formula::Subscript(a, b) => {
            write_nucleus(a, out);
            out.push_str("_{");
            write_node(b, out)?;
            out.push('}');
        }
        Formula::SubSup(a, b, c) => {
            write_nucleus(a, out);
            out.push_str("_{");
            write_node(b, out)?;
            out.push_str("}^{");
            write_node(c, out)?;
            out.push('}');
        }
        Formula::Under(a, b) | Formula::Over(a, b) => {
            let (is_over, base, glyph) = match formula {
                Formula::Over(a, b) => (true, a, b),
                _ => (false, a, b),
            };
            if is_over {
                if let Formula::Operator(spelling) = base.as_ref() {
                    if let Some(command) = x_arrow_command(spelling) {
                        out.push_str(command);
                        push_group(glyph, out)?;
                        return Ok(());
                    }
                }
            }
            let accent = if is_over {
                over_accent(glyph)
            } else {
                under_accent(glyph)
            };
            match accent {
                Some(name) => {
                    out.push('\\');
                    out.push_str(name);
                    push_group(base, out)?;
                }
                None => {
                    if is_over {
                        out.push_str("\\overset");
                        push_group(glyph, out)?;
                        push_group(base, out)?;
                    } else {
                        out.push_str("\\underset");
                        push_group(glyph, out)?;
                        push_group(base, out)?;
                    }
                }
            }
        }
        Formula::UnderOver(a, b, c) => {
            if let Formula::Operator(spelling) = a.as_ref() {
                let command = match x_arrow_command(spelling) {
                    Some(command) => Some(command),
                    None => match spelling.as_str() {
                        "→" => Some("\\xrightarrow"),
                        "←" => Some("\\xleftarrow"),
                        "↔" => Some("\\xleftrightarrow"),
                        "⇒" => Some("\\xRightarrow"),
                        "⇐" => Some("\\xLeftarrow"),
                        "⇔" => Some("\\xLeftrightarrow"),
                        "↪" => Some("\\xhookrightarrow"),
                        "↩" => Some("\\xhookleftarrow"),
                        "⇌" => Some("\\xrightleftharpoons"),
                        "⇋" => Some("\\xleftrightharpoons"),
                        "⇄" => Some("\\xrightleftarrows"),
                        "↠" => Some("\\xtwoheadrightarrow"),
                        "↦" => Some("\\xmapsto"),
                        _ => None,
                    },
                };
                if let Some(command) = command {
                    out.push_str(command);
                    out.push('[');
                    write_node(b, out)?;
                    out.push_str("]{");
                    write_node(c, out)?;
                    out.push('}');
                    return Ok(());
                }
            }
            write_nucleus(a, out);
            out.push_str("_{");
            write_node(b, out)?;
            out.push_str("}^{");
            write_node(c, out)?;
            out.push('}');
        }
        Formula::Table(rows, style) => write_table(rows, style, out)?,
        Formula::Space(width, _, _) => {
            let width = width.as_ref().ok_or_else(|| {
                WriteError::new(
                    WriteErrorKind::UnsupportedConstruct,
                    "an unnamed space has no LaTeX spelling",
                )
            })?;
            out.push_str(&space_name(width).ok_or_else(|| {
                WriteError::new(
                    WriteErrorKind::UnsupportedConstruct,
                    "the space has no named LaTeX spelling",
                )
            })?);
        }
        Formula::Phantom(children) => {
            // The mathstrut's phantom of one `(` writes its own command.
            if children.len() == 1 && children[0] == Formula::Symbol("(".into()) {
                out.push_str("\\mathstrut ");
                return Ok(());
            }
            out.push_str("\\phantom{");
            for child in children {
                write_node(child, out)?;
            }
            out.push('}');
        }
        Formula::Menclose { notation, content }
            if matches!(
                notation.as_ref(),
                "box"
                    | "updiagonalstrike"
                    | "downdiagonalstrike"
                    | "updiagonalstrike downdiagonalstrike"
            ) =>
        {
            let command = match notation.as_ref() {
                "box" => "\\boxed",
                "updiagonalstrike" => "\\cancel",
                "downdiagonalstrike" => "\\bcancel",
                _ => "\\xcancel",
            };
            out.push_str(command);
            push_group(content, out)?;
        }
        Formula::PaddedBox {
            width: None,
            height: Some(height),
            depth: Some(depth),
            left_space: None,
            vertical_offset: None,
            content,
        } if content.len() == 1 && height.value == 0.0 && depth.value == 0.0 => {
            out.push_str("\\smash{");
            write_node(&content[0], out)?;
            out.push('}');
        }
        Formula::PaddedBox {
            width: Some(width),
            height: None,
            depth: None,
            left_space: None,
            vertical_offset: None,
            content,
        } if content.len() == 1 && width.value == 0.0 => {
            out.push_str("\\rlap{");
            write_node(&content[0], out)?;
            out.push('}');
        }
        Formula::PaddedBox {
            width: None,
            height: None,
            depth: None,
            left_space: None,
            vertical_offset: Some(offset),
            content,
        } if content.len() == 1 => {
            out.push_str("\\raisebox{");
            out.push_str(&offset.to_css());
            out.push('}');
            push_group(&content[0], out)?;
        }
        Formula::Stack(align, rows)
            if *align == logifos_model::StackAlign::Center
                && rows.iter().all(|row| {
                    matches!(row, logifos_model::StackRow::Cells { position: None, cells } if cells.len() == 1)
                }) =>
        {
            out.push_str("\\substack{");
            for (index, row) in rows.iter().enumerate() {
                if index > 0 {
                    out.push_str(" \\\\ ");
                }
                if let logifos_model::StackRow::Cells { cells, .. } = row {
                    write_node(&cells[0], out)?;
                }
            }
            out.push('}');
        }
        Formula::FractionNoBar(numerator, denominator) => {
            out.push('{');
            push_group(numerator, out)?;
            out.push_str(" \\atop ");
            push_group(denominator, out)?;
            out.push('}');
        }
        Formula::MathChoice {
            display,
            text,
            script,
            script_script,
        } => {
            out.push_str("\\mathchoice");
            for branch in [display, text, script, script_script] {
                push_group(branch, out)?;
            }
        }
        Formula::LineBreak {
            content: None,
            style: logifos_model::LineBreakStyle::After,
        } => out.push_str("\\\\"),
        _ => {
            return Err(WriteError::new(
                WriteErrorKind::UnsupportedConstruct,
                "the construct has no LaTeX spelling",
            ));
        }
    }
    Ok(())
}

/// A single-character nucleus writes bare; compound nuclei take their own
/// group.
fn write_nucleus(inner: &Formula, out: &mut String) {
    match inner {
        Formula::Symbol(text)
            if text.chars().count() == 1
                && text
                    .chars()
                    .next()
                    .map(|character| character.is_ascii_digit())
                    == Some(true) =>
        {
            out.push_str(&symbol_latex(text));
        }
        Formula::Operator(spelling) if spelling.chars().count() == 1 => {
            if let Some(latex) = simple_operator(spelling) {
                out.push_str(latex);
            } else if let Some(latex) = operator_latex(spelling) {
                out.push_str(&latex);
            } else {
                out.push('{');
                let _ = write_node(inner, out);
                out.push('}');
            }
        }
        _ => {
            out.push('{');
            let _ = write_node(inner, out);
            out.push('}');
        }
    }
}

fn simple_operator(spelling: &str) -> Option<&'static str> {
    match spelling {
        "+" => Some("+"),
        "=" => Some("="),
        "(" => Some("("),
        ")" => Some(")"),
        "[" => Some("["),
        "]" => Some("]"),
        "|" => Some("|"),
        "/" => Some("/"),
        "−" => Some("-"),
        "<" => Some("<"),
        ">" => Some(">"),
        "." => Some("."),
        "," => Some(","),
        ":" => Some(":"),
        ";" => Some(";"),
        "!" => Some("!"),
        "?" => Some("?"),
        "*" => Some("*"),
        "{" => Some("\\{"),
        "}" => Some("\\}"),
        "$" => Some("\\$"),
        "%" => Some("\\%"),
        "&" => Some("\\&"),
        "#" => Some("\\#"),
        "_" => Some("\\_"),
        "'" => Some("'"),
        _ => None,
    }
}

/// The accent commands the transformer emits, by their over-glyph.
fn over_accent(glyph: &Formula) -> Option<&'static str> {
    let Formula::Operator(spelling) = glyph else {
        return None;
    };
    match spelling.as_str() {
        "‾" => Some("overline"),
        "^" => Some("hat"),
        "~" => Some("tilde"),
        "ˉ" => Some("bar"),
        "→" => Some("vec"),
        "˙" => Some("dot"),
        "¨" => Some("ddot"),
        "´" => Some("acute"),
        "˘" => Some("breve"),
        "ˇ" => Some("check"),
        "`" => Some("grave"),
        "⏞" => Some("overbrace"),
        "⎴" => Some("overbracket"),
        _ => None,
    }
}

fn under_accent(glyph: &Formula) -> Option<&'static str> {
    let Formula::Operator(spelling) = glyph else {
        return None;
    };
    match spelling.as_str() {
        "_" => Some("underline"),
        "→" => Some("underrightarrow"),
        "⏟" => Some("underbrace"),
        "⎵" => Some("underbracket"),
        "←" => Some("underleftarrow"),
        "↔" => Some("underleftrightarrow"),
        "˜" => Some("utilde"),
        _ => None,
    }
}

fn write_styled(
    style: &logifos_model::PresentationStyle,
    content: &Formula,
    out: &mut String,
) -> Result<(), WriteError> {
    if let Some(limits) = style.movable_limits {
        out.push_str(if limits { "\\limits" } else { "\\nolimits" });
        push_group(content, out)?;
        return Ok(());
    }
    if let Some(variant) = style.math_variant {
        let command = match variant {
            MathVariant::Normal => "\\mathrm",
            MathVariant::Bold => "\\mathbf",
            MathVariant::Italic => "",
            MathVariant::DoubleStruck => "\\mathbb",
            MathVariant::Script => "\\mathcal",
            MathVariant::Fraktur => "\\mathfrak",
            MathVariant::SansSerif => "\\mathsf",
            MathVariant::SansSerifItalic => "\\mathsfit",
            MathVariant::Monospace => "\\mathtt",
            _ => {
                return Err(WriteError::new(
                    WriteErrorKind::UnsupportedConstruct,
                    "the math variant has no LaTeX command",
                ))
            }
        };
        if command.is_empty() {
            // Italic is the math default: the letters write bare, so the
            // reparse re-wraps them instead of carrying a redundant wrapper.
            match content {
                Formula::Symbol(text) => out.push_str(&symbol_latex(text)),
                Formula::Sequence(children) => {
                    for child in children {
                        write_node(child, out)?;
                    }
                }
                other => push_group(other, out)?,
            }
            return Ok(());
        }
        out.push_str(command);
        match content {
            Formula::Symbol(text) => {
                out.push('{');
                out.push_str(&symbol_latex(text));
                out.push('}');
            }
            other => push_group(other, out)?,
        }
        return Ok(());
    }
    if let Some(color) = style.math_color {
        out.push_str("\\textcolor{");
        out.push_str(&color.spelling());
        out.push('}');
        push_group(content, out)?;
        return Ok(());
    }
    if let Some(background) = style.math_background {
        // A black space is the rule's native shape: it writes as \rule.
        if background.spelling() == "#000000" {
            if let Formula::Space(Some(width), Some(height), None) = content {
                out.push_str("\\rule{");
                out.push_str(&width.to_css());
                out.push_str("}{");
                out.push_str(&height.to_css());
                out.push('}');
                return Ok(());
            }
        }
        out.push_str("\\colorbox{");
        out.push_str(&background.spelling());
        out.push('}');
        push_group(content, out)?;
        return Ok(());
    }
    if let Some(level) = style.script_level {
        let command = match (level, style.displaystyle) {
            (logifos_model::ScriptLevel::Add(1), Some(false)) => Some("\\scriptstyle"),
            (logifos_model::ScriptLevel::Add(2), Some(false)) => Some("\\scriptscriptstyle"),
            _ => None,
        };
        if let Some(command) = command {
            out.push_str(command);
            push_group(content, out)?;
            return Ok(());
        }
    }
    if let Some(size) = style.math_size {
        if size.unit == LengthUnit::Em {
            let command = [
                (0.7, "\\scriptsize"),
                (0.8, "\\footnotesize"),
                (0.9, "\\small"),
                (1.0, "\\normalsize"),
                (1.2, "\\large"),
                (1.44, "\\Large"),
                (1.72, "\\LARGE"),
                (2.07, "\\huge"),
                (2.49, "\\Huge"),
            ]
            .into_iter()
            .find(|(value, _)| (size.value - value).abs() < 1e-9)
            .map(|(_, command)| command);
            if let Some(command) = command {
                out.push_str(command);
                push_group(content, out)?;
                return Ok(());
            }
        }
    }
    // \dfrac/\tfrac: a display switch over a fraction writes the direct
    // command, whose own scoping matches.
    if style.displaystyle == Some(true) {
        if let Formula::Fraction(a, b) = content {
            out.push_str("\\dfrac");
            push_group(a, out)?;
            push_group(b, out)?;
            return Ok(());
        }
        out.push_str("\\displaystyle");
        push_group(content, out)?;
        return Ok(());
    }
    if style.displaystyle == Some(false) {
        if let Formula::Fraction(a, b) = content {
            out.push_str("\\tfrac");
            push_group(a, out)?;
            push_group(b, out)?;
            return Ok(());
        }
        out.push_str("\\textstyle");
        push_group(content, out)?;
        return Ok(());
    }
    Err(WriteError::new(
        WriteErrorKind::UnsupportedConstruct,
        "the presentation hints have no LaTeX spelling",
    ))
}

fn space_name(width: &Length) -> Option<String> {
    if width.unit != LengthUnit::Em {
        // Non-em dimensions ride \kern with their own spelling.
        return Some(format!("\\kern{{{}}}", width.to_css()));
    }
    match width.value {
        value if (value - 1.0).abs() < 1e-9 => Some("\\quad ".to_owned()),
        value if (value - 2.0).abs() < 1e-9 => Some("\\qquad ".to_owned()),
        value if (value - 3.0 / 18.0).abs() < 1e-9 => Some("\\, ".to_owned()),
        value if (value - 4.0 / 18.0).abs() < 1e-9 => Some("\\: ".to_owned()),
        value if (value - 5.0 / 18.0).abs() < 1e-9 => Some("\\; ".to_owned()),
        value if (value - 1.0 / 3.0).abs() < 1e-9 => Some("\\ ".to_owned()),
        value if (value + 3.0 / 18.0).abs() < 1e-9 => Some("\\! ".to_owned()),
        _ => Some(format!("\\kern{{{}}}", width.to_css())),
    }
}

fn write_table(
    rows: &[Vec<Formula>],
    style: &logifos_model::TableStyle,
    out: &mut String,
) -> Result<(), WriteError> {
    let (environment, spec) = if !style.column_align.is_empty() {
        let aligned = style.column_align.len() >= 2
            && style.column_align.iter().enumerate().all(|(index, align)| {
                matches!(
                    (index % 2 == 0, align),
                    (true, logifos_model::ColumnAlign::Right)
                        | (false, logifos_model::ColumnAlign::Left)
                )
            });
        if aligned {
            ("aligned", None)
        } else {
            let mut spec = String::new();
            let rule = |lines| match lines {
                logifos_model::TableLines::None => None,
                logifos_model::TableLines::Solid => Some('|'),
                logifos_model::TableLines::Dashed => Some(':'),
            };
            let between = rule(style.column_lines);
            let edge = rule(style.frame);
            let last = style.column_align.len().saturating_sub(1);
            if let Some(edge) = edge {
                spec.push(edge);
            }
            for (index, align) in style.column_align.iter().enumerate() {
                spec.push(match align {
                    logifos_model::ColumnAlign::Center => 'c',
                    logifos_model::ColumnAlign::Left => 'l',
                    logifos_model::ColumnAlign::Right => 'r',
                });
                if let Some(rule) = between {
                    if index != last {
                        spec.push(rule);
                    }
                }
            }
            if let Some(edge) = edge {
                spec.push(edge);
            }
            ("array", Some(spec))
        }
    } else {
        ("matrix", None)
    };
    out.push_str("\\begin{");
    out.push_str(environment);
    out.push('}');
    if let Some(spec) = spec {
        out.push('{');
        out.push_str(&spec);
        out.push('}');
    }
    for (row_index, row) in rows.iter().enumerate() {
        if row_index > 0 {
            out.push_str(" \\\\ ");
        }
        for (cell_index, cell) in row.iter().enumerate() {
            if cell_index > 0 {
                out.push_str(" & ");
            }
            // An empty cell writes nothing: `{}` would re-enter as a group
            // node one level deeper than the original cell.
            if matches!(cell, Formula::Sequence(children) if children.is_empty()) {
                continue;
            }
            write_node(cell, out)?;
        }
    }
    out.push_str("\\end{");
    out.push_str(environment);
    out.push('}');
    Ok(())
}

/// Letters stay bare (the math italic default), digits and upright text as
/// themselves; LaTeX's special characters escape.
fn symbol_latex(text: &str) -> String {
    let mut out = String::new();
    for character in text.chars() {
        match character {
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '%' | '&' | '#' | '_' => {
                out.push('\\');
                out.push(character);
            }
            '$' => out.push_str("\\$"),
            _ => out.push(character),
        }
    }
    out
}
