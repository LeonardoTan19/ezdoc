//! v0.1 遗留：comrak AST → Typst 源码。阶段 2 切换后删除（见 markdown-pipeline-v2.md §9）。

use comrak::nodes::{AstNode, NodeValue};
use comrak::{parse_document, Arena, Options};

use super::prescan::{prescan, Segment};
use crate::engine::rule::ParserConfig;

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

/// 无断点串的最大容忍长度，超过就在字符间插 ZWSP。
///
/// 取 30：自然语言词不超过此长（技术词约 25–28 字符），超出的连续拉丁串多为
/// 哈希/base64/长标识符等机器产物。阈值不能取小 —— ZWSP 是无惩罚断点，
/// 优化器会真在那里断行，插进正常词里就成了词中断行。
const MAX_UNBROKEN_RUN: usize = 30;

/// UAX #14 下本就存在断点机会的字符：空白，以及 CJK 表意/假名/谚文（相邻表意字
/// 之间可断）。这些字符不参与「无断点串」的累计。
fn gives_break_opportunity(c: char) -> bool {
    if c.is_whitespace() {
        return true;
    }
    matches!(u32::from(c),
        0x2E80..=0x9FFF        // CJK 部首补充 … CJK 统一表意
        | 0xAC00..=0xD7AF      // 谚文音节
        | 0xF900..=0xFAFF      // CJK 兼容表意
        | 0xFF00..=0xFF60      // 全角形式
        | 0x20000..=0x3FFFF    // CJK 扩展 B 及以后
    )
}

/// 给超长无断点串插零宽空格（U+200B），对位 v0.1 `overflow-wrap: break-word`。
///
/// ZWSP 只是断点机会，Typst 仅在需要时使用，短于阈值的文本原样返回。Typst 侧
/// 无等价开关：`hyphenate` 靠词典、`costs` 只调权重，都新增不了断点。
pub fn soften_long_runs(text: &str) -> String {
    // 先定位每个无断点串，只对超阈值的那些插 ZWSP，其余原样复制。
    let mut out = String::with_capacity(text.len());
    let mut run = String::new();

    let flush = |run: &mut String, out: &mut String| {
        if run.chars().count() > MAX_UNBROKEN_RUN {
            let mut first = true;
            for c in run.chars() {
                if !first {
                    out.push('\u{200B}');
                }
                out.push(c);
                first = false;
            }
        } else {
            out.push_str(run);
        }
        run.clear();
    };

    for c in text.chars() {
        if gives_break_opportunity(c) {
            flush(&mut run, &mut out);
            out.push(c);
        } else {
            run.push(c);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// 引号串转义（用于链接 URL / 代码语言 / 容器 rule value 里的双引号字符串字面量）。
fn escape_raw(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn emit(markdown: &str, parser: &ParserConfig) -> Result<String, EmitError> {
    let segments =
        prescan(markdown, parser).map_err(|e| EmitError::Comrak(format!("prescan: {e:?}")))?;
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
                // 补换行：Typst 的块级标记（`=` 标题、列表项等）只在行首生效。
                // 容器闭合的 `]` 后面直接拼下一段的话，`# 标题` 会变成 `]= 标题`
                // —— `=` 不在行首，渲染成字面量文本，看起来就是「标题没映射」。
                if !out.ends_with('\n') {
                    out.push('\n');
                }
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
        // soften 必须在 escape 之前：反过来会在反斜杠与被转义字符之间插入 ZWSP，
        // 把转义拆坏。代码块（CodeBlock/raw）故意不 soften —— ZWSP 会跟着复制粘贴
        // 进代码里。
        NodeValue::Text(t) => out.push_str(&escape_text(&soften_long_runs(t))),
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
                out.push_str(&format!(
                    "#raw(block: true, lang: \"{}\")[",
                    escape_raw(lang)
                ));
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
    use crate::engine::rule::ParserConfig;
    use std::collections::BTreeMap;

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
        let out = emit(
            "# Title\n\n**bold** and *ital* and [link](https://x.y)\n",
            &parser(),
        )
        .unwrap();
        assert!(out.contains("= Title"), "heading: {out}");
        assert!(out.contains("#strong[bold]"), "strong: {out}");
        assert!(out.contains("#emph[ital]"), "emph: {out}");
        assert!(out.contains("#link(\"https://x.y\")[link]"), "link: {out}");
    }

    #[test]
    fn emits_code_inline_and_fence() {
        let out = emit("`inline`\n\n```rust\nlet x = 1;\n```\n", &parser()).unwrap();
        assert!(out.contains("#raw(\"inline\")"), "code: {out}");
        assert!(
            out.contains("#raw(block: true, lang: \"rust\")"),
            "fence: {out}"
        );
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
    fn long_unbroken_run_gets_break_opportunities() {
        // 问题 4：Typst 遵循 UAX #14，无断点长串不拆 → 溢出页面。hyphenate 也救不了
        // （重复字母没有词典断点，实测仍是单行）。对位 v0.1 的
        // `overflow-wrap: break-word`：插 U+200B 给断点机会。
        let long = "A".repeat(86);
        let out = soften_long_runs(&long);
        assert!(out.contains('\u{200B}'), "long run must get ZWSP");
        assert_eq!(
            out.chars().filter(|c| *c != '\u{200B}').collect::<String>(),
            long,
            "ZWSP 之外的字符必须原样保留"
        );
    }

    #[test]
    fn ordinary_words_are_left_alone() {
        // ZWSP 只是断点机会，但插进正常词里会让优化器在词中间断行。
        // 阈值以下一律不碰。
        for word in ["hello", "internationalization", "中文正文没有连续拉丁串"] {
            assert_eq!(soften_long_runs(word), word, "{word} must be untouched");
        }
    }

    #[test]
    fn cjk_runs_need_no_softening() {
        // CJK 表意字之间 UAX #14 本就可断，不必插。
        let cjk = "中".repeat(120);
        assert_eq!(soften_long_runs(&cjk), cjk);
    }

    #[test]
    fn softening_runs_before_escaping_keeps_escapes_intact() {
        // 端到端：先 soften 再 escape，反斜杠与被转义字符之间不能被 ZWSP 切开。
        let out = emit(&format!("{}#x\n", "A".repeat(86)), &parser()).unwrap();
        assert!(out.contains('\u{200B}'), "long run must be softened: {out}");
        assert!(out.contains(r"\#"), "hash must still be escaped: {out}");
        // 真正的不变量：反斜杠与它转义的字符之间不能夹 ZWSP，否则转义失效。
        let chars: Vec<char> = out.chars().collect();
        for (i, c) in chars.iter().enumerate() {
            if *c == '\\' {
                assert_ne!(
                    chars.get(i + 1),
                    Some(&'\u{200B}'),
                    "ZWSP must never follow a backslash: {out}"
                );
            }
        }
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
    fn block_after_container_starts_on_its_own_line() {
        // Typst 的 `=` 只在行首才是标题标记。容器发射完不补换行的话，
        // 紧跟的标题会拼成 `...]= 标题` —— 渲染成字面量文本，
        // 表现为「`#` 不映射为标题」。
        let out = emit(
            ":::content.style.foo: red\ninside\n:::\n# 标题\n",
            &parser(),
        )
        .unwrap();
        let heading_line = out
            .lines()
            .find(|l| l.contains("标题"))
            .expect("标题行必须存在");
        assert!(
            heading_line.trim_start().starts_with('='),
            "标题必须独占行首，实测行为 {heading_line:?}（完整输出 {out:?}）"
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
