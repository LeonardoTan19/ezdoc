//! 字体加载：系统兜底 + 配置目录。
//! 实测 ~18-27s（debug），属重操作 —— 只能建一次且必须放后台线程。
//!
//! font-cache：扫描结果序列化到磁盘（`default_font_cache_path`），失效校验靠
//! 源目录字体清单指纹（只 stat 不读内容），任一字体文件变化即作废重扫。

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use typst::text::{FontBook, FontInfo};
use typst_kit::fonts::{self, FontPath, FontStore};

/// 磁盘缓存的单条字体：来源路径 + 集合内 index + 元数据；失效校验统一走目录指纹。
#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedFont {
    path: PathBuf,
    index: u32,
    info: FontInfo,
}

/// 缓存文件格式版本；typst 升级导致 `FontInfo` serde 形态变化时递增。
const FONT_CACHE_VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
struct FontCacheFile {
    version: u32,
    /// 扫描源目录的字体文件清单指纹；不匹配则整份缓存作废。
    fingerprint: String,
    entries: Vec<CachedFont>,
}

/// 构建字体存储：系统兜底 + 配置目录；不加载字节，渲染时才读文件。
pub fn load_font_store(font_dirs: &[PathBuf]) -> FontStore {
    load_font_store_with_cache(font_dirs, None)
}

/// 带磁盘缓存的构建：缓存命中直接还原（不重扫），否则全量扫描并回写。
/// 调用方负责放后台线程（`TypstEngine::new` 已是）；命中时只有指纹遍历 + JSON 解析。
pub fn load_font_store_with_cache(font_dirs: &[PathBuf], cache_path: Option<&Path>) -> FontStore {
    let fingerprint = cache_path.map(|_| scan_sources_fingerprint(font_dirs));
    if let Some(path) = cache_path {
        if let Some(entries) = fingerprint.as_ref().and_then(|fp| read_cache(path, fp)) {
            return store_from(entries);
        }
    }
    let entries = scan_entries(font_dirs);
    if let (Some(path), Some(fp)) = (cache_path, fingerprint.as_ref()) {
        write_cache(path, fp, &entries);
    }
    store_from(entries)
}

/// 默认字体缓存路径：平台缓存目录（`$XDG_CACHE_HOME` / `~/Library/Caches` /
/// `%LOCALAPPDATA%`）下的 `ezdoc/font-cache-v{N}.json`。拿不到环境变量返回
/// None（不启用缓存）。`EZDOC_FONT_CACHE=off`（或空 / `0`）关闭缓存，任意路径则指定缓存文件。
pub fn default_font_cache_path() -> Option<PathBuf> {
    if let Ok(override_path) = std::env::var("EZDOC_FONT_CACHE") {
        if override_path.is_empty()
            || override_path == "0"
            || override_path.eq_ignore_ascii_case("off")
        {
            return None;
        }
        return Some(PathBuf::from(override_path));
    }
    let base = cache_dir()?;
    Some(
        base.join("ezdoc")
            .join(format!("font-cache-v{FONT_CACHE_VERSION}.json")),
    )
}

fn cache_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var("HOME").ok()?;
        return Some(PathBuf::from(home).join("Library").join("Caches"));
    }
    #[cfg(target_os = "windows")]
    {
        return std::env::var("LOCALAPPDATA").ok().map(PathBuf::from);
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
            return Some(PathBuf::from(xdg));
        }
        let home = std::env::var("HOME").ok()?;
        return Some(PathBuf::from(home).join(".cache"));
    }
}

/// 全量扫描：与旧实现走同一条 typst-kit 发现逻辑（fontdb），顺序保持一致。
fn scan_entries(font_dirs: &[PathBuf]) -> Vec<CachedFont> {    let mut entries = Vec::new();
    for (path, info) in fonts::system() {
        entries.push(CachedFont {
            path: path.path,
            index: path.index,
            info,
        });
    }
    for dir in font_dirs {
        if dir.is_dir() {
            for (path, info) in fonts::scan(dir) {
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

fn read_cache(path: &Path, fingerprint: &str) -> Option<Vec<CachedFont>> {
    let text = std::fs::read_to_string(path).ok()?;
    let file: FontCacheFile = serde_json::from_str(&text).ok()?;
    if file.version != FONT_CACHE_VERSION || file.fingerprint != fingerprint {
        return None;
    }
    Some(file.entries)
}

/// 原子写缓存：先写同目录临时文件再 rename，避免崩溃留下半截缓存。
/// 任何一步失败都静默忽略（下次启动退回全量扫描）。
fn write_cache(path: &Path, fingerprint: &str, entries: &[CachedFont]) {
    let file = FontCacheFile {
        version: FONT_CACHE_VERSION,
        fingerprint: fingerprint.to_owned(),
        entries: entries.to_vec(),
    };
    let Ok(bytes) = serde_json::to_vec(&file) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, bytes).is_err() {
        return;
    }
    let _ = std::fs::rename(&tmp, path);
}

/// 源目录字体文件清单指纹：递归列出 ttf/ttc/otf/otc（同 fontdb），只 stat
/// 不读内容，排序后哈希 (路径, 大小, mtime 纳秒)。任一字体文件变化即失效。
fn scan_sources_fingerprint(font_dirs: &[PathBuf]) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let mut files: Vec<(String, u64, u64)> = Vec::new();
    for root in system_font_dirs() {
        collect_font_files(&root, &mut files);
    }
    for dir in font_dirs {
        if dir.is_dir() {
            collect_font_files(dir, &mut files);
        }
    }
    files.sort_unstable();
    let mut hasher = DefaultHasher::new();
    FONT_CACHE_VERSION.hash(&mut hasher);
    for file in &files {
        file.hash(&mut hasher);
    }
    format!("{:x}", hasher.finish())
}

/// 递归收集目录下字体文件的 (绝对路径, 大小, mtime 纳秒)。扩展名过滤与
/// fontdb 的 `load_fonts_dir_impl` 保持一致。
fn collect_font_files(dir: &Path, out: &mut Vec<(String, u64, u64)>) {
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            collect_font_files(&path, out);
        } else if file_type.is_file() && is_font_file(&path) {
            if let Ok(meta) = std::fs::metadata(&path) {
                out.push((
                    path.to_string_lossy().into_owned(),
                    meta.len(),
                    mtime_ns(&meta).unwrap_or(0),
                ));
            }
        }
    }
}

