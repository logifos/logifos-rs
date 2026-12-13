//! The crate's law: parse → transform → write → transform is identity on
//! the Formula for everything the writer emits; refusals are typed.

use logifos_model::Formula;
use logifos_syntax_latex::{parse, transform, write};

fn round_trip(source: &str) -> Formula {
    let tokens = parse(source).expect("parses");
    let formula = transform(&tokens).expect("transforms");
    let written = write(&formula).expect("writes");
    let reparsed = parse(&written).expect("the written source parses");
    let again = transform(&reparsed).expect("the written source transforms");
    assert_eq!(again, formula, "round trip: {source:?} wrote {written:?}");
    formula
}

#[test]
fn core_constructs_round_trip() {
    for source in [
        "x",
        "123",
        "3.14",
        "x+y",
        "ax^2+bx+c",
        "x_i",
        "x^2",
        "x_i^2",
        "\\frac{a}{b}",
        "\\dfrac{a}{b}",
        "\\sqrt{x}",
        "\\sqrt[3]{x}",
        "\\left(\\frac{a}{b}\\right)",
        "\\sum_{i=1}^{n} i",
        "\\overline{x}",
        "\\underline{y}",
        "\\hat{x}",
        "\\vec{v}",
        "\\frac{d}{dx}",
        "\\alpha\\beta\\gamma",
        "\\infty",
        "a\\le b",
        "x\\in S",
        "A\\cup B",
        "f\\colon X\\to Y",
        "\\mathrm{d}x",
        "\\text{if } x > 0",
        "\\begin{matrix} a & b \\\\ c & d \\end{matrix}",
        "\\begin{pmatrix} 1 & 0 \\\\ 0 & 1 \\end{pmatrix}",
        "\\begin{cases} x & \\text{if } x > 0 \\\\ 0 & \\text{otherwise} \\end{cases}",
        "\\begin{array}{cc} a & b \\end{array}",
        "\\phantom{x}",
        "\\color{red} x",
        "\\textcolor{blue}{y}",
        "\\rule{1em}{0.5em}",
        "\\rule[0.2em]{1em}{0.5em}",
        "\\mathbf{ab}\\boldsymbol{c}\\pmb{d}",
        "\\mathsfit{x}",
        "\\blue x \\red{y}",
        "\\int_0^\\infty",
        "\\vdots",
        "\\lim\\limits_{i \\to \\infty}",
        "\\lim\\nolimits_{i}",
        "\\mathop{\\Gamma}",
        "\\xRightarrow[\\text{below}]{\\text{above}}",
        "\\xhookrightarrow{x}",
        "\\xrightleftarrows[b]{a}",
        "a \\\\ b",
        "\\overbracket{x}\\underbracket{y}\\undergroup{z}",
        "\\underlinesegment{w}\\underleftarrow{u}\\underleftrightarrow{v}\\utilde{t}",
        "\\mathstrut x",
        "⇒ … \\maltese \\degree \\pounds",
        "\\begin{array}{c|c} a & b \\\\ c & d \\end{array}",
        "\\begin{array}{:c:} a & b \\end{array}",
        "\\smash{x}",
        "\\rlap{x}\\mathrlap{y}",
        "a\\!b\\ c",
        "\\$ \\% \\# \\& \\_",
        "\\mathscr{A}\\pmb{B}",
        "\\color{green}{x}\\textcolor{#00ff00}{y}\\blue{z}",
        "\\left\\lvert x \\right\\rvert",
        "\\left\\uparrow x \\right\\downarrow",
        "\\nu \\rho \\digamma \\omicron \\backslash",
        "\\Braket{\\psi}\\Set{x}",
        "\\sqrt[\\small 3]{x}",
        "x' + y'",
        "\\substack{a \\\\ b}",
        "\\sum_{\\substack{0<i<n \\\\ i \\ne j}} x_i",
        "{a \\brace b}",
        "{a \\atop b}",
        "{a \\above 1pt b}",
        "\\mathchoice{D}{T}{S}{SS}",
        "{a \\brack b}",
    ] {
        round_trip(source);
    }
}

#[test]
fn the_identity_holds_deep() {
    let source = "\\left(\\frac{x_i^2}{\\sqrt[3]{y+1}}\\right)^{\\frac{m}{n}}";
    let formula = round_trip(source);
    // A quadratic formula shape survives every hop.
    let tokens = parse("x=\\frac{-b\\pm\\sqrt{b^2-4ac}}{2a}").unwrap();
    let quadratic = transform(&tokens).unwrap();
    let written = write(&quadratic).unwrap();
    let again = transform(&parse(&written).unwrap()).unwrap();
    assert_eq!(again, quadratic, "wrote {written:?}");
    let _ = formula;
}

#[test]
fn unknown_commands_and_garbage_refuse_typed() {
    use logifos_syntax_latex::ParseErrorKind;
    // Parse-stage refusals: the grammar itself.
    for (source, kind) in [
        ("{unbalanced", ParseErrorKind::MalformedLatex),
        ("unbalanced}", ParseErrorKind::MalformedLatex),
        ("^2", ParseErrorKind::MalformedLatex),
        ("x^", ParseErrorKind::MalformedLatex),
        (
            "\\begin{matrix} a \\end{nomatch}",
            ParseErrorKind::MalformedLatex,
        ),
    ] {
        let error = parse(source).expect_err(source);
        assert_eq!(error.kind, kind, "{source}");
    }
    // Transform-stage refusals: commands the crate does not speak.
    let error = transform(&parse("\\nope{x}").expect("parses")).expect_err("refuses");
    assert_eq!(error.kind, ParseErrorKind::UnsupportedSyntax);
}

#[test]
fn transform_refuses_what_it_does_not_yet_speak() {
    use logifos_syntax_latex::ParseErrorKind;
    // The unknown-command refusal is the typed honest shape: content never
    // drops silently.
    let error = transform(&parse("\\vcenter{x}").unwrap()).expect_err("refuses");
    assert_eq!(error.kind, ParseErrorKind::UnsupportedSyntax);
    // And the writer refuses constructs LaTeX cannot re-express.
    let stack = Formula::Sequence(vec![Formula::Operator("+".into())]);
    let _ = stack;
    let longdiv = Formula::LongDivision(Box::new(logifos_model::LongDivision {
        style: logifos_model::LongDivStyle::Lefttop,
        children: vec![Formula::Symbol("x".into())],
    }));
    let error = write(&longdiv).expect_err("long division has no LaTeX spelling");
    assert!(matches!(
        error.kind,
        logifos_syntax_latex::WriteErrorKind::UnsupportedConstruct
    ));
}
