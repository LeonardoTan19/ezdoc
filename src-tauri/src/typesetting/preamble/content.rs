//! `ContentConfig` → `#set text` / `#set par` / `#show heading`。

use super::page::PreambleError;
use super::value::{
    css_color_to_typst, css_length_to_typst, font_stack_to_typst, number_literal,
    paragraph_spacing_to_typst, parse_line_height, split_number_unit, LengthContext, LineHeight,
    ValueError,
};
use crate::typesetting::rule::{ContentConfig, ContentItemConfig, ParserConfig};

/// CSS `line-height`（总行高）→ Typst `leading`（行盒空隙）。
///
/// 前提是调用方同时发出 `top-edge: 0.75em, bottom-edge: -0.25em` 把行盒
/// 钉成 1em。这是把 CSS 的总行高语义翻译成 Typst 的行间空隙语义的唯一
/// 可靠办法 —— 否则 leading 要减的是字体自身的 ascender + descender，
/// 那个值随字体变，规则无法移植。
pub fn line_height_to_leading(
    line_height: &str,
    font_size_pt: f64,
    ctx: &LengthContext,
) -> Result<String, ValueError> {
    // 单位语义交给 parse_line_height：相对单位（无单位/em/%）是字号倍数，
    // 绝对单位换算成 pt。此前这里自造 `LengthContext { content_width_pt: 0.0 }`
    // 并把 `root_font_size_pt` 写成本级字号，导致 `%` 算出 0pt、`rem` 用错基准。
    Ok(match parse_line_height(line_height, ctx)? {
        // 行盒钉成 1em，空隙 (m − 1)em
        LineHeight::Multiple(m) => format!("{}em", number_literal(m - 1.0)),
        LineHeight::Absolute(pt) => format!("{}pt", number_literal(pt - font_size_pt)),
    })
}

/// 每行字数 → Typst `tracking`（字符后附加间距）。
///
/// v0.1 用 CSS `calc()` 算 letter-spacing 达到同样效果。负值是正常的：
/// 16pt 的全宽 CJK 字形本身就比 28 字格宽。
pub fn chars_per_line_to_tracking(chars: f64, content_width_pt: f64, font_size_pt: f64) -> String {
    if chars <= 0.0 {
        return "0pt".to_owned();
    }
    format!("{}pt", number_literal(content_width_pt / chars - font_size_pt))
}

/// 一个 `ContentItemConfig.style` → `set text` 的参数列表。
/// 标题与正文共用，差别只在调用方把它包进 `set` 还是 `show … : set`。
fn text_args(item: &ContentItemConfig, ctx: &LengthContext) -> Result<Vec<String>, PreambleError> {
    let style = &item.style;
    let size = css_length_to_typst(&style.size.0, ctx)?;
    let (size_pt, _) = split_number_unit(&size)
        .ok_or_else(|| ValueError::Length(style.size.0.clone()))?;

    let mut args = vec![
        format!(
            "font: {}",
            font_stack_to_typst(&item.fonts.latin_family, &item.fonts.cjk_family)
        ),
        format!("size: {size}"),
        format!("weight: {}", style.weight),
        format!("fill: {}", css_color_to_typst(&style.colors.text)?),
        // 行盒钉成 1em，line_height_to_leading 的前提
        "top-edge: 0.75em".to_owned(),
        "bottom-edge: -0.25em".to_owned(),
        // Typst 默认插 1/4 em 中西文间距，会顶歪字格
        "cjk-latin-spacing: none".to_owned(),
    ];

    // chars_per_line 是三态 `Option<Option<u32>>`：缺省 / 显式 null / 值。
    // 只有值是"值"时才算字格；null 表示显式自然换行，同样不加 tracking。
    if let Some(chars) = item.paragraph.chars_per_line.flatten() {
        if chars > 0 {
            args.push(format!(
                "tracking: {}",
                chars_per_line_to_tracking(chars as f64, ctx.content_width_pt, size_pt)
            ));
        }
    }

    Ok(args)
}

