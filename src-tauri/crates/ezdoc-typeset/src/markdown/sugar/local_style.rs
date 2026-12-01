//! The `:::` block-container sugar: descriptor parsing plus the `ezdoc-local` preamble definition.
//! `;` or `；` separates rules, each split at its first `:` or `：` into path and value.
//! Paths are validated, alias-resolved, prefixed with `content.`, and unsafe ones rejected.

use super::{BlockSugar, RewriteError};
use crate::markdown::events::EzdocEvent;
use ezdoc_rules::rule::ParserConfig;

/// Path segments that are always rejected, including `..` and prototype-pollution names.
const UNSAFE_PATH_SEGMENT_SET: &[&str] = &["..", "constructor", "prototype", "__proto__"];

/// Returns the path if it is canonical: `content.` prefix, two or more segments and no unsafe ones.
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

/// Resolves a descriptor key to a canonical path, rejecting unsafe segments outright.
/// Tries the literal path, an alias, then a `content.` prefix; unresolvable keys yield `Ok(None)`.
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

/// Strips one matching pair of single or double quotes from a value.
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

/// Parses a descriptor into rules, splitting on `;` and each rule at its first `:`.
fn parse_rules(desc: &str, parser: &ParserConfig) -> Result<Vec<(String, String)>, RewriteError> {
    let mut rules = Vec::new();
    for segment in desc.split([';', '；']) {
        let segment = segment.trim();
        if segment.is_empty() {
            continue;
        }
        // A segment without a separator is skipped, though the container itself is kept.
        let Some(sep) = segment.find([':', '：']) else {
            continue;
        };
        let key = &segment[..sep];
        let value = &segment[sep + 1..];
        // Skip an unresolvable rule but still emit the container.
        if let Some(path) = resolve_path(key, parser)? {
            rules.push((path, strip_quotes(value)));
        }
    }
    Ok(rules)
}

/// The `ezdoc-local` definition mapping a path suffix to a local text, paragraph or align scope.
/// Unknown path suffixes fall back to `ezdoc-unknown`, printing a diagnostic instead of failing.
/// Values are evaluated with `eval`; an invalid value fails compilation since Typst has no `try`.
/// `ezdoc-unknown` itself is always defined in the preamble; this constant only references it.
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

/// The `:::` block-container sugar: the only block sugar, accepting every non-empty descriptor.
pub struct LocalStyleSugar;

impl BlockSugar for LocalStyleSugar {
    fn parse_descriptor(
        &self,
        desc: &str,
        parser: &ParserConfig,
    ) -> Result<Option<EzdocEvent>, RewriteError> {
        // Emit the container even when its rule list is empty; the emitter passes children through.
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
        // Both `;` and full-width `；` separate rules.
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
        // A single unresolvable segment is silently skipped.
        assert!(rules("justword: 1").is_empty());
    }

    #[test]
    fn unsafe_path_segment_is_rejected() {
        // An unsafe segment is a hard failure, so parsing returns `InvalidDescriptor`.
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
        // A rule with no separator is skipped.
        assert_eq!(
            rules("content.a: 1; justtext"),
            vec![("content.a".to_owned(), "1".to_owned())]
        );
    }
}
