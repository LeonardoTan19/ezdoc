//! 编号格式化。D9 把标题编号从 TS token 处理搬到 Typst counter，
//! 标题与页码从此共用同一份实现 —— 这是编号规则一致性的唯一保证。
//!
//! TS 侧 `number-format-utils.ts` 仍在（表单校验用），但已不参与预览
//! 渲染路径；`number-fixture.json` 是它与本文件之间的契约。
//!
//! Phase 2 不 import typst crate，所以把 `toChinese` 的算法留在 Rust，用
//! 查表数组 + 索引函数在 Typst 侧落成编号。查表有上界 `NUMBER_TABLE_LIMIT`，
//! 超出由 Typst 侧 `ezdoc-num-page` 的守卫回落阿拉伯数字。

use crate::typesetting::rule::{ContentConfig, PaginationConfig, ParserConfig};
use std::collections::BTreeSet;

/// 查表上界。超出回落阿拉伯数字。
pub const NUMBER_TABLE_LIMIT: i64 = 500;

/// `heading-numbering.ts` 的哨兵值：index 等于它时该级不编号。
pub const HEADING_INDEX_DISABLED_VALUE: &str = "0lines";

const ROMAN_MAP: &[(i64, &str)] = &[
    (1000, "M"),
    (900, "CM"),
    (500, "D"),
    (400, "CD"),
    (100, "C"),
    (90, "XC"),
    (50, "L"),
    (40, "XL"),
    (10, "X"),
    (9, "IX"),
    (5, "V"),
    (4, "IV"),
    (1, "I"),
];

const ZH_HANS_DIGITS: [&str; 10] =
    ["零", "一", "二", "三", "四", "五", "六", "七", "八", "九"];
const ZH_HANT_DIGITS: [&str; 10] =
    ["零", "壹", "贰", "叁", "肆", "伍", "陆", "柒", "捌", "玖"];
const ZH_HANS_UNITS: [&str; 4] = ["", "十", "百", "千"];
const ZH_HANT_UNITS: [&str; 4] = ["", "拾", "佰", "仟"];
const SECTION_UNITS: [&str; 4] = ["", "万", "亿", "兆"];

/// 与 TS `formatByStyle` 逐值等价的格式化。入参是 `i64`，所以 TS 侧对
/// 非有限值 / 非整数的守卫（分别返回 `""` 与十进制字符串）在此无从触发 ——
/// 计数器的值永远是整数。`roman` 超出 1..=3999、`zhHans`/`zhHant` 的零与
/// 负数在下方各自处理。
pub fn format_by_style(value: i64, style: &str) -> String {
    match style {
        "roman" => to_roman(value),
        "zhHans" => to_chinese(value, &ZH_HANS_DIGITS, &ZH_HANS_UNITS),
        "zhHant" => to_chinese(value, &ZH_HANT_DIGITS, &ZH_HANT_UNITS),
        _ => value.to_string(),
    }
}

fn to_roman(value: i64) -> String {
    if value <= 0 || value > 3999 {
        return value.to_string();
    }
    let mut remain = value;
    let mut out = String::new();
    for (weight, symbol) in ROMAN_MAP {
        while remain >= *weight {
            out.push_str(symbol);
            remain -= weight;
        }
    }
    out
}

