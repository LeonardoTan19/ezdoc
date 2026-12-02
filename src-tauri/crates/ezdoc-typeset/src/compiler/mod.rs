//! Builds Typst source and compiles it into a [`CompiledDocument`].
//! Compilation takes `&self`, so it runs concurrently across hosts.

pub mod world;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use typst::diag::{SourceDiagnostic, Warned};
use typst::syntax::DiagSpanKind;
use typst_layout::PagedDocument;

use super::error::{Diagnostic, EngineError};
use super::fonts::FontManager;
use super::preamble::{PreambleError, generate_preamble};
use ezdoc_rules::RuleConfig;
use world::EzdocWorld;

/// A compiled document with its warnings, opaque so typst types stay private.
pub struct CompiledDocument {
    pub(crate) doc: PagedDocument,
    warnings: Vec<SourceDiagnostic>,
}

impl CompiledDocument {
    /// Compile-time warnings such as font fallback, converted to the transport form.
    pub fn warnings(&self) -> Vec<Diagnostic> {
        diagnostics_from(&self.warnings, "warning")
    }

    /// Number of laid-out pages.
    pub fn page_count(&self) -> usize {
        self.doc.pages().len()
    }

    /// Laid-out pages for the export layer; typst types stay private to this crate.
    pub(crate) fn pages(&self) -> &[typst_layout::Page] {
        self.doc.pages()
    }
}

/// Converts typst diagnostics to the transport form, shared by warnings and errors.
pub(crate) fn diagnostics_from(diags: &[SourceDiagnostic], severity: &str) -> Vec<Diagnostic> {
    diags
        .iter()
        .map(|d| {
            // A Range span yields byte offsets; other span kinds carry no position here.
            let (start, end) = match d.span.get() {
                DiagSpanKind::Range { range, .. } => (Some(range.start), Some(range.end)),
                _ => (None, None),
            };
            Diagnostic {
                severity: severity.to_owned(),
                message: d.message.to_string(),
                start,
                end,
            }
        })
        .collect()
}

pub struct Compiler {
    fonts: Arc<FontManager>,
    document_dir: PathBuf,
    /// Caches the preamble by configuration fingerprint, ignoring any caller-supplied epoch.
    preamble_cache: Mutex<Option<(String, String)>>,
}

impl Compiler {
    pub fn new(fonts: Arc<FontManager>, document_dir: PathBuf) -> Self {
        Self {
            fonts,
            document_dir,
            preamble_cache: Mutex::new(None),
        }
    }

    /// Returns the preamble for a configuration, cached by its fingerprint.
    pub fn preamble_for(&self, config: &RuleConfig) -> Result<String, PreambleError> {
        // Without a fingerprint, skip the cache: colliding keys would return the wrong preamble.
        let Some(fingerprint) = config_fingerprint(config) else {
            return generate_preamble(config);
        };
        {
            let cache = self.preamble_cache.lock().expect("preamble cache poisoned");
            if let Some((cached_fingerprint, cached)) = &*cache {
                if *cached_fingerprint == fingerprint {
                    return Ok(cached.clone());
                }
            }
        }
        let preamble = generate_preamble(config)?;
        let mut cache = self.preamble_cache.lock().expect("preamble cache poisoned");
        *cache = Some((fingerprint, preamble.clone()));
        Ok(preamble)
    }

    /// Builds the full Typst source, preamble and body, shared by preview and export.
    pub fn build_source(&self, markdown: &str, config: &RuleConfig) -> Result<String, EngineError> {
        let preamble = self.preamble_for(config)?;
        let body = super::markdown::emit::emit(markdown, &config.parser)?;
        Ok(format!("{preamble}\n{body}"))
    }

    /// Builds a compiler that scans fonts on every use, for tests only.
    #[cfg(test)]
    pub fn new_for_test(font_dirs: Vec<PathBuf>, document_dir: PathBuf) -> Self {
        Self::new(Arc::new(FontManager::new(&font_dirs, None)), document_dir)
    }

    /// Compiles full source into a [`CompiledDocument`] consumed by the export layer.
    pub fn compile(&self, source: &str) -> Result<CompiledDocument, EngineError> {
        let store = self.fonts.get()?;
        let mut world = EzdocWorld::new("", store, self.document_dir.clone());
        world.set_source(source);
        let Warned { output, warnings } = typst::compile::<PagedDocument>(&world);
        let doc: PagedDocument =
            output.map_err(|errors| EngineError::Compile(diagnostics_from(&errors, "error")))?;
        Ok(CompiledDocument {
            doc,
            warnings: warnings.to_vec(),
        })
    }
}

/// Fingerprints a configuration by its full JSON string, or `None` if it cannot serialize.
fn config_fingerprint(config: &RuleConfig) -> Option<String> {
    serde_json::to_string(config).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ezdoc_rules::rule::RuleConfig;

    fn gb_rule() -> RuleConfig {
        serde_yaml::from_str(include_str!(
            "../../../../../src/engine/schema/test/rule-config-full.yaml"
        ))
        .expect("fixture must parse")
    }

    #[test]
    fn compile_succeeds_for_every_heading_level() {
        // `show heading` is lazy, so every level must appear in the body for its rule to run.
        let config = gb_rule();
        let compiler = Compiler::new_for_test(vec![], PathBuf::from("/tmp"));
        let body = "# 一级\n\n## 二级\n\n### 三级\n\n#### 四级\n\n正文\n";
        let source = compiler.build_source(body, &config).unwrap();
        let doc = compiler
            .compile(&source)
            .unwrap_or_else(|e| panic!("headings must compile: {e:?}"));
        assert!(!doc.doc.pages().is_empty());
    }

    #[test]
    fn preamble_for_is_keyed_by_config_fingerprint() {
        let config = gb_rule();
        let compiler = Compiler::new_for_test(vec![], PathBuf::from("/tmp"));
        let first = compiler.preamble_for(&config).unwrap();
        assert_eq!(compiler.preamble_for(&config).unwrap(), first);
        // A config change must regenerate even without an external epoch.
        let mut different = config.clone();
        different.content.body.style.size = ezdoc_rules::rule::CssLength("18pt".into());
        let second = compiler.preamble_for(&different).unwrap();
        assert_ne!(first, second, "config change must regenerate preamble");
        assert!(second.contains("size: 18pt"), "{second}");
        assert_eq!(compiler.preamble_for(&different).unwrap(), second);
    }

    #[test]
    fn compile_failure_carries_structured_diagnostics() {
        // Failures keep structured diagnostics so the frontend can highlight the span.
        let compiler = Compiler::new_for_test(vec![], PathBuf::from("/tmp"));
        let Err(err) = compiler.compile("#nonexistent-function()") else {
            panic!("undefined function must fail");
        };
        match err {
            EngineError::Compile(diags) => {
                assert!(!diags.is_empty(), "diagnostics must not be empty");
                assert_eq!(diags[0].severity, "error");
                assert!(!diags[0].message.is_empty());
            }
            other => panic!("expected Compile variant, got {other:?}"),
        }
    }
}
