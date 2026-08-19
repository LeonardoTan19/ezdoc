pub mod engine;
pub mod fonts;
#[cfg(test)]
mod geometry_test;
pub mod markdown;
pub mod preamble;
pub mod protocol;
pub mod rule;
pub mod world;

use std::sync::Mutex;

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
) -> Result<engine::PageManifest, String> {
    let mut engine = state.lock().map_err(|e| format!("engine lock: {e}"))?;
    let preamble = engine
        .preamble_for(&config, preamble_epoch)
        .map_err(|e| format!("preamble: {e:?}"))?;
    let body = crate::typesetting::markdown::emit::emit(&markdown, &config.parser)
        .map_err(|e| format!("emit: {e:?}"))?;
    let source = format!("{preamble}\n{body}");
    engine.compile(&source).map_err(|e| format!("compile: {e:?}"))
}

/// 检查规则声明的字体名在本机找不找得到。走常驻 `TypstEngine` 的 FontStore，
/// 不再收 `font_dirs` 每次重扫（~27s）。
#[tauri::command]
pub fn list_fonts(
    state: tauri::State<Mutex<engine::TypstEngine>>,
    names: Vec<String>,
) -> Result<Vec<fonts::FontLookup>, String> {
    let mut engine = state.lock().map_err(|e| format!("engine lock: {e}"))?;
    engine.lookup_fonts(&names).map_err(|e| format!("font lookup: {e:?}"))
}

/// 导出 PDF：markdown + RuleConfig → 与预览同一编译管线 → typst_pdf → 写文件。
/// 页面尺寸/边距/方向由 RuleConfig 决定，所见即所得。
///
/// 错误为 `CODE: detail`，CODE 取 COMPILE_FAILED / PDF_GENERATE_FAILED /
/// WRITE_FAILED，前端按前缀映射 i18n 文案。
#[tauri::command]
pub fn export_pdf(
    state: tauri::State<Mutex<engine::TypstEngine>>,
    markdown: String,
    config: crate::typesetting::rule::RuleConfig,
    preamble_epoch: u64,
    output_path: String,
) -> Result<ExportPdfResult, String> {
    let mut engine = state
        .lock()
        .map_err(|e| format!("COMPILE_FAILED: engine lock {e}"))?;
    let preamble = engine
        .preamble_for(&config, preamble_epoch)
        .map_err(|e| format!("COMPILE_FAILED: preamble {e:?}"))?;
    let body = crate::typesetting::markdown::emit::emit(&markdown, &config.parser)
        .map_err(|e| format!("COMPILE_FAILED: emit {e:?}"))?;
    let source = format!("{preamble}\n{body}");
    let (doc, _warnings) = engine
        .compile_document(&source)
        .map_err(|e| format!("COMPILE_FAILED: {e:?}"))?;

    let bytes = typst_pdf::pdf(&doc, &typst_pdf::PdfOptions::default())
        .map_err(|e| format!("PDF_GENERATE_FAILED: {e:?}"))?;

    std::fs::write(&output_path, &bytes).map_err(|e| format!("WRITE_FAILED: {e}"))?;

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
