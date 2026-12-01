//! Sugar registry where each handler owns its event rewrite and preamble definitions.
//! Emitting and defining from one source keeps documents with containers from failing to compile.

pub mod local_style;

use std::sync::OnceLock;

use super::events::EzdocEvent;
use ezdoc_rules::rule::ParserConfig;

/// Error shared by `rewrite` and sugar `parse_descriptor`.
/// Only unsafe path segments are fatal; other malformed input falls back to plain text.
#[derive(Debug)]
pub enum RewriteError {
    /// The descriptor contains an unsafe path segment like `..` or `__proto__` and is rejected.
    InvalidDescriptor(String),
}

impl std::fmt::Display for RewriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RewriteError::InvalidDescriptor(desc) => {
                write!(f, "invalid local-style descriptor: {desc:?}")
            }
        }
    }
}

/// A block sugar turning a `:::` descriptor into a container start, or `Ok(None)`.
pub trait BlockSugar: Send + Sync {
    /// Parses a descriptor into a container start, or `Ok(None)` when it does not apply.
    fn parse_descriptor(
        &self,
        desc: &str,
        parser: &ParserConfig,
    ) -> Result<Option<EzdocEvent>, RewriteError>;
    /// The preamble `#let` definitions this sugar needs.
    fn preamble_definitions(&self) -> Option<String>;
}

/// An inline sugar that matches merged plain text and replaces matches with sugar events.
pub trait InlineSugar: Send + Sync {
    /// Matches merged plain text, returning replacement events or `None`.
    #[allow(dead_code)] // Used by registered inline sugar.
    fn rewrite_text(&self, text: &str) -> Option<Vec<EzdocEvent>>;
    fn preamble_definitions(&self) -> Option<String>;
}

/// The registry, currently holding only the local-style block sugar and no inline sugar.
pub struct SugarRegistry {
    blocks: Vec<Box<dyn BlockSugar>>,
    inlines: Vec<Box<dyn InlineSugar>>,
}

impl Default for SugarRegistry {
    fn default() -> Self {
        let mut registry = Self {
            blocks: Vec::new(),
            inlines: Vec::new(),
        };
        registry.register_block(local_style::LocalStyleSugar);
        registry
    }
}

impl SugarRegistry {
    /// Process-wide default registry, so preamble generation and rewriting use the same handlers.
    pub fn builtin() -> &'static Self {
        static REGISTRY: OnceLock<SugarRegistry> = OnceLock::new();
        REGISTRY.get_or_init(SugarRegistry::default)
    }

    pub fn register_block(&mut self, sugar: impl BlockSugar + 'static) {
        self.blocks.push(Box::new(sugar));
    }

    #[allow(dead_code)] // Used to register inline sugar.
    pub fn register_inline(&mut self, sugar: impl InlineSugar + 'static) {
        self.inlines.push(Box::new(sugar));
    }

    pub fn blocks(&self) -> impl Iterator<Item = &dyn BlockSugar> {
        self.blocks.iter().map(|b| b.as_ref())
    }

    #[allow(dead_code)] // Used to match inline sugar.
    pub fn inlines(&self) -> impl Iterator<Item = &dyn InlineSugar> {
        self.inlines.iter().map(|i| i.as_ref())
    }

    /// Joins registered `#let` definitions; emitting all keeps the preamble cache config-only.
    pub fn preamble_definitions(&self) -> String {
        let mut out = String::new();
        for block in &self.blocks {
            if let Some(def) = block.preamble_definitions() {
                out.push_str(&def);
            }
        }
        for inline in &self.inlines {
            if let Some(def) = inline.preamble_definitions() {
                out.push_str(&def);
            }
        }
        out
    }
}
