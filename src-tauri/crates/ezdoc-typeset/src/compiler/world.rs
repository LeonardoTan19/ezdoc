//! `typst::World` implementation restricted to the document directory, with shared fonts.
//! One instance is created per compile.

use std::path::PathBuf;
use std::sync::Arc;
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt};

#[cfg(test)]
use crate::fonts;
use typst_kit::fonts::FontStore;

pub struct EzdocWorld {
    pub library: LazyHash<Library>,
    pub book: LazyHash<FontBook>,
    font_store: Arc<FontStore>, // Lazy typst-kit store shared across compiles.
    pub source: Source,         // Main source lives in memory, not on disk.
    pub document_dir: PathBuf,
}

impl EzdocWorld {
    pub fn new(markdown: &str, font_store: Arc<FontStore>, document_dir: PathBuf) -> Self {
        let vpath = VirtualPath::new("main.typ").expect("valid virtual path");
        let id = RootedPath::new(VirtualRoot::Project, vpath).intern();
        let book = font_store.book().clone(); // Already a LazyHash<FontBook>, so cloning is cheap.
        Self {
            library: LazyHash::new(Library::default()),
            book,
            font_store,
            source: Source::new(id, markdown.to_owned()),
            document_dir,
        }
    }

    /// Replaces the whole source before compiling, relying on typst's incremental reparse.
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
        // Defence in depth: reject absolute paths and `..` even though `VirtualPath` also does.
        if vpath.starts_with('/') || vpath.split('/').any(|seg| seg == "..") {
            return Err(FileError::NotFound(PathBuf::from(vpath)));
        }
        let path = self.document_dir.join(vpath);
        // Canonicalize before the prefix check, so symlinks inside the directory cannot escape.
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
    use typst::World;
    use typst::syntax::{RootedPath, VirtualPath, VirtualRoot};

    #[test]
    fn world_file_rejects_parent_escape() {
        let world = EzdocWorld::new_for_test("hello", vec![], PathBuf::from("/documents/proj"));
        // `..` is rejected by `VirtualPath`; the `file()` check is defence in depth.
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
        // A symlink pointing outside the directory must be rejected after canonicalization.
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
