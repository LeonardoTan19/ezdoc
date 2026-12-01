//! 排版引擎统一错误类型。
//!
//! `engine` 内部各层（preamble / markdown / compiler / fonts / preview /
//! export）全部收敛到 `EngineError`，Tauri command / CLI / server 只负责把
//! 它映射成各自传输层能表达的形式（例如 JSON `{ code, message }`）。
//! 文件 I/O 错误不在引擎错误域内：引擎只产字节，落盘归适配层。

use std::fmt;

use ezdoc_rules::ValidationResult;

use super::markdown::EmitError;
use super::preamble::PreambleError;

/// 编译诊断的传输形态：typst 的 `SourceDiagnostic` 不进公共表面，warning 与
/// error 都收敛成这个结构。`start`/`end` 是源码字节区间（span 无法定位时缺省）。
#[derive(Debug, Clone, serde::Serialize)]
pub struct Diagnostic {
    pub severity: String,
    pub message: String,
    pub start: Option<usize>,
    pub end: Option<usize>,
}

#[derive(Debug)]
pub enum EngineError {
    /// 规则值级校验失败（语义层）。结构层在 serde 反序列化时已挡掉，
    /// 走不到这里。`issues` 原样透传，适配层按 code 翻译。
    InvalidRule(ValidationResult),
    Preamble(PreambleError),
    Emit(EmitError),
    /// typst 编译失败。携带结构化诊断（含 span），适配层原样透传给前端，
    /// 不要在这里拍成字符串。
    Compile(Vec<Diagnostic>),
    /// 后台字体扫描线程 panic 了。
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
