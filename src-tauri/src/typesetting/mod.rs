pub mod engine;
pub mod error;
pub mod fonts;
#[cfg(test)]
mod geometry_test;
pub mod markdown;
pub mod preamble;
pub mod protocol;
pub mod rule;
pub mod world;

use std::sync::Mutex;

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

impl From<error::TypesettingError> for CommandError {
    fn from(e: error::TypesettingError) -> Self {
        let code = match &e {
            error::TypesettingError::Lock(_) => "ENGINE_LOCK_FAILED",
            error::TypesettingError::Preamble(_) | error::TypesettingError::Emit(_) | error::TypesettingError::Compile(_) => {
                "COMPILE_FAILED"
            }
            error::TypesettingError::Pdf(_) => "PDF_GENERATE_FAILED",
            error::TypesettingError::Write(_) => "WRITE_FAILED",
        };
        Self::new(code, e.to_string())
    }
}

/// 预览编译（spec §4）：markdown + RuleConfig → Typst 排版 → PageManifest +
/// 逐页 SVG 缓存。TS 侧只拿 manifest，SVG 走 `ezdoc-page://N?v=hash` 协议；
/// revision 单调递增，前端据此丢弃过期响应（spec §3）。
///
/// `compile` 是 `&mut self` 而 `State::inner()` 只给 `&T`，故 manage 用 Mutex，
/// 这里 lock；Tauri 2 同步 command 跑在独立线程池，Mutex 只串行化并发 invoke，
/// protocol handler 读缓存同样锁 `Mutex<TypstEngine>`。
#[tauri::command]
pub fn preview_compile(
    state: tauri::State<Mutex<engine::TypstEngine>>,
    markdown: String,
    config: crate::typesetting::rule::RuleConfig,
    preamble_epoch: u64,
) -> Result<engine::PageManifest, CommandError> {
    let mut engine = state.lock().map_err(|e| {
        CommandError::from(error::TypesettingError::Lock(format!("engine lock: {e}")))
    })?;
    let source = engine
        .build_source(&markdown, &config, preamble_epoch)
        .map_err(error::TypesettingError::from)?;
    let manifest = engine
        .compile(&source)
        .map_err(error::TypesettingError::from)?;
    Ok(manifest)
}

/// 检查规则声明的字体名在本机找不找得到。走常驻 `TypstEngine` 的 FontStore，
/// 不再收 `font_dirs` 每次重扫（~27s）。
#[tauri::command]
pub fn list_fonts(
    state: tauri::State<Mutex<engine::TypstEngine>>,
    names: Vec<String>,
) -> Result<Vec<fonts::FontLookup>, CommandError> {
    let mut engine = state.lock().map_err(|e| {
        CommandError::from(error::TypesettingError::Lock(format!("engine lock: {e}")))
    })?;
    engine
        .lookup_fonts(&names)
        .map_err(|e| CommandError::from(error::TypesettingError::from(e)))
}

/// 导出 PDF：markdown + RuleConfig → 与预览同一编译管线 → typst_pdf → 写文件。
/// 页面尺寸/边距/方向由 RuleConfig 决定，所见即所得。
///
/// 错误统一为 `CommandError { code, message }`，前端按 `code` 映射 i18n 文案。
#[tauri::command]
pub fn export_pdf(
    state: tauri::State<Mutex<engine::TypstEngine>>,
    markdown: String,
    config: crate::typesetting::rule::RuleConfig,
    preamble_epoch: u64,
    output_path: String,
) -> Result<ExportPdfResult, CommandError> {
    let mut engine = state.lock().map_err(|e| {
        CommandError::from(error::TypesettingError::Lock(format!("engine lock: {e}")))
    })?;
    let source = engine
        .build_source(&markdown, &config, preamble_epoch)
        .map_err(error::TypesettingError::from)?;
    let (doc, _warnings) = engine
        .compile_document(&source)
        .map_err(error::TypesettingError::from)?;

    let bytes = typst_pdf::pdf(&doc, &typst_pdf::PdfOptions::default())
        .map_err(|e| CommandError::from(error::TypesettingError::Pdf(format!("{e:?}"))))?;

    std::fs::write(&output_path, &bytes).map_err(|e| {
        CommandError::from(error::TypesettingError::Write(e))
    })?;

    Ok(ExportPdfResult {
        output_path,
        bytes_written: bytes.len() as u64,
    })
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPdfResult {
    pub output_path: String,
    pub bytes_written: u64,
}
