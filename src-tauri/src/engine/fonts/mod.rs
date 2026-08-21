//! 字体包：扫描 + 生命周期管理 + 名字查询；磁盘缓存在 `cache`。
//!
//! 系统字体扫描实测 ~18-27s（debug），属重操作 —— 只能扫一次且必须放后台
//! 线程。`FontManager` 负责这个生命周期：构造立即返回，`get()` 首次调用等
//! 扫描完成，之后直接克隆共享 `Arc<FontStore>`。

mod cache;

pub use cache::default_font_cache_path;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use typst::text::FontBook;
use typst_kit::fonts::{self as typst_fonts, FontPath, FontStore};

use super::error::EngineError;
use cache::CachedFont;

/// 字体库状态。首次编译前持有后台扫描句柄；扫描完成后变成 `Ready`。
enum FontState {
    Pending(Option<JoinHandle<Arc<FontStore>>>),
    Ready(Arc<FontStore>),
    Failed,
}

/// 字体库生命周期管理：后台扫描 + 磁盘缓存 + 共享 `Arc<FontStore>`。
pub struct FontManager {
    state: Mutex<FontState>,
    font_dirs: Vec<PathBuf>,
}

impl FontManager {
    /// 立即返回：扫描交给后台线程（同步扫描会堵住调用方，例如 Tauri 的
    /// Builder 链，窗口根本不创建）。`cache_path` 为 Some 时启用磁盘缓存：
    /// 首次全量扫描并写缓存，之后读缓存还原（~18-27s → 毫秒级），字体文件
    /// 变化自动失效重扫。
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

    /// 确保字体库就绪，返回共享 `Arc<FontStore>`。并发调用安全：首次扫描期间
    /// 持有 `state` 锁，其他线程等待，不会重复全量扫描。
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
                    // 句柄已取走却没进入 Ready：上一次 join panic 过，就地重扫。
                    None => Arc::new(load_font_store(&self.font_dirs)),
                };
                *state = FontState::Ready(store.clone());
                Ok(store)
            }
        }
    }

    /// 规则声明的字体名在本机找不找得到；复用常驻 store，不重扫。
    pub fn lookup(&self, names: &[String]) -> Result<Vec<FontLookup>, EngineError> {
        let store = self.get()?;
        Ok(lookup_in_book(store.book(), names))
    }
}

/// 构建字体存储：系统兜底 + 配置目录；不加载字节，渲染时才读文件。
pub fn load_font_store(font_dirs: &[PathBuf]) -> FontStore {
    load_font_store_with_cache(font_dirs, None)
}

/// 带磁盘缓存的构建：缓存命中直接还原（不重扫），否则全量扫描并回写。
/// 调用方负责放后台线程（`FontManager::new` 已是）；命中时只有指纹遍历 + JSON 解析。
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

/// 全量扫描：与旧实现走同一条 typst-kit 发现逻辑（fontdb），顺序保持一致。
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

/// list_fonts 的返回项。避开 typst_library::text::FontInfo 撞名。
#[derive(Debug, serde::Serialize)]
pub struct FontLookup {
    pub name: String,
    pub found: bool,
    pub path: Option<String>,
}

/// 在常驻字体书里查名字。必须复用常驻 store，全量重扫不可接受。
pub fn lookup_in_book(book: &FontBook, names: &[String]) -> Vec<FontLookup> {
    names
        .iter()
        .map(|name| {
            let found = book.families().any(|(family, _)| family == name);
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
        // 系统字体扫描实测 ~27s，此前跑在 Tauri Builder 链上会堵住窗口创建。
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
        // 端到端：一次全量扫描写缓存，二次从缓存还原，family/face 必须一致。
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
