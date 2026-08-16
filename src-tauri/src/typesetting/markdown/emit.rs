//! comrak AST → Typst 源码（spec §8 第 3 层 + §9 转义）。

use comrak::nodes::{AstNode, NodeValue};
use comrak::{parse_document, Arena, Options};

use super::prescan::{prescan, Segment};
use crate::typesetting::rule::ParserConfig;

#[derive(Debug)]
pub enum EmitError {
    Comrak(String),
    UnsupportedNode(String),
}

/// 文本节点转义。Typst 里这些字符有结构意义，正文里出现必须反斜杠转义（spec §9）。
pub fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '#' | '\\' | '[' | ']' | '$' | '*' | '_' | '@' | '`' | '<' | '>' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

/// 引号串转义（用于链接 URL / 代码语言 / 容器 rule value 里的双引号字符串字面量）。
fn escape_raw(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn emit(markdown: &str, parser: &ParserConfig) -> Result<String, EmitError> {
    let segments = prescan(markdown, parser)
        .map_err(|e| EmitError::Comrak(format!("prescan: {e:?}")))?;
    let mut out = String::new();
    emit_segments(&mut out, &segments, parser)?;
    Ok(out)
}

fn emit_segments(
    out: &mut String,
    segments: &[Segment],
    parser: &ParserConfig,
) -> Result<(), EmitError> {
    for seg in segments {
        match seg {
            Segment::Text(t) => emit_markdown(out, t, parser)?,
            // P4：Container 的 rules 是多条 `path: value`。逆序嵌套生成 ezdoc-local——
            // 单规则退化为 `#ezdoc-local(p, v)[children]`（spec §8.1 形态）；多规则
            // 外层规则包内层（`#ezdoc-local(p1, v1)[#ezdoc-local(p2, v2)[children]]`）。
            // rules 为空（v0.1 无 value 的 descriptor 静默跳过）→ 只发 children。
            Segment::Container {
                rules, children, ..
            } => {
                let mut inner = String::new();
                emit_segments(&mut inner, children, parser)?;
                for (path, value) in rules.iter().rev() {
                    inner = format!(
                        "#ezdoc-local(\"{}\", \"{}\")[{inner}]",
                        escape_raw(path),
                        escape_raw(value)
                    );
                }
                out.push_str(&inner);
            }
        }
    }
    Ok(())
}

/// 发射上下文：softbreak 依 `enter_style` 决定是空格还是换行（§8.1）。
struct EmitCtx<'a> {
    parser: &'a ParserConfig,
}

fn emit_markdown(out: &mut String, markdown: &str, parser: &ParserConfig) -> Result<(), EmitError> {
    let mut options = Options::default();
    options.parse.smart = true; // findings §6.3：引号弯化，序言 show regex 依赖
    options.extension.table = true;
    options.extension.autolink = true;
    let arena = Arena::new();
    let root = parse_document(&arena, markdown, &options);
    let ctx = EmitCtx { parser };
    emit_node(out, root, &ctx)?;
    Ok(())
}

