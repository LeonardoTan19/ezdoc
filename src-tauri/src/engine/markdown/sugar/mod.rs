//! 语法糖注册表：块糖 / 行内糖各自实现 handler trait，handler 同时携带
//! 「事件改写」与「所需的序言 `#let` 定义」——「发射」与「定义」同源，
//! 含容器的文档编译失败在结构上不再可能发生（docs §7）。

pub mod local_style;

use std::sync::OnceLock;

use super::events::EzdocEvent;
use crate::engine::rule::ParserConfig;

/// 改写层错误。`rewrite` 与糖的 `parse_descriptor` 共用。
///
/// 目前只有 unsafe 路径段这一种硬失败（安全语义不静默跳过，同 prescan 的
/// `InvalidDescriptor`）。其余形态按设计回退为普通文本，不报错。
#[derive(Debug)]
pub enum RewriteError {
    /// descriptor 含 unsafe 路径段（`..` / `__proto__` 等），安全上必须拒绝。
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

/// 块糖：`:::` 开行的 descriptor → 容器开事件。不归本糖管返回 `Ok(None)`。
pub trait BlockSugar: Send + Sync {
    /// descriptor（`:::` 后原文）→ 容器开事件。descriptor 非空且归本糖管时
    /// 返回 `Some(ContainerStart { rules })`；不归本糖管返回 `Ok(None)`。
    fn parse_descriptor(
        &self,
        desc: &str,
        parser: &ParserConfig,
    ) -> Result<Option<EzdocEvent>, RewriteError>;
    /// 本糖需要的序言定义（进 `PreambleStage::Definitions`）。
    fn preamble_definitions(&self) -> Option<String>;
}

/// 行内糖：在合并后的纯文本上匹配，命中片段替换为糖事件。
pub trait InlineSugar: Send + Sync {
    /// 在合并后的纯文本上匹配；返回替换片段（未命中返回 `None`）。
    #[allow(dead_code)] // 阶段 4 首批行内糖用，见 markdown-pipeline-v2.md 阶段 4
    fn rewrite_text(&self, text: &str) -> Option<Vec<EzdocEvent>>;
    fn preamble_definitions(&self) -> Option<String>;
}

/// 注册表：v1 只有 local_style 一个块糖，行内糖为空（阶段 4 首批）。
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
    /// 进程级单例（默认注册表）。序言生成与 rewrite 各自取用同一个 registry，
    /// 保证「序言定义」与「事件改写」始终同源。
    pub fn builtin() -> &'static Self {
        static REGISTRY: OnceLock<SugarRegistry> = OnceLock::new();
        REGISTRY.get_or_init(SugarRegistry::default)
    }

    pub fn register_block(&mut self, sugar: impl BlockSugar + 'static) {
        self.blocks.push(Box::new(sugar));
    }

    #[allow(dead_code)] // 阶段 4 首批行内糖注册用
    pub fn register_inline(&mut self, sugar: impl InlineSugar + 'static) {
        self.inlines.push(Box::new(sugar));
    }

    pub fn blocks(&self) -> impl Iterator<Item = &dyn BlockSugar> {
        self.blocks.iter().map(|b| b.as_ref())
    }

    #[allow(dead_code)] // 阶段 4 首批行内糖匹配用
    pub fn inlines(&self) -> impl Iterator<Item = &dyn InlineSugar> {
        self.inlines.iter().map(|i| i.as_ref())
    }

    /// 全部注册糖的 `#let` 定义拼接。恒发全部定义、不按文档实际使用裁剪：
    /// `Compiler` 的序言缓存按 RuleConfig 指纹全量缓存（compiler/mod.rs:63），
    /// 按使用裁剪会让序言依赖正文、击穿缓存键；几个 `#let` 的常数开销可忽略。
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
