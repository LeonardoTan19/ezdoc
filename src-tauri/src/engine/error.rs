//! 排版引擎统一错误类型。
//!
//! `engine` 内部各层（preamble / markdown / compiler / fonts / preview /
//! export）全部收敛到 `EngineError`，Tauri command / CLI / server 只负责把
//! 它映射成各自传输层能表达的形式（例如 JSON `{ code, message }`）。
//! 文件 I/O 错误不在引擎错误域内：引擎只产字节，落盘归适配层。

use std::fmt;

use super::markdown::EmitError;
use super::preamble::PreambleError;

#[derive(Debug)]
pub enum EngineError {
    Preamble(PreambleError),
    Emit(EmitError),
    Compile(String),
    /// 后台字体扫描线程 panic 了。
    FontScan,
    Pdf(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Preamble(e) => write!(f, "preamble: {e}"),
            Self::Emit(e) => write!(f, "emit: {e:?}"),
            Self::Compile(e) => write!(f, "compile: {e}"),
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
