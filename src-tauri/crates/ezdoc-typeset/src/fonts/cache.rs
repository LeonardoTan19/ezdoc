//! On-disk font-scan cache that invalidates when the font-file manifest fingerprint changes.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use typst::text::FontInfo;

/// One cached font: source path, collection index and metadata, validated by directory fingerprint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct CachedFont {
    pub(super) path: PathBuf,
    pub(super) index: u32,
    pub(super) info: FontInfo,
}

/// Cache file format version, bumped when a typst upgrade changes `FontInfo`'s serde shape.
const FONT_CACHE_VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
struct FontCacheFile {
    version: u32,
    /// Fingerprint of the font-file manifest; a mismatch discards the whole cache.
    fingerprint: String,
    entries: Vec<CachedFont>,
}

/// Default cache path in platform cache directory, overridable or disabled by `EZDOC_FONT_CACHE`.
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

pub(super) fn read_cache(path: &Path, fingerprint: &str) -> Option<Vec<CachedFont>> {
    let text = std::fs::read_to_string(path).ok()?;
    let file: FontCacheFile = serde_json::from_str(&text).ok()?;
    if file.version != FONT_CACHE_VERSION || file.fingerprint != fingerprint {
        return None;
    }
    Some(file.entries)
}

/// Writes the cache atomically via a temp file and rename, silently ignoring any failure.
pub(super) fn write_cache(path: &Path, fingerprint: &str, entries: &[CachedFont]) {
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

/// Hashes sorted font-file stats without reading contents, so any change invalidates the cache.
pub(super) fn scan_sources_fingerprint(font_dirs: &[PathBuf]) -> String {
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

/// Recursively collects (path, size, mtime nanos) of font files, filtering extensions like fontdb.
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

/// System font directories matching fontdb's discovery, so fingerprint covers what scanning sees.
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
        // Downloadable-font dirs vary by macOS release, so fontdb filters by prefix.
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
        // Linux/BSD: prefer fontconfig's `<dir>` entries, else default dirs like fontdb.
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

/// Linux/BSD fontconfig `<dir>` lookup mirroring fontdb's loader, with a leading `~` expanded.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_changes_when_font_files_change() {
        // The fingerprint only reads stats, so a dummy font file is enough to change it.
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
}
