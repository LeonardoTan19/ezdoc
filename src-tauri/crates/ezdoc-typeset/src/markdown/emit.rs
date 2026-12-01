//! Renders the event stream into Typst source; `Start` opens brackets and `End` closes them.
//! Containers buffer children and nest their rules in reverse order when closed.

use std::ops::Range;

use pulldown_cmark::{Options, Parser};

use super::events::{EzdocEvent, EzdocTag};
use super::rewrite::rewrite;
use super::sugar::SugarRegistry;
use ezdoc_rules::rule::ParserConfig;

#[derive(Debug)]
pub enum EmitError {
    /// The rewrite layer failed, currently only for a rejected unsafe path segment.
    Rewrite(String),
}

/// Escapes characters that carry structural meaning in Typst so body text renders literally.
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

/// Runs longer than this get zero-width spaces; a smaller threshold would split ordinary words.
const MAX_UNBROKEN_RUN: usize = 30;

/// Characters that already offer a break opportunity under UAX #14, like whitespace and CJK.
fn gives_break_opportunity(c: char) -> bool {
    if c.is_whitespace() {
        return true;
    }
    matches!(u32::from(c),
        0x2E80..=0x9FFF        // CJK radicals through unified ideographs
        | 0xAC00..=0xD7AF      // Hangul syllables
        | 0xF900..=0xFAFF      // CJK compatibility ideographs
        | 0xFF00..=0xFF60      // Fullwidth forms
        | 0x20000..=0x3FFFF    // CJK extensions B and later
    )
}

/// Inserts zero-width spaces (U+200B) into overlong unbroken runs, mirroring CSS `overflow-wrap`.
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

/// Escapes backslashes and quotes inside a Typst string literal such as a link URL or rule value.
fn escape_raw(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Converts Markdown into Typst body source, the only entry point used by `Compiler::build_source`.
pub fn emit(markdown: &str, parser: &ParserConfig) -> Result<String, EmitError> {
    let events = parse_and_rewrite(markdown, parser)?;
    Ok(emit_typst(&events, parser))
}

/// Parses once, applies the rewrite layer, and returns the resulting events.
fn parse_and_rewrite(markdown: &str, parser: &ParserConfig) -> Result<Vec<EzdocEvent>, EmitError> {
    let mut opts = Options::empty();
    // Enables smart punctuation and tables; no other extensions are turned on.
    if parser.typographer {
        opts.insert(Options::ENABLE_SMART_PUNCTUATION);
    }
    opts.insert(Options::ENABLE_TABLES);

    let raw: Vec<(pulldown_cmark::Event, Range<usize>)> =
        Parser::new_ext(markdown, opts).into_offset_iter().collect();
    let registry = SugarRegistry::builtin();
    rewrite(raw, markdown, registry, parser).map_err(|e| EmitError::Rewrite(e.to_string()))
}

/// Accumulates table cell arguments as each cell closes.
struct TableAccum {
    columns: usize,
    current_cell: String,
    cells: Vec<String>,
}

/// Renders the event stream to Typst source using a buffer stack and a table state machine.
pub fn emit_typst(events: &[EzdocEvent], parser: &ParserConfig) -> String {
    // Buffer stack: `ContainerStart` pushes a child and `ContainerEnd` nests its rules.
    let mut buffers: Vec<String> = vec![String::new()];
    let mut rules_stack: Vec<Vec<(String, String)>> = Vec::new();
    let mut table: Option<TableAccum> = None;
    // Code block depth: text inside is escaped but not softened.
    let mut code_depth = 0usize;

    for ev in events {
        // Handle the table end first so `table.take()` does not conflict with the borrow.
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

        // In table mode, inline events fill the current cell; other structural events are ignored.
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
                // Block-level structures cannot appear inside a cell, so the rest are ignored.
                _ => {}
            }
            continue;
        }

        // Non-table mode.
        match ev {
            EzdocEvent::ContainerStart { rules } => {
                buffers.push(String::new());
                rules_stack.push(rules.clone());
            }
            EzdocEvent::ContainerEnd => {
                let inner = buffers.pop().expect("container buffer");
                let rules = rules_stack.pop().expect("container rules");
                // Nest rules in reverse; an empty rule list emits only the children.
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
                // Add a newline because Typst block markers only work at the start of a line.
                if !target.ends_with('\n') {
                    target.push('\n');
                }
            }
            EzdocEvent::Text(text) => {
                let target = buffers.last_mut().expect("buffer stack nonempty");
                if code_depth > 0 {
                    // Escape but do not soften code text; zero-width spaces would copy out with it.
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
                // A soft break becomes a space in paragraph mode and a newline otherwise.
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
            // Enter table mode; inline events fill cells until `End(Table)` assembles arguments.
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
                // Inline sugar does not produce this yet.
            }
        }
    }

    buffers.pop().expect("final buffer")
}

/// Emits the opening bracket for a `Start` event.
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
        // Tables are handled by the state machine in `emit_typst`, not here.
        EzdocTag::Table { .. } => unreachable!("table handled in emit_typst state machine"),
        EzdocTag::TableRow | EzdocTag::TableCell => {}
    }
}

/// Emits the closing bracket for an `End` event.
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
    use ezdoc_rules::rule::ParserConfig;

    fn parser() -> ParserConfig {
        ParserConfig {
            html: false,
            enter_style: "paragraph".into(),
            typographer: true,
            heading_numbering: false,
            disabled_syntax: vec![],
            local_style_aliases: Default::default(),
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
        // `escape_text` escapes the `@` in the link text.
        assert!(
            out.contains("#link(\"a@b.com\")[a\\@b.com]"),
            "bare email must linkify: {out}"
        );
    }

    #[test]
    fn url_trailing_punctuation_is_not_part_of_link() {
        // A trailing sentence period stays in the text instead of joining the link.
        let out = emit("see https://x.y.\n", &parser()).unwrap();
        assert!(
            out.contains("#link(\"https://x.y\")[https://x.y]"),
            "trailing dot must be excluded: {out}"
        );
    }

    #[test]
    fn code_block_text_is_not_linkified_or_softened() {
        // Code block text is neither linkified nor softened.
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
        // Image alt text must not leak into the body, so image children are dropped.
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
        // Disabled unordered lists lift children to paragraphs, so tight items need separating.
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

    #[test]
    fn container_inside_list_item_is_supported() {
        // `marker_descriptor` trims the source range, so indented containers in list items match.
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
        // An unclosed marker paragraph stays plain text without swallowing later content.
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
        // A `:::` inside a code fence is paragraph text, so it is never mistaken for a marker.
        let out = emit("```\n:::content.a: 1\n```\n", &parser()).unwrap();
        assert!(!out.contains("ezdoc-local"), "fence must shield: {out}");
        assert!(out.contains("#raw("), "code fence emitted: {out}");
    }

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
        // A loose list item carries its own paragraph, which stays separate after lifting.
        let mut p = parser();
        p.disabled_syntax = vec!["unorderedList".into()];
        let out = emit("- aaa\n\n- bbb\n", &p).unwrap();
        assert!(!out.contains("#list["), "list wrapper dropped: {out}");
        assert!(out.contains("aaa\n\nbbb"), "loose items separate: {out:?}");
    }
}
