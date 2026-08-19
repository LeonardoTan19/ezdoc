//! Tauri command 适配层。
//!
//! 只做薄封装：从 `State` 取引擎、加锁、调用 `typesetting::service`，
//! 把 `TypesettingError` 映射成前端可消费的 `CommandError { code, message }`。

use std::sync::Mutex;

use crate::typesetting::{self, engine, fonts};

/// Tauri command 的统一错误返回。`code` 给前端做 i18n 映射，`message` 给日志/详情。
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

impl CommandError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }
}

impl From<typesetting::error::TypesettingError> for CommandError {
    fn from(e: typesetting::error::TypesettingError) -> Self {
        let code = match &e {
            typesetting::error::TypesettingError::Lock(_) => "ENGINE_LOCK_FAILED",
            typesetting::error::TypesettingError::Preamble(_)
            | typesetting::error::TypesettingError::Emit(_)
            | typesetting::error::TypesettingError::Compile(_) => "COMPILE_FAILED",
            typesetting::error::TypesettingError::Pdf(_) => "PDF_GENERATE_FAILED",
            typesetting::error::TypesettingError::Write(_) => "WRITE_FAILED",
        };
        Self::new(code, e.to_string())
    }
}

/// 预览编译（spec §4）：markdown + RuleConfig → Typst 排版 → PageManifest +
/// 逐页 SVG 缓存。TS 侧只拿 manifest，SVG 走 `ezdoc-page://N?v=hash` 协议；
/// revision 单调递增，前端据此丢弃过期响应（spec §3）。
#[tauri::command]
pub fn preview_compile(
    state: tauri::State<Mutex<engine::TypstEngine>>,
    markdown: String,
    config: crate::typesetting::rule::RuleConfig,
) -> Result<engine::PageManifest, CommandError> {
    let mut engine = state.lock().map_err(|e| {
        CommandError::from(typesetting::error::TypesettingError::Lock(format!("engine lock: {e}")))
    })?;
    typesetting::service::compile_preview(&mut engine, &markdown, &config).map_err(CommandError::from)
}

/// 检查规则声明的字体名在本机找不找得到。走常驻 `TypstEngine` 的 FontStore，
/// 不再收 `font_dirs` 每次重扫（~27s）。
#[tauri::command]
pub fn list_fonts(
    state: tauri::State<Mutex<engine::TypstEngine>>,
    names: Vec<String>,
) -> Result<Vec<fonts::FontLookup>, CommandError> {
    let mut engine = state.lock().map_err(|e| {
        CommandError::from(typesetting::error::TypesettingError::Lock(format!("engine lock: {e}")))
    })?;
    typesetting::service::lookup_fonts(&mut engine, &names).map_err(CommandError::from)
}

/// 导出 PDF：markdown + RuleConfig → 与预览同一编译管线 → typst_pdf → 写文件。
/// 页面尺寸/边距/方向由 RuleConfig 决定，所见即所得。
#[tauri::command]
pub fn export_pdf(
    state: tauri::State<Mutex<engine::TypstEngine>>,
    markdown: String,
    config: crate::typesetting::rule::RuleConfig,
    output_path: String,
) -> Result<ExportPdfResult, CommandError> {
    let mut engine = state.lock().map_err(|e| {
        CommandError::from(typesetting::error::TypesettingError::Lock(format!("engine lock: {e}")))
    })?;
    let bytes_written =
        typesetting::service::export_pdf(&mut engine, &markdown, &config, std::path::Path::new(&output_path))
            .map_err(CommandError::from)?;
    Ok(ExportPdfResult { output_path, bytes_written })
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPdfResult {
    pub output_path: String,
    pub bytes_written: u64,
}
