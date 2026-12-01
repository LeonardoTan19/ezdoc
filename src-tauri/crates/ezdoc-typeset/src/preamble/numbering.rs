//! Formats numbers for headings and page numbers so both follow the same style rules.

use ezdoc_rules::rule::{ContentConfig, PaginationConfig, ParserConfig};
use std::collections::BTreeSet;

/// Largest value stored in a lookup table; larger values fall back to Arabic numerals.
pub const NUMBER_TABLE_LIMIT: i64 = 500;

/// Sentinel index meaning the level is unnumbered.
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

const ZH_HANS_DIGITS: [&str; 10] = ["零", "一", "二", "三", "四", "五", "六", "七", "八", "九"];
const ZH_HANT_DIGITS: [&str; 10] = ["零", "壹", "贰", "叁", "肆", "伍", "陆", "柒", "捌", "玖"];
const ZH_HANS_UNITS: [&str; 4] = ["", "十", "百", "千"];
const ZH_HANT_UNITS: [&str; 4] = ["", "拾", "佰", "仟"];
const SECTION_UNITS: [&str; 4] = ["", "万", "亿", "兆"];

/// Formats an integer by style, falling back to Arabic numerals for unknown styles.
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

/// Renders an integer as Chinese numerals, grouping digits into four-digit sections.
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

    // Collapses consecutive zeros and strips a trailing zero.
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

    // Turns a leading "one ten" into "ten" after zero folding.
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

/// Maps template placeholders to numbering styles; the placeholder name encodes the style.
const INDEX_PLACEHOLDERS: &[(&str, &str)] = &[
    ("{zhHansIndex}", "zhHans"),
    ("{zhHantIndex}", "zhHant"),
    ("{romanIndex}", "roman"),
    ("{arabicIndex}", "arabic"),
];

/// Default index template per level; h1 and h5+ are unnumbered.
fn default_index_style(level: u8) -> Option<&'static str> {
    match level {
        2 => Some("{zhHansIndex}"),
        3 => Some("{zhHansIndex}"),
        4 => Some("{arabicIndex}"),
        _ => None,
    }
}

/// Resolves the index template: parser styles first, then heading config, then the default.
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
        // h5 and beyond are unnumbered.
        _ => return None,
    };
    match &item.style.index {
        Some(None) => None,
        Some(Some(s)) => Some(s.as_str()),
        None => default_index_style(level),
    }
}

/// Splits a template into the text before and after its single placeholder, plus the style.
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

