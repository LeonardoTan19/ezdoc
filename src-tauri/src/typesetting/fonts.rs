//! 字体加载：配置目录 → 系统兜底（spec §4 / D7）。用 typst-kit FontStore（P3）。
//!
//! **懒加载只覆盖字体字节，不覆盖元数据。** `FontSlot` 用 `OnceLock` 缓存
//! `Font`，所以渲染没用到的字体不会驻留内存 —— 这部分成立。但 `book()` 里的
//! `FontInfo` 是**全量急切**构建的：`typst_kit::fonts::system()` 内部
//! `db.load_system_fonts()` 后对每一个 face 调 `with_face_data(FontInfo::new)`
//! 读全字节 + 解析，再 `collect::<Vec<_>>()`。本机实测 706 family / ~1160 face
//! 耗时 ~27s（debug）。
//!
//! 结论：`load_font_store` 是重操作，绝不能放在启动路径或按需重复调用。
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

/// 检查规则声明的字体名在**已建好**的书里找得到没。
///
/// 必须接现成的 book：全量扫描实测 ~27s，每次查询重扫一遍是不可接受的
/// （旧的 `list_fonts(font_dirs, names)` 正是那样）。常驻 store 由
/// `TypstEngine` 持有，见 `TypstEngine::lookup_fonts`。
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
