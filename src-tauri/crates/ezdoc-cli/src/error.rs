//! CLI error carrying a one-line message, detail lines and an exit-code class.

use std::io;
use std::process::ExitCode;

use crate::msg;

/// Exit codes; 2 matches clap's usage errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitKind {
    /// Content problems such as an invalid rule, a failed compile or missing fonts.
    Failure = 1,
    /// A bad combination of arguments.
    Usage = 2,
    /// A failure reading or writing a file.
    Io = 3,
}

#[derive(Debug)]
pub struct CliError {
    pub kind: ExitKind,
    pub message: String,
    pub details: Vec<String>,
}

impl CliError {
    pub fn failure(message: String) -> Self {
        Self {
            kind: ExitKind::Failure,
            message,
            details: Vec::new(),
        }
    }

    pub fn usage(message: String) -> Self {
        Self {
            kind: ExitKind::Usage,
            message,
            details: Vec::new(),
        }
    }

    pub fn io(message: String, error: &io::Error) -> Self {
        Self {
            kind: ExitKind::Io,
            message,
            details: vec![msg::io_error(error)],
        }
    }

    pub fn with_details(mut self, details: impl IntoIterator<Item = String>) -> Self {
        self.details.extend(details);
        self
    }

    /// Writes the prefix and message to stderr, with each detail line indented.
    pub fn report(&self) {
        eprintln!("{}{}", msg::error_prefix(), self.message);
        for detail in &self.details {
            for line in detail.lines() {
                eprintln!("  {line}");
            }
        }
    }

    pub fn exit_code(&self) -> ExitCode {
        ExitCode::from(self.kind as u8)
    }
}

pub type CliResult<T = ()> = Result<T, CliError>;
