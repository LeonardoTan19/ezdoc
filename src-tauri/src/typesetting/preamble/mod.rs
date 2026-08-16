pub mod content;
pub mod expression;
pub mod numbering;
pub mod page;
pub mod value;

use crate::typesetting::preamble::content::{render_body_rules, render_heading_rules};
use crate::typesetting::preamble::numbering::render_numbering_functions;
use crate::typesetting::preamble::page::{render_page_rule, PreambleError};
use crate::typesetting::preamble::value::{css_length_to_pt, split_number_unit, LengthContext};
use crate::typesetting::rule::{
    CssLength, PaginationAnchor, PaginationConfig, PaginationPositionConfig,
    PaginationStyleConfig, PaginationStyleColors, RuleConfig, TextFontConfig,
};

/// 配置缺省时用的「不启用页码」pagination。render_page_rule 只在 `enabled` 时
/// 发页码前景，所以其余字段取空值即可（规格 §4：规则编译在 Rust）。
fn disabled_pagination() -> PaginationConfig {
    PaginationConfig {
        enabled: false,
        format: String::new(),
        number_style: None,
        style: PaginationStyleConfig {
            fonts: TextFontConfig {
                latin_family: String::new(),
                cjk_family: String::new(),
                cn_quote_family: None,
                cn_book_title_family: None,
            },
            size: CssLength("12pt".into()),
            weight: 400,
            colors: PaginationStyleColors { text: String::new() },
        },
        position: PaginationPositionConfig {
            vertical: PaginationAnchor {
                anchor: "bottom".into(),
                offset: CssLength("0pt".into()),
            },
            horizontal: PaginationAnchor {
                anchor: "center".into(),
                offset: CssLength("0pt".into()),
            },
        },
    }
}

/// 把各 render_* 聚合成一份 Typst 序言（spec §4：规则编译在 Rust）。
pub fn generate_preamble(config: &RuleConfig) -> Result<String, PreambleError> {
    // 版心宽 = 页面宽 − 左右边距；root font size = 正文字号。都按绝对单位算
    // 长度 → pt 数值。**单位转换（用户实测 bug）**：之前 split_number_unit 直接取
    // 数值不转单位，`210mm` 当 210pt 用，content_width = 210−28−26 = 156pt（应 442pt），
    // tracking 变成 −10.43pt 每个字符压扁。mm/cm/in 转 pt；em/无单位按 root_font。
    fn pt_of(value: &str, root_font_pt: f64) -> Option<f64> {
        let (n, unit) = split_number_unit(value)?;
        // `em` / 无单位是相对单位，基准由调用方给（这里是根字号）；其余绝对单位
        // 交给 css_length_to_pt 统一换算，避免单位表出现第三份副本各自漂移。
        match unit {
            "em" | "" => Some(n * root_font_pt),
            _ => css_length_to_pt(
                value,
                &LengthContext { root_font_size_pt: root_font_pt, content_width_pt: 0.0 },
            ),
        }
    }
    let root_font_size_pt = pt_of(&config.content.body.style.size.0, 16.0).unwrap_or(16.0);
    let w = pt_of(&config.page.dimensions.width.0, root_font_size_pt).unwrap_or(0.0);
    let ml = pt_of(&config.page.margins.left.0, root_font_size_pt).unwrap_or(0.0);
    let mr = pt_of(&config.page.margins.right.0, root_font_size_pt).unwrap_or(0.0);
    let content_width_pt = w - ml - mr;
    let ctx = LengthContext { root_font_size_pt, content_width_pt };

    let disabled = disabled_pagination();
    let pagination = config.pagination.as_ref().unwrap_or(&disabled);

    let mut out = String::new();
    out.push_str("#set text(cjk-latin-spacing: none)\n");
    // #let 定义必须先于引用：`#set page(foreground: …ezdoc-num-page…)`、
    // `#set heading(numbering: ezdoc-num-h)` 都是急求值，函数未定义会报
    // "unknown variable"。foreground 里的 `context` 虽是惰性求值，但作用域
    // 仍以出现位置为准，所以定义放在最前最稳。
    out.push_str(&render_numbering_functions(&config.content, &config.parser, pagination));
    out.push_str(&render_page_rule(&config.page, pagination, &ctx)?);
    out.push_str(&render_body_rules(&config.content.body, &ctx)?);
    out.push_str(&render_heading_rules(&config.content, &config.parser, &ctx)?);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typesetting::rule::RuleConfig;

    /// 从共享 fixture 解析内置规则。preamble 各测试模块（content/page/numbering）
    /// 各自的 `fn gb_rule()` 也是这套模式；此处照抄，路径同 rule.rs:327 的 FULL 常量。
    fn gb_rule() -> RuleConfig {
        // 本文件在 src-tauri/src/typesetting/preamble/，比 rule.rs 深一级，需 4 个 ../。
        serde_json::from_str(
            include_str!("../../../../src/engine/schema/test/rule-config-full.json"),
        )
        .expect("fixture must parse")
    }

    #[test]
    fn preamble_includes_all_sections() {
        let config = gb_rule();
        let out = generate_preamble(&config).unwrap();
        assert!(out.contains("#set page("), "page rule: {out}");
        assert!(out.contains("#set text("), "text rule: {out}");
        assert!(out.contains("cjk-latin-spacing: none"), "cjk-latin-spacing: {out}");
        assert!(out.contains("#set heading(numbering: ezdoc-num-h)"), "heading numbering: {out}");
        assert!(out.contains("#let ezdoc-num-page("), "num page fn: {out}");
        assert!(out.contains("#let ezdoc-num-h("), "num h fn: {out}");
    }
}
