//! `PageConfig` + `PaginationConfig` → `#set page(…)`。

use super::expression::{ExprError, compile_page_expression};
use super::value::{
    LengthContext, ValueError, css_color_to_typst, css_length_to_typst, font_stack_to_typst,
    number_literal, split_number_unit,
};
use ezdoc_rules::rule::{PageConfig, PaginationConfig};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreambleError {
    Value(ValueError),
    Expression(ExprError),
    /// The page-number template has an unclosed `{...}` placeholder.
    UnterminatedPlaceholder(String),
}

impl From<ValueError> for PreambleError {
    fn from(e: ValueError) -> Self {
        Self::Value(e)
    }
}

impl From<ExprError> for PreambleError {
    fn from(e: ExprError) -> Self {
        Self::Expression(e)
    }
}

impl fmt::Display for PreambleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Value(e) => write!(f, "{e}"),
            Self::Expression(e) => write!(f, "{e}"),
            Self::UnterminatedPlaceholder(t) => {
                write!(f, "unterminated placeholder in template: {t}")
            }
        }
    }
}

impl std::error::Error for PreambleError {}

/// Renders a page-number template as a Typst content expression joined with `+`.
fn render_template(format: &str, style: &str) -> Result<String, PreambleError> {
    let mut parts: Vec<String> = Vec::new();
    let mut literal = String::new();
    let mut rest = format;

    while let Some(open) = rest.find('{') {
        literal.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let close = after
            .find('}')
            .ok_or_else(|| PreambleError::UnterminatedPlaceholder(format.to_owned()))?;
        if !literal.is_empty() {
            parts.push(format!("[{}]", escape_bracket_text(&literal)));
            literal.clear();
        }
        let expr = compile_page_expression(&after[..close])?;
        parts.push(format!("[#ezdoc-num-page({expr}, \"{style}\")]"));
        rest = &after[close + 1..];
    }

    literal.push_str(rest);
    if !literal.is_empty() {
        parts.push(format!("[{}]", escape_bracket_text(&literal)));
    }

    if parts.is_empty() {
        // Empty template: emit `[]`, because an empty string is not a valid expression.
        return Ok("[]".to_owned());
    }
    Ok(parts.join(" + "))
}

/// Escapes characters that would break the Typst content block.
fn escape_bracket_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        // A backtick opens a raw block and would split the content block.
        if matches!(
            c,
            '\\' | '`' | '[' | ']' | '#' | '$' | '*' | '_' | '@' | '<' | '>'
        ) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

pub fn render_page_rule(
    page: &PageConfig,
    pagination: &PaginationConfig,
    ctx: &LengthContext,
) -> Result<String, PreambleError> {
    // Landscape swaps width and height because `dimensions` stores the paper's intrinsic size.
    let (width, height) = if page.orientation == "landscape" {
        (&page.dimensions.height.0, &page.dimensions.width.0)
    } else {
        (&page.dimensions.width.0, &page.dimensions.height.0)
    };

    let mut args = vec![
        format!("width: {}", css_length_to_typst(width, ctx)?.literal),
        format!("height: {}", css_length_to_typst(height, ctx)?.literal),
        format!(
            "margin: (top: {}, right: {}, bottom: {}, left: {})",
            css_length_to_typst(&page.margins.top.0, ctx)?.literal,
            css_length_to_typst(&page.margins.right.0, ctx)?.literal,
            css_length_to_typst(&page.margins.bottom.0, ctx)?.literal,
            css_length_to_typst(&page.margins.left.0, ctx)?.literal,
        ),
    ];

    if pagination.enabled {
        args.push(render_foreground(page, pagination, ctx)?);
    }

    Ok(format!("#set page({})\n", args.join(", ")))
}

/// Folds two same-unit lengths into one literal, returning `None` when units differ.
fn fold_same_unit(a: &str, b: &str, combine: fn(f64, f64) -> f64) -> Option<String> {
    let (a_val, a_unit) = split_number_unit(a)?;
    let (b_val, b_unit) = split_number_unit(b)?;
    if a_unit != b_unit {
        return None;
    }
    Some(format!(
        "{}{}",
        number_literal(combine(a_val, b_val)),
        a_unit
    ))
}

