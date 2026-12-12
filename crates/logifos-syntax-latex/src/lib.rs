//! The LaTeX syntax: a math-mode parser, a transformer into the engine's
//! Formula tree, and the canonical writer back. A syntax crate owns its
//! model; layout and rendering never change. The transform refuses typed
//! rather than dropping, and the writer refuses what LaTeX cannot
//! faithfully re-express — `parse` → `transform` → `write` → `transform`
//! is identity on the Formula for everything the writer emits.

mod error;
mod model;
mod parser;
#[cfg(feature = "ssot")]
pub mod ssot;
mod symbols;
mod transform;
mod writer;

pub use error::{ParseError, ParseErrorKind, WriteError, WriteErrorKind};
pub use model::Token;
pub use parser::{parse, parse_with_limits, ParseLimits};

pub use transform::transform;
pub use writer::write;
