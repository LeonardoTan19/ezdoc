//! 预览会话层（spec §3/§4）：持有 `Arc<Engine>`，对「编译 + SVG 导出」包
//! 逐页缓存 + revision + manifest，实现前后端高效预览。
//!
//! 缓存与 revision 是一个前端会话的状态，不是引擎的固有能力：CLI 不经过
//! 这一层，将来 server 可以 per-client 各建一个会话。SVG 生成本身在
//! `export::svg`，这里只做会话状态管理。

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use typst::syntax::DiagSpanKind;

use super::error::EngineError;
use super::export;
use super::rule::RuleConfig;
use super::Engine;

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

/// 预览会话：组合引擎能力（编译）与 SVG 导出，自身只持会话状态。
pub struct PreviewSession {
    engine: Arc<Engine>,
    /// 单调递增 revision，供前端丢弃过期 manifest。
    revision: AtomicU64,
    /// 逐页 SVG 缓存：只读请求走 RwLock，编译线程并发写入时用 extend 合入。
    svg_cache: RwLock<HashMap<(usize, String), Vec<u8>>>,
}

impl PreviewSession {
    pub fn new(engine: Arc<Engine>) -> Self {
        Self {
            engine,
            revision: AtomicU64::new(0),
            svg_cache: RwLock::new(HashMap::new()),
        }
    }

    /// Markdown + 规则配置 → manifest；逐页 SVG 进缓存，前端经
    /// `ezdoc-page://N?v=hash` 取字节。
    pub fn compile(
        &self,
        markdown: &str,
        config: &RuleConfig,
    ) -> Result<PageManifest, EngineError> {
        let doc = self.engine.compile(markdown, config)?;
        let svg = export::svg::to_svg_pages(&doc);

        let mut page_hashes = Vec::with_capacity(svg.pages.len());
        let mut new_entries = HashMap::new();
        for (i, page_svg) in svg.pages.iter().enumerate() {
            let hash = hash_svg(page_svg);
            new_entries.insert((i, hash.clone()), page_svg.clone().into_bytes());
            page_hashes.push(hash);
        }

        let revision = self.revision.fetch_add(1, Ordering::Relaxed) + 1;
        let diagnostics = doc
            .warnings()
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

        // 并发编译时只合入新页，不整表替换，避免旧编译覆盖新 manifest 的缓存。
        self.svg_cache
            .write()
            .expect("svg cache poisoned")
            .extend(new_entries);
        Ok(PageManifest {
            revision,
            page_count: svg.pages.len(),
            page_width_pt: svg.page_width_pt,
            page_height_pt: svg.page_height_pt,
            page_hashes,
            diagnostics,
        })
    }

    /// protocol handler 从缓存取 SVG 字节。返回克隆以避开 RwLock 生命周期。
    pub fn svg_for(&self, page: usize, hash: &str) -> Option<Vec<u8>> {
        self.svg_cache
            .read()
            .ok()?
            .get(&(page, hash.to_owned()))
            .cloned()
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
    use std::path::PathBuf;

    fn gb_rule() -> RuleConfig {
        serde_json::from_str(include_str!(
            "../../../../src/engine/schema/test/rule-config-full.json"
        ))
        .expect("fixture must parse")
    }

    #[test]
    fn compile_caches_svg_and_bumps_revision() {
        let engine = Arc::new(Engine::new_for_test(PathBuf::from("/tmp")));
        let preview = PreviewSession::new(engine);
        let config = gb_rule();
        let manifest = preview.compile("正文段落测试", &config).unwrap();
        assert_eq!(manifest.revision, 1);
        assert!(manifest.page_count >= 1, "at least one page");
        assert_eq!(manifest.page_hashes.len(), manifest.page_count);
        let svg = preview.svg_for(0, &manifest.page_hashes[0]);
        assert!(svg.is_some());
        assert!(svg.unwrap().starts_with(b"<svg"), "SVG content");
        // revision 单调递增，前端据此丢弃过期响应。
        let manifest2 = preview.compile("另一段正文", &config).unwrap();
        assert_eq!(manifest2.revision, 2);
    }

    #[test]
    fn svg_for_misses_on_unknown_hash() {
        let engine = Arc::new(Engine::new_for_test(PathBuf::from("/tmp")));
        let preview = PreviewSession::new(engine);
        assert!(preview.svg_for(0, "deadbeef").is_none());
    }
}