fn render_foreground(
    page: &PageConfig,
    pagination: &PaginationConfig,
    ctx: &LengthContext,
) -> Result<String, PreambleError> {
    let vertical_anchor = if pagination.position.vertical.anchor == "top" {
        "top"
    } else {
        "bottom"
    };
    let offset = css_length_to_typst(&pagination.position.vertical.offset.0, ctx)?.literal;
    let margin = match vertical_anchor {
        "top" => css_length_to_typst(&page.margins.top.0, ctx)?.literal,
        _ => css_length_to_typst(&page.margins.bottom.0, ctx)?.literal,
    };
    // The offset grows downward from the content edge, so a bottom anchor negates it.
    let dy = match vertical_anchor {
        "top" => fold_same_unit(&margin, &offset, |m, o| m + o)
            .unwrap_or_else(|| format!("{margin} + {offset}")),
        _ => fold_same_unit(&margin, &offset, |m, o| -(m - o))
            .unwrap_or_else(|| format!("-({margin} - {offset})")),
    };

    let style = pagination.number_style.as_deref().unwrap_or("arabic");

    // The body is already a content expression, so pass it directly as the `text(...)` argument.
    let body = render_template(&pagination.format, style)?;
    // `#text(...)` must be an explicit call, or underscores in font names become markup.
    let styled = format!(
        "#text(font: {}, size: {}, fill: {})[#({body})]",
        font_stack_to_typst(
            &pagination.style.fonts.latin_family,
            &pagination.style.fonts.cjk_family
        ),
        css_length_to_typst(&pagination.style.size.0, ctx)?.literal,
        css_color_to_typst(&pagination.style.colors.text)?,
    );

    Ok(match pagination.position.horizontal.anchor.as_str() {
        // inside/outside depend on page parity, which only `context` can evaluate.
        "inside" | "outside" => {
            let (odd, even) = if pagination.position.horizontal.anchor == "outside" {
                ("right", "left")
            } else {
                ("left", "right")
            };
            format!(
                "foreground: context place({vertical_anchor} + \
                 (if calc.odd(here().page()) {{ {odd} }} else {{ {even} }}), \
                 dy: {dy})[{styled}]"
            )
        }
        other => {
            let anchor = match other {
                "left" => "left",
                "right" => "right",
                _ => "center",
            };
            format!("foreground: context place({vertical_anchor} + {anchor}, dy: {dy})[{styled}]")
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ezdoc_rules::rule::RuleConfig;

    fn gb_rule() -> RuleConfig {
        let raw = include_str!("../../../../../src/engine/schema/test/rule-config-full.yaml");
        serde_yaml::from_str(raw).expect("fixture must deserialize")
    }

    fn ctx() -> LengthContext {
        LengthContext {
            root_font_size_pt: 16.0,
            content_width_pt: 442.204724409,
        }
    }

    #[test]
    fn emits_explicit_page_dimensions_and_margins() {
        let rule = gb_rule();
        let pagination = rule.pagination.expect("fixture has pagination");
        let out = render_page_rule(&rule.page, &pagination, &ctx()).unwrap();
        assert!(out.contains("width: 210mm"), "{out}");
        assert!(out.contains("height: 297mm"), "{out}");
        assert!(
            out.contains("margin: (top: 37mm, right: 26mm, bottom: 35mm, left: 28mm)"),
            "{out}"
        );
    }

    #[test]
    fn landscape_swaps_width_and_height() {
        let rule = gb_rule();
        let mut page = rule.page.clone();
        page.orientation = "landscape".to_owned();
        let pagination = rule.pagination.expect("fixture has pagination");
        let out = render_page_rule(&page, &pagination, &ctx()).unwrap();
        assert!(out.contains("width: 297mm"), "{out}");
        assert!(out.contains("height: 210mm"), "{out}");
    }

    #[test]
    fn bottom_page_number_offset_is_measured_from_paper_edge() {
        let rule = gb_rule();
        let pagination = rule.pagination.expect("fixture has pagination");
        let out = render_page_rule(&rule.page, &pagination, &ctx()).unwrap();
        assert!(out.contains("bottom + center"), "{out}");
        assert!(out.contains("dy: -18mm"), "{out}");
    }

    #[test]
    fn omits_foreground_when_pagination_disabled() {
        let rule = gb_rule();
        let mut pagination = rule.pagination.expect("fixture has pagination");
        pagination.enabled = false;
        let out = render_page_rule(&rule.page, &pagination, &ctx()).unwrap();
        assert!(!out.contains("foreground"), "{out}");
    }

    #[test]
    fn inside_outside_anchors_branch_on_page_parity() {
        let rule = gb_rule();
        let mut pagination = rule.pagination.expect("fixture has pagination");
        pagination.position.horizontal.anchor = "outside".to_owned();
        let out = render_page_rule(&rule.page, &pagination, &ctx()).unwrap();
        assert!(out.contains("calc.odd(here().page())"), "{out}");
    }

    #[test]
    fn foreground_uses_hash_text_call() {
        // Without `#`, `text(...)` is literal markup and breaks on the font name's underscore.
        let rule = gb_rule();
        let pagination = rule.pagination.expect("fixture has pagination");
        let out = render_page_rule(&rule.page, &pagination, &ctx()).unwrap();
        assert!(
            out.contains("[#text(font:"),
            "foreground must be an explicit call: {out}"
        );
    }

    #[test]
    fn page_number_template_expression_is_compiled() {
        let rule = gb_rule();
        let mut pagination = rule.pagination.expect("fixture has pagination");
        pagination.format = "— {currentPage} —".to_owned();
        let out = render_page_rule(&rule.page, &pagination, &ctx()).unwrap();
        // The call matches `#let ezdoc-num-page(n, style)` with two arguments.
        assert!(out.contains("ezdoc-num-page(here().page(), \""), "{out}");
    }

    #[test]
    fn backtick_in_template_is_escaped() {
        // A backtick opens a raw block and must be escaped.
        let rule = gb_rule();
        let mut pagination = rule.pagination.expect("fixture has pagination");
        pagination.format = "第`x`页 {currentPage}".to_owned();
        let out = render_page_rule(&rule.page, &pagination, &ctx()).unwrap();
        assert!(out.contains("\\`"), "{out}");
        assert!(out.contains("[#ezdoc-num-page(here().page(), "), "{out}");
    }

    #[test]
    fn dy_falls_back_to_algebraic_form_when_units_differ() {
        // Different units fall back to the algebraic form, which is still valid Typst.
        let rule = gb_rule();

        let mut bottom_pagination = rule.pagination.clone().expect("fixture has pagination");
        bottom_pagination.position.vertical.offset = ezdoc_rules::rule::CssLength("8pt".to_owned());
        let out = render_page_rule(&rule.page, &bottom_pagination, &ctx()).unwrap();
        assert!(out.contains("dy: -(35mm - 8pt)"), "{out}");

        let mut top_pagination = rule.pagination.expect("fixture has pagination");
        top_pagination.position.vertical.anchor = "top".to_owned();
        top_pagination.position.vertical.offset = ezdoc_rules::rule::CssLength("8pt".to_owned());
        let out = render_page_rule(&rule.page, &top_pagination, &ctx()).unwrap();
        assert!(out.contains("dy: 37mm + 8pt"), "{out}");
    }

    #[test]
    fn rejects_injected_identifier_in_template() {
        let rule = gb_rule();
        let mut pagination = rule.pagination.expect("fixture has pagination");
        pagination.format = r#"{read("/etc/passwd")}"#.to_owned();
        assert!(render_page_rule(&rule.page, &pagination, &ctx()).is_err());
    }
}
