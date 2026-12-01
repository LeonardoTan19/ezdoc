//! Preview session state: per-page SVG cache, revision counter and manifest over an `Arc<Engine>`.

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

/// Cache keeps the current revision plus the previous, which protocol may still fetch by old hash.
const KEPT_REVISIONS: u64 = 2;

/// Cached page: SVG bytes plus the last revision that referenced it, used for eviction.
struct CachedPage {
    revision: u64,
    bytes: Arc<[u8]>,
}

/// Preview session combining engine compilation and SVG export while holding only session state.
pub struct PreviewSession {
    engine: Arc<Engine>,
    /// Monotonic revision so the frontend can drop stale manifests.
    revision: AtomicU64,
    /// Per-page SVG cache; writes merge by (page, hash) and evict entries from expired revisions.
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

    /// Compiles Markdown and rules into a manifest, caching per-page SVGs for hash-based fetches.
    pub fn compile(
        &self,
        markdown: &str,
        config: &RuleConfig,
    ) -> Result<PageManifest, EngineError> {
        let doc = self.engine.compile(markdown, config)?;
        let svg = export::svg::to_svg_pages(&doc);
        let diagnostics = doc.warnings();

        let page_count = svg.pages.len();
        let mut page_hashes = Vec::with_capacity(page_count);
        let mut new_entries = Vec::with_capacity(page_count);
        // Pages are consumed by value so the bytes move straight into an `Arc` without cloning.
        for (i, page_svg) in svg.pages.into_iter().enumerate() {
            let hash = hash_svg(&page_svg);
            new_entries.push(((i, hash.clone()), Arc::<[u8]>::from(page_svg.into_bytes())));
            page_hashes.push(hash);
        }

        let revision = self.revision.fetch_add(1, Ordering::Relaxed) + 1;

        // Concurrent compiles merge new pages; re-seen keys keep max revision to avoid eviction.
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

    /// Returns the cached SVG bytes for the protocol handler as a shared reference without copying.
    pub fn svg_for(&self, page: usize, hash: &str) -> Option<Arc<[u8]>> {
        self.svg_cache
            .read()
            .ok()?
            .get(&(page, hash.to_owned()))
            .map(|e| e.bytes.clone())
    }
}

fn hash_svg(svg: &str) -> String {
    // Page content hash: DefaultHasher suffices for a URL cache key, not cryptography.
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
        let engine = Arc::new(Engine::new_for_test(PathBuf::from("/tmp")));
        let preview = PreviewSession::new(engine);
        let config = gb_rule();
        let m1 = preview.compile("第一版内容", &config).unwrap();
        let m2 = preview.compile("第二版内容", &config).unwrap();
        assert!(preview.svg_for(0, &m1.page_hashes[0]).is_some());
        let m3 = preview.compile("第三版内容", &config).unwrap();
        assert!(
            preview.svg_for(0, &m1.page_hashes[0]).is_none(),
            "revision 1 must be evicted after two newer compiles"
        );
        assert!(preview.svg_for(0, &m2.page_hashes[0]).is_some());
        assert!(preview.svg_for(0, &m3.page_hashes[0]).is_some());
    }

    #[test]
    fn recompiling_same_content_refreshes_entry_revision() {
        // Re-referenced pages refresh their revision so unchanged earlier pages are not evicted.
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
