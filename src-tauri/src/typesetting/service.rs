//! 排版核心的纯 Rust 服务入口。
//!
//! 这里不依赖 Tauri，Tauri command、CLI、未来 server 都通过这一层调用。
//! 目前 engine 仍是 `&mut self` 的单例模型；后续改成 `Arc<FontStore>` +
//! per-request world 后，这一层的签名可以平滑升级为 `&self` 并发版本。

use std::path::Path;

use super::engine::{PageManifest, TypstEngine};
use super::error::TypesettingError;
use super::fonts::FontLookup;
use super::rule::RuleConfig;

/// Markdown + 规则配置 → 完整 Typst 源码。
pub fn build_source(
    engine: &mut TypstEngine,
    markdown: &str,
    config: &RuleConfig,
) -> Result<String, TypesettingError> {
    Ok(engine.build_source(markdown, config)?)
}

/// 编译预览：与 `preview_compile` command 使用同一条管线。
pub fn compile_preview(
    engine: &mut TypstEngine,
    markdown: &str,
    config: &RuleConfig,
) -> Result<PageManifest, TypesettingError> {
    let source = build_source(engine, markdown, config)?;
    Ok(engine.compile(&source)?)
}

/// 生成 PDF 字节，不写盘。
pub fn render_pdf(
    engine: &mut TypstEngine,
    markdown: &str,
    config: &RuleConfig,
) -> Result<Vec<u8>, TypesettingError> {
    let source = build_source(engine, markdown, config)?;
    let (doc, _warnings) = engine.compile_document(&source)?;
    typst_pdf::pdf(&doc, &typst_pdf::PdfOptions::default())
        .map_err(|e| TypesettingError::Pdf(format!("{e:?}")))
}

/// 导出 PDF 到指定路径。
pub fn export_pdf(
    engine: &mut TypstEngine,
    markdown: &str,
    config: &RuleConfig,
    output_path: &Path,
) -> Result<u64, TypesettingError> {
    let bytes = render_pdf(engine, markdown, config)?;
    std::fs::write(output_path, &bytes)?;
    Ok(bytes.len() as u64)
}

/// 查询字体是否可用。
pub fn lookup_fonts(
    engine: &mut TypstEngine,
    names: &[String],
) -> Result<Vec<FontLookup>, TypesettingError> {
    Ok(engine.lookup_fonts(names)?)
}