fn emit_node<'a>(out: &mut String, node: &'a AstNode<'a>, ctx: &EmitCtx) -> Result<(), EmitError> {
    let value = &node.data.borrow().value;
    match value {
        // 根节点：直接展开块级子节点（不属于 §8.1 内容词汇表，是结构节点）。
        NodeValue::Document => {
            for child in node.children() {
                emit_node(out, child, ctx)?;
            }
        }
        NodeValue::Paragraph => {
            for child in node.children() {
                emit_node(out, child, ctx)?;
            }
            out.push_str("\n\n");
        }
        NodeValue::Heading(h) => {
            // Typst 标题语法 `= 标题`（不是 `# 标题`）。
            out.push_str(&"=".repeat(h.level as usize));
            out.push(' ');
            for child in node.children() {
                emit_node(out, child, ctx)?;
            }
            out.push('\n');
        }
        NodeValue::Text(t) => out.push_str(&escape_text(t)),
        NodeValue::Strong => {
            out.push_str("#strong[");
            for child in node.children() {
                emit_node(out, child, ctx)?;
            }
            out.push(']');
        }
        NodeValue::Emph => {
            out.push_str("#emph[");
            for child in node.children() {
                emit_node(out, child, ctx)?;
            }
            out.push(']');
        }
        NodeValue::Link(l) => {
            out.push_str(&format!("#link(\"{}\")[", escape_raw(&l.url)));
            for child in node.children() {
                emit_node(out, child, ctx)?;
            }
            out.push(']');
        }
        NodeValue::Code(c) => out.push_str(&format!("#raw(\"{}\")", escape_raw(&c.literal))),
        NodeValue::LineBreak => out.push_str("\\\n"),
        NodeValue::SoftBreak => {
            // §8.1：softbreak 依 enterStyle 决定。paragraph 模式空格，其余换行。
            if ctx.parser.enter_style == "paragraph" {
                out.push(' ');
            } else {
                out.push('\n');
            }
        }
        NodeValue::HtmlBlock(_) | NodeValue::HtmlInline(_) => {}
        NodeValue::List(l) => {
            let open = if l.list_type == comrak::nodes::ListType::Ordered {
                "#enum["
            } else {
                "#list["
            };
            out.push_str(open);
            for child in node.children() {
                emit_node(out, child, ctx)?;
            }
            out.push_str("]\n");
        }
        NodeValue::Item(_) => {
            // 有序/无序项：子节点递归发射（Paragraph 里的行内会展开）。
            for child in node.children() {
                emit_node(out, child, ctx)?;
            }
            out.push('\n');
        }
        NodeValue::BlockQuote => {
            out.push_str("#quote(block: true)[");
            for child in node.children() {
                emit_node(out, child, ctx)?;
            }
            out.push_str("]\n");
        }
        NodeValue::ThematicBreak => out.push_str("#line(length: 100%)\n"),
        NodeValue::CodeBlock(c) => {
            let lang = c.info.trim();
            if lang.is_empty() {
                out.push_str("#raw(block: true)[");
            } else {
                out.push_str(&format!("#raw(block: true, lang: \"{}\")[", escape_raw(lang)));
            }
            out.push_str(&escape_text(&c.literal));
            out.push_str("]\n");
        }
        NodeValue::Table(_t) => {
            // §8.1：列数从首行单元格数直接数（树上可见，不必整表缓冲）。
            let columns = node
                .children()
                .find_map(|row| {
                    matches!(&row.data.borrow().value, NodeValue::TableRow(_)).then_some(row)
                })
                .map(|row| row.children().count())
                .unwrap_or(0);
            out.push_str(&format!("#table(columns: {columns})[\n"));
            for child in node.children() {
                emit_node(out, child, ctx)?;
            }
            out.push_str("]\n");
        }
        NodeValue::TableRow(_) => {
            // 每行以 `- ` 开头的表格行内容（Typst table 语法）。
            out.push_str("- ");
            for child in node.children() {
                emit_node(out, child, ctx)?;
            }
            out.push('\n');
        }
        NodeValue::TableCell => {
            for child in node.children() {
                emit_node(out, child, ctx)?;
            }
            out.push_str(" / "); // 单元格分隔（表结束行多余的分隔由 Typst 容忍）
        }
        NodeValue::Image(i) => {
            out.push_str(&format!("#image(\"{}\")", escape_raw(&i.url)));
        }
        other => {
            // §8.1 兜底：未识别构造 → 醒目标记 + 进 diagnostics（Task 13 接线 diagnostics）。
            out.push_str(&format!("#ezdoc-unknown(\"{}\")", variant_name(other)));
        }
    }
    Ok(())
}

