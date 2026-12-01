//! CSS 值 → Typst 值：把 CSS 声明的值转成 Typst 表达式字面量。

use std::fmt;

/// 解析上下文相对单位所需的信息。两个字段都来自 `RuleConfig`（Task 8 复用）：
/// `root_font_size_pt` = `content.body.style.size`，
/// `content_width_pt` = 纸宽 − 左右页边距。
#[derive(Debug, Clone, Copy)]
pub struct LengthContext {
    pub root_font_size_pt: f64,
    pub content_width_pt: f64,
}

/// 已解析的 Typst 长度。`literal` 可直接拼进源码；`value_pt` 是其
/// `LengthContext` 下的换算值（统一到 pt），供调用方做算术，免去二次
/// `split_number_unit`（「mm 当 pt 读」的温床）。
///
/// `em` 字面量原样保留给 Typst（按使用处字号解析），`value_pt` 按根字号折算。
#[derive(Debug, Clone)]
pub struct TypstLength {
    pub value_pt: f64,
    pub literal: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueError {
    Length(String),
    Color(String),
    Spacing(String),
}

impl fmt::Display for ValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Length(v) => write!(f, "unsupported CSS length: {v}"),
            Self::Color(v) => write!(f, "unsupported CSS color: {v}"),
            Self::Spacing(v) => write!(f, "unsupported paragraph spacing: {v}"),
        }
    }
}

impl std::error::Error for ValueError {}

/// 把 f64 写成尽量短的 Typst 数字字面量：整数不带小数点，
/// 非整数保留 4 位并去掉尾零。golden 测试依赖这个稳定形态。
pub(crate) fn number_literal(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 {
        return format!("{}", value.round() as i64);
    }
    let s = format!("{value:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// 切出数值与单位。`-16pt` → `(-16.0, "pt")`，`0` → `(0.0, "")`。
pub(crate) fn split_number_unit(value: &str) -> Option<(f64, &str)> {
    let trimmed = value.trim();
    let boundary = trimmed
        .find(|c: char| c.is_ascii_alphabetic() || c == '%')
        .unwrap_or(trimmed.len());
    let (number, unit) = trimmed.split_at(boundary);
    number.trim().parse::<f64>().ok().map(|n| (n, unit))
}

/// 绝对长度 → pt 数值。`css_length_to_typst` 对 mm/cm/in/em 原样返回，需做
/// 算术时不能拿其输出直接相减（等于把 `10mm` 当 10pt 读）；`em` 是相对
/// 单位，基准由调用方决定。
pub(crate) fn css_length_to_pt(value: &str, ctx: &LengthContext) -> Option<f64> {
    let (n, unit) = split_number_unit(value)?;
    Some(match unit {
        "pt" => n,
        "mm" => n * 72.0 / 25.4,
        "cm" => n * 72.0 / 2.54,
        "in" => n * 72.0,
        "px" => n * 0.75,
        "rem" => n * ctx.root_font_size_pt,
        "" if n == 0.0 => 0.0,
        _ => return None,
    })
}

/// 绝对长度 → pt，`em`/无单位按给定字号基准折算。供 `generate_preamble` 在
/// `LengthContext` 尚未成形时解析自举值（根字号、页宽、页边距）；单位表复用
/// `css_length_to_pt`，不另开第三份副本。
pub(crate) fn css_length_to_pt_with_font_base(value: &str, base_font_pt: f64) -> Option<f64> {
    let (n, unit) = split_number_unit(value)?;
    match unit {
        // `em` / 无单位是相对单位，按调用方给的基准（根字号）折算。
        "em" | "" => Some(n * base_font_pt),
        _ => css_length_to_pt(
            value,
            &LengthContext {
                root_font_size_pt: base_font_pt,
                content_width_pt: 0.0,
            },
        ),
    }
}

/// CSS `line-height`：相对单位（无单位/`em`/`%`）一律以字号为基准
/// （`150%` = 字号的 150%，区别于宽度类属性的语义），其余是绝对长度。
///
/// 此语义此前未落实：`%` 走版心宽、`mm/cm/in` 当 pt、`rem` 基准错、`em`
/// 当 pt，前两种会算出负 leading 让两行墨迹重叠。
pub(crate) enum LineHeight {
    /// 字号的倍数
    Multiple(f64),
    /// 绝对长度（pt）
    Absolute(f64),
}

pub(crate) fn parse_line_height(
    value: &str,
    ctx: &LengthContext,
) -> Result<LineHeight, ValueError> {
    let err = || ValueError::Length(value.to_owned());
    let (n, unit) = split_number_unit(value).ok_or_else(err)?;
    Ok(match unit {
        "" | "em" => LineHeight::Multiple(n),
        "%" => LineHeight::Multiple(n / 100.0),
        _ => LineHeight::Absolute(css_length_to_pt(value, ctx).ok_or_else(err)?),
    })
}

pub fn css_length_to_typst(value: &str, ctx: &LengthContext) -> Result<TypstLength, ValueError> {
    let err = || ValueError::Length(value.to_owned());
    let (n, unit) = split_number_unit(value).ok_or_else(err)?;

    let (literal, value_pt) = match unit {
        // 无单位只接受 0；CSS 允许裸 0，Typst 需要 0pt
        "" if n == 0.0 => ("0pt".to_owned(), 0.0),
        "" => return Err(err()),
        // Typst 原生同名单位。字面量原样保留；value_pt 统一换算到 pt，
        // em 是相对单位按根字号折算（见 TypstLength 注释）。
        "pt" => (format!("{}{}", number_literal(n), unit), n),
        "mm" => (format!("{}{}", number_literal(n), unit), n * 72.0 / 25.4),
        "cm" => (format!("{}{}", number_literal(n), unit), n * 72.0 / 2.54),
        "in" => (format!("{}{}", number_literal(n), unit), n * 72.0),
        "em" => (
            format!("{}{}", number_literal(n), unit),
            n * ctx.root_font_size_pt,
        ),
        // CSS px 定义为 1/96 inch，Typst pt 为 1/72 inch
        "px" => (format!("{}pt", number_literal(n * 0.75)), n * 0.75),
        "rem" => {
            let v = n * ctx.root_font_size_pt;
            (format!("{}pt", number_literal(v)), v)
        }
        "%" => {
            let v = n / 100.0 * ctx.content_width_pt;
            (format!("{}pt", number_literal(v)), v)
        }
        _ => return Err(err()),
    };
    Ok(TypstLength { value_pt, literal })
}

/// 取出 `name(a, b, c)` 里的参数列表。函数名大小写不敏感。
fn split_call<'a>(value: &'a str, name: &str) -> Option<Vec<&'a str>> {
    let trimmed = value.trim();
    let rest = trimmed.strip_suffix(')')?;
    let (head, args) = rest.split_once('(')?;
    if !head.trim().eq_ignore_ascii_case(name) {
        return None;
    }
    Some(args.split(',').map(str::trim).collect())
}

