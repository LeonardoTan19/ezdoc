//! Unified engine error type; adapters map it to transport forms, and file I/O stays outside it.

use std::fmt;

use ezdoc_rules::ValidationResult;

use super::markdown::EmitError;
use super::preamble::PreambleError;

/// Wire form of a compile diagnostic; `start`/`end` are source byte ranges when known.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Diagnostic {
    pub severity: String,
    pub message: String,
    pub start: Option<usize>,
    pub end: Option<usize>,
}

#[derive(Debug)]
pub enum EngineError {
    /// Value-level rule validation failed; structural errors are caught earlier by serde.
    InvalidRule(ValidationResult),
    Preamble(PreambleError),
    Emit(EmitError),
    /// Typst compilation failed, carrying structured diagnostics with spans for adapters.
    Compile(Vec<Diagnostic>),
    /// The background font scan thread panicked.
    FontScan,
    Pdf(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRule(v) => write!(f, "rule: {}", v.errors.join("; ")),
            Self::Preamble(e) => write!(f, "preamble: {e}"),
            Self::Emit(e) => write!(f, "emit: {e:?}"),
            Self::Compile(diags) => {
                let joined = diags
                    .iter()
                    .map(|d| d.message.as_str())
                    .collect::<Vec<_>>()
                    .join("; ");
                write!(f, "compile: {joined}")
            }
            Self::FontScan => write!(f, "font scan: background font scan failed"),
            Self::Pdf(e) => write!(f, "pdf: {e}"),
        }
    }
}

impl std::error::Error for EngineError {}

impl From<PreambleError> for EngineError {
    fn from(e: PreambleError) -> Self {
        Self::Preamble(e)
    }
}

impl From<EmitError> for EngineError {
    fn from(e: EmitError) -> Self {
        Self::Emit(e)
    }
}
