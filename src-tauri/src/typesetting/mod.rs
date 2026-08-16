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