/// `ContentItemConfig.paragraph` → `set par` 的参数列表。
fn par_args(item: &ContentItemConfig, ctx: &LengthContext) -> Result<Vec<String>, PreambleError> {
    let p = &item.paragraph;
    let size = css_length_to_typst(&item.style.size.0, ctx)?;
    let (size_pt, _) = split_number_unit(&size)
        .ok_or_else(|| ValueError::Length(item.style.size.0.clone()))?;

    let mut args = vec![
        format!(
            "leading: {}",
            line_height_to_leading(&p.spacing.line_height, size_pt, ctx)?
        ),
        // Typst 0.15 的 first-line-indent 默认 `all: false`：段落**紧跟标题/块元素**
        // 或位于文档开头时（ParSituation::First / Other）首行不缩进，只有连续段落
        // （Consecutive）缩进 —— 与 v0.1 的 `p { text-indent }`（每段都缩进）
        // 不一致，正文首段和标题后的首段会顶格。`all: true` 让所有段落的
        // 首行都缩进；amount 为 0 时（如标题 indent: 0em）本就无缩进，不受影响。
        format!(
            "first-line-indent: (amount: {}, all: true)",
            css_length_to_typst(&p.indent.0, ctx)?
        ),
    ];
    // CSS text-align → Typst。`justify` 是 `set par` 的参数；`center/right/left`
    // 是 `block` 的参数（Typst 的 `set par` **不支持 `align`**，见 block_args）。
    // 实测：`set par(align: center)` 报 `unexpected argument: align`。
    if p.align == "justify" {
        args.push("justify: true".to_owned());
    }
    Ok(args)
}

/// 段前后间距 → `block(above:, below:)`。`set par` 管不到这个。
fn block_spacing_args(
    item: &ContentItemConfig,
    ctx: &LengthContext,
) -> Result<Vec<String>, PreambleError> {
    let p = &item.paragraph;
    Ok(vec![
        format!(
            "above: {}",
            paragraph_spacing_to_typst(&p.spacing.before.0, &p.spacing.line_height, ctx)?
        ),
        format!(
            "below: {}",
            paragraph_spacing_to_typst(&p.spacing.after.0, &p.spacing.line_height, ctx)?
        ),
    ])
}

/// `block` 参数 = 段间距。**对齐不在这里**：Typst 的 `block` 不接受 `align`
/// 参数（`set par` 也不接受），水平对齐是独立的 `align` 元素，见
/// `align_set_statement`。曾经把 `align: center` 塞进 `block(...)` —— 那让
/// 每一个带 `align != justify` 标题的文档在 `show heading` 求值时直接编译失败
/// （`unexpected argument: align`），而 `show` 惰性求值使得不含标题的
/// smoke test 永远发现不了。
fn block_args(
    item: &ContentItemConfig,
    ctx: &LengthContext,
) -> Result<Vec<String>, PreambleError> {
    block_spacing_args(item, ctx)
}

/// CSS `text-align` 的 `left/center/right` → Typst `set align(...)`。
/// `justify` 不在此列：它是 `set par(justify: true)`，由 `par_args` 处理。
fn align_set_statement(item: &ContentItemConfig) -> Option<&'static str> {
    match item.paragraph.align.as_str() {
        "center" => Some("center"),
        "right" => Some("right"),
        "left" => Some("left"),
        _ => None,
    }
}

pub fn render_body_rules(
    body: &ContentItemConfig,
    ctx: &LengthContext,
) -> Result<String, PreambleError> {
    let mut out = String::new();
    out.push_str(&format!("#set text({})\n", text_args(body, ctx)?.join(", ")));
    out.push_str(&format!("#set par({})\n", par_args(body, ctx)?.join(", ")));
    if let Some(align) = align_set_statement(body) {
        out.push_str(&format!("#set align({align})\n"));
    }
    out.push_str(&format!(
        "#show par: set block({})\n",
        block_args(body, ctx)?.join(", ")
    ));
    Ok(out)
}