/// 照 `number-format-utils.ts` 的 `toChinese` 逐步搬。四位一节，
/// 节间补零，末尾去零，最后去掉前导"一十"。负数前置"负"。
fn to_chinese(value: i64, digits: &[&str; 10], units: &[&str; 4]) -> String {
    if value == 0 {
        return digits[0].to_owned();
    }

    let negative = value < 0;
    let text = value.abs().to_string();
    let padded_len = text.len().div_ceil(4) * 4;
    let padded = format!("{:0>width$}", text, width = padded_len);
    let sections: Vec<&str> = padded
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).expect("ascii digits"))
        .collect();

    let mut merged = String::new();
    let mut need_zero_between = false;

    for (index, section) in sections.iter().enumerate() {
        let section_value: i64 = section.parse().expect("ascii digits");
        let unit_index = sections.len() - index - 1;

        if section_value == 0 {
            need_zero_between = !merged.is_empty();
            continue;
        }

        if need_zero_between && !merged.ends_with(digits[0]) {
            merged.push_str(digits[0]);
        }

        let mut section_text = String::new();
        let mut zero_pending = false;
        for (digit_index, ch) in section.chars().enumerate() {
            let digit = ch.to_digit(10).expect("ascii digit") as usize;
            let pos = section.len() - digit_index - 1;

            if digit == 0 {
                if !section_text.is_empty() {
                    zero_pending = true;
                }
                continue;
            }

            if zero_pending && !section_text.is_empty() {
                section_text.push_str(digits[0]);
            }

            section_text.push_str(digits[digit]);
            section_text.push_str(units[pos]);
            zero_pending = false;
        }

        merged.push_str(&section_text);
        merged.push_str(SECTION_UNITS[unit_index]);
        need_zero_between = section.ends_with('0');
    }

    // 折叠连续零、去掉尾零 —— 对应 TS 的 replace(/零+/g, "零").replace(/零$/g, "")
    let zero = digits[0];
    let mut normalized = String::with_capacity(merged.len());
    for part in merged.split(zero) {
        if !normalized.is_empty() {
            normalized.push_str(zero);
        }
        normalized.push_str(part);
    }
    while normalized.ends_with(zero) {
        normalized.truncate(normalized.len() - zero.len());
    }
    if normalized.is_empty() {
        return digits[0].to_owned();
    }

    // "一十" → "十"，与 TS 一致（位置必须在折叠之后）
    let leading_one_ten = format!("{}{}", digits[1], units[1]);
    let stripped = normalized
        .strip_prefix(&leading_one_ten)
        .map(|rest| format!("{}{rest}", units[1]))
        .unwrap_or(normalized);

    if negative {
        format!("负{stripped}")
    } else {
        stripped
    }
}

/// 模板占位符 → numberStyle。占位符名字本身编码了风格，
/// 例如 `{zhHansIndex}` 用 zhHans，`{arabicIndex}` 用 arabic。
const INDEX_PLACEHOLDERS: &[(&str, &str)] = &[
    ("{zhHansIndex}", "zhHans"),
    ("{zhHantIndex}", "zhHant"),
    ("{romanIndex}", "roman"),
    ("{arabicIndex}", "arabic"),
];

/// 镜像 v0.1 `getDefaultHeadingStyle`。h2/h3/h4 有默认模板；h1 与 h5+ 不编号。
/// v0.1 的 h3 默认 `"  {zhHansIndex}"` 带两个前导空格缩进 hack，兜底时裁剪掉。
fn default_index_style(level: u8) -> Option<&'static str> {
    match level {
        2 => Some("{zhHansIndex}"),
        3 => Some("{zhHansIndex}"),
        4 => Some("{arabicIndex}"),
        _ => None,
    }
}

/// 取某级标题实际生效的 index 模板。
/// 解析顺序：`parser.headingStyles` 覆盖 `content.hN.style.index`；两者皆缺省
/// 时镜像 v0.1 `getDefaultHeadingStyle` 兜底。`content.hN.style.index` 的
/// 三态语义：缺省（外层 None）→ 兜底；显式 null（`Some(None)`）→ 明确不编号；
/// 值（`Some(Some(..))`）→ 用它。h5+ 不编号（镜像 v0.1 的 `level > 4 → continue`）。
fn effective_index<'a>(
    level: u8,
    content: &'a ContentConfig,
    parser: &'a ParserConfig,
) -> Option<&'a str> {
    let key = format!("h{level}");
    if let Some(from_parser) = parser.heading_styles.as_ref().and_then(|m| m.get(&key)) {
        return Some(from_parser.as_str());
    }
    let item = match level {
        1 => &content.h1,
        2 => &content.h2,
        3 => &content.h3,
        4 => &content.h4,
        // h5+ 不编号
        _ => return None,
    };
    match &item.style.index {
        Some(None) => None,
        Some(Some(s)) => Some(s.as_str()),
        None => default_index_style(level),
    }
}

