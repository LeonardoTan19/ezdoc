//! 块级预扫描（spec §8 第 1 层）：comrak 不认识 `:::`，需先把容器区间切出来，
//! 把内容递归喂回；`disabledSyntax` 并入这里。

use crate::engine::rule::ParserConfig;

#[derive(Debug, PartialEq)]
pub enum Segment {
    Text(String),
    /// `:::` 容器。rules 是 v0.1 语义的多规则（每 `path: value` 一条，path 已 canonical）。
    Container {
        level: u8,
        rules: Vec<(String, String)>,
        children: Vec<Segment>,
    },
}

#[derive(Debug)]
pub enum PrescanError {
    // 缺闭合的容器按设计回退 Text（findings §6.1），不是错误，故无对应变体。
    // 字段经 emit 层 `{e:?}` 进错误信息（dead_code 分析有意忽略 Debug derive）。
    #[allow(dead_code)]
    InvalidDescriptor(String),
}

/// 从 TS local-style-patterns 搬：`{__proto__, prototype, constructor}`。
/// 比 TS 多 `..`（格式 pattern 已排除，这里更严）与空段（`content..secret` 的 `..` 语义）。
const UNSAFE_PATH_SEGMENT_SET: &[&str] = &["..", "constructor", "prototype", "__proto__"];

/// path 是否直接 valid（镜像 TS validateLocalStyleTargetPath + pattern）：
/// `content.` 前缀、至少两段、每段 `[a-zA-Z_][\w]*`、无 unsafe 段。
fn canonical_if_valid(path: &str) -> Option<String> {
    if !path.starts_with("content.") {
        return None;
    }
    let segments: Vec<&str> = path.split('.').collect();
    if segments.len() < 2 {
        return None;
    }
    for seg in &segments {
        if seg.is_empty() || UNSAFE_PATH_SEGMENT_SET.contains(seg) {
            return None;
        }
        let mut chars = seg.chars();
        let Some(first) = chars.next() else {
            return None;
        };
        if !(first.is_ascii_alphabetic() || first == '_') {
            return None;
        }
        if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return None;
        }
    }
    Some(path.to_owned())
}

/// path 解析（镜像 TS resolveLocalStyleTargetPath + resolveCanonicalLocalStylePath）：
/// 1. 先做安全边界：key 任一 unsafe 段（空段/`..`/UNSAFE_SET）→ Err，绝不静默跳过；
/// 2. 直接 valid → Some；3. 别名 → target canonical；4. 含 `.` 的 key 补 `content.`。
/// 解析全失败（safe-but-unresolvable）→ Ok(None)（静默跳过，镜像 TS 返回 null）。
fn resolve_path(key: &str, parser: &ParserConfig) -> Result<Option<String>, PrescanError> {
    let key = key.trim();
    if key
        .split('.')
        .any(|seg| seg.is_empty() || UNSAFE_PATH_SEGMENT_SET.contains(&seg))
    {
        return Err(PrescanError::InvalidDescriptor(key.to_owned()));
    }
    if let Some(p) = canonical_if_valid(key) {
        return Ok(Some(p));
    }
    if let Some(target) = parser.local_style_aliases.get(key) {
        if let Some(p) = canonical_if_valid(target) {
            return Ok(Some(p));
        }
    }
    if key.contains('.') {
        if let Some(p) = canonical_if_valid(&format!("content.{key}")) {
            return Ok(Some(p));
        }
    }
    Ok(None)
}

/// value 剥单/双引号（镜像 TS normalizeLocalStyleValue 的引号处理）。
fn strip_quotes(value: &str) -> String {
    let v = value.trim();
    let bytes = v.as_bytes();
    let quoted =
        (v.starts_with('\'') && v.ends_with('\'')) || (v.starts_with('"') && v.ends_with('"'));
    if quoted && bytes.len() >= 2 {
        v[1..v.len() - 1].trim().to_owned()
    } else {
        v.to_owned()
    }
}

