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

/// 序言拼接阶段。`assemble` 按阶段稳定排序 —— 依赖顺序是硬约束：
/// `#let` 函数定义必须排在所有 `#set` 之前（急求值，未定义会报
/// "unknown variable"），页规则先于正文/标题规则。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreambleStage {
    /// `#let` 函数定义（ezdoc-num-page / ezdoc-num-h）
    Definitions,
    /// `#set page(...)`
    Page,
    /// `#set text/par/align` 正文规则
    Content,
    /// `#set heading` / `#show heading`
    Headings,
}

/// 一段序言。多规则叠加（预设 + 覆盖）＝ 收集各规则源的 fragment 后交给
/// `assemble` 统一排序拼接；单规则退化为一组固定顺序的 fragment。
#[derive(Debug, Clone)]
pub struct PreambleFragment {
    pub stage: PreambleStage,
    pub code: String,
}

impl PreambleFragment {
    pub fn new(stage: PreambleStage, code: String) -> Self {
        Self { stage, code }
    }
}

/// 按阶段稳定排序后拼接成完整序言。同阶段内保持输入顺序（stable sort），
/// 叠加的多个规则源在阶段边界上天然收敛。
pub fn assemble(fragments: Vec<PreambleFragment>) -> String {
    let mut fragments = fragments;
    fragments.sort_by_key(|f| f.stage);
    let mut out = String::new();
    for f in fragments {
        out.push_str(&f.code);
    }
    out
}

/// 把各 render_* 聚合成一份 Typst 序言（spec §4：规则编译在 Rust）。
pub fn generate_preamble(config: &RuleConfig) -> Result<String, PreambleError> {
    // 版心宽 = 页面宽 − 左右边距；root font size = 正文字号；统一转 pt。
    // 此前 split_number_unit 只取数值不转单位（`210mm` 当 210pt），tracking 被
    // 压扁；mm/cm/in 转 pt，em/无单位按 root_font。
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

    // 全局 `#set text(cjk-latin-spacing: none)` 恒在最前兜底，其余交给 fragment
    // 按阶段排序。`#let` 定义必须最前：`#set page(foreground: …ezdoc-num-page…)`
    // 与 `#set heading(numbering: ezdoc-num-h)` 都是急求值，函数未定义会报错。
    let mut out = String::from("#set text(cjk-latin-spacing: none)\n");
    let fragments = vec![
        PreambleFragment::new(
            PreambleStage::Definitions,
            render_numbering_functions(&config.content, &config.parser, pagination),
        ),
        PreambleFragment::new(
            PreambleStage::Page,
            render_page_rule(&config.page, pagination, &ctx)?,
        ),
        PreambleFragment::new(
            PreambleStage::Content,
            render_body_rules(&config.content.body, &ctx)?,
        ),
        PreambleFragment::new(
            PreambleStage::Headings,
            render_heading_rules(&config.content, &config.parser, &ctx)?,
        ),
    ];
    out.push_str(&assemble(fragments));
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

    #[test]
    fn assemble_sorts_out_of_order_fragments_by_stage() {
        // 叠加多个规则源时 fragment 可能乱序，assemble 必须按阶段收敛：
        // #let 定义先于 #set page，正文规则先于标题规则。同阶段保持输入顺序。
        let out = assemble(vec![
            PreambleFragment::new(PreambleStage::Headings, "H".to_owned()),
            PreambleFragment::new(PreambleStage::Definitions, "D".to_owned()),
            PreambleFragment::new(PreambleStage::Content, "C".to_owned()),
            PreambleFragment::new(PreambleStage::Page, "P".to_owned()),
            PreambleFragment::new(PreambleStage::Headings, "H2".to_owned()),
        ]);
        assert_eq!(out, "DPCHH2");
    }

    #[test]
    fn generate_preamble_prepends_global_text_rule() {
        // 兜底 `#set text` 恒在最前，且 #let 定义紧随其后（急求值依赖）。
        // numbering 输出以查表 `#let ezdoc-num-table` 开头，故只断言 `#let `。
        let config = gb_rule();
        let out = generate_preamble(&config).unwrap();
        assert!(
            out.starts_with("#set text(cjk-latin-spacing: none)\n#let "),
            "{out}"
        );
    }
}
