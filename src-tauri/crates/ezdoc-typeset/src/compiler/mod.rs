//! Compiler：Markdown + RuleConfig → Typst 源码 → `CompiledDocument`。
//! 编译是 `&self`，可被 Tauri command / CLI / server 并发调用。
//!
//! 字体生命周期归 `fonts::FontManager`，这里只在编译时取用共享
//! `Arc<FontStore>`；导出（PDF / SVG）不在本层：`export` 的纯函数消费
//! 本层产出的 `CompiledDocument`；预览会话状态（缓存 / revision）见
//! `preview`。

pub mod world;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use typst::diag::{SourceDiagnostic, Warned};
use typst::syntax::DiagSpanKind;
use typst_layout::PagedDocument;

use super::error::{Diagnostic, EngineError};
use super::fonts::FontManager;
use super::preamble::{generate_preamble, PreambleError};
use ezdoc_rules::RuleConfig;
use world::EzdocWorld;

/// 编译产物：排版完成的文档 + 编译警告。对外不透明（typst 类型不进公共
/// 表面），`export` / `preview` 在 crate 内部消费。
pub struct CompiledDocument {
    pub(crate) doc: PagedDocument,
    warnings: Vec<SourceDiagnostic>,
}

impl CompiledDocument {
    /// 编译期警告（如字体回退），已转成传输形态。预览层放进 manifest，CLI 打到 stderr。
    pub fn warnings(&self) -> Vec<Diagnostic> {
        diagnostics_from(&self.warnings, "warning")
    }

    /// 排版后的页数。
    pub fn page_count(&self) -> usize {
        self.doc.pages().len()
    }
}

/// typst `SourceDiagnostic` → 传输形态。warning 与编译失败的 error 共用这
/// 一个转换，span 定位规则只此一处。
pub(crate) fn diagnostics_from(diags: &[SourceDiagnostic], severity: &str) -> Vec<Diagnostic> {
    diags
        .iter()
        .map(|d| {
            // DiagSpan 不暴露 number()；Range 形态给字节区间，其余置 None。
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
    /// 规则 → 序言缓存（键 = 配置指纹）：指纹相同就跳过生成，后端自行判断
    /// 配置是否变化，不信任调用方递增的 epoch。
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

    /// 规则 → 序言，按配置指纹缓存（`serde_json::to_string(config)` 计算），
    /// 避免前端漏传/错传 epoch。
    pub fn preamble_for(&self, config: &RuleConfig) -> Result<String, PreambleError> {
        // 指纹算不出来（序列化失败）就不走缓存：两份坏配置若都退化成同一个
        // 键会互相错命中，静默返回错误的序言，比每次重新生成更糟。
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

    /// Markdown + 规则配置 → 完整 Typst 源码（序言 + 正文）；预览与导出共用。
    pub fn build_source(&self, markdown: &str, config: &RuleConfig) -> Result<String, EngineError> {
        let preamble = self.preamble_for(config)?;
        let body = super::markdown::emit::emit(markdown, &config.parser)?;
        Ok(format!("{preamble}\n{body}"))
    }

    /// 不带磁盘字体缓存的构造：每次全量扫描，仅测试用。
    #[cfg(test)]
    pub fn new_for_test(font_dirs: Vec<PathBuf>, document_dir: PathBuf) -> Self {
        Self::new(Arc::new(FontManager::new(&font_dirs, None)), document_dir)
    }

    /// 编译整份源码（序言 + 正文）→ `CompiledDocument`。所有导出形式共用
    /// 这一个入口，产物交给 `export` 层。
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

/// 规则配置缓存指纹：完整 JSON 串（字段有序），同一配置序列化结果稳定。
/// 序列化失败返回 None，调用方跳过缓存。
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
        // 回归：`show heading` 是惰性求值，正文不含标题时坏规则不触发，
        // 因此每一级标题都必须真的编译一次。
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
        // 相同配置：直接命中缓存，不重复生成。
        assert_eq!(compiler.preamble_for(&config).unwrap(), first);
        // 配置变化：即使没有外部 epoch，也必须重新生成。
        let mut different = config.clone();
        different.content.body.style.size = ezdoc_rules::rule::CssLength("18pt".into());
        let second = compiler.preamble_for(&different).unwrap();
        assert_ne!(first, second, "config change must regenerate preamble");
        assert!(second.contains("size: 18pt"), "{second}");
        // 新配置再次命中自己的缓存。
        assert_eq!(compiler.preamble_for(&different).unwrap(), second);
    }

    #[test]
    fn compile_failure_carries_structured_diagnostics() {
        // 编译失败不能拍成 debug 字符串：前端要拿到 message + span 做定位。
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
