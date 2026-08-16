//! 字体加载：配置目录 → 系统兜底（spec §4 / D7）。用 typst-kit FontStore（P3）。
//!
//! FontStore 内置懒加载：book() 给元数据，font(index) 首次访问才读文件加载，
//! 常驻内存 ≈ 实际用到的字体（CJK 大字体不会全量驻留）。

use std::path::PathBuf;
use typst_kit::fonts::{self, FontStore};

/// 构建字体存储：系统兜底 + 配置目录。extend 收 (FontPath, FontInfo) 路径迭代器，
/// 不加载字节，渲染请求某字体时才读文件。
pub fn load_font_store(font_dirs: &[PathBuf]) -> FontStore {
    let mut store = FontStore::new();
    store.extend(fonts::system());
    for dir in font_dirs {
        if dir.is_dir() {
            store.extend(fonts::scan(dir));
        }
    }
    store
}

/// list_fonts 的返回项。避开 typst_library::text::FontInfo 撞名。
#[derive(Debug, serde::Serialize)]
pub struct FontLookup {
    pub name: String,
    pub found: bool,
    pub path: Option<String>,
}

/// 检查规则声明的字体名在书里找得到没。
pub fn list_fonts(font_dirs: &[PathBuf], names: &[String]) -> Vec<FontLookup> {
    let store = load_font_store(font_dirs);
    names
        .iter()
        .map(|name| {
            let found = store.book().families().any(|(family, _)| family == name);
            FontLookup { name: name.clone(), found, path: None }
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
    fn list_fonts_reports_unknown_name_not_found() {
        let _store = load_font_store(&[]);
        let info = list_fonts(&[], &["A Font That Does Not Exist 7B9F".to_owned()]);
        assert_eq!(info.len(), 1);
        assert!(!info[0].found);
    }
}
