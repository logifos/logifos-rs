//! Typed failures for the LaTeX syntax boundary.

use std::fmt;

/// A stable failure category, mirroring the MathML crate's vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseErrorKind {
    /// Source bytes are not UTF-8.
    InvalidUtf8,
    /// Structure, command arguments or environment bodies are malformed.
    MalformedLatex,
    /// The source is outside the supported math-mode boundary.
    UnsupportedSyntax,
    /// A source-byte, node-count or depth ceiling was exceeded.
    ResourceLimit,
}

/// A bounded diagnostic that never includes caller source text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Stable parser category.
    pub kind: ParseErrorKind,
    /// UTF-8 byte offset in the original source.
    pub offset: usize,
    /// Diagnostic; not a stable assertion string.
    pub message: String,
}

impl ParseError {
    pub(crate) fn new(kind: ParseErrorKind, offset: usize, message: impl Into<String>) -> Self {
        Self {
            kind,
            offset,
            message: message.into(),
        }
    }

    /// Maps parser categories to the facade's version 1 error vocabulary.
    pub fn code(&self) -> &'static str {
        match self.kind {
            ParseErrorKind::InvalidUtf8 => "INVALID_UTF8",
            ParseErrorKind::ResourceLimit => "RESOURCE_LIMIT",
            ParseErrorKind::MalformedLatex | ParseErrorKind::UnsupportedSyntax => {
                "UNSUPPORTED_SYNTAX"
            }
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at byte {}", self.message, self.offset)
    }
}

impl std::error::Error for ParseError {}

/// A stable failure category for the canonical writer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteErrorKind {
    /// The tree carries a construct LaTeX cannot express.
    UnsupportedConstruct,
    /// The written source exceeded a ceiling.
    ResourceLimit,
}

/// A bounded diagnostic for the writer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteError {
    /// Stable writer category.
    pub kind: WriteErrorKind,
    /// Static diagnostic.
    pub message: &'static str,
}

impl WriteError {
    pub(crate) fn new(kind: WriteErrorKind, message: &'static str) -> Self {
        Self { kind, message }
    }
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for WriteError {}
