//! 预览会话层（spec §3/§4）：持有 `Arc<Engine>`，对「编译 + SVG 导出」包
//! 逐页缓存 + revision + manifest，实现前后端高效预览。
//!
//! 缓存与 revision 是一个前端会话的状态，不是引擎的固有能力：CLI 不经过
//! 这一层，将来 server 可以 per-client 各建一个会话。SVG 生成本身在
//! `export::svg`，这里只做会话状态管理。

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use super::error::{Diagnostic, EngineError};
use super::export;
use super::Engine;
use ezdoc_rules::RuleConfig;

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

/// 缓存里保留的 revision 数：当前一版 + 上一版。上一版必须留着 —— 前端拿到
/// 新 manifest 之前，协议层还会按旧 manifest 的 hash 来取页；再往前的都可以
/// 逐出，否则长编辑会话里每次击键都在缓存里沉积一整套页面 SVG。
const KEPT_REVISIONS: u64 = 2;

/// 缓存页：SVG 字节 + 最后一次被 manifest 引用的 revision（逐出依据）。
struct CachedPage {
    revision: u64,
    bytes: Arc<[u8]>,
}

/// 预览会话：组合引擎能力（编译）与 SVG 导出，自身只持会话状态。
pub struct PreviewSession {
    engine: Arc<Engine>,
    /// 单调递增 revision，供前端丢弃过期 manifest。
    revision: AtomicU64,
    /// 逐页 SVG 缓存：只读请求走 RwLock；写入按 (页号, hash) 合入并逐出
    /// 过期 revision 的条目。
    svg_cache: RwLock<HashMap<(usize, String), CachedPage>>,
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
        let diagnostics = doc.warning_diagnostics();

        let page_count = svg.pages.len();
        let mut page_hashes = Vec::with_capacity(page_count);
        let mut new_entries = Vec::with_capacity(page_count);
        // 按值消费 pages：字节直接挪进 Arc，不再克隆一份完整 SVG。
        for (i, page_svg) in svg.pages.into_iter().enumerate() {
            let hash = hash_svg(&page_svg);
            new_entries.push(((i, hash.clone()), Arc::<[u8]>::from(page_svg.into_bytes())));
            page_hashes.push(hash);
        }

        let revision = self.revision.fetch_add(1, Ordering::Relaxed) + 1;

        // 并发编译时只合入新页，不整表替换，避免旧编译覆盖新 manifest 的缓存。
        // 同键重现时 revision 只取 max：晚归的旧编译不能把新条目「变旧」导致
        // 被错误逐出。逐出阈值按全局最新 revision 算，与本轮是否过期无关。
        let mut cache = self.svg_cache.write().expect("svg cache poisoned");
        for (key, bytes) in new_entries {
            cache
                .entry(key)
                .and_modify(|e| e.revision = e.revision.max(revision))
                .or_insert(CachedPage { revision, bytes });
        }
        let latest = self.revision.load(Ordering::Relaxed);
        cache.retain(|_, e| e.revision + KEPT_REVISIONS > latest);
        drop(cache);

        Ok(PageManifest {
            revision,
            page_count,
            page_width_pt: svg.page_width_pt,
            page_height_pt: svg.page_height_pt,
            page_hashes,
            diagnostics,
        })
    }

    /// protocol handler 从缓存取 SVG 字节。返回共享引用，不复制字节。
    pub fn svg_for(&self, page: usize, hash: &str) -> Option<Arc<[u8]>> {
        self.svg_cache
            .read()
            .ok()?
            .get(&(page, hash.to_owned()))
            .map(|e| e.bytes.clone())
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
        serde_yaml::from_str(include_str!(
            "../../../../../src/engine/schema/test/rule-config-full.yaml"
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

    #[test]
    fn cache_keeps_previous_revision_and_evicts_older() {
        // 上一版要留（前端换 manifest 期间协议层还按旧 hash 取页），
        // 再往前的必须逐出，否则缓存随击键无界增长。
        let engine = Arc::new(Engine::new_for_test(PathBuf::from("/tmp")));
        let preview = PreviewSession::new(engine);
        let config = gb_rule();
        let m1 = preview.compile("第一版内容", &config).unwrap();
        let m2 = preview.compile("第二版内容", &config).unwrap();
        // rev2 之后：rev1 是「上一版」，仍可命中。
        assert!(preview.svg_for(0, &m1.page_hashes[0]).is_some());
        let m3 = preview.compile("第三版内容", &config).unwrap();
        // rev3 之后：rev1 逐出，rev2 与 rev3 保留。
        assert!(
            preview.svg_for(0, &m1.page_hashes[0]).is_none(),
            "revision 1 must be evicted after two newer compiles"
        );
        assert!(preview.svg_for(0, &m2.page_hashes[0]).is_some());
        assert!(preview.svg_for(0, &m3.page_hashes[0]).is_some());
    }

    #[test]
    fn recompiling_same_content_refreshes_entry_revision() {
        // 同内容页在新 manifest 里被重新引用时，条目 revision 要跟着刷新，
        // 不能因「早出生」被逐出 —— 否则前 N−1 页不变的常见场景会全部 404。
        let engine = Arc::new(Engine::new_for_test(PathBuf::from("/tmp")));
        let preview = PreviewSession::new(engine);
        let config = gb_rule();
        let m1 = preview.compile("不变的内容", &config).unwrap();
        for _ in 0..3 {
            let m = preview.compile("不变的内容", &config).unwrap();
            assert_eq!(m.page_hashes, m1.page_hashes, "same content, same hashes");
        }
        assert!(
            preview.svg_for(0, &m1.page_hashes[0]).is_some(),
            "re-referenced entry must survive eviction"
        );
    }
}