/// 解析 descriptor 为规则列表（v0.1 语义，P4）：
/// `:::a: 1; b: 2` → [("content.a", "1"), ("content.b", "2")]。
/// 按 `;`/`；` 切多规则；每规则首个 `:`/`：` 切 path/value。
fn parse_rules(desc: &str, parser: &ParserConfig) -> Result<Vec<(String, String)>, PrescanError> {
    let mut rules = Vec::new();
    for segment in desc.split([';', '；']) {
        let segment = segment.trim();
        if segment.is_empty() {
            continue;
        }
        // 无 `:`/`：` 分隔：v0.1 视为无效规则静默跳过（容器结构保留，rules 可能空）。
        let Some(sep) = segment.find([':', '：']) else {
            continue;
        };
        let key = &segment[..sep];
        let value = &segment[sep + 1..];
        // safe-but-unresolvable → None，静默跳过该规则（容器结构保留）。
        if let Some(path) = resolve_path(key, parser)? {
            rules.push((path, strip_quotes(value)));
        }
    }
    Ok(rules)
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
            let rules = parse_rules(desc, parser)?;
            let (content, closed, end) = collect_container(&lines, i + 1);
            if !closed {
                // 缺闭合：从开行到 EOF 整体回退 Text（不吞到 EOF 之外，也不报错）。
                text_buf.push_str(&lines[i..].join("\n"));
                text_buf.push('\n');
                break;
            }
            flush_text(&mut text_buf, &mut segments);
            let inner = scan(&content.join("\n"), level + 1, parser)?;
            segments.push(Segment::Container {
                level,
                rules,
                children: inner,
            });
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
    use crate::engine::rule::ParserConfig;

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
        // v0.1 语法：`path: value`（冒号分隔，P4）
        let src = "before\n:::content.style.foo: red\ninside\n:::\nafter\n";
        let segs = prescan(src, &parser()).unwrap();
        assert_eq!(segs.len(), 3);
        match &segs[1] {
            Segment::Container { rules, .. } => {
                assert_eq!(
                    rules,
                    &vec![("content.style.foo".to_owned(), "red".to_owned())]
                );
            }
            other => panic!("expected container, got {other:?}"),
        }
    }

    #[test]
    fn multiple_semicolon_separated_rules() {
        // v0.1 多规则：`;` 分隔多个 `path: value`（35 用例 312 行同款）
        let src = ":::content.body.paragraph.indent: 0em; content.style.colors.text: '#ff0000'\n内容\n:::\n";
        let segs = prescan(src, &parser()).unwrap();
        let Segment::Container { rules, .. } = &segs[0] else {
            panic!("expected container")
        };
        assert_eq!(rules.len(), 2);
        assert_eq!(
            rules[0],
            ("content.body.paragraph.indent".to_owned(), "0em".to_owned())
        );
        assert_eq!(
            rules[1],
            ("content.style.colors.text".to_owned(), "#ff0000".to_owned())
        );
    }

    #[test]
    fn unqualified_path_gets_content_prefix() {
        // 无 `content.` 前缀但含 `.` → 补前缀（35 用例 192 行 `h2.style.size` 同款）
        let src = ":::h2.style.size: 14pt\n## 标题\n:::\n";
        let segs = prescan(src, &parser()).unwrap();
        let Segment::Container { rules, .. } = &segs[0] else {
            panic!("expected container")
        };
        assert_eq!(
            rules,
            &vec![("content.h2.style.size".to_owned(), "14pt".to_owned())]
        );
    }

    #[test]
    fn alias_is_resolved_through_local_style_aliases() {
        // 别名（35 用例 225 行 `bodyIndent` 同款）：走 local_style_aliases
        let mut p = parser();
        p.local_style_aliases
            .insert("bodyIndent".into(), "content.body.paragraph.indent".into());
        let src = ":::bodyIndent: 1em\n段落\n:::\n";
        let segs = prescan(src, &p).unwrap();
        let Segment::Container { rules, .. } = &segs[0] else {
            panic!("expected container")
        };
        assert_eq!(
            rules,
            &vec![("content.body.paragraph.indent".to_owned(), "1em".to_owned())]
        );
    }

    #[test]
    fn unresolvable_descriptor_is_skipped() {
        // safe-but-unresolvable：`bodyIndent` 无别名、无 `.` → 静默跳过，容器结构保留、rules 空。
        let src = ":::bodyIndent: 0em\n段落\n:::\n";
        let segs = prescan(src, &parser()).unwrap();
        assert_eq!(segs.len(), 1);
        let Segment::Container {
            rules, children, ..
        } = &segs[0]
        else {
            panic!("expected container")
        };
        assert!(
            rules.is_empty(),
            "unresolvable rule must be skipped: {rules:?}"
        );
        assert_eq!(children.len(), 1);
    }

    #[test]
    fn nesting_is_supported() {
        let src =
            ":::content.style.outer\n:::content.style.inner\ninner text\n:::\nouter text\n:::\n";
        let segs = prescan(src, &parser()).unwrap();
        assert!(matches!(&segs[0], Segment::Container { children, .. } if children.len() == 2));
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
        assert!(
            matches!(&segs[0], Segment::Text(_)),
            "fence-internal ::: must not be a marker"
        );
        assert!(!segs.iter().any(|s| matches!(s, Segment::Container { .. })));
    }

    #[test]
    fn disabled_code_block_strips_fences() {
        let mut p = parser();
        p.disabled_syntax = vec!["codeBlock".into()];
        let segs = prescan("```rust\nlet x = 1;\n```", &p).unwrap();
        let Segment::Text(t) = &segs[0] else {
            panic!("expected text")
        };
        assert!(!t.contains("```"), "fences stripped: {t}");
    }

    #[test]
    fn disabled_blockquote_strips_prefix() {
        let mut p = parser();
        p.disabled_syntax = vec!["blockquote".into()];
        let segs = prescan("> quoted\n> line2", &p).unwrap();
        let Segment::Text(t) = &segs[0] else {
            panic!("expected text")
        };
        assert!(!t.contains('>'), "prefix stripped: {t}");
    }

    #[test]
    fn disabled_unordered_list_strips_markers() {
        let mut p = parser();
        p.disabled_syntax = vec!["unorderedList".into()];
        let segs = prescan("- item\n* other", &p).unwrap();
        let Segment::Text(t) = &segs[0] else {
            panic!("expected text")
        };
        assert!(
            !t.lines()
                .any(|l| l.starts_with("- ") || l.starts_with("* ")),
            "markers stripped: {t}"
        );
    }

    #[test]
    fn unsafe_path_segment_is_rejected() {
        // UNSAFE_PATH_SEGMENT_SET 的防护：`..` 上跳必须拒绝。
        // 用 v0.1 冒号语法（`=` 是 v0.0 遗留，v0.1 无分隔规则会静默跳过、不走路径校验）。
        let src = ":::content..secret: x\nb\n:::\n";
        assert!(
            prescan(src, &parser()).is_err(),
            "`..` path segment must be rejected"
        );
    }
}