/// 收集该级标题的 (level, item)。命名的 h1–h4 之外，`extra` 里形如 `h5`/`h6`
/// 的键也是受支持的层级（镜像 v0.1 `resolveHeadingTargets` 的 `/^h(\d+)$/`
/// 匹配），非 `hN` 键（如 `note`）丢弃。
fn heading_targets(content: &ContentConfig) -> Vec<(u32, &ContentItemConfig)> {
    let mut targets = vec![
        (1, &content.h1),
        (2, &content.h2),
        (3, &content.h3),
        (4, &content.h4),
    ];
    for (key, item) in &content.extra {
        if let Some(level) = key
            .strip_prefix('h')
            .and_then(|n| n.parse::<u32>().ok())
            .filter(|l| *l >= 1)
        {
            targets.push((level, item));
        }
    }
    targets.sort_by_key(|(level, _)| *level);
    targets
}

pub fn render_heading_rules(
    content: &ContentConfig,
    parser: &ParserConfig,
    ctx: &LengthContext,
) -> Result<String, PreambleError> {
    let mut out = String::new();

    // spec §5：headingNumbering 为 false 时整个不 set
    if parser.heading_numbering {
        out.push_str("#set heading(numbering: ezdoc-num-h)\n");
    }

    for (level, item) in heading_targets(content) {
        let text = text_args(item, ctx)?.join(", ");
        let par = par_args(item, ctx)?.join(", ");
        let mut block = block_args(item, ctx)?;
        // spec §12：标题不与下文分离。段内孤行寡行仍无对等物。
        block.push("sticky: true".to_owned());

        // 对齐必须是 `set align(...)`，不能进 `block(...)` 的参数表。
        let align = align_set_statement(item)
            .map(|a| format!("set align({a})\n  "))
            .unwrap_or_default();

        // `#it.body` 丢掉了编号：`set heading(numbering:)` 生成的编号在
        // `it.body` 之外，自定义 `show heading` 必须自己拼回去。
        //
        // `block(...)` 的内容是**行内内容**（无 par 元素，布局时 par situation
        // 为 None），`set par(first-line-indent:)` 对它完全无效 —— h2/h3/h4 的
        // 2em 首行缩进会整行丢失（实测顶格）。把内容包进 `#par[...]` 让它成为
        // 真正的段落，`all: true` 的 first-line-indent 才落得到首行。
        out.push_str(&format!(
            "#show heading.where(level: {level}): it => {{\n  \
             set text({text})\n  \
             set par({par})\n  \
             {align}\
             block({})[#par[#if it.numbering != none [#counter(heading).display(it.numbering) ]#it.body]]\n\
             }}\n",
            block.join(", ")
        ));
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typesetting::rule::RuleConfig;

    fn gb_rule() -> RuleConfig {
        let raw = include_str!("../../../../src/engine/schema/test/rule-config-full.json");
        serde_json::from_str(raw).expect("fixture must deserialize")
    }

    fn ctx() -> LengthContext {
        LengthContext { root_font_size_pt: 16.0, content_width_pt: 442.204724409 }
    }

    // ─── 两处核心算术 ───────────────────────────────────────────────────────

    #[test]
    fn absolute_line_height_becomes_pitch_minus_one_em() {
        // 行盒钉成 1em 后：leading = 28.95pt − 16pt = 12.95pt
        assert_eq!(line_height_to_leading("28.95pt", 16.0, &ctx()).unwrap(), "12.95pt");
    }

    #[test]
    fn unitless_line_height_becomes_relative_leading() {
        // 1.5 倍行距 → 行盒 1em + 空隙 0.5em
        assert_eq!(line_height_to_leading("1.5", 16.0, &ctx()).unwrap(), "0.5em");
    }

    #[test]
    fn single_line_height_yields_zero_leading() {
        assert_eq!(line_height_to_leading("1", 16.0, &ctx()).unwrap(), "0em");
    }

    #[test]
    fn percent_line_height_is_relative_to_font_size_not_content_width() {
        // CSS `line-height: 150%` = 字号的 150%，**不是**版心宽的 150%。
        // 曾经走 css_length_to_typst 的 `%` 分支（版心宽百分比）且 ctx 里
        // content_width 被写死 0 → leading = 0 − 16 = −16pt → 基线距 0，整段叠死。
        assert_eq!(line_height_to_leading("150%", 16.0, &ctx()).unwrap(), "0.5em");
    }

    #[test]
    fn millimetre_line_height_converts_before_subtracting() {
        // css_length_to_typst 对 mm 原样返回，直接相减等于把 10mm 当 10pt 读，
        // 得到负 leading。10mm = 28.3465pt → leading = 12.3465pt。
        assert_eq!(
            line_height_to_leading("10mm", 16.0, &ctx()).unwrap(),
            "12.3465pt"
        );
    }

    #[test]
    fn rem_line_height_resolves_against_root_font_size() {
        // rem 是根字号的倍数。标题 22pt 时 1.5rem 仍是 1.5 × 16 = 24pt，
        // 不是 1.5 × 22 —— leading = 24 − 22 = 2pt。
        assert_eq!(line_height_to_leading("1.5rem", 22.0, &ctx()).unwrap(), "2pt");
    }

    #[test]
    fn em_line_height_stays_relative() {
        assert_eq!(line_height_to_leading("1.5em", 16.0, &ctx()).unwrap(), "0.5em");
    }

    #[test]
    fn chars_per_line_becomes_tracking() {
        // GB/T 9704：版心 156mm = 442.2047pt，28 字，16pt 字号
        // 442.204724409 / 28 − 16 = -0.20697pt，number_literal 四舍五入到 4 位 → -0.207pt
        // （负值正常：16pt 全宽字比字格宽）
        assert_eq!(
            chars_per_line_to_tracking(28.0, 442.204724409, 16.0),
            "-0.207pt"
        );
    }

    #[test]
    fn zero_chars_per_line_is_not_a_division_by_zero() {
        assert_eq!(chars_per_line_to_tracking(0.0, 442.0, 16.0), "0pt");
    }

    // ─── 正文与标题序言 ─────────────────────────────────────────────────────

    #[test]
    fn body_rules_pin_line_box_and_disable_cjk_latin_spacing() {
        let rule = gb_rule();
        let out = render_body_rules(&rule.content.body, &ctx()).unwrap();
        // Typst 默认在中西文之间插 1/4 em，会把 28 字格顶歪
        assert!(out.contains("cjk-latin-spacing: none"), "{out}");
        assert!(out.contains("top-edge: 0.75em"), "{out}");
        assert!(out.contains("bottom-edge: -0.25em"), "{out}");
    }

    #[test]
    fn body_rules_emit_par_from_paragraph_config() {
        let rule = gb_rule();
        let out = render_body_rules(&rule.content.body, &ctx()).unwrap();
        assert!(out.contains("#set par("), "{out}");
        assert!(out.contains("first-line-indent:"), "{out}");
        assert!(out.contains("justify:"), "{out}");
    }

    #[test]
    fn center_align_goes_to_set_align_not_par_or_block() {
        // fixture 的 h1 是 align: center。Typst 的 `set par` 和 `block(...)`
        // **都不接受 align**（各自报 `unexpected argument: align`）；水平对齐
        // 只能是独立的 `set align(...)`。旧断言验证了 par 那半句就假定 block
        // 接受，于是每个带标题的文档都编译失败 —— 见 engine.rs 的
        // compile_succeeds_for_every_heading_level。
        let rule = gb_rule();
        let par = par_args(&rule.content.h1, &ctx()).unwrap();
        assert!(
            !par.iter().any(|a| a.starts_with("align")),
            "set par must not carry align: {par:?}"
        );
        assert!(
            !par.iter().any(|a| a.starts_with("justify")),
            "par must not get justify for center: {par:?}"
        );
        let block = block_args(&rule.content.h1, &ctx()).unwrap();
        assert!(
            !block.iter().any(|a| a.starts_with("align")),
            "block must not carry align: {block:?}"
        );
        assert_eq!(align_set_statement(&rule.content.h1), Some("center"));

        // 序言里落成语句形态
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        assert!(out.contains("set align(center)"), "{out}");
        assert!(!out.contains("align: center"), "{out}");
    }

    #[test]
    fn justify_body_emits_no_set_align() {
        // justify 是 `set par(justify: true)`，不该同时发 `set align`。
        let rule = gb_rule();
        assert_eq!(align_set_statement(&rule.content.body), None);
        let out = render_body_rules(&rule.content.body, &ctx()).unwrap();
        assert!(!out.contains("#set align("), "{out}");
    }

    #[test]
    fn heading_rules_dispatch_per_level() {
        let rule = gb_rule();
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        for level in 1..=4 {
            assert!(
                out.contains(&format!("heading.where(level: {level})")),
                "level {level} missing from {out}"
            );
        }
    }

    #[test]
    fn heading_numbering_is_omitted_when_parser_disables_it() {
        let mut rule = gb_rule();
        rule.parser.heading_numbering = false;
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        // spec §5：headingNumbering 为 false 时整个不 set
        assert!(!out.contains("set heading(numbering"), "{out}");
    }

    #[test]
    fn heading_numbering_is_set_when_enabled() {
        let rule = gb_rule();
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        assert!(out.contains("#set heading(numbering: ezdoc-num-h)"), "{out}");
    }

    #[test]
    fn headings_are_sticky_to_following_content() {
        // spec §12：段内孤行寡行没有对等物，但"标题不与下文分离"可以用 sticky 顶上
        let rule = gb_rule();
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        assert!(out.contains("sticky: true"), "{out}");
    }

    #[test]
    fn extra_heading_levels_beyond_h4_render_their_own_rule() {
        // fixture 的 content.extra 里带 h5（catchall 捕获，见 rule.rs 的
        // catchall_captures_extra_heading_levels）。extra 键的顺序取决于
        // BTreeMap，只断言 level: 5 的 show 规则存在，不依赖顺序。
        let rule = gb_rule();
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        assert!(
            out.contains("heading.where(level: 5)"),
            "level 5 missing from {out}"
        );
    }

    #[test]
    fn non_heading_extra_keys_are_skipped() {
        let mut rule = gb_rule();
        // 塞一个非 hN 键（如 note），render 必须跳过而不是崩溃/当成层级
        let note = rule.content.h1.clone();
        rule.content.extra.insert("note".to_owned(), note);
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        assert!(!out.contains("level: 0"), "{out}");
        assert!(!out.contains("note"), "{out}");
        // h5 仍要正常出
        assert!(out.contains("heading.where(level: 5)"), "{out}");
    }

    #[test]
    fn h0_heading_key_is_skipped() {
        // v0.1 resolveHeadingTargets 拒绝 headingIndex < 1：h0 不能产出 level: 0
        let mut rule = gb_rule();
        let h0 = rule.content.h1.clone();
        rule.content.extra.insert("h0".to_owned(), h0);
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        assert!(!out.contains("heading.where(level: 0)"), "{out}");
        // h1–h4 与 extra 的 h5 不受影响
        assert!(out.contains("heading.where(level: 1)"), "{out}");
        assert!(out.contains("heading.where(level: 5)"), "{out}");
    }

    #[test]
    fn heading_show_rule_reconciles_numbering_outside_body() {
        // `set heading(numbering:)` 生成的编号在 it.body 之外，自定义 show
        // 必须自己拼回去，否则编号被静默吞掉（Task 12 的编译 smoke 验渲染结果）。
        let rule = gb_rule();
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        assert!(
            out.contains("#counter(heading).display(it.numbering)"),
            "numbering reconciliation missing from {out}"
        );
    }
}
