//! Typesetting engine: Markdown + `RuleConfig` → Typst source → compiled document → export.

mod compiler;
mod error;
pub mod export;
mod fonts;
#[cfg(test)]
mod geometry_test;
mod markdown;
mod preamble;
mod preview;

pub use compiler::CompiledDocument;
pub use error::{Diagnostic, EngineError};
// Re-export rule types and validation so adapters can depend on this crate alone.
pub use ezdoc_rules::{
    BuiltinRule, IssueLevel, RuleConfig, RuleYamlError, SchemaFieldDescriptor, SchemaFieldType,
    ValidationErrorCode, ValidationIssue, ValidationResult, builtin_rule, builtin_rules,
    parse_rule_yaml, rule_schema, rule_to_yaml, validate_rule,
};
pub use fonts::{FontLookup, FontStackCheck};
pub use markdown::EmitError;
pub use preamble::PreambleError;
pub use preview::{PageManifest, PreviewSession};

use std::path::PathBuf;
use std::sync::Arc;

use compiler::Compiler;
use fonts::FontManager;

/// [`Engine`] facade owning font management and a resident compiler, concurrent behind `Arc`.
pub struct Engine {
    fonts: Arc<FontManager>,
    compiler: Compiler,
}

impl Engine {
    /// Desktop and CLI constructor; returns at once with background font scanning and caching.
    pub fn new(font_dirs: &[PathBuf], document_dir: PathBuf) -> Self {
        let fonts = Arc::new(FontManager::new(
            font_dirs,
            fonts::default_font_cache_path(),
        ));
        Self {
            compiler: Compiler::new(fonts.clone(), document_dir),
            fonts,
        }
    }

    /// Compiles Markdown and a rule config into an opaque [`CompiledDocument`] for export.
    pub fn compile(
        &self,
        markdown: &str,
        config: &RuleConfig,
    ) -> Result<CompiledDocument, EngineError> {
        // Semantic validation is bound to compilation so preview, export and CLI cannot bypass it.
        let validation = validate_rule(config);
        if !validation.valid {
            return Err(EngineError::InvalidRule(validation));
        }
        let source = self.compiler.build_source(markdown, config)?;
        self.compiler.compile(&source)
    }

    /// Reports whether each font name declared by a rule is available locally.
    pub fn lookup_fonts(&self, names: &[String]) -> Result<Vec<FontLookup>, EngineError> {
        self.fonts.lookup(names)
    }

    /// Checks every typesetting font stack in a rule, splitting stacks as typesetting does.
    pub fn check_rule_fonts(&self, rule: &RuleConfig) -> Result<Vec<FontStackCheck>, EngineError> {
        self.fonts.check_rule(rule)
    }

    /// Blocks until fonts are ready, so callers can await it to show progress during first scan.
    pub fn wait_for_fonts(&self) -> Result<(), EngineError> {
        self.fonts.get().map(|_| ())
    }

    /// Shares the font store but resolves relative resources against a different document root.
    pub fn with_document_dir(&self, document_dir: PathBuf) -> Engine {
        Engine {
            compiler: Compiler::new(self.fonts.clone(), document_dir),
            fonts: self.fonts.clone(),
        }
    }

    /// Test-only constructor with no disk cache and no extra font directories.
    #[cfg(test)]
    pub(crate) fn new_for_test(document_dir: PathBuf) -> Self {
        let fonts = Arc::new(FontManager::new(&[], None));
        Self {
            compiler: Compiler::new(fonts.clone(), document_dir),
            fonts,
        }
    }
}
