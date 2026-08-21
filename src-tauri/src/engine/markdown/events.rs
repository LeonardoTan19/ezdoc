//! 自有事件 IR（`EzdocEvent`）：emitter 只认识这个枚举，pulldown-cmark 的
//! `Event` 不越过 rewrite 层。扁平 Start/End 配对，糖事件由 rewrite 产出。
//!
//! 设计约束：变体集合 = 现 `emit_node` 消费的节点集合 + 糖事件。规则见
//! docs/architecture/markdown-pipeline-v2.md §5。

/// 行内糖元数据种类（阶段 4 首批 `==title==` / `==author==`；枚举先定义，
/// Metadata 事件当前只在阶段 4 的 InlineSugar 产出）。
#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)] // 阶段 4 启用，见 markdown-pipeline-v2.md 阶段 4
pub enum MetadataKind {
    Title,
    Author,
    /// 未知 kind（后缀兜底，非标题/作者）原样携带。
    Other(String),
}

/// 糖事件之外的配对标签。`Start(tag)` / `End(tag)` 一一配对；`End` 只用
/// tag 的身份做弹栈，字段（url/columns）在 `Start` 侧携带。
#[derive(Debug, Clone, PartialEq)]
pub enum EzdocTag {
    Paragraph,
    Heading(u8),
    Strong,
    Emphasis,
    Link {
        url: String,
    },
    Image {
        url: String,
    },
    List {
        ordered: bool,
    },
    Item,
    BlockQuote,
    CodeBlock {
        lang: Option<String>,
    },
    /// 列数由 rewrite 层在 `Start(Table)` 时数第一个 `TableRow` 的单元格填入。
    Table {
        columns: usize,
    },
    TableRow,
    TableCell,
}

/// 事件流。Text/Code/SoftBreak/HardBreak/Rule 是叶事件，其余成对。
#[derive(Debug, Clone, PartialEq)]
pub enum EzdocEvent {
    Start(EzdocTag),
    End(EzdocTag),
    /// 已合并的文本；escape/soften 在 emitter 内做，这里保留原文。
    Text(String),
    /// 行内代码。
    Code(String),
    SoftBreak,
    HardBreak,
    /// 分隔线。
    Rule,
    /// `:::descriptor` 容器开事件。rules 为空时仍发容器事件，emitter 侧只
    /// 透传 children（同 v0.1「空 rules 只发 children」）。
    ContainerStart {
        rules: Vec<(String, String)>,
    },
    ContainerEnd,
    /// 行内糖事件（阶段 4 首批 `==title==` 等，rewrite 产出，emitter 消费）。
    #[allow(dead_code)] // 阶段 4 启用
    Metadata {
        kind: MetadataKind,
        value: String,
    },
    /// 防御性兜底：未识别的 pulldown 事件（未启用扩展不会出现）。emitter 发
    /// `#ezdoc-unknown("…")`，同现 emit.rs 的 `variant_name` 语义。
    Unknown(String),
}
