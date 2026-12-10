//! The LaTeX syntax model: a token tree faithful to the source's own
//! structure, which the transformer lowers into the engine's Formula tree.
//!
//! The model deliberately keeps commands and their arguments apart: the
//! transformer owns every semantic decision, so the model stays a faithful
//! record of what the source said and the round trip
//! `parse` → `transform` → `write` → `transform` is identity on the Formula.

/// One math-mode token. Groups and scripts carry children; every command
/// keeps its arguments as captured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// Literal characters and resolved symbol spellings (`α` for `\alpha`).
    Atom(String),
    /// A `{...}` group.
    Group(Vec<Token>),
    /// A control sequence with its captured arguments, e.g. `\frac` with
    /// two groups, or `\begin` whose first argument names the environment
    /// and whose body carries the row tokens.
    Command { name: String, args: Vec<Vec<Token>> },
    /// A nucleus with its scripts, in source order: `x^2`, `x_i`, `x_i^2`.
    Scripted {
        nucleus: Box<Token>,
        sub: Option<Box<Token>>,
        sup: Option<Box<Token>>,
    },
    /// A whole `\begin{name}[opts]{spec} body \end{name}` environment.
    Environment {
        name: String,
        options: Vec<String>,
        spec: Option<String>,
        rows: Vec<Vec<Vec<Token>>>,
    },
}
