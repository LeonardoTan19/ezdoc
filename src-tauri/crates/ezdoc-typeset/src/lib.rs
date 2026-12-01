//! 排版引擎：Markdown + RuleConfig → Typst 源码 → 编译产物 → 导出。
//!
//! 本 crate 保持纯 Rust，不依赖 Tauri。这个文件就是全部公共表面，按抽象层次
//! 分三块：
//! - 能力层：`Engine` 门面（`compile` 产出不透明 `CompiledDocument`、
//!   `lookup_fonts`）；
//! - 导出层：`export::pdf` / `export::svg` 的无状态纯函数，吃
//!   `CompiledDocument` 吐字节/字符串，不做 I/O；
//! - 会话层：`PreviewSession` 持 `Arc<Engine>`，包逐页缓存 + revision。
//!
//! compiler / fonts / markdown / preamble 都是内部实现包，越层引用会直接
//! 编译失败（crate 边界强制分层）。规则定义与校验在上游 `ezdoc-rules`。
//! I/O 策略（落盘、协议响应、流式返回）归适配层：
//! Tauri command 在 `src-tauri/src/commands.rs`，自定义协议在
//! `src-tauri/src/protocol.rs`；CLI / server 自行组合 `Engine` + `export`。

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
// 规则层类型与校验从 ezdoc-rules 透传，适配层可以只依赖本 crate。
pub use ezdoc_rules::{
    builtin_rule, builtin_rules, parse_rule_yaml, rule_schema, rule_to_yaml, validate_rule,
    BuiltinRule, IssueLevel, RuleConfig, RuleYamlError, SchemaFieldDescriptor, SchemaFieldType,
    ValidationErrorCode, ValidationIssue, ValidationResult,
};
pub use fonts::{FontLookup, FontStackCheck};
pub use markdown::EmitError;
pub use preamble::PreambleError;
pub use preview::{PageManifest, PreviewSession};

use std::path::PathBuf;
use std::sync::Arc;

use compiler::Compiler;
use fonts::FontManager;

/// 排版引擎门面：字体管理 + 常驻编译器。内部全是 `&self` 并发模型
/// （`Arc<FontStore>` + per-request world），可以放进 `Arc` 被并发调用。
/// 预览会话状态不在这里：见 `PreviewSession`。
pub struct Engine {
    fonts: Arc<FontManager>,
    compiler: Compiler,
}

impl Engine {
    /// 桌面应用与 CLI 共用的构造：字体扫描在后台线程跑、结果落磁盘缓存
    /// （`fonts::default_font_cache_path`），构造立即返回，缓存命中时毫秒级可用。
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

    /// Markdown + RuleConfig → 编译产物；`export` 层各函数消费它。
    /// 预览与导出共用这一个入口，同一产物可以做多格式导出。
    pub fn compile(
        &self,
        markdown: &str,
        config: &RuleConfig,
    ) -> Result<CompiledDocument, EngineError> {
        // 语义校验与编译绑在一起：调用方（预览 / 导出 / CLI）无法绕过。
        // 校验只有 ezdoc-rules 一份实现，前端不再重复。
        let validation = validate_rule(config);
        if !validation.valid {
            return Err(EngineError::InvalidRule(validation));
        }
        let source = self.compiler.build_source(markdown, config)?;
        self.compiler.compile(&source)
    }

    /// 查询规则声明的字体名在本机是否可用。
    pub fn lookup_fonts(&self, names: &[String]) -> Result<Vec<FontLookup>, EngineError> {
        self.fonts.lookup(names)
    }

    /// 规则里每个影响排版的字体栈在本机能否命中（拆分规则与排版一致）。
    pub fn check_rule_fonts(&self, rule: &RuleConfig) -> Result<Vec<FontStackCheck>, EngineError> {
        self.fonts.check_rule(rule)
    }

    /// 阻塞到字体库就绪。`new` 立即返回、扫描在后台；调用方想在等待期间给出
    /// 提示（首次全量扫描要十几秒）时，先显式等这一步。
    pub fn wait_for_fonts(&self) -> Result<(), EngineError> {
        self.fonts.get().map(|_| ())
    }

    /// 共享字体库、换一个文档根目录的引擎。相对路径资源（图片等）按根目录
    /// 解析且不能越出它；批量处理不同目录下的文档时用，不重扫字体。
    pub fn with_document_dir(&self, document_dir: PathBuf) -> Engine {
        Engine {
            compiler: Compiler::new(self.fonts.clone(), document_dir),
            fonts: self.fonts.clone(),
        }
    }

    /// 不带磁盘字体缓存、不扫额外目录的构造：仅测试用。
    #[cfg(test)]
    pub(crate) fn new_for_test(document_dir: PathBuf) -> Self {
        let fonts = Arc::new(FontManager::new(&[], None));
        Self {
            compiler: Compiler::new(fonts.clone(), document_dir),
            fonts,
        }
    }
}
