//! pulldown-cmark 单次 parse → 事件流改写 → `EzdocEvent` → 自写 Typst emitter。
//! 栈式发射：`Start` 发开括号、`End` 发闭括号；容器用缓冲栈「开标记攒内容、
//! 闭标记逆序嵌套 rules」；表格逐单元格发射参数（docs §8）。

use std::ops::Range;

use pulldown_cmark::{Options, Parser};

use super::events::{EzdocEvent, EzdocTag};
use super::rewrite::rewrite;
use super::sugar::SugarRegistry;
use crate::engine::rule::ParserConfig;

#[derive(Debug)]
pub enum EmitError {
    /// 改写层失败（目前只有 unsafe 路径段硬拒绝这一种）。
    Rewrite(String),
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
pub fn soften_long_runs(text: &str) -> String {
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

/// Markdown → Typst 正文源码。调用点不变（`Compiler::build_source` 仍是唯一入口）。
pub fn emit(markdown: &str, parser: &ParserConfig) -> Result<String, EmitError> {
    let events = parse_and_rewrite(markdown, parser)?;
    Ok(emit_typst(&events, parser))
}

/// 单次 parse → 事件流改写 → `EzdocEvent`。
fn parse_and_rewrite(markdown: &str, parser: &ParserConfig) -> Result<Vec<EzdocEvent>, EmitError> {
    let mut opts = Options::empty();
    // 选项映射：typographer → ENABLE_SMART_PUNCTUATION，表格 → ENABLE_TABLES，其余不开。
    if parser.typographer {
        opts.insert(Options::ENABLE_SMART_PUNCTUATION);
    }
    opts.insert(Options::ENABLE_TABLES);

    let raw: Vec<(pulldown_cmark::Event, Range<usize>)> =
        Parser::new_ext(markdown, opts).into_offset_iter().collect();
    let registry = SugarRegistry::builtin();
    rewrite(raw, markdown, registry, parser).map_err(|e| EmitError::Rewrite(e.to_string()))
}

/// 表格发射的累积状态：逐单元格攒参数列表。
struct TableAccum {
    columns: usize,
    current_cell: String,
    cells: Vec<String>,
}

/// `EzdocEvent` 流 → Typst 源码。容器缓冲栈 + 表格状态机。
pub fn emit_typst(events: &[EzdocEvent], parser: &ParserConfig) -> String {
    // 输出缓冲栈：栈顶是当前输出目标。`ContainerStart` push 新缓冲（children），
    // `ContainerEnd` pop 后逆序嵌套 rules 再追加到新栈顶。
    let mut buffers: Vec<String> = vec![String::new()];
    let mut rules_stack: Vec<Vec<(String, String)>> = Vec::new();
    let mut table: Option<TableAccum> = None;
    // 当前 CodeBlock 深度：块内文本只 escape 不 soften（docs §8 不变量）。
    let mut code_depth = 0usize;

    for ev in events {
        // 表格结束：先于表格状态检查处理（避免 `table.take()` 与借用冲突）。
        if let EzdocEvent::End(EzdocTag::Table { .. }) = ev {
            if let Some(t) = table.take() {
                let mut params = vec![format!("columns: {}", t.columns)];
                params.extend(t.cells);
                buffers
                    .last_mut()
                    .expect("buffer stack nonempty")
                    .push_str(&format!("#table({})\n", params.join(", ")));
            }
            continue;
        }

        // 表格模式下，行内事件进 current_cell，其余结构事件防御性忽略。
        if let Some(t) = &mut table {
            match ev {
                EzdocEvent::Text(text) => t
                    .current_cell
                    .push_str(&escape_text(&soften_long_runs(text))),
                EzdocEvent::Code(code) => t
                    .current_cell
                    .push_str(&format!("#raw(\"{}\")", escape_raw(code))),
                EzdocEvent::SoftBreak => t.current_cell.push(' '),
                EzdocEvent::HardBreak => t.current_cell.push_str("\\\n"),
                EzdocEvent::Start(EzdocTag::Strong) => t.current_cell.push_str("#strong["),
                EzdocEvent::End(EzdocTag::Strong) => t.current_cell.push(']'),
                EzdocEvent::Start(EzdocTag::Emphasis) => t.current_cell.push_str("#emph["),
                EzdocEvent::End(EzdocTag::Emphasis) => t.current_cell.push(']'),
                EzdocEvent::Start(EzdocTag::Link { url }) => t
                    .current_cell
                    .push_str(&format!("#link(\"{}\")[", escape_raw(url))),
                EzdocEvent::End(EzdocTag::Link { .. }) => t.current_cell.push(']'),
                EzdocEvent::Start(EzdocTag::Image { url }) => t
                    .current_cell
                    .push_str(&format!("#image(\"{}\")", escape_raw(url))),
                EzdocEvent::End(EzdocTag::Image { .. }) => {}
                EzdocEvent::End(EzdocTag::TableCell) => {
                    t.cells.push(format!("[{}]", t.current_cell));
                    t.current_cell.clear();
                }
                // 表格 cell 内不允许块级结构（`:::` 标记是块级段落，事件层已排除）；
                // 防御性忽略其余结构事件。
                _ => {}
            }
            continue;
        }

        // 非表格模式。
        match ev {
            EzdocEvent::ContainerStart { rules } => {
                buffers.push(String::new());
                rules_stack.push(rules.clone());
            }
            EzdocEvent::ContainerEnd => {
                let inner = buffers.pop().expect("container buffer");
                let rules = rules_stack.pop().expect("container rules");
                // 多规则逆序嵌套：单规则退化为 `#ezdoc-local(p, v)[children]`；
                // 多规则外层包内层；rules 为空只发 children。
                let mut wrapped = inner;
                for (path, value) in rules.iter().rev() {
                    wrapped = format!(
                        "#ezdoc-local(\"{}\", \"{}\")[{wrapped}]",
                        escape_raw(path),
                        escape_raw(value)
                    );
                }
                let target = buffers.last_mut().expect("outer buffer");
                target.push_str(&wrapped);
                // 补换行：Typst 的块级标记（`=` 标题、列表项等）只在行首生效。
                // 容器闭合的 `]` 后面直接拼下一段的话，`# 标题` 会变成 `]= 标题`。
                if !target.ends_with('\n') {
                    target.push('\n');
                }
            }
            EzdocEvent::Text(text) => {
                let target = buffers.last_mut().expect("buffer stack nonempty");
                if code_depth > 0 {
                    // 代码块内文本不 soften（ZWSP 会跟着复制粘贴进代码里），只 escape。
                    target.push_str(&escape_text(text));
                } else {
                    target.push_str(&escape_text(&soften_long_runs(text)));
                }
            }
            EzdocEvent::Code(code) => {
                let target = buffers.last_mut().expect("buffer stack nonempty");
                target.push_str(&format!("#raw(\"{}\")", escape_raw(code)))
            }
            EzdocEvent::SoftBreak => {
                let target = buffers.last_mut().expect("buffer stack nonempty");
                // §8.1：softbreak 依 enterStyle 决定。paragraph 模式空格，其余换行。
                if parser.enter_style == "paragraph" {
                    target.push(' ');
                } else {
                    target.push('\n');
                }
            }
            EzdocEvent::HardBreak => buffers
                .last_mut()
                .expect("buffer stack nonempty")
                .push_str("\\\n"),
            EzdocEvent::Rule => buffers
                .last_mut()
                .expect("buffer stack nonempty")
                .push_str("#line(length: 100%)\n"),
            // 表格进入：后续行内事件进 current_cell，End(Table) 统一拼参数。
            EzdocEvent::Start(EzdocTag::Table { columns }) => {
                table = Some(TableAccum {
                    columns: *columns,
                    current_cell: String::new(),
                    cells: Vec::new(),
                });
            }
            EzdocEvent::Start(tag) => {
                if matches!(tag, EzdocTag::CodeBlock { .. }) {
                    code_depth += 1;
                }
                emit_start(&mut buffers, tag);
            }
            EzdocEvent::End(tag) => {
                if matches!(tag, EzdocTag::CodeBlock { .. }) {
                    code_depth = code_depth.saturating_sub(1);
                }
                emit_end(&mut buffers, tag);
            }
            EzdocEvent::Unknown(name) => {
                let target = buffers.last_mut().expect("buffer stack nonempty");
                target.push_str(&format!("#ezdoc-unknown(\"{}\")", escape_raw(name)))
            }
            EzdocEvent::Metadata { .. } => {
                // 阶段 4 启用；当前 rewrite 不会产出。
            }
        }
    }

    buffers.pop().expect("final buffer")
}

/// Start 事件的开括号发射。
fn emit_start(buffers: &mut [String], tag: &EzdocTag) {
    let target = buffers.last_mut().expect("buffer stack nonempty");
    match tag {
        EzdocTag::Paragraph => {}
        EzdocTag::Heading(level) => {
            target.push_str(&"=".repeat(*level as usize));
            target.push(' ');
        }
        EzdocTag::Strong => target.push_str("#strong["),
        EzdocTag::Emphasis => target.push_str("#emph["),
        EzdocTag::Link { url } => target.push_str(&format!("#link(\"{}\")[", escape_raw(url))),
        EzdocTag::Image { url } => target.push_str(&format!("#image(\"{}\")", escape_raw(url))),
        EzdocTag::List { ordered } => target.push_str(if *ordered { "#enum[" } else { "#list[" }),
        EzdocTag::Item => {}
        EzdocTag::BlockQuote => target.push_str("#quote(block: true)["),
        EzdocTag::CodeBlock { lang } => match lang {
            Some(lang) => target.push_str(&format!(
                "#raw(block: true, lang: \"{}\")[",
                escape_raw(lang)
            )),
            None => target.push_str("#raw(block: true)["),
        },
        // 表格在 emit_typst 主循环的状态机里处理（Start(Table) 进入表格模式）。
        EzdocTag::Table { .. } => unreachable!("table handled in emit_typst state machine"),
        EzdocTag::TableRow | EzdocTag::TableCell => {}
    }
}

/// End 事件的闭括号发射。
fn emit_end(buffers: &mut [String], tag: &EzdocTag) {
    let target = buffers.last_mut().expect("buffer stack nonempty");
    match tag {
        EzdocTag::Paragraph => target.push_str("\n\n"),
        EzdocTag::Heading(_) => target.push('\n'),
        EzdocTag::Strong | EzdocTag::Emphasis => target.push(']'),
        EzdocTag::Link { .. } => target.push(']'),
        EzdocTag::Image { .. } => {}
        EzdocTag::List { .. } => target.push_str("]\n"),
        EzdocTag::Item => target.push('\n'),
        EzdocTag::BlockQuote => target.push_str("]\n"),
        EzdocTag::CodeBlock { .. } => target.push_str("]\n"),
        EzdocTag::Table { .. } => unreachable!("table handled in emit_typst state machine"),
        EzdocTag::TableRow | EzdocTag::TableCell => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::rule::ParserConfig;
    use std::collections::BTreeMap;

    fn parser() -> ParserConfig {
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
        // §8 修复：逐单元格发射参数（旧形态 `#table(columns: N)[…]` 不合法）。
        let out = emit("| a | b |\n|---|---|\n| 1 | 2 |\n", &parser()).unwrap();
        assert!(
            out.contains("#table(columns: 2, [a], [b], [1], [2])"),
            "table: {out}"
        );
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
        for word in ["hello", "internationalization", "中文正文没有连续拉丁串"] {
            assert_eq!(soften_long_runs(word), word, "{word} must be untouched");
        }
    }

    #[test]
    fn cjk_runs_need_no_softening() {
        let cjk = "中".repeat(120);
        assert_eq!(soften_long_runs(&cjk), cjk);
    }

    #[test]
    fn softening_runs_before_escaping_keeps_escapes_intact() {
        let out = emit(&format!("{}#x\n", "A".repeat(86)), &parser()).unwrap();
        assert!(out.contains('\u{200B}'), "long run must be softened: {out}");
        assert!(out.contains(r"\#"), "hash must still be escaped: {out}");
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
        let out = emit("has #hash\n", &parser()).unwrap();
        assert!(out.contains(r"\#hash"), "hash must be escaped: {out}");
    }

    // ─── v2 容器：空行形态（`:::` 前后必须空行，docs §3.1） ────────────────

    #[test]
    fn container_single_rule_wraps_children() {
        let out = emit(":::content.style.foo: red\n\ninside\n\n:::\n", &parser()).unwrap();
        assert!(
            out.contains("#ezdoc-local(\"content.style.foo\", \"red\")[inside"),
            "single-rule container: {out}"
        );
    }

    #[test]
    fn container_multi_rule_nests_outer_rule_outside() {
        let out = emit(":::content.a: 1; content.b: 2\n\nx\n\n:::\n", &parser()).unwrap();
        assert!(
            out.contains("#ezdoc-local(\"content.a\", \"1\")[#ezdoc-local(\"content.b\", \"2\")[x"),
            "multi-rule nesting: {out}"
        );
    }

    #[test]
    fn container_empty_rules_emit_children_only() {
        let out = emit(":::bodyIndent: 0em\n\npara\n\n:::\n", &parser()).unwrap();
        assert!(
            out.contains("para") && !out.contains("ezdoc-local"),
            "empty rules must not wrap: {out}"
        );
    }

    #[test]
    fn compact_container_falls_back_to_plain_text() {
        // v2：紧凑形态（无空行）被懒延续糊进段落，回退为普通文本（docs §3.1）。
        let out = emit(
            "before\n\n:::content.style.foo: red\ninside\n:::\nafter\n",
            &parser(),
        )
        .unwrap();
        assert!(
            !out.contains("ezdoc-local"),
            "compact container must not wrap: {out}"
        );
        assert!(out.contains("inside"), "content must survive: {out}");
    }

    #[test]
    fn block_after_container_starts_on_its_own_line() {
        let out = emit(
            ":::content.style.foo: red\n\ninside\n\n:::\n\n# 标题\n",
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

    // ─── v2 新增：linkify（pulldown 不原生支持裸 URL autolink，rewrite 补 pass） ──

    #[test]
    fn bare_url_becomes_link() {
        let out = emit("visit https://example.com/page now\n", &parser()).unwrap();
        assert!(
            out.contains("#link(\"https://example.com/page\")[https://example.com/page]"),
            "bare url must linkify: {out}"
        );
    }

    #[test]
    fn bare_email_becomes_link() {
        let out = emit("mail a@b.com please\n", &parser()).unwrap();
        // 链接内容里的 `@` 被 escape_text 转义（Typst 渲染一致）。
        assert!(
            out.contains("#link(\"a@b.com\")[a\\@b.com]"),
            "bare email must linkify: {out}"
        );
    }

    #[test]
    fn url_trailing_punctuation_is_not_part_of_link() {
        // 句尾标点不并入链接（`https://x.y.` 的 `.` 应留在文本里）。
        let out = emit("see https://x.y.\n", &parser()).unwrap();
        assert!(
            out.contains("#link(\"https://x.y\")[https://x.y]"),
            "trailing dot must be excluded: {out}"
        );
    }

    // ─── v2 回归锁定：代码块 / Image / disabled 列表（docs §8 不变量） ──────

    #[test]
    fn code_block_text_is_not_linkified_or_softened() {
        // 代码块内文本不 linkify 不 soften（docs §8：CodeBlock/Code 内不 soften）。
        let long = "A".repeat(86);
        let out = emit(
            &format!("```\nsee https://example.com/x\n{long}\n```\n"),
            &parser(),
        )
        .unwrap();
        assert!(
            !out.contains("#link("),
            "code block must not linkify: {out}"
        );
        assert!(
            !out.contains('\u{200B}'),
            "code block must not soften: {out}"
        );
    }

    #[test]
    fn image_alt_text_is_not_emitted() {
        // Image 的 alt 文本不得泄漏到正文（对位现 emit.rs Image 不输出 children）。
        let out = emit("见下图 ![alt text](img.png) 吧\n", &parser()).unwrap();
        assert!(
            !out.contains("alt text"),
            "alt must not leak into output: {out}"
        );
        assert!(out.contains("#image(\"img.png\")"), "image emitted: {out}");
        assert!(out.contains("见下图"), "prefix must survive: {out}");
        assert!(out.contains("吧"), "suffix must survive: {out}");
    }

    #[test]
    fn disabled_unordered_list_keeps_item_separation() {
        // disabled unorderedList：children 上提为段落（docs §6），tight item 之间
        // 必须有段落分隔（此前 `- aaa\n- bbb` 粘连成 "aaabbb"）。
        let mut p = parser();
        p.disabled_syntax = vec!["unorderedList".into()];
        let out = emit("- aaa\n- bbb\n", &p).unwrap();
        assert!(
            !out.contains("aaabbb"),
            "items must stay separated: {out:?}"
        );
        assert!(
            out.contains("aaa\n\nbbb"),
            "items must be separate paragraphs: {out:?}"
        );
    }

    // ─── v2 正向用例：容器在列表/引用块内成立（docs §3.1 + §10 新增） ─────

    #[test]
    fn container_inside_list_item_is_supported() {
        // 旧架构做不到：列表项内的 `:::` 容器。marker_descriptor 用 offset 回源
        // trim，天然免疫缩进（`  :::…` 与 `- item` 之后的缩进内容块）。
        let out = emit(
            "- item\n\n  :::content.style.foo: red\n\n  inside\n\n  :::\n",
            &parser(),
        )
        .unwrap();
        assert!(out.contains("#list["), "list wrapper: {out}");
        assert!(
            out.contains("#ezdoc-local(\"content.style.foo\", \"red\")[inside"),
            "container in list item: {out}"
        );
    }

    #[test]
    fn container_inside_blockquote_is_supported() {
        let out = emit(
            "> :::content.style.foo: red\n>\n> inside\n>\n> :::\n",
            &parser(),
        )
        .unwrap();
        assert!(out.contains("#quote(block: true)["), "quote wrapper: {out}");
        assert!(
            out.contains("#ezdoc-local(\"content.style.foo\", \"red\")[inside"),
            "container in quote: {out}"
        );
    }

    #[test]
    fn nested_containers_pair_by_depth() {
        let out = emit(
            ":::content.a: 1\n\n外\n\n:::content.b: 2\n\n内\n\n:::\n\n:::\n",
            &parser(),
        )
        .unwrap();
        assert!(
            out.contains("#ezdoc-local(\"content.a\", \"1\")[外"),
            "outer container: {out}"
        );
        assert!(
            out.contains("#ezdoc-local(\"content.b\", \"2\")[内"),
            "inner container: {out}"
        );
    }

    #[test]
    fn unterminated_container_falls_back_to_plain() {
        // 缺闭合：开标记段落原样保留为普通文本，不吞后文、不报错（docs §3.1）。
        let out = emit(
            ":::content.a: 1\n\n正文\n\n:::content.b: 2\n\n正文2\n",
            &parser(),
        )
        .unwrap();
        assert!(!out.contains("ezdoc-local"), "unterminated: {out}");
        assert!(out.contains("正文"), "content must survive: {out}");
        assert!(out.contains("正文2"), "content must survive: {out}");
    }

    #[test]
    fn code_fence_shields_markers() {
        // fence 屏蔽白送：代码围栏内的 `:::` 是 CodeBlock 内部 Text，不满足独立
        // 段落形态，不会误认（docs §3.1）。
        let out = emit("```\n:::content.a: 1\n```\n", &parser()).unwrap();
        assert!(!out.contains("ezdoc-local"), "fence must shield: {out}");
        assert!(out.contains("#raw("), "code fence emitted: {out}");
    }

    // ─── disabledSyntax pass（docs §6.4，事件级过滤替掉字符串剥除） ─────────

    #[test]
    fn disabled_code_block_flattens_to_paragraph() {
        let mut p = parser();
        p.disabled_syntax = vec!["codeBlock".into()];
        let out = emit("```rust\nlet x = 1;\n```\n", &p).unwrap();
        assert!(!out.contains("#raw("), "code block wrapper dropped: {out}");
        assert!(out.contains("let x = 1"), "content must survive: {out}");
    }

    #[test]
    fn disabled_blockquote_flattens_children() {
        let mut p = parser();
        p.disabled_syntax = vec!["blockquote".into()];
        let out = emit("> quoted\n", &p).unwrap();
        assert!(!out.contains("#quote"), "quote wrapper dropped: {out}");
        assert!(out.contains("quoted"), "content must survive: {out}");
    }

    #[test]
    fn disabled_unordered_list_flattens_loose_items_to_paragraphs() {
        // loose 列表项自带 Paragraph，上提后仍为独立段落。
        let mut p = parser();
        p.disabled_syntax = vec!["unorderedList".into()];
        let out = emit("- aaa\n\n- bbb\n", &p).unwrap();
        assert!(!out.contains("#list["), "list wrapper dropped: {out}");
        assert!(out.contains("aaa\n\nbbb"), "loose items separate: {out:?}");
    }
}
