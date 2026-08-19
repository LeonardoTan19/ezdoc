//! 排版核心统一错误类型。
//!
//! 所有 `typesetting` 内部错误都应收敛到这里，Tauri command / CLI / server
//! 只负责把 `TypesettingError` 映射成各自传输层能表达的形式（例如 JSON `{ code, message }`）。

use std::fmt;

use super::engine::EngineError;
use super::markdown::emit::EmitError;
use super::preamble::page::PreambleError;

#[derive(Debug)]
pub enum TypesettingError {
    /// 引擎锁不可用（当前 Tauri 单例 Mutex 被污染等）。
    Lock(String),
    Preamble(PreambleError),
    Emit(EmitError),
    Compile(String),
    Pdf(String),
    Write(std::io::Error),
}

impl fmt::Display for TypesettingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lock(e) => write!(f, "engine lock: {e}"),
            Self::Preamble(e) => write!(f, "preamble: {e}"),
            Self::Emit(e) => write!(f, "emit: {e:?}"),
            Self::Compile(e) => write!(f, "compile: {e}"),
            Self::Pdf(e) => write!(f, "pdf: {e}"),
            Self::Write(e) => write!(f, "write: {e}"),
        }
    }
}

impl std::error::Error for TypesettingError {}

impl From<EngineError> for TypesettingError {
    fn from(e: EngineError) -> Self {
        match e {
            EngineError::Compile(msg) => Self::Compile(msg),
            EngineError::Preamble(e) => Self::Preamble(e),
            EngineError::Emit(e) => Self::Emit(e),
            EngineError::FontScan => Self::Compile("background font scan failed".to_owned()),
        }
    }
}

impl From<PreambleError> for TypesettingError {
    fn from(e: PreambleError) -> Self {
        Self::Preamble(e)
    }
}

impl From<EmitError> for TypesettingError {
    fn from(e: EmitError) -> Self {
        Self::Emit(e)
    }
}

impl From<std::io::Error> for TypesettingError {
    fn from(e: std::io::Error) -> Self {
        Self::Write(e)
    }
}
