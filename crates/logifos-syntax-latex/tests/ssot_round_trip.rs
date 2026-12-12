//! The opt-in SSOT front door (the `ssot` feature, logifos-rs#184): the
//! latexmath artifact's bound model adapts into the token tree, and the
//! crate's law applies behind the boundary. The adapter is mid-migration:
//! these pins cover what it carries today, and the round trip over the
//! KaTeX corpus is the parity gate before the feature becomes the default.

#![cfg(feature = "ssot")]

use logifos_syntax_latex::{ssot, transform, write};

fn round_trip(source: &str) {
    let tokens = ssot::parse(source).expect("the SSOT parses");
    let formula = transform(&tokens).expect("transforms");
    let written = write(&formula).expect("writes");
    let reparsed = ssot::parse(&written).expect("the written source parses");
    let again = transform(&reparsed).expect("the written source transforms");
    assert_eq!(again, formula, "round trip: {source:?} wrote {written:?}");
}

#[test]
fn the_ssot_bound_model_adapts() {
    for source in [
        "x",
        "123",
        "x+y",
        "x_i",
        "x^2",
        "x_i^2",
        "\\frac{a}{b}",
        "\\sqrt{x}",
        "\\sqrt[3]{x}",
        "\\begin{matrix} a & b \\\\ c & d \\end{matrix}",
        "\\overline{x}",
    ] {
        round_trip(source);
    }
}

/// The known gap: the writer's plain-paren spelling of a `\left`/`
/// \right` pair regroups through the grammar's parenthesis rule, so the
/// reparse nests one Sequence deeper. The parity round (logifos-rs#184)
/// resolves it on the writer side.
#[test]
#[ignore = "the left/right written form regroups through the grammar (logifos-rs#184)"]
fn the_delimiter_pair_round_trips() {
    round_trip("\\left(\\frac{a}{b}\\right)");
}

#[test]
fn the_ssot_refusals_carry_their_offset() {
    let error = ssot::parse("\\nope{x}").expect_err("refuses");
    assert_eq!(
        error.kind,
        logifos_syntax_latex::ParseErrorKind::MalformedLatex
    );
    assert!(error.offset > 0, "the SSOT reports its byte offset");
}
