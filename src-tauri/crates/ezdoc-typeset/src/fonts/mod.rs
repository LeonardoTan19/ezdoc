//! Font scanning, lifecycle management and name lookup, with the disk cache in `cache`.

mod cache;

pub use cache::default_font_cache_path;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use typst::text::FontBook;
use typst_kit::fonts::{self as typst_fonts, FontPath, FontStore};

use super::error::EngineError;
use super::preamble::value::font_family_names;
use cache::CachedFont;
use ezdoc_rules::RuleConfig;

/// Font-store state: a pending scan handle turns into `Ready` once scanning finishes.
enum FontState {
    Pending(Option<JoinHandle<Arc<FontStore>>>),
    Ready(Arc<FontStore>),
    Failed,
}

/// Manages the font-store lifecycle: background scanning, disk caching and shared `Arc<FontStore>`.
pub struct FontManager {
    state: Mutex<FontState>,
    font_dirs: Vec<PathBuf>,
}

impl FontManager {
    /// Returns immediately, scanning on a background thread and using an optional disk cache.
    pub fn new(font_dirs: &[PathBuf], cache_path: Option<PathBuf>) -> Self {
        let dirs = font_dirs.to_vec();
        let scan_dirs = dirs.clone();
        let pending = Some(std::thread::spawn(move || {
            Arc::new(load_font_store_with_cache(
                &scan_dirs,
                cache_path.as_deref(),
            ))
        }));
        Self {
            state: Mutex::new(FontState::Pending(pending)),
            font_dirs: dirs,
        }
    }

    /// Ensures the store is ready, returning a shared handle while the lock blocks duplicate scans.
    pub fn get(&self) -> Result<Arc<FontStore>, EngineError> {
        let mut state = self.state.lock().map_err(|_| EngineError::FontScan)?;
        match &mut *state {
            FontState::Ready(store) => Ok(store.clone()),
            FontState::Failed => Err(EngineError::FontScan),
            FontState::Pending(handle) => {
                let store = match handle.take() {
                    Some(handle) => handle.join().map_err(|_| {
                        *state = FontState::Failed;
                        EngineError::FontScan
                    })?,
                    // A taken handle was never Ready, so a previous join panicked; rescan in place.
                    None => Arc::new(load_font_store(&self.font_dirs)),
                };
                *state = FontState::Ready(store.clone());
                Ok(store)
            }
        }
    }

    /// Reports which declared font names are locally available, reusing the resident store.
    pub fn lookup(&self, names: &[String]) -> Result<Vec<FontLookup>, EngineError> {
        let store = self.get()?;
        Ok(lookup_in_book(store.book(), names))
    }

    /// Looks up each font name in every rule font stack that affects typesetting.
    pub fn check_rule(&self, rule: &RuleConfig) -> Result<Vec<FontStackCheck>, EngineError> {
        let store = self.get()?;
        Ok(rule_font_stacks(rule)
            .into_iter()
            .map(|(path, stack)| FontStackCheck {
                fonts: lookup_in_book(store.book(), &font_family_names(&stack)),
                path,
                stack,
            })
            .collect())
    }
}

/// Builds a font store from system and configured directories, loading bytes only at render time.
pub fn load_font_store(font_dirs: &[PathBuf]) -> FontStore {
    load_font_store_with_cache(font_dirs, None)
}

/// Builds with a disk cache, restoring on a hit and otherwise scanning and writing back.
pub fn load_font_store_with_cache(font_dirs: &[PathBuf], cache_path: Option<&Path>) -> FontStore {
    let fingerprint = cache_path.map(|_| cache::scan_sources_fingerprint(font_dirs));
    if let Some(path) = cache_path {
        if let Some(entries) = fingerprint
            .as_ref()
            .and_then(|fp| cache::read_cache(path, fp))
        {
            return store_from(entries);
        }
    }
    let entries = scan_entries(font_dirs);
    if let (Some(path), Some(fp)) = (cache_path, fingerprint.as_ref()) {
        cache::write_cache(path, fp, &entries);
    }
    store_from(entries)
}

/// Full scan through typst-kit's fontdb discovery, preserving its order.
fn scan_entries(font_dirs: &[PathBuf]) -> Vec<CachedFont> {
    let mut entries = Vec::new();
    for (path, info) in typst_fonts::system() {
        entries.push(CachedFont {
            path: path.path,
            index: path.index,
            info,
        });
    }
    for dir in font_dirs {
        if dir.is_dir() {
            for (path, info) in typst_fonts::scan(dir) {
                entries.push(CachedFont {
                    path: path.path,
                    index: path.index,
                    info,
                });
            }
        }
    }
    entries
}

fn store_from(entries: Vec<CachedFont>) -> FontStore {
    let mut store = FontStore::new();
    store.extend(entries.into_iter().map(|e| {
        (
            FontPath {
                path: e.path,
                index: e.index,
            },
            e.info,
        )
    }));
    store
}