/// 模板里出现的占位符 → 风格与前后字面文本。只支持单占位符模板。
fn split_template(template: &str) -> Option<(&str, &'static str, &str)> {
    for (placeholder, style) in INDEX_PLACEHOLDERS {
        if let Some(at) = template.find(placeholder) {
            let before = &template[..at];
            let after = &template[at + placeholder.len()..];
            return Some((before, style, after));
        }
    }
    None
}

/// Typst 字符串字面量转义。表里全是编号文本，只可能含引号与反斜杠。
fn typst_string(text: &str) -> String {
    let escaped = text.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

/// 生成 `ezdoc-num-table` / `ezdoc-num-page` / `ezdoc-num-h` 三个 Typst 函数。
///
/// - `ezdoc-num-table`：只为实际被引用的非 arabic 风格建表 —— arabic 用
///   `str(n)` 就够，建表会白占约 4KB 序言。
/// - `ezdoc-num-page(n, style)`：页码查表入口，超出 `NUMBER_TABLE_LIMIT`
///   或非表内风格回落 `str(n)`。
/// - `ezdoc-num-h(..nums)`：标题编号分派。Typst 的 `numbering` 只收一个函数，
///   逐级模板在这里按 `values.len()`（层级）分派。
pub fn render_numbering_functions<'a>(
    content: &'a ContentConfig,
    parser: &'a ParserConfig,
    pagination: &'a PaginationConfig,
) -> String {
    let mut styles: BTreeSet<&'a str> = BTreeSet::new();
    let page_style = pagination.number_style.as_deref().unwrap_or("arabic");
    if page_style != "arabic" {
        styles.insert(page_style);
    }

    let mut levels: Vec<(u8, &'a str, &'a str, &'a str)> = Vec::new();
    for level in 1..=4u8 {
        let Some(template) = effective_index(level, content, parser) else {
            continue;
        };
        if template == HEADING_INDEX_DISABLED_VALUE || template.is_empty() {
            continue;
        }
        let Some((before, style, after)) = split_template(template) else {
            continue;
        };
        if style != "arabic" {
            styles.insert(style);
        }
        levels.push((level, before, style, after));
    }

    let mut out = String::new();

    out.push_str("#let ezdoc-num-table = (\n");
    for style in &styles {
        let entries: Vec<String> = (1..=NUMBER_TABLE_LIMIT)
            .map(|n| typst_string(&format_by_style(n, style)))
            .collect();
        out.push_str(&format!("  {style}: ({}),\n", entries.join(", ")));
    }
    out.push_str(")\n");

    // 页码与标题共用这一个函数 —— 编号规则一致性的实现点（D9）
    out.push_str(&format!(
        "#let ezdoc-num-page(n, style) = {{\n  \
         if style == \"arabic\" or n < 1 or n > {NUMBER_TABLE_LIMIT} {{ str(n) }}\n  \
         else {{ ezdoc-num-table.at(style, default: ()).at(n - 1, default: str(n)) }}\n\
         }}\n"
    ));

    out.push_str(
        "#let ezdoc-num-h(..nums) = {\n  let values = nums.pos()\n  \
         let level = values.len()\n  let n = values.last()\n",
    );
    for (i, (level, before, style, after)) in levels.iter().enumerate() {
        let keyword = if i == 0 { "if" } else { "else if" };
        out.push_str(&format!(
            "  {keyword} level == {level} {{ {} + ezdoc-num-page(n, \"{style}\") + {} }}\n",
            typst_string(before),
            typst_string(after),
        ));
    }
    if levels.is_empty() {
        out.push_str("  \"\"\n");
    } else {
        out.push_str("  else { \"\" }\n");
    }
    out.push_str("}\n");

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typesetting::rule::RuleConfig;
    use std::collections::BTreeMap;

    fn fixture() -> BTreeMap<String, Vec<String>> {
        let raw = include_str!("../../../../src/engine/utils/test/number-fixture.json");
        serde_json::from_str(raw).expect("fixture must be valid JSON")
    }

    fn gb_rule() -> RuleConfig {
        let raw = include_str!("../../../../src/engine/schema/test/rule-config-full.json");
        serde_json::from_str(raw).expect("fixture must deserialize")
    }

    fn pagination_of(rule: &RuleConfig) -> &PaginationConfig {
        rule.pagination.as_ref().expect("fixture has pagination")
    }

    // ─── 逐值对照 ────────────────────────────────────────────────────────

    #[test]
    fn matches_typescript_for_every_style_and_value() {
        // spec §10：四种 numberStyle 全覆盖，逐值对照。
        // 编号规则不一致是违标级缺陷，不是观感问题。
        let fixture = fixture();
        for (style, expected) in &fixture {
            for n in 1..=NUMBER_TABLE_LIMIT {
                let want = &expected[n as usize];
                let got = format_by_style(n, style);
                assert_eq!(&got, want, "style={style} n={n}");
            }
        }
    }

    #[test]
    fn covers_all_four_styles() {
        let fixture = fixture();
        let mut styles: Vec<&str> = fixture.keys().map(String::as_str).collect();
        styles.sort_unstable();
        assert_eq!(styles, ["arabic", "roman", "zhHans", "zhHant"]);
    }

    #[test]
    fn values_beyond_the_table_still_format_correctly() {
        // 查表上界只在 Typst 运行时生效（ezdoc-num-page 的守卫）；Rust 侧
        // format_by_style 不设上界，始终给出该风格的完整文本。
        assert_eq!(format_by_style(NUMBER_TABLE_LIMIT + 1, "zhHans"), "五百零一");
        assert_eq!(format_by_style(NUMBER_TABLE_LIMIT + 1, "zhHant"), "伍佰零壹");
        assert_eq!(format_by_style(NUMBER_TABLE_LIMIT + 1, "roman"), "DI");
    }

    #[test]
    fn unknown_style_falls_back_to_arabic() {
        assert_eq!(format_by_style(7, "klingon"), "7");
    }

    // ─── 边界（fixture 1..500 未覆盖） ────────────────────────────────────

    #[test]
    fn roman_out_of_range_falls_back_to_decimal() {
        assert_eq!(format_by_style(0, "roman"), "0");
        assert_eq!(format_by_style(-1, "roman"), "-1");
        assert_eq!(format_by_style(3999, "roman"), "MMMCMXCIX");
        assert_eq!(format_by_style(4000, "roman"), "4000");
    }

    #[test]
    fn chinese_handles_zero_negative_and_large() {
        assert_eq!(format_by_style(0, "zhHans"), "零");
        assert_eq!(format_by_style(0, "zhHant"), "零");
        assert_eq!(format_by_style(-100, "zhHans"), "负一百");
        assert_eq!(format_by_style(-100, "zhHant"), "负壹佰");
        // 大数走字符串精度，不因数值溢出截断（含 TS 的不补零怪癖：10001 → 一万一）
        assert_eq!(format_by_style(10_000, "zhHans"), "一万");
        assert_eq!(format_by_style(10_001, "zhHans"), "一万一");
    }

    // ─── Typst 函数发射 ─────────────────────────────────────────────────

    #[test]
    fn defines_both_numbering_functions() {
        let rule = gb_rule();
        let out =
            render_numbering_functions(&rule.content, &rule.parser, pagination_of(&rule));
        assert!(out.contains("#let ezdoc-num-page("), "{out}");
        assert!(out.contains("#let ezdoc-num-h("), "{out}");
    }

    #[test]
    fn emits_lookup_tables_only_for_referenced_styles() {
        let rule = gb_rule();
        let out =
            render_numbering_functions(&rule.content, &rule.parser, pagination_of(&rule));
        // arabic 不需要查表（str(n) 即可），不该出现在表里
        assert!(!out.contains("arabic: ("), "{out}");
        // fixture 的 h2 用 zhHansIndex、h4 用 romanIndex —— 都该建表
        assert!(out.contains("zhHans: ("), "{out}");
        assert!(out.contains("roman: ("), "{out}");
        // 未被任何模板引用的风格（fixture 无 zhHant）不进序言
        assert!(!out.contains("zhHant: ("), "{out}");
    }

    #[test]
    fn dispatches_heading_templates_by_level() {
        let rule = gb_rule();
        let out =
            render_numbering_functions(&rule.content, &rule.parser, pagination_of(&rule));
        // Typst 的 numbering 只收一个函数，逐级模板要在函数里按层级分派
        assert!(out.contains("let level = values.len()"), "{out}");
        assert!(out.contains("if level == 2"), "{out}");
        assert!(out.contains("else if level == 3"), "{out}");
        assert!(out.contains("else if level == 4"), "{out}");
        // h2 的字面后缀 "、" 进序言
        assert!(out.contains("、"), "{out}");
    }

    #[test]
    fn skips_levels_whose_index_is_disabled() {
        let mut rule = gb_rule();
        // spec §5：index 为 null 或哨兵 "0lines" 时该级不编号
        rule.content.h3.style.index = Some(Some(HEADING_INDEX_DISABLED_VALUE.to_owned()));
        rule.content.h4.style.index = Some(None);
        let out =
            render_numbering_functions(&rule.content, &rule.parser, pagination_of(&rule));
        assert!(!out.contains("if level == 3"), "{out}");
        assert!(!out.contains("if level == 4"), "{out}");
    }

    #[test]
    fn parser_heading_styles_override_content_index() {
        let mut rule = gb_rule();
        rule.parser
            .heading_styles
            .as_mut()
            .expect("fixture has headingStyles")
            .insert("h2".to_owned(), "第{arabicIndex}章 ".to_owned());
        let out =
            render_numbering_functions(&rule.content, &rule.parser, pagination_of(&rule));
        assert!(out.contains("第"), "{out}");
        assert!(out.contains("章"), "{out}");
    }

    #[test]
    fn defaults_to_v01_heading_style_when_index_missing() {
        // 镜像 v0.1：headingStyles 与 content.index 都没有时走 getDefaultHeadingStyle
        let mut rule = gb_rule();
        rule.parser.heading_styles = None;
        rule.content.h1.style.index = None;
        rule.content.h2.style.index = None;
        let out =
            render_numbering_functions(&rule.content, &rule.parser, pagination_of(&rule));
        // h2 缺省兜底 → {zhHansIndex} 仍编号（v0.1 行为）
        assert!(out.contains("if level == 2"), "{out}");
        assert!(out.contains("zhHans"), "{out}");
        // h1 缺省不编号（getDefaultHeadingStyle(h1) == ""）
        assert!(!out.contains("if level == 1"), "{out}");
    }

    #[test]
    fn extra_heading_levels_beyond_h4_are_not_numbered() {
        // h5 落在 extra catchall 里；即使给它活跃模板，也不该出现在 ezdoc-num-h
        let mut rule = gb_rule();
        rule.content
            .extra
            .get_mut("h5")
            .expect("fixture has h5")
            .style
            .index = Some(Some("{zhHansIndex}".to_owned()));
        let out =
            render_numbering_functions(&rule.content, &rule.parser, pagination_of(&rule));
        assert!(!out.contains("level == 5"), "{out}");
        assert!(!out.contains("level: 5"), "{out}");
    }

    #[test]
    fn table_limit_bound_is_emitted_so_typst_can_fall_back() {
        let rule = gb_rule();
        let out =
            render_numbering_functions(&rule.content, &rule.parser, pagination_of(&rule));
        assert!(out.contains(&NUMBER_TABLE_LIMIT.to_string()), "{out}");
    }
}
