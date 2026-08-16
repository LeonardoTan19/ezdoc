//! 块级预扫描（spec §8 第 1 层）：comrak 不认识 `:::`，需先把容器区间切出来，
//! 把内容递归喂回；`disabledSyntax` 并入这里。

use crate::typesetting::rule::ParserConfig;

#[derive(Debug, PartialEq)]
pub enum Segment {
    Text(String),
    Container { level: u8, path: String, value: String, children: Vec<Segment> },
}

#[derive(Debug)]
pub enum PrescanError {
    UnterminatedContainer(String),
    InvalidDescriptor(String),
}

/// `content.` 前缀之外、被视为危险的路径段（从 TS local-style-path-utils 搬）。
const UNSAFE_PATH_SEGMENT_SET: &[&str] = &["..", "constructor", "prototype", "__proto__"];

fn validate_path(path: &str) -> Result<(), PrescanError> {
    if !path.starts_with("content.") {
        return Err(PrescanError::InvalidDescriptor(path.to_owned()));
    }
    for seg in path.split('.') {
        // 空段来自连续点（`content..secret`），即 `..` 上跳尝试；split 产不出
        // 字面 `".."` 段，必须靠空段拦截。
        if seg.is_empty() || UNSAFE_PATH_SEGMENT_SET.contains(&seg) {
            return Err(PrescanError::InvalidDescriptor(path.to_owned()));
        }
    }
    Ok(())
}

