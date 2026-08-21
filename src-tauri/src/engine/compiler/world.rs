//! typst::World 实现（spec §4）。`file()` 只放行当前文档目录及其子目录。
//! 每个编译请求创建一份，字体库通过 `Arc<FontStore>` 共享。

use std::path::PathBuf;
use std::sync::Arc;
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt};

#[cfg(test)]
use crate::engine::fonts;
use typst_kit::fonts::FontStore;

pub struct EzdocWorld {
    pub library: LazyHash<Library>,
    pub book: LazyHash<FontBook>,
    font_store: Arc<FontStore>, // typst-kit 懒加载（P3：不预建 Vec<Font>），跨编译共享
    pub source: Source,         // main 是内存中的 markdown，不走文件
    pub document_dir: PathBuf,
}

impl EzdocWorld {
    pub fn new(markdown: &str, font_store: Arc<FontStore>, document_dir: PathBuf) -> Self {
        let vpath = VirtualPath::new("main.typ").expect("valid virtual path");
        let id = RootedPath::new(VirtualRoot::Project, vpath).intern();
        let book = font_store.book().clone(); // 已是 LazyHash<FontBook>，元数据 Clone 便宜
        Self {
            library: LazyHash::new(Library::default()),
            book,
            font_store,
            source: Source::new(id, markdown.to_owned()),
            document_dir,
        }
    }

    /// 编译前替换整份源码（增量 reparse，typst 自带）。
    pub fn set_source(&mut self, text: &str) {
        self.source = Source::new(self.source.id(), text.to_owned());
    }

    #[cfg(test)]
    pub fn new_for_test(markdown: &str, font_dirs: Vec<PathBuf>, document_dir: PathBuf) -> Self {
        Self::new(
            markdown,
            Arc::new(fonts::load_font_store(&font_dirs)),
            document_dir,
        )
    }
}

impl typst::World for EzdocWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }
    fn main(&self) -> FileId {
        self.source.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.source.id() {
            Ok(self.source.clone())
        } else {
            Err(FileError::NotFound(PathBuf::from(
                id.vpath().get_without_slash(),
            )))
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        let vpath = id.vpath().get_without_slash();
        // 纵深防御：绝对路径与 `..` 上跳在这里先挡一次（VirtualPath 构造层
        // 也会拒）。
        if vpath.starts_with('/') || vpath.split('/').any(|seg| seg == "..") {
            return Err(FileError::NotFound(PathBuf::from(vpath)));
        }
        let path = self.document_dir.join(vpath);
        // 安全边界（spec §9）：canonicalize 之后再比较前缀。目录内的符号链接
        // 可以指向目录外，未解析的路径做 starts_with 对此不设防。
        let (Ok(root), Ok(real)) = (self.document_dir.canonicalize(), path.canonicalize()) else {
            return Err(FileError::NotFound(path));
        };
        if !real.starts_with(&root) {
            return Err(FileError::NotFound(path));
        }
        match std::fs::read(&real) {
            Ok(bytes) => Ok(Bytes::new(bytes)),
            Err(_) => Err(FileError::NotFound(real)),
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.font_store.font(index)
    }
    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use typst::syntax::{RootedPath, VirtualPath, VirtualRoot};
    use typst::World;

    #[test]
    fn world_file_rejects_parent_escape() {
        let world = EzdocWorld::new_for_test("hello", vec![], PathBuf::from("/documents/proj"));
        // `..` 上跳在 VirtualPath 构造层就被拒（typst 正规化：空根 pop 失败 →
        // PathError::Escapes），file() 里的 `..` 检查是纵深防御。断言构造失败，
        // 并验证目录内不存在的路径也返回 NotFound。
        assert!(VirtualPath::new("../secret.png").is_err());
        let id = RootedPath::new(
            VirtualRoot::Project,
            VirtualPath::new("secret.png").unwrap(),
        )
        .intern();
        assert!(world.file(id).is_err());
    }

    #[test]
    fn world_file_allows_subdir() {
        let dir = std::env::temp_dir().join(format!("ezdoc-world-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub/a.png"), b"PNG").unwrap();
        let world = EzdocWorld::new_for_test("x", vec![], dir.clone());
        let id =
            RootedPath::new(VirtualRoot::Project, VirtualPath::new("sub/a.png").unwrap()).intern();
        assert!(world.file(id).is_ok());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn world_file_rejects_symlink_escape() {
        // 目录内的符号链接指向目录外：canonicalize 后前缀比较必须拒绝，
        // 否则「安全边界」名不副实。
        let base = std::env::temp_dir().join(format!("ezdoc-world-symlink-{}", std::process::id()));
        let outside = base.join("outside");
        let docs = base.join("docs");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(outside.join("secret.txt"), b"secret").unwrap();
        std::os::unix::fs::symlink(outside.join("secret.txt"), docs.join("link.txt")).unwrap();
        let world = EzdocWorld::new_for_test("x", vec![], docs.clone());
        let id =
            RootedPath::new(VirtualRoot::Project, VirtualPath::new("link.txt").unwrap()).intern();
        assert!(
            world.file(id).is_err(),
            "symlink escaping the document dir must be rejected"
        );
        std::fs::remove_dir_all(base).unwrap();
    }
}