fn variant_name(v: &NodeValue) -> String {
    format!("{v:?}") // 调试形态足够作为诊断名；若过于冗长，任务内可换 match 给短名
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use crate::typesetting::rule::ParserConfig;

    fn parser() -> ParserConfig {
        // local_style_aliases 是 BTreeMap（rule.rs:245），不是 Option。
        ParserConfig {
            html: false,
            enter_style: "paragraph".into(),
            typographer: true,
            heading_numbering: false,
            disabled_syntax: vec![],
            local_style_aliases: BTreeMap::new(),
            heading_styles: None,
            linkify: true,
        }
    }

    #[test]
    fn emits_heading_strong_em_and_link() {
        let out = emit("# Title\n\n**bold** and *ital* and [link](https://x.y)\n", &parser()).unwrap();
        assert!(out.contains("= Title"), "heading: {out}");
        assert!(out.contains("#strong[bold]"), "strong: {out}");
        assert!(out.contains("#emph[ital]"), "emph: {out}");
        assert!(out.contains("#link(\"https://x.y\")[link]"), "link: {out}");
    }

    #[test]
    fn emits_code_inline_and_fence() {
        let out = emit("`inline`\n\n```rust\nlet x = 1;\n```\n", &parser()).unwrap();
        assert!(out.contains("#raw(\"inline\")"), "code: {out}");
        assert!(out.contains("#raw(block: true, lang: \"rust\")"), "fence: {out}");
    }

    #[test]
    fn emits_lists_and_quote() {
        let out = emit("- a\n- b\n\n> quoted\n", &parser()).unwrap();
        assert!(out.contains("#list["), "list: {out}");
        assert!(out.contains("#quote(block: true)["), "quote: {out}");
    }

    #[test]
    fn html_is_dropped() {
        let out = emit("<div>no</div>\n", &parser()).unwrap();
        assert!(!out.contains("<div>"), "html must be dropped: {out}");
    }

    #[test]
    fn emits_table_with_column_count() {
        let out = emit("| a | b |\n|---|---|\n| 1 | 2 |\n", &parser()).unwrap();
        assert!(out.contains("#table(columns: 2"), "table columns: {out}");
    }

    #[test]
    fn emits_hr() {
        let out = emit("---\n", &parser()).unwrap();
        assert!(out.contains("#line(length: 100%)"), "hr: {out}");
    }

    #[test]
    fn emits_image_path() {
        let out = emit("![alt](img.png)\n", &parser()).unwrap();
        assert!(out.contains("#image(\"img.png\")"), "image: {out}");
    }

    #[test]
    fn escape_text_covers_all_special_characters() {
        // 直接测 escape_text（绕过 comrak：`\` 会被 CommonMark 消费成转义，
        // 端到端测不到反斜杠）。
        let escaped = escape_text("a#b\\c[d]e$f@g`h<i>j");
        assert!(escaped.contains(r"\#"), "hash: {escaped}");
        assert!(escaped.contains(r"\\"), "backslash: {escaped}");
        assert!(escaped.contains(r"\["), "bracket: {escaped}");
        assert!(escaped.contains(r"\$"), "dollar: {escaped}");
        assert!(escaped.contains(r"\@"), "at: {escaped}");
        assert!(escaped.contains(r"\`"), "backtick: {escaped}");
        assert!(escaped.contains(r"\<"), "angle: {escaped}");
    }

    #[test]
    fn emit_escapes_hash_in_paragraph() {
        // 端到端：段落里的 `#` 必须转义（spec §9 最重要的一条）。
        let out = emit("has #hash\n", &parser()).unwrap();
        assert!(out.contains(r"\#hash"), "hash must be escaped: {out}");
    }

    #[test]
    fn container_single_rule_wraps_children() {
        // P4：单规则退化为 `#ezdoc-local(p, v)[children]`（spec §8.1 形态）。
        let out = emit(":::content.style.foo: red\ninside\n:::\n", &parser()).unwrap();
        assert!(
            out.contains("#ezdoc-local(\"content.style.foo\", \"red\")[inside"),
            "single-rule container: {out}"
        );
    }

    #[test]
    fn container_multi_rule_nests_outer_rule_outside() {
        // P4：多规则逆序嵌套，外层规则包内层。
        let out = emit(":::content.a: 1; content.b: 2\nx\n:::\n", &parser()).unwrap();
        assert!(
            out.contains("#ezdoc-local(\"content.a\", \"1\")[#ezdoc-local(\"content.b\", \"2\")[x"),
            "multi-rule nesting: {out}"
        );
    }

    #[test]
    fn container_empty_rules_emit_children_only() {
        // P4：rules 为空（v0.1 无 value 的 descriptor 静默跳过）→ 只发 children。
        let out = emit(":::bodyIndent: 0em\npara\n:::\n", &parser()).unwrap();
        assert!(
            out.contains("para") && !out.contains("ezdoc-local"),
            "empty rules must not wrap: {out}"
        );
    }
}
