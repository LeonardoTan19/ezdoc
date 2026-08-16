pub mod engine;
pub mod fonts;
pub mod markdown;
pub mod preamble;
pub mod rule;
pub mod world;

use std::path::PathBuf;

/// 检查规则声明的字体名在本机字体目录 + 系统字体里找得到没。
#[tauri::command]
pub fn list_fonts(font_dirs: Vec<String>, names: Vec<String>) -> Vec<fonts::FontLookup> {
    let dirs = font_dirs.iter().map(PathBuf::from).collect::<Vec<_>>();
    fonts::list_fonts(&dirs, &names)
}
