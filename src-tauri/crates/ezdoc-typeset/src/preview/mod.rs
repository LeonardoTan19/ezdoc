//! Preview session state: per-page SVG cache, revision counter and manifest over an `Arc<Engine>`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use super::Engine;
use super::error::{Diagnostic, EngineError};
use super::export;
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
        let diagnostics = doc.warnings();
        let pages = doc.pages();

        let revision = self.revision.fetch_add(1, Ordering::Relaxed) + 1;

        // Fingerprint pages by content: unchanged pages keep their cached SVG and URL.
        let page_hashes: Vec<String> = pages.iter().map(page_fingerprint).collect();
        let reusable: Vec<Option<Arc<[u8]>>> = {
            let cache = self.svg_cache.read().expect("svg cache poisoned");
            page_hashes
                .iter()
                .enumerate()
                .map(|(i, hash)| cache.get(&(i, hash.clone())).map(|e| e.bytes.clone()))
                .collect()
        };

        // Rendering happens outside the lock so protocol reads are never blocked by it.
        let mut new_entries = Vec::with_capacity(pages.len());
        for (i, (page, (hash, reusable))) in pages
            .iter()
            .zip(page_hashes.iter().zip(reusable))
            .enumerate()
        {
            let bytes = reusable
                .unwrap_or_else(|| Arc::<[u8]>::from(export::svg::to_svg_page(page).into_bytes()));
            new_entries.push(((i, hash.clone()), bytes));
        }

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

        let page_count = pages.len();
        let page_width_pt = pages
            .first()
            .map(|p| p.frame.width().to_pt())
            .unwrap_or(0.0);
        let page_height_pt = pages
            .first()
            .map(|p| p.frame.height().to_pt())
            .unwrap_or(0.0);

        Ok(PageManifest {
            revision,
            page_count,
            page_width_pt,
            page_height_pt,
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

/// Content fingerprint of a laid-out page, used as its URL version and cache key.
/// Hashing the page is far cheaper than rendering it to SVG first.
fn page_fingerprint(page: &typst_layout::Page) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    page.hash(&mut h);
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

    #[test]
    fn unchanged_pages_reuse_cached_svg_bytes() {
        let engine = Arc::new(Engine::new_for_test(PathBuf::from("/tmp")));
        let preview = PreviewSession::new(engine);
        let config = gb_rule();
        let mut markdown = String::new();
        for i in 0..80 {
            markdown.push_str(&format!("第{i}段用于产生多页的正文内容。\n\n"));
        }
        // End inside the last paragraph so the edit below is a keystroke, not a new node.
        markdown = markdown.trim_end().to_owned();

        let first = preview.compile(&markdown, &config).unwrap();
        assert!(first.page_count >= 2, "fixture must span multiple pages");
        let before = preview.svg_for(0, &first.page_hashes[0]).unwrap();

        markdown.push('字');
        let second = preview.compile(&markdown, &config).unwrap();
        assert_eq!(
            second.page_hashes[0], first.page_hashes[0],
            "unchanged page keeps its fingerprint"
        );
        let after = preview.svg_for(0, &second.page_hashes[0]).unwrap();
        assert!(
            Arc::ptr_eq(&before, &after),
            "unchanged page must reuse its cached SVG instead of re-rendering"
        );
    }
}