/// 应用 disabledSyntax 的三个剥除规则（移植 syntax-stripper.ts）。
fn apply_disabled_syntax(markdown: &str, disabled: &[String]) -> String {
    let mut out = markdown.to_owned();
    if disabled.iter().any(|s| s == "codeBlock") {
        out = strip_fences(&out);
    }
    let strip_quote = disabled.iter().any(|s| s == "blockquote");
    let strip_list = disabled.iter().any(|s| s == "unorderedList");
    if strip_quote || strip_list {
        out = out
            .lines()
            .map(|line| {
                let mut l = line.to_owned();
                if strip_quote {
                    l = l.trim_start_matches([' ', '\t']).to_owned();
                    l = match l.strip_prefix('>') {
                        Some(rest) => rest.trim_start().to_owned(),
                        None => l,
                    };
                }
                if strip_list {
                    l = l.trim_start().to_owned();
                    if l.starts_with("- ") || l.starts_with("* ") || l.starts_with("+ ") {
                        l = l[2..].to_owned();
                    }
                }
                l
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    out
}

/// 剥掉 ``` 围栏行、保留内容行（syntax-stripper 的 codeBlock 语义）。
fn strip_fences(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with("```"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// descriptor `content.style.foo=red` → (path, value)。无 `=` 时 value 为空串。
fn parse_descriptor(desc: &str) -> Result<(String, String), PrescanError> {
    let desc = desc.trim();
    let (path, value) = match desc.split_once('=') {
        Some((p, v)) => (p.trim(), v.trim().trim_matches('"').to_owned()),
        None => (desc, String::new()),
    };
    validate_path(path)?;
    Ok((path.to_owned(), value))
}

pub fn prescan(markdown: &str, parser: &ParserConfig) -> Result<Vec<Segment>, PrescanError> {
    let prepared = apply_disabled_syntax(markdown, &parser.disabled_syntax);
    scan(&prepared, 0, parser)
}

/// 区间切割 + 递归：扫到 `:::desc` 开行，用 `collect_container` 切出配对区间，
/// 区间内容递归 `scan` 作 children；缺闭合的容器整段回退 `Text`（findings §6.1）。
fn scan(src: &str, level: u8, parser: &ParserConfig) -> Result<Vec<Segment>, PrescanError> {
    let mut segments: Vec<Segment> = Vec::new();
    let mut text_buf = String::new();
    let mut in_fence = false;
    let lines: Vec<&str> = src.lines().collect();
    let mut i = 0;

    let flush_text = |buf: &mut String, segs: &mut Vec<Segment>| {
        if !buf.trim().is_empty() {
            segs.push(Segment::Text(std::mem::take(buf)));
        } else {
            buf.clear();
        }
    };

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start();

        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            text_buf.push_str(line);
            text_buf.push('\n');
            i += 1;
            continue;
        }
        if in_fence {
            text_buf.push_str(line);
            text_buf.push('\n');
            i += 1;
            continue;
        }

        if let Some(desc) = trimmed.strip_prefix(":::") {
            if desc.trim().is_empty() {
                // 多余的裸 :::（无对应开行），当普通文本。
                text_buf.push_str(line);
                text_buf.push('\n');
                i += 1;
                continue;
            }
            let (path, value) = parse_descriptor(desc)?;
            let (content, closed, end) = collect_container(&lines, i + 1);
            if !closed {
                // 缺闭合：从开行到 EOF 整体回退 Text（不吞到 EOF 之外，也不报错）。
                text_buf.push_str(&lines[i..].join("\n"));
                text_buf.push('\n');
                break;
            }
            flush_text(&mut text_buf, &mut segments);
            let inner = scan(&content.join("\n"), level + 1, parser)?;
            segments.push(Segment::Container { level, path, value, children: inner });
            i = end;
            continue;
        }

        text_buf.push_str(line);
        text_buf.push('\n');
        i += 1;
    }

    flush_text(&mut text_buf, &mut segments);
    Ok(segments)
}

/// 从 `start` 收集容器内容行，直到匹配的裸 `:::`。返回（内容行，是否闭合，下一索引）。
/// fence 内的 `:::` 不算标记；嵌套的 `:::desc` 开行保留在内容里（由 `scan` 递归处理），
/// 其配对闭合用 `depth` 跟踪，避免提前终止外层收集。
fn collect_container(lines: &[&str], start: usize) -> (Vec<String>, bool, usize) {
    let mut depth = 0u32;
    let mut in_fence = false;
    let mut i = start;
    while i < lines.len() {
        let trimmed = lines[i].trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
        } else if !in_fence {
            if let Some(desc) = trimmed.strip_prefix(":::") {
                if desc.trim().is_empty() {
                    if depth == 0 {
                        return (
                            lines[start..i].iter().map(|s| s.to_string()).collect(),
                            true,
                            i + 1,
                        );
                    }
                    depth -= 1;
                } else {
                    depth += 1;
                }
            }
        }
        i += 1;
    }
    (
        lines[start..].iter().map(|s| s.to_string()).collect(),
        false,
        lines.len(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typesetting::rule::ParserConfig;

    fn parser() -> ParserConfig {
        // 用内置规则 gb-t-33476 的 parser 段；这里构造最小默认。
        // 注意 local_style_aliases 是 BTreeMap（rule.rs:245），不是 Option。
        use std::collections::BTreeMap;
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
    fn pair_is_recognized() {
        let src = "before\n:::content.style.foo=red\ninside\n:::\nafter\n";
        let segs = prescan(src, &parser()).unwrap();
        assert_eq!(segs.len(), 3);
        match &segs[1] {
            Segment::Container { path, value, .. } => {
                assert_eq!(path, "content.style.foo");
                assert_eq!(value.trim(), "red");
            }
            other => panic!("expected container, got {other:?}"),
        }
    }

    #[test]
    fn nesting_is_supported() {
        // outer 的内容横跨内层 close 之后：children = [内层 Container, Text("outer text")]。
        let src = ":::content.style.outer\n:::content.style.inner\ninner text\n:::\nouter text\n:::\n";
        let segs = prescan(src, &parser()).unwrap();
        assert_eq!(segs.len(), 1);
        match &segs[0] {
            Segment::Container { level, path, children, .. } => {
                assert_eq!(*level, 0);
                assert_eq!(path, "content.style.outer");
                assert_eq!(children.len(), 2, "outer 含内层容器 + 尾部文本");
                match &children[0] {
                    Segment::Container { level, path, children, .. } => {
                        assert_eq!(*level, 1);
                        assert_eq!(path, "content.style.inner");
                        assert_eq!(children.len(), 1);
                        assert!(matches!(&children[0], Segment::Text(t) if t.trim() == "inner text"));
                    }
                    other => panic!("expected inner container, got {other:?}"),
                }
                assert!(matches!(&children[1], Segment::Text(t) if t.trim() == "outer text"));
            }
            other => panic!("expected container, got {other:?}"),
        }
    }

    #[test]
    fn unterminated_falls_back_to_plain() {
        // 找不到闭合：整段回退 Text，不吞到 EOF、不报错。
        let src = ":::content.style.foo\nnever closed\n";
        let segs = prescan(src, &parser()).unwrap();
        assert_eq!(segs.len(), 1);
        assert!(matches!(&segs[0], Segment::Text(_)));
    }

    #[test]
    fn code_block_shields_markers() {
        let src = "```\n:::content.style.foo\n```\nafter\n";
        let segs = prescan(src, &parser()).unwrap();
        assert!(matches!(&segs[0], Segment::Text(_)), "fence-internal ::: must not be a marker");
        assert!(!segs.iter().any(|s| matches!(s, Segment::Container { .. })));
    }

    #[test]
    fn disabled_code_block_strips_fences() {
        let mut p = parser();
        p.disabled_syntax = vec!["codeBlock".into()];
        let segs = prescan("```rust\nlet x = 1;\n```", &p).unwrap();
        let Segment::Text(t) = &segs[0] else { panic!("expected text") };
        assert!(!t.contains("```"), "fences stripped: {t}");
    }

    #[test]
    fn disabled_blockquote_strips_prefix() {
        let mut p = parser();
        p.disabled_syntax = vec!["blockquote".into()];
        let segs = prescan("> quoted\n> line2", &p).unwrap();
        let Segment::Text(t) = &segs[0] else { panic!("expected text") };
        assert!(!t.contains('>'), "prefix stripped: {t}");
    }

    #[test]
    fn disabled_unordered_list_strips_markers() {
        let mut p = parser();
        p.disabled_syntax = vec!["unorderedList".into()];
        let segs = prescan("- item\n* other", &p).unwrap();
        let Segment::Text(t) = &segs[0] else { panic!("expected text") };
        assert!(!t.lines().any(|l| l.starts_with("- ") || l.starts_with("* ")), "markers stripped: {t}");
    }

    #[test]
    fn unsafe_path_segment_is_rejected() {
        // UNSAFE_PATH_SEGMENT_SET 的防护：`..` 上跳必须拒绝。
        let src = ":::content..secret=x\nb\n:::\n";
        assert!(prescan(src, &parser()).is_err(), "`..` path segment must be rejected");
    }
}