fn is_font_file(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("ttf" | "ttc" | "otf" | "otc")
    )
}

fn mtime_ns(meta: &std::fs::Metadata) -> Option<u64> {
    let dur = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(dur.as_nanos()).ok()
}

/// 系统字体目录 —— 与 fontdb 的发现逻辑一致，保证指纹覆盖 == 扫描覆盖；
/// fontdb 升级时需同步检查。
fn system_font_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Some(system_root) = std::env::var_os("SYSTEMROOT") {
            dirs.push(PathBuf::from(system_root).join("Fonts"));
        } else {
            dirs.push(PathBuf::from(r"C:\Windows\Fonts"));
        }
        if let Ok(home) = std::env::var("USERPROFILE") {
            dirs.push(PathBuf::from(&home).join(r"AppData\Local\Microsoft\Windows\Fonts"));
            dirs.push(PathBuf::from(&home).join(r"AppData\Roaming\Microsoft\Windows\Fonts"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        dirs.push(PathBuf::from("/Library/Fonts"));
        dirs.push(PathBuf::from("/System/Library/Fonts"));
        // Downloadable fonts，目录名随 macOS 大版本变化，fontdb 用前缀过滤。
        if let Ok(read_dir) = std::fs::read_dir("/System/Library/AssetsV2") {
            for entry in read_dir.flatten() {
                if entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("com_apple_MobileAsset_Font")
                {
                    dirs.push(entry.path());
                }
            }
        }
        dirs.push(PathBuf::from("/Network/Library/Fonts"));
        if let Ok(home) = std::env::var("HOME") {
            dirs.push(PathBuf::from(home).join("Library/Fonts"));
        }
    }
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    {
        // Linux/BSD：fontdb 优先用 fontconfig 配置里的 `<dir>`，
        // 配置解析失败或没有 `<dir>` 时回退到默认目录。此处保持一致。
        if let Some(configured) = fontconfig_font_dirs() {
            dirs.extend(configured);
        } else {
            dirs.push(PathBuf::from("/usr/share/fonts"));
            dirs.push(PathBuf::from("/usr/local/share/fonts"));
            if let Ok(home) = std::env::var("HOME") {
                dirs.push(PathBuf::from(&home).join(".fonts"));
                dirs.push(PathBuf::from(&home).join(".local/share/fonts"));
            }
        }
    }
    dirs
}

/// Linux/BSD：用 fontdb 同款 fontconfig-parser 解析 `<dir>`，合并顺序与
/// `fontdb::Database::load_fontconfig` 相同（`$FONTCONFIG_FILE` → 用户配置
/// → `/etc/fonts/local.conf` → `/etc/fonts/fonts.conf`）。无 `<dir>` 返回 None，
/// 返回的路径已展开开头的 `~`。
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn fontconfig_font_dirs() -> Option<Vec<PathBuf>> {
    let mut config = fontconfig_parser::FontConfig::default();
    let home = std::env::var("HOME").ok();

    if let Ok(config_file) = std::env::var("FONTCONFIG_FILE") {
        let _ = config.merge_config(Path::new(&config_file));
    } else {
        let xdg_config_home = std::env::var("XDG_CONFIG_HOME")
            .ok()
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|h| PathBuf::from(h).join(".config")));
        let read_global = match xdg_config_home {
            Some(p) => config
                .merge_config(&p.join("fontconfig/fonts.conf"))
                .is_err(),
            None => true,
        };
        if read_global {
            let _ = config.merge_config(Path::new("/etc/fonts/local.conf"));
        }
        let _ = config.merge_config(Path::new("/etc/fonts/fonts.conf"));
    }

    if config.dirs.is_empty() {
        return None;
    }
    let mut dirs = Vec::with_capacity(config.dirs.len());
    for dir in config.dirs {
        if let Ok(rest) = dir.path.strip_prefix("~") {
            if let Some(home) = &home {
                dirs.push(PathBuf::from(home).join(rest));
            }
        } else {
            dirs.push(dir.path);
        }
    }
    Some(dirs)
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
    fn fingerprint_changes_when_font_files_change() {
        // 指纹只 stat 不读内容，假字体文件也足以触发变化。
        let dir = std::env::temp_dir().join(format!("ezdoc-font-fp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("dummy.ttf");
        let _ = std::fs::remove_file(&file);

        let empty = scan_sources_fingerprint(&[dir.clone()]);
        std::fs::write(&file, b"not really a font").unwrap();
        let with_font = scan_sources_fingerprint(&[dir.clone()]);
        std::fs::remove_file(&file).unwrap();
        let emptied = scan_sources_fingerprint(&[dir.clone()]);

        let _ = std::fs::remove_dir_all(&dir);
        assert_ne!(empty, with_font, "新增字体文件必须改变指纹");
        assert_eq!(empty, emptied, "删除后指纹应还原");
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