fn parse_percent(value: &str) -> Option<f64> {
    value.strip_suffix('%')?.trim().parse::<f64>().ok()
}

pub fn css_color_to_typst(value: &str) -> Result<String, ValueError> {
    let err = || ValueError::Color(value.to_owned());
    let trimmed = value.trim();

    // 十六进制：Typst 的 rgb() 直接吃 "#rgb" / "#rrggbb" / "#rrggbbaa"
    if let Some(hex) = trimmed.strip_prefix('#') {
        let ok = matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit());
        if !ok {
            return Err(err());
        }
        return Ok(format!(r##"rgb("{trimmed}")"##));
    }

    for name in ["rgba", "rgb"] {
        if let Some(args) = split_call(trimmed, name) {
            if args.len() != 3 && args.len() != 4 {
                return Err(err());
            }
            let mut parts = Vec::with_capacity(args.len());
            for channel in &args[..3] {
                // 通道可以是 0–255 或百分比
                let literal = match parse_percent(channel) {
                    Some(p) => format!("{}%", number_literal(p)),
                    None => number_literal(channel.parse::<f64>().map_err(|_| err())?),
                };
                parts.push(literal);
            }
            if let Some(alpha) = args.get(3) {
                let a = match parse_percent(alpha) {
                    Some(p) => p / 100.0,
                    None => alpha.parse::<f64>().map_err(|_| err())?,
                };
                parts.push(number_literal(a * 255.0));
            }
            return Ok(format!("rgb({})", parts.join(", ")));
        }
    }

    for name in ["hsla", "hsl"] {
        if let Some(args) = split_call(trimmed, name) {
            if args.len() != 3 && args.len() != 4 {
                return Err(err());
            }
            let hue = args[0]
                .trim_end_matches("deg")
                .trim()
                .parse::<f64>()
                .map_err(|_| err())?;
            let sat = parse_percent(args[1]).ok_or_else(err)?;
            let light = parse_percent(args[2]).ok_or_else(err)?;
            let mut parts = vec![
                format!("{}deg", number_literal(hue)),
                format!("{}%", number_literal(sat)),
                format!("{}%", number_literal(light)),
            ];
            if let Some(alpha) = args.get(3) {
                let a = match parse_percent(alpha) {
                    Some(p) => p / 100.0,
                    None => alpha.parse::<f64>().map_err(|_| err())?,
                };
                parts.push(format!("{}%", number_literal(a * 100.0)));
            }
            return Ok(format!("color.hsl({})", parts.join(", ")));
        }
    }

    Err(err())
}

// Phase 3 待核对：color.hsl 第四参按 ratio（50%）传，与 rgb() 按 0–255 传不一致。
// 这是照 Typst 文档写的，Task 12 的编译 smoke 里要拿一份 hsla 规则实际编译过一次确认。

/// CSS 通用族关键字。Typst 无此概念，留着会被当真实字体名去 FontBook 找，
/// 找不到也不报错，白占回退位。
//
// fangsong/songti/heiti/kaiti 虽同为通用族，但与真实字体名（FangSong/SimSun 等）
// 小写化后无法区分，剥掉会断 gb-t-33476.yaml 的中文回退链，故不列入 ——
// 保留的代价只是 Typst 跳过一个找不到的名字，无害。
const CSS_GENERIC_FAMILIES: &[&str] = &[
    "serif",
    "sans-serif",
    "monospace",
    "cursive",
    "fantasy",
    "system-ui",
    "ui-serif",
    "ui-sans-serif",
    "ui-monospace",
    "ui-rounded",
    "math",
    "emoji",
];

/// CSS 字体栈 → 交给 Typst 的具体字体名（按优先级，去引号、去通用族、去重）。
/// 排版与字体检查共用这一份拆分规则。
pub(crate) fn font_family_names(stack: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for raw in stack.split(',') {
        let name = raw.trim().trim_matches(|c| c == '"' || c == '\'').trim();
        if name.is_empty() || CSS_GENERIC_FAMILIES.contains(&name.to_ascii_lowercase().as_str()) {
            continue;
        }
        if !names.iter().any(|existing| existing == name) {
            names.push(name.to_owned());
        }
    }
    names
}

/// 拉丁字体栈 + 中文字体栈 → Typst 字体数组字面量。
///
/// 顺序即优先级：拉丁字体先命中 ASCII 字形，中文字体接住 CJK。
/// 这就是 spec §8.2 说的"中西文分字体由回退列表天然实现"。
pub fn font_stack_to_typst(latin: &str, cjk: &str) -> String {
    let mut names: Vec<String> = Vec::new();
    for name in [latin, cjk].into_iter().flat_map(font_family_names) {
        if !names.contains(&name) {
            names.push(name);
        }
    }

    let quoted: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    // 单元素数组必须带尾逗号：Typst 里 ("A") 是括号包住的字符串
    if quoted.len() == 1 {
        format!("({},)", quoted[0])
    } else {
        format!("({})", quoted.join(", "))
    }
}

/// `CssParagraphSpacing` → Typst 长度。`Nlines` 乘行距：行距为绝对值则得
/// 绝对 pt，为倍数（`1.5`）则得 `em` —— 都不需要字号，交给 Typst 解析。
pub fn paragraph_spacing_to_typst(
    value: &str,
    line_height: &str,
    ctx: &LengthContext,
) -> Result<String, ValueError> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed == "0" {
        return Ok("0pt".to_owned());
    }

    if let Some(count) = trimmed.strip_suffix("lines") {
        let n = count
            .trim()
            .parse::<f64>()
            .map_err(|_| ValueError::Spacing(value.to_owned()))?;
        // 行高的单位语义由 parse_line_height 统一裁决（相对 → 字号倍数）。
        return Ok(
            match parse_line_height(line_height, ctx)
                .map_err(|_| ValueError::Spacing(value.to_owned()))?
            {
                LineHeight::Multiple(m) => format!("{}em", number_literal(n * m)),
                LineHeight::Absolute(pt) => format!("{}pt", number_literal(n * pt)),
            },
        );
    }

    css_length_to_typst(trimmed, ctx).map(|l| l.literal)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> LengthContext {
        // GB/T 9704：版心宽 = 210 - 28 - 26 = 156mm = 442.2047…pt，正文 16pt
        LengthContext {
            root_font_size_pt: 16.0,
            content_width_pt: 442.204724409,
        }
    }

    #[test]
    fn font_family_names_drops_generics_quotes_and_duplicates() {
        assert_eq!(
            font_family_names(r#""Times New Roman", serif, 黑体, Times New Roman, '仿宋'"#),
            ["Times New Roman", "黑体", "仿宋"]
        );
    }

    #[test]
    fn passes_through_native_units() {
        for input in ["16pt", "37mm", "2em", "1.5cm", "8.5in"] {
            assert_eq!(css_length_to_typst(input, &ctx()).unwrap().literal, input);
        }
    }

    #[test]
    fn bare_zero_becomes_zero_pt() {
        assert_eq!(css_length_to_typst("0", &ctx()).unwrap().literal, "0pt");
    }

    #[test]
    fn converts_px_at_three_quarters() {
        assert_eq!(css_length_to_typst("16px", &ctx()).unwrap().literal, "12pt");
    }

    #[test]
    fn resolves_rem_against_root_font_size() {
        // rem 不能退化成 em：em 在 set text 内解析当前字号，根字号语义会丢
        assert_eq!(css_length_to_typst("2rem", &ctx()).unwrap().literal, "32pt");
    }

    #[test]
    fn resolves_percentage_against_content_width() {
        assert_eq!(
            css_length_to_typst("50%", &ctx()).unwrap().literal,
            "221.1024pt"
        );
    }

    #[test]
    fn rejects_unknown_unit() {
        assert!(css_length_to_typst("3vh", &ctx()).is_err());
    }

    #[test]
    fn resolves_value_pt_for_arithmetic() {
        // value_pt 供调用方做算术，不再对 literal 二次 split_number_unit。
        assert_eq!(css_length_to_typst("16pt", &ctx()).unwrap().value_pt, 16.0);
        assert_eq!(
            css_length_to_typst("10mm", &ctx()).unwrap().value_pt,
            10.0 * 72.0 / 25.4
        );
        assert_eq!(css_length_to_typst("16px", &ctx()).unwrap().value_pt, 12.0);
        assert_eq!(css_length_to_typst("2rem", &ctx()).unwrap().value_pt, 32.0);
        // value_pt 是精确值；literal 才经过 number_literal 四舍五入（221.1024pt）。
        assert_eq!(
            css_length_to_typst("50%", &ctx()).unwrap().value_pt,
            0.5 * 442.204724409
        );
        // em 按根字号折算（与 set text 在 show heading 块内的求值一致）
        assert_eq!(css_length_to_typst("2em", &ctx()).unwrap().value_pt, 32.0);
    }

    #[test]
    fn font_base_helper_resolves_relative_and_absolute_units() {
        // em / 无单位按给定基准折算，绝对单位与 css_length_to_pt 同一张表。
        assert_eq!(css_length_to_pt_with_font_base("2em", 16.0), Some(32.0));
        assert_eq!(css_length_to_pt_with_font_base("1.5", 16.0), Some(24.0));
        assert_eq!(css_length_to_pt_with_font_base("16pt", 16.0), Some(16.0));
        assert_eq!(
            css_length_to_pt_with_font_base("210mm", 16.0),
            Some(210.0 * 72.0 / 25.4)
        );
        assert_eq!(css_length_to_pt_with_font_base("3vh", 16.0), None);
    }

    #[test]
    fn wraps_hex_colors_as_rgb_string() {
        assert_eq!(css_color_to_typst("#000").unwrap(), r##"rgb("#000")"##);
        assert_eq!(
            css_color_to_typst("#1a2b3c").unwrap(),
            r##"rgb("#1a2b3c")"##
        );
        assert_eq!(
            css_color_to_typst("#1a2b3c80").unwrap(),
            r##"rgb("#1a2b3c80")"##
        );
    }

    #[test]
    fn reorders_rgb_and_scales_alpha_to_255() {
        assert_eq!(css_color_to_typst("rgb(0, 0, 0)").unwrap(), "rgb(0, 0, 0)");
        // CSS alpha 是 0–1，Typst rgb() 第四参是 0–255
        assert_eq!(
            css_color_to_typst("rgba(255, 0, 0, 0.5)").unwrap(),
            "rgb(255, 0, 0, 127.5)"
        );
    }

    #[test]
    fn maps_hsl_to_color_hsl() {
        assert_eq!(
            css_color_to_typst("hsl(210, 50%, 40%)").unwrap(),
            "color.hsl(210deg, 50%, 40%)"
        );
        assert_eq!(
            css_color_to_typst("hsla(210, 50%, 40%, 0.5)").unwrap(),
            "color.hsl(210deg, 50%, 40%, 50%)"
        );
    }

    #[test]
    fn rejects_named_and_malformed_colors() {
        // CssColorSchema 不放行颜色关键字，这里守住同一条线
        assert!(css_color_to_typst("red").is_err());
        assert!(css_color_to_typst("rgb(1, 2)").is_err());
    }

    #[test]
    fn builds_font_stack_latin_first() {
        // 拉丁在前、中文在后 —— Typst 按顺序回退，命中拉丁字形就不会落到中文字体，
        // 这正是 text-font-scope 插件被删掉后中西文分字体的实现方式
        assert_eq!(
            font_stack_to_typst("Times New Roman, serif", "仿宋_GB2312, FangSong"),
            r#"("Times New Roman", "仿宋_GB2312", "FangSong")"#
        );
    }

    #[test]
    fn drops_css_generic_families() {
        // serif / sans-serif 在 Typst 无对应概念，留着会被当成真实字体名去找
        assert_eq!(font_stack_to_typst("sans-serif", "黑体"), r#"("黑体",)"#);
    }

    #[test]
    fn single_name_keeps_trailing_comma() {
        // Typst 里 ("A") 是带括号的字符串而非数组，单元素必须留逗号
        assert_eq!(font_stack_to_typst("", "楷体"), r#"("楷体",)"#);
    }

    #[test]
    fn deduplicates_and_strips_quotes() {
        assert_eq!(
            font_stack_to_typst("\"Arial\", Arial", "'黑体'"),
            r#"("Arial", "黑体")"#
        );
    }

    #[test]
    fn spacing_lines_use_absolute_pitch_when_line_height_has_unit() {
        // 2lines × 28.95pt 行距
        assert_eq!(
            paragraph_spacing_to_typst("2lines", "28.95pt", &ctx()).unwrap(),
            "57.9pt"
        );
    }

    #[test]
    fn spacing_lines_keep_em_line_height_relative() {
        // `1.5em` 行距的 2 行 = 3em。曾经走绝对分支把 em 的数值当 pt 用 → "3pt"。
        assert_eq!(
            paragraph_spacing_to_typst("2lines", "1.5em", &ctx()).unwrap(),
            "3em"
        );
    }

    #[test]
    fn spacing_lines_treat_percent_line_height_as_font_multiple() {
        // `150%` 行距的 2 行 = 3em，不是版心宽的 300%。
        assert_eq!(
            paragraph_spacing_to_typst("2lines", "150%", &ctx()).unwrap(),
            "3em"
        );
    }

    #[test]
    fn spacing_lines_convert_millimetre_line_height() {
        // 10mm = 28.3465pt → 2 行 = 56.6929pt（曾经当 10pt 读 → "20pt"）。
        assert_eq!(
            paragraph_spacing_to_typst("2lines", "10mm", &ctx()).unwrap(),
            "56.6929pt"
        );
    }

    #[test]
    fn spacing_lines_use_em_when_line_height_is_unitless() {
        // CssLineHeightSchema 允许裸数字（倍数），此时行距本身是相对的
        assert_eq!(
            paragraph_spacing_to_typst("2lines", "1.5", &ctx()).unwrap(),
            "3em"
        );
    }

    #[test]
    fn empty_spacing_is_zero() {
        // CssParagraphSpacingSchema 放行空串表示"不加间距"
        assert_eq!(
            paragraph_spacing_to_typst("", "28.95pt", &ctx()).unwrap(),
            "0pt"
        );
        assert_eq!(
            paragraph_spacing_to_typst("0", "28.95pt", &ctx()).unwrap(),
            "0pt"
        );
    }

    #[test]
    fn spacing_accepts_plain_length() {
        assert_eq!(
            paragraph_spacing_to_typst("12pt", "28.95pt", &ctx()).unwrap(),
            "12pt"
        );
    }
}
