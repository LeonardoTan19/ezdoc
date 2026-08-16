//! TypstEngine：常驻 World + 编译 + 逐页 SVG 缓存 + revision（spec §4）。
//! Task 14 的 preview_compile command 消费之前，lib 侧尚无调用方，dead_code 属预期。

#![allow(dead_code)]

use std::collections::HashMap;
use std::path::PathBuf;
use typst::diag::Warned;
use typst::syntax::DiagSpanKind;
use typst_layout::PagedDocument;

use super::fonts;
use super::world::EzdocWorld;

#[derive(Debug, serde::Serialize, Clone)]
pub struct Diagnostic {
    pub severity: String,
    pub message: String,
    pub start: Option<usize>,
    pub end: Option<usize>,
}

#[derive(Debug, serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PageManifest {
    pub revision: u64,
    pub page_count: usize,
    pub page_width_pt: f64,
    pub page_height_pt: f64,
    pub page_hashes: Vec<String>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug)]
pub enum EngineError {
    Compile(String),
    Preamble(super::preamble::page::PreambleError),
    Emit(super::markdown::emit::EmitError),
}

pub struct TypstEngine {
    world: EzdocWorld,
    revision: u64,
    svg_cache: HashMap<(usize, String), Vec<u8>>,
}

impl TypstEngine {
    pub fn new(font_dirs: &[PathBuf], document_dir: PathBuf) -> Self {
        let font_store = fonts::load_font_store(font_dirs);
        let world = EzdocWorld::new("", font_store, document_dir);
        Self { world, revision: 0, svg_cache: HashMap::new() }
    }

    #[cfg(test)]
    pub fn new_for_test(font_dirs: Vec<PathBuf>, document_dir: PathBuf) -> Self {
        Self::new(&font_dirs, document_dir)
    }

    /// 编译整份源码（已含序言 + 正文）→ manifest；逐页 SVG 进缓存。
    pub fn compile(&mut self, source: &str) -> Result<PageManifest, EngineError> {
        self.world.set_source(source);
        let Warned { output, warnings } = typst::compile::<PagedDocument>(&self.world);
        let doc: PagedDocument = output.map_err(|e| EngineError::Compile(format!("{e:?}")))?;

        // findings §3.1：PagedDocument::pages() 是方法；Page 持有 pub `frame` 字段。
        let width_pt = doc.pages().first().map(|p| p.frame.width().to_pt()).unwrap_or(0.0);
        let height_pt = doc.pages().first().map(|p| p.frame.height().to_pt()).unwrap_or(0.0);

        let mut page_hashes = Vec::with_capacity(doc.pages().len());
        let mut svg_cache = HashMap::new();
        for (i, page) in doc.pages().iter().enumerate() {
            let svg = typst_svg::svg(page, &typst_svg::SvgOptions::default());
            let hash = hash_svg(&svg);
            svg_cache.insert((i, hash.clone()), svg.into_bytes());
            page_hashes.push(hash);
        }

        self.revision += 1;
        let diagnostics = warnings
            .iter()
            .map(|w| {
                // DiagSpan 不暴露 number()；Range 形态给字节区间，其余置 None。
                let (start, end) = match w.span.get() {
                    DiagSpanKind::Range { range, .. } => (Some(range.start), Some(range.end)),
                    _ => (None, None),
                };
                Diagnostic {
                    severity: "warning".into(),
                    message: w.message.to_string(),
                    start,
                    end,
                }
            })
            .collect();

        self.svg_cache = svg_cache;
        Ok(PageManifest {
            revision: self.revision,
            page_count: doc.pages().len(),
            page_width_pt: width_pt,
            page_height_pt: height_pt,
            page_hashes,
            diagnostics,
        })
    }

    /// protocol handler 从缓存取 SVG 字节。
    pub fn svg_for(&self, page: usize, hash: &str) -> Option<&[u8]> {
        self.svg_cache.get(&(page, hash.to_owned())).map(|v| v.as_slice())
    }
}

fn hash_svg(svg: &str) -> String {
    // 页级内容 hash：用内置 DefaultHasher 足够（仅供 URL 缓存键，非加密）。
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    svg.hash(&mut h);
    format!("{:x}", h.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typesetting::preamble::generate_preamble;
    use crate::typesetting::rule::RuleConfig;

    fn gb_rule() -> RuleConfig {
        serde_json::from_str(
            include_str!("../../../src/engine/schema/test/rule-config-full.json"),
        )
        .expect("fixture must parse")
    }

    #[test]
    fn compile_produces_pages() {
        let config = gb_rule();
        let preamble = generate_preamble(&config).unwrap();
        let body = r#"正文段落测试"#;
        let source = format!("{preamble}\n{body}");
        let mut engine = TypstEngine::new_for_test(vec![], PathBuf::from("/tmp"));
        let manifest = engine.compile(&source).unwrap();
        assert!(manifest.page_count >= 1, "at least one page");
        assert_eq!(manifest.revision, 1);
        assert_eq!(manifest.page_hashes.len() as usize, manifest.page_count as usize);
    }

    #[test]
    fn svg_for_returns_cached_bytes() {
        let mut engine = TypstEngine::new_for_test(vec![], PathBuf::from("/tmp"));
        let source = "#set page(width: 100mm, height: 50mm)\n正文\n".to_owned();
        let manifest = engine.compile(&source).unwrap();
        let hash = manifest.page_hashes[0].clone();
        let svg = engine.svg_for(0, &hash);
        assert!(svg.is_some());
        assert!(svg.unwrap().starts_with(b"<svg"), "SVG content");
    }
}