/// Result item for font lookups, named to avoid clashing with typst's `FontInfo`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FontLookup {
    pub name: String,
    pub found: bool,
    pub path: Option<String>,
}

/// Check result for one rule font stack that affects typesetting.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontStackCheck {
    /// Rule field path, such as `content.body.fonts.cjkFamily`.
    pub path: String,
    /// The original CSS font stack.
    pub stack: String,
    /// Lookup result for each concrete family in stack, generic families removed, by priority.
    pub fonts: Vec<FontLookup>,
}

impl FontStackCheck {
    /// The first locally available font in the stack, or `None` when the whole stack is missing.
    pub fn resolved(&self) -> Option<&str> {
        self.fonts.iter().find(|f| f.found).map(|f| f.name.as_str())
    }
}

/// Font stacks that reach typesetting: Latin and CJK fonts per content level and pagination.
fn rule_font_stacks(rule: &RuleConfig) -> Vec<(String, String)> {
    let content = &rule.content;
    let levels = [
        ("body", &content.body),
        ("h1", &content.h1),
        ("h2", &content.h2),
        ("h3", &content.h3),
        ("h4", &content.h4),
    ]
    .into_iter()
    .chain(content.extra.iter().map(|(k, v)| (k.as_str(), v)))
    .map(|(key, item)| (format!("content.{key}.fonts"), &item.fonts));
    let pagination = rule
        .pagination
        .iter()
        .filter(|p| p.enabled)
        .map(|p| ("pagination.style.fonts".to_owned(), &p.style.fonts));

    levels
        .chain(pagination)
        .flat_map(|(prefix, fonts)| {
            [
                (format!("{prefix}.latinFamily"), fonts.latin_family.clone()),
                (format!("{prefix}.cjkFamily"), fonts.cjk_family.clone()),
            ]
        })
        .collect()
}

/// Looks names up in the resident font book, matching Typst by lowercasing family names.
pub fn lookup_in_book(book: &FontBook, names: &[String]) -> Vec<FontLookup> {
    names
        .iter()
        .map(|name| {
            let found = book.select_family(&name.to_lowercase()).next().is_some();
            FontLookup {
                name: name.clone(),
                found,
                path: None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_font_store_falls_back_to_system_fonts() {
        let store = load_font_store(&[]);
        assert!(
            !store.book().families().collect::<Vec<_>>().is_empty(),
            "system font fallback should populate the book"
        );
    }

    #[test]
    fn rule_font_stacks_covers_levels_and_pagination() {
        let rule = ezdoc_rules::builtin_rule("gb-t-9704").unwrap().rule.clone();
        let stacks = rule_font_stacks(&rule);
        let paths: Vec<&str> = stacks.iter().map(|(path, _)| path.as_str()).collect();
        assert!(paths.contains(&"content.body.fonts.cjkFamily"));
        assert!(paths.contains(&"content.h1.fonts.latinFamily"));
        assert!(
            paths
                .iter()
                .any(|p| p.starts_with("pagination.style.fonts"))
        );
        assert!(stacks.iter().any(|(_, stack)| stack.contains("仿宋")));
    }

    #[test]
    fn lookup_reports_unknown_name_not_found() {
        let store = load_font_store(&[]);
        let info = lookup_in_book(
            &store.book(),
            &["A Font That Does Not Exist 7B9F".to_owned()],
        );
        assert_eq!(info.len(), 1);
        assert!(!info[0].found);
    }

    #[test]
    fn manager_new_does_not_block_on_scanning() {
        let t0 = std::time::Instant::now();
        let _manager = FontManager::new(&[], None);
        let elapsed = t0.elapsed();
        assert!(
            elapsed < std::time::Duration::from_millis(500),
            "构造必须立即返回，实测 {elapsed:?}"
        );
    }

    #[test]
    fn cache_roundtrip_preserves_font_book() {
        // End-to-end scan writes the cache; a second load restores identical families and faces.
        let cache =
            std::env::temp_dir().join(format!("ezdoc-font-cache-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&cache);

        let first = load_font_store_with_cache(&[], Some(&cache));
        let second = load_font_store_with_cache(&[], Some(&cache));
        let _ = std::fs::remove_file(&cache);

        let first_families = sorted_families(first.book());
        let second_families = sorted_families(second.book());
        assert!(!first_families.is_empty(), "system fonts expected");
        assert_eq!(
            first_families, second_families,
            "缓存还原的 family 集合必须一致"
        );
        assert_eq!(
            face_count(first.book()),
            face_count(second.book()),
            "缓存还原的 face 总数必须一致"
        );
    }

    fn sorted_families(book: &FontBook) -> Vec<String> {
        let mut families: Vec<String> = book
            .families()
            .map(|(family, _)| family.to_owned())
            .collect();
        families.sort_unstable();
        families
    }

    fn face_count(book: &FontBook) -> usize {
        book.families().map(|(_, ids)| ids.count()).sum()
    }
}
