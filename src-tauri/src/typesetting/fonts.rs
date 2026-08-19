//! 字体加载：配置目录 → 系统兜底（spec §4 / D7）。`FontSlot` 惰性缓存 `Font`，
//! 未用的字体不驻留；但 `FontInfo` 元数据是全量急切构建的 —— 对每个 face
//! 读全字节 + 解析，本机 706 family / ~1160 face 实测 ~27s（debug）。
//!
//! 结论：`load_font_store` 是重操作，不能上启动路径或重复调用；
//! `TypstEngine::new` 把它扔到后台线程，全进程只建一次。

use std::path::PathBuf;
use typst::text::FontBook;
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

/// 在已建好的字体书里查名字。必须复用常驻 store：全量扫描 ~27s，
/// 每次查询重扫不可接受（旧 `list_fonts(font_dirs, names)` 正是那样）。
pub fn lookup_in_book(book: &FontBook, names: &[String]) -> Vec<FontLookup> {
    names
        .iter()
        .map(|name| {
            let found = book.families().any(|(family, _)| family == name);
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
    fn lookup_reports_unknown_name_not_found() {
        let store = load_font_store(&[]);
        let info = lookup_in_book(&store.book(), &["A Font That Does Not Exist 7B9F".to_owned()]);
        assert_eq!(info.len(), 1);
        assert!(!info[0].found);
    }
}
