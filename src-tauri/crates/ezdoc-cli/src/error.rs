//! CLI 错误：一句话说明 + 若干条原因/明细，带退出码类别。

use std::io;
use std::process::ExitCode;

use crate::msg;

/// 退出码。2 与 clap 的用法错误一致。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitKind {
    /// 规则无效、排版失败、字体缺失等「内容」问题。
    Failure = 1,
    /// 参数组合不对。
    Usage = 2,
    /// 读写文件失败。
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

    /// 写到 stderr：`错误：说明`，明细逐行缩进。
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
