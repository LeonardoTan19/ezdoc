//! `:::` 块容器糖：descriptor 解析（从 prescan.rs 整体搬入）+ `#let
//! ezdoc-local` 序言定义（本方案首次真正落地，docs §7）。
//!
//! descriptor 语义不变：`;`/`；` 分隔多规则，每规则 `:`/`：` 切 path/value；
//! path 解析（canonical 校验、`local_style_aliases` 别名、`content.` 补前缀、
//! UNSAFE 段拒绝）整体沿用 prescan.rs 现有实现。

use super::{BlockSugar, RewriteError};
use crate::engine::markdown::events::EzdocEvent;
use crate::engine::rule::ParserConfig;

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
fn resolve_path(key: &str, parser: &ParserConfig) -> Result<Option<String>, RewriteError> {
    let key = key.trim();
    if key
        .split('.')
        .any(|seg| seg.is_empty() || UNSAFE_PATH_SEGMENT_SET.contains(&seg))
    {
        return Err(RewriteError::InvalidDescriptor(key.to_owned()));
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

/// 解析 descriptor 为规则列表（v0.1 语义）：
/// `:::a: 1; b: 2` → [("content.a", "1"), ("content.b", "2")]。
/// 按 `;`/`；` 切多规则；每规则首个 `:`/`：` 切 path/value。
fn parse_rules(desc: &str, parser: &ParserConfig) -> Result<Vec<(String, String)>, RewriteError> {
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

/// v1 的 `#let ezdoc-local` 定义（docs §7）。
///
/// 实现：按 path 后缀映射到 `set text` / `set par` / `set align` 的局部 scope。
/// v1 只覆盖内置规则实际用到的 path 子集；未知 path 走 `ezdoc-unknown` 兜底
/// （输出醒目诊断文本，不失败），对齐 docs §11「未知 path 走 ezdoc-unknown
/// 同类兜底」的承诺。
///
/// 长度/数字类 value 经 `ezdoc-local-eval`（`eval`）求值转成 Typst 值。非法
/// value（如 `garbage(`）会让 eval 在编译期报错、该文档编译失败：Typst 0.15
/// 已移除 `try`（探针实证 `unknown variable: try`），文档内无法捕获 eval 错误。
/// 这不是 v1 的兜底缺口 —— 文档侧承诺的只有 path 兜底，value 合法性等价于
/// 手写 Typst 的编译期校验，非法即报错，不静默吞。
///
/// `ezdoc-unknown` 的定义在 preamble 层恒发（见 preamble/mod.rs），这里只保证
/// 被引用。
const EZDOC_LOCAL_DEFINITION: &str = r#"#let ezdoc-local-eval(value) = eval(value)
#let ezdoc-local(path, value, body) = {
  if path.ends-with("paragraph.indent") {
    set par(first-line-indent: (amount: ezdoc-local-eval(value), all: true))
    body
  } else if path.ends-with("paragraph.spacing.lineHeight") {
    set par(leading: ezdoc-local-eval(value))
    body
  } else if path.ends-with("paragraph.align") {
    if value == "justify" {
      set par(justify: true)
      body
    } else if value == "left" {
      set align(left)
      body
    } else if value == "center" {
      set align(center)
      body
    } else if value == "right" {
      set align(right)
      body
    } else {
      ezdoc-unknown("invalid local-style align: " + value)
      body
    }
  } else if path.ends-with("style.size") {
    set text(size: ezdoc-local-eval(value))
    body
  } else if path.ends-with("style.weight") {
    set text(weight: ezdoc-local-eval(value))
    body
  } else if path.ends-with("style.colors.text") {
    set text(fill: rgb(value))
    body
  } else if path.ends-with("style.colors.background") {
    set text(background: rgb(value))
    body
  } else {
    ezdoc-unknown("local-style: " + path)
    body
  }
}
"#;

/// `:::` 块容器糖。v1 唯一块糖，兜底全收：任何非空 descriptor 都走
/// `parse_rules`，不归本糖管的「其他块糖」形态 v1 不存在。
pub struct LocalStyleSugar;

impl BlockSugar for LocalStyleSugar {
    fn parse_descriptor(
        &self,
        desc: &str,
        parser: &ParserConfig,
    ) -> Result<Option<EzdocEvent>, RewriteError> {
        // rules 为空（safe-but-unresolvable）仍发容器事件，emitter 侧只透传 children，
        // 同 v0.1「空 rules 只发 children」。
        let rules = parse_rules(desc, parser)?;
        Ok(Some(EzdocEvent::ContainerStart { rules }))
    }

    fn preamble_definitions(&self) -> Option<String> {
        Some(EZDOC_LOCAL_DEFINITION.to_owned())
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

    fn rules(desc: &str) -> Vec<(String, String)> {
        parse_rules(desc, &parser()).expect("desc 必须可解析")
    }

    #[test]
    fn pair_is_recognized() {
        assert_eq!(
            rules("content.style.foo: red"),
            vec![("content.style.foo".to_owned(), "red".to_owned())]
        );
    }

    #[test]
    fn multiple_semicolon_separated_rules() {
        // `;` 与全角 `；` 都能分隔多规则。
        let out = rules("content.a: 1; content.b: 2；content.c: 3");
        assert_eq!(out.len(), 3);
        assert_eq!(out[0], ("content.a".to_owned(), "1".to_owned()));
        assert_eq!(out[1], ("content.b".to_owned(), "2".to_owned()));
        assert_eq!(out[2], ("content.c".to_owned(), "3".to_owned()));
    }

    #[test]
    fn unqualified_path_gets_content_prefix() {
        assert_eq!(
            rules("body.paragraph.indent: 0em"),
            vec![("content.body.paragraph.indent".to_owned(), "0em".to_owned())]
        );
    }

    #[test]
    fn alias_is_resolved_through_local_style_aliases() {
        let mut p = parser();
        p.local_style_aliases.insert(
            "indent".to_owned(),
            "content.body.paragraph.indent".to_owned(),
        );
        let out = parse_rules("indent: 2em", &p).unwrap();
        assert_eq!(
            out,
            vec![("content.body.paragraph.indent".to_owned(), "2em".to_owned())]
        );
    }

    #[test]
    fn unresolvable_descriptor_is_skipped() {
        // safe-but-unresolvable（单段、无别名、无 `content.` 前缀）→ 规则静默跳过。
        assert!(rules("justword: 1").is_empty());
    }

    #[test]
    fn unsafe_path_segment_is_rejected() {
        // descriptor 解析阶段的硬失败：unsafe 段（`..` 空段 / `__proto__` 等）→
        // Err(InvalidDescriptor)，安全语义不降级（docs §6.4）。
        for bad in [
            "content..secret: 1",
            "content.__proto__.x: 1",
            "content.constructor.x: 1",
            "content.prototype.x: 1",
        ] {
            let r = parse_rules(bad, &parser());
            assert!(
                matches!(r, Err(RewriteError::InvalidDescriptor(_))),
                "{bad} 必须硬拒绝"
            );
        }
    }

    #[test]
    fn value_quotes_are_stripped() {
        assert_eq!(
            rules("content.style.colors.text: '#ff0000'"),
            vec![("content.style.colors.text".to_owned(), "#ff0000".to_owned())]
        );
    }

    #[test]
    fn rule_without_separator_is_skipped() {
        // 无 `:`/`：` 分隔：v0.1 视为无效规则静默跳过（容器结构保留）。
        assert_eq!(
            rules("content.a: 1; justtext"),
            vec![("content.a".to_owned(), "1".to_owned())]
        );
    }
}