/// Escapes a number table entry as a Typst string literal.
fn typst_string(text: &str) -> String {
    let escaped = text.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

/// Emits the shared numbering functions used for page numbers and heading numbers.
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

    // Page numbers and headings share this function so their numbering stays consistent.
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
    use ezdoc_rules::rule::RuleConfig;
    use std::collections::BTreeMap;

    fn fixture() -> BTreeMap<String, Vec<String>> {
        let raw = include_str!("fixtures/number-fixture.json");
        serde_json::from_str(raw).expect("fixture must be valid JSON")
    }

    fn gb_rule() -> RuleConfig {
        let raw = include_str!("../../../../../src/engine/schema/test/rule-config-full.yaml");
        serde_yaml::from_str(raw).expect("fixture must deserialize")
    }

    fn pagination_of(rule: &RuleConfig) -> &PaginationConfig {
        rule.pagination.as_ref().expect("fixture has pagination")
    }

    #[test]
    fn matches_typescript_for_every_style_and_value() {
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
        // The table limit only applies inside Typst; the Rust formatter has no upper bound.
        assert_eq!(
            format_by_style(NUMBER_TABLE_LIMIT + 1, "zhHans"),
            "五百零一"
        );
        assert_eq!(
            format_by_style(NUMBER_TABLE_LIMIT + 1, "zhHant"),
            "伍佰零壹"
        );
        assert_eq!(format_by_style(NUMBER_TABLE_LIMIT + 1, "roman"), "DI");
    }

    #[test]
    fn unknown_style_falls_back_to_arabic() {
        assert_eq!(format_by_style(7, "klingon"), "7");
    }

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
        // Large values format without numeric overflow.
        assert_eq!(format_by_style(10_000, "zhHans"), "一万");
        assert_eq!(format_by_style(10_001, "zhHans"), "一万一");
    }

    #[test]
    fn defines_both_numbering_functions() {
        let rule = gb_rule();
        let out = render_numbering_functions(&rule.content, &rule.parser, pagination_of(&rule));
        assert!(out.contains("#let ezdoc-num-page("), "{out}");
        assert!(out.contains("#let ezdoc-num-h("), "{out}");
    }

    #[test]
    fn emits_lookup_tables_only_for_referenced_styles() {
        let rule = gb_rule();
        let out = render_numbering_functions(&rule.content, &rule.parser, pagination_of(&rule));
        // Arabic uses `str(n)`, so it needs no lookup table.
        assert!(!out.contains("arabic: ("), "{out}");
        // h2 uses zhHansIndex and h4 uses romanIndex, so both styles need tables.
        assert!(out.contains("zhHans: ("), "{out}");
        assert!(out.contains("roman: ("), "{out}");
        // zhHant is unreferenced, so it is not emitted.
        assert!(!out.contains("zhHant: ("), "{out}");
    }

    #[test]
    fn dispatches_heading_templates_by_level() {
        let rule = gb_rule();
        let out = render_numbering_functions(&rule.content, &rule.parser, pagination_of(&rule));
        // Typst takes one numbering function, so levels dispatch inside it.
        assert!(out.contains("let level = values.len()"), "{out}");
        assert!(out.contains("if level == 2"), "{out}");
        assert!(out.contains("else if level == 3"), "{out}");
        assert!(out.contains("else if level == 4"), "{out}");
        // The h2 literal suffix appears in the preamble.
        assert!(out.contains("、"), "{out}");
    }

    #[test]
    fn skips_levels_whose_index_is_disabled() {
        let mut rule = gb_rule();
        rule.content.h3.style.index = Some(Some(HEADING_INDEX_DISABLED_VALUE.to_owned()));
        rule.content.h4.style.index = Some(None);
        let out = render_numbering_functions(&rule.content, &rule.parser, pagination_of(&rule));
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
        let out = render_numbering_functions(&rule.content, &rule.parser, pagination_of(&rule));
        assert!(out.contains("第"), "{out}");
        assert!(out.contains("章"), "{out}");
    }

    #[test]
    fn defaults_to_builtin_heading_style_when_index_missing() {
        let mut rule = gb_rule();
        rule.parser.heading_styles = None;
        rule.content.h1.style.index = None;
        rule.content.h2.style.index = None;
        let out = render_numbering_functions(&rule.content, &rule.parser, pagination_of(&rule));
        assert!(out.contains("if level == 2"), "{out}");
        assert!(out.contains("zhHans"), "{out}");
        assert!(!out.contains("if level == 1"), "{out}");
    }

    #[test]
    fn extra_heading_levels_beyond_h4_are_not_numbered() {
        // h5 lives in the extra catchall and must stay out of `ezdoc-num-h`.
        let mut rule = gb_rule();
        rule.content
            .extra
            .get_mut("h5")
            .expect("fixture has h5")
            .style
            .index = Some(Some("{zhHansIndex}".to_owned()));
        let out = render_numbering_functions(&rule.content, &rule.parser, pagination_of(&rule));
        assert!(!out.contains("level == 5"), "{out}");
        assert!(!out.contains("level: 5"), "{out}");
    }

    #[test]
    fn table_limit_bound_is_emitted_so_typst_can_fall_back() {
        let rule = gb_rule();
        let out = render_numbering_functions(&rule.content, &rule.parser, pagination_of(&rule));
        assert!(out.contains(&NUMBER_TABLE_LIMIT.to_string()), "{out}");
    }
}
