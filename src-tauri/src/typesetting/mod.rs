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

/// 预览编译（spec §4）：markdown + RuleConfig → Typst 排版 → PageManifest + 逐页
/// SVG 缓存。TS 侧只拿 manifest，SVG 字节走 `ezdoc-page://N?v=hash` 协议（见
/// protocol.rs）。revision 由 engine 单调递增，前端据此丢弃过期响应（spec §3）。
///
/// Mutex 是 spec §4 的要求：`TypstEngine::compile` 是 `&mut self`（改
/// world.source、svg_cache），而 `tauri::State::inner()` 只给 `&T`，所以 manage
/// 的是 `Mutex<TypstEngine>`，这里 lock。Tauri 2 同步 command 本就跑在独立线程池
/// 上，长编译不占主线程；Mutex 只负责串行化并发 invoke。protocol handler 读缓存
/// 同样 `state::<Mutex<TypstEngine>>()` 后 lock 读 `svg_for`。
#[tauri::command]
pub fn preview_compile(
    state: tauri::State<Mutex<engine::TypstEngine>>,
    markdown: String,
    config: crate::typesetting::rule::RuleConfig,
) -> Result<engine::PageManifest, String> {
    let preamble = crate::typesetting::preamble::generate_preamble(&config)
        .map_err(|e| format!("preamble: {e:?}"))?;
    let body = crate::typesetting::markdown::emit::emit(&markdown, &config.parser)
        .map_err(|e| format!("emit: {e:?}"))?;
    let source = format!("{preamble}\n{body}");
    let mut engine = state.lock().map_err(|e| format!("engine lock: {e}"))?;
    engine.compile(&source).map_err(|e| format!("compile: {e:?}"))
}

/// 检查规则声明的字体名在本机字体目录 + 系统字体里找得到没。
///
/// 走常驻 `TypstEngine` 的 FontStore，不再自己扫。字体目录由引擎构造时确定
/// （lib.rs），所以这里不再收 `font_dirs` —— 每次调用重扫一遍要 ~27s。
#[tauri::command]
pub fn list_fonts(
    state: tauri::State<Mutex<engine::TypstEngine>>,
    names: Vec<String>,
) -> Result<Vec<fonts::FontLookup>, String> {
    let mut engine = state.lock().map_err(|e| format!("engine lock: {e}"))?;
    engine.lookup_fonts(&names).map_err(|e| format!("font lookup: {e:?}"))
}

/// 导出 PDF（typst 路径）：markdown + RuleConfig → 与预览同一编译管线 →
/// typst_pdf 字节 → 写文件。所见即所得：页面尺寸/边距/方向均由 RuleConfig 的
/// page 配置决定，前端不再传 HTML 或纸张参数。
///
/// 错误字符串形如 `CODE: detail`，CODE 为 COMPILE_FAILED / PDF_GENERATE_FAILED /
/// WRITE_FAILED，前端按前缀映射 i18n 文案并展示 detail。
#[tauri::command]
pub fn export_pdf(
    state: tauri::State<Mutex<engine::TypstEngine>>,
    markdown: String,
    config: crate::typesetting::rule::RuleConfig,
    output_path: String,
) -> Result<ExportPdfResult, String> {
    let preamble = crate::typesetting::preamble::generate_preamble(&config)
        .map_err(|e| format!("COMPILE_FAILED: preamble {e:?}"))?;
    let body = crate::typesetting::markdown::emit::emit(&markdown, &config.parser)
        .map_err(|e| format!("COMPILE_FAILED: emit {e:?}"))?;
    let source = format!("{preamble}\n{body}");

    let mut engine = state
        .lock()
        .map_err(|e| format!("COMPILE_FAILED: engine lock {e}"))?;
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
