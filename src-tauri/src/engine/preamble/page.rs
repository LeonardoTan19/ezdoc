//! `PageConfig` + `PaginationConfig` → `#set page(…)`。

use super::expression::{compile_page_expression, ExprError};
use super::value::{
    css_color_to_typst, css_length_to_typst, font_stack_to_typst, number_literal,
    split_number_unit, LengthContext, ValueError,
};
use crate::engine::rule::{PageConfig, PaginationConfig};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreambleError {
    Value(ValueError),
    Expression(ExprError),
    /// 页码模板里的 `{...}` 没有闭合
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

/// 页码模板 → Typst content 表达式序列。
///
/// `— {currentPage} —` → `[— ] + [#ezdoc-num-page(here().page(), "arabic")] + [ —]`
///
/// 占位符内是表达式，外是字面文本。必须用 `+` 连接（逗号会构造数组）；
/// `ezdoc-num-page` 返回 `str`，占位符侧用 `[#…]` 包成 content 再拼接。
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
        // 空模板：发一个空 content 块，别发空字符串（`[]` 合法，`` 不是表达式）
        return Ok("[]".to_owned());
    }
    Ok(parts.join(" + "))
}

/// 模板里的字面文本进 Typst content 块，只需转义会破坏块结构的字符。
/// 正文的完整转义在 TS 侧 `typst-escape.ts`（Phase 4），这里是独立的小范围。
fn escape_bracket_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        // 反引号开 raw 块，不转义会把 content 块劈成 raw 文本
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
    // v0.1 `resolvePageDimensions`：landscape 时交换宽高（dimensions 存的是
    // 纸的固有宽高，orientation 决定哪个尺寸上纸的哪一边）。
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

/// 把两个同单位的 Typst 长度字面量（如 "35mm" / "17mm"）按 `combine` 折算成
/// 单个字面量（如 "18mm"）。单位不一致时返回 `None`——两个长度单位不同无法
/// 直接相减/相加出一个字面量，调用方据此回退到算式形态（`a + b` / `-(a - b)`）。
/// 算式形态与折算形态对 Typst 等价，只是折算后更易读（brief Step 7/8 的选定形态）。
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
    // v0.1 语义：offset 从版心边缘量、向下为正。
    // top 锚点：dy = margin + offset（都向下）
    // bottom 锚点：dy = -(margin − offset)（向上为负）
    let dy = match vertical_anchor {
        "top" => fold_same_unit(&margin, &offset, |m, o| m + o)
            .unwrap_or_else(|| format!("{margin} + {offset}")),
        _ => fold_same_unit(&margin, &offset, |m, o| -(m - o))
            .unwrap_or_else(|| format!("-({margin} - {offset})")),
    };

    let style = pagination.number_style.as_deref().unwrap_or("arabic");

    // body 已是 content 序列（`[…] + [#ezdoc-num-page(…)] + […]`），故用
    // text(…)(body) 的调用形式直接把它作为参数传进去，不再套一层 content 块。
    let body = render_template(&pagination.format, style)?;
    // content 块里 `text(…)` 会被当字面文本解析（markup 没有隐式调用），`#text(…)`
    // 才是真正的函数调用；否则字体名里的 `_`（如 `仿宋_GB2312`）会被当作强调标记，
    // 解析成 "unclosed delimiter"（typst-syntax 0.15 实测）。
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
        // inside/outside 依赖页码奇偶，只能在 context 里判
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
    use crate::engine::rule::RuleConfig;

    fn gb_rule() -> RuleConfig {
        // Task 5 引入的同一份 fixture，避免手搓 RuleConfig
        let raw = include_str!("../../../../src/engine/schema/test/rule-config-full.yaml");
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
        // v0.1 resolvePageDimensions：orientation == "landscape" 时交换宽高。
        // fixture 的 dimensions 是 210mm×297mm，交换后 297mm×210mm。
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
        // vertical.offset 从版心边缘量、向下为正（v0.1 use-pagination-display 语义）；
        // Typst place(bottom) 从纸底量。35mm 边距 − 17mm 偏移 = 18mm，向上故取负。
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
        // 奇偶只能在 context 里判，故必须出现 calc.odd(here().page())
        assert!(out.contains("calc.odd(here().page())"), "{out}");
    }

    #[test]
    fn foreground_uses_hash_text_call() {
        // content 块里 `text(…)` 会被当字面文本解析（markup 没有隐式调用），
        // 且字体名 `仿宋_GB2312` 的 `_` 会被当作强调标记导致 "unclosed delimiter"。
        // 必须发 `#text(…)` 显式调用。回归：ezdoc#4 真实编译失败。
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
        // 签名与 Task 9 的 #let ezdoc-num-page(n, style) 对齐：两参
        assert!(out.contains("ezdoc-num-page(here().page(), \""), "{out}");
    }

    #[test]
    fn backtick_in_template_is_escaped() {
        // 反引号在 Typst 里开 raw 块，必须转义，否则字面文本会把 content 块劈开。
        let rule = gb_rule();
        let mut pagination = rule.pagination.expect("fixture has pagination");
        pagination.format = "第`x`页 {currentPage}".to_owned();
        let out = render_page_rule(&rule.page, &pagination, &ctx()).unwrap();
        assert!(out.contains("\\`"), "{out}");
        // 结构不被破坏：占位符仍是 content 化的函数调用
        assert!(out.contains("[#ezdoc-num-page(here().page(), "), "{out}");
    }

    #[test]
    fn dy_falls_back_to_algebraic_form_when_units_differ() {
        // schema 不约束 margin 与 offset 同单位；折算（fold_same_unit）只在
        // 同单位时适用，跨单位应回退到算式形态，且输出仍是合法 Typst。
        let rule = gb_rule();

        // bottom 锚点：margins.bottom = 35mm（fixture 默认），offset 换成 8pt。
        let mut bottom_pagination = rule.pagination.clone().expect("fixture has pagination");
        bottom_pagination.position.vertical.offset =
            crate::engine::rule::CssLength("8pt".to_owned());
        let out = render_page_rule(&rule.page, &bottom_pagination, &ctx()).unwrap();
        assert!(out.contains("dy: -(35mm - 8pt)"), "{out}");

        // top 锚点：margins.top = 37mm（fixture 默认），offset 同样换成 8pt。
        let mut top_pagination = rule.pagination.expect("fixture has pagination");
        top_pagination.position.vertical.anchor = "top".to_owned();
        top_pagination.position.vertical.offset = crate::engine::rule::CssLength("8pt".to_owned());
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
