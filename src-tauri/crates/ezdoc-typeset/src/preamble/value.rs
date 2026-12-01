//! Converts CSS values from rule declarations into Typst expression literals.

use std::fmt;

/// Basis for resolving relative units: the root font size and the content width.
#[derive(Debug, Clone, Copy)]
pub struct LengthContext {
    pub root_font_size_pt: f64,
    pub content_width_pt: f64,
}

/// A resolved Typst length: source-ready `literal` plus `value_pt` for arithmetic.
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

/// Formats an f64 as the shortest stable Typst number literal.
pub(crate) fn number_literal(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 {
        return format!("{}", value.round() as i64);
    }
    let s = format!("{value:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Splits a value into its number and unit, e.g. `-16pt` into `(-16.0, "pt")`.
pub(crate) fn split_number_unit(value: &str) -> Option<(f64, &str)> {
    let trimmed = value.trim();
    let boundary = trimmed
        .find(|c: char| c.is_ascii_alphabetic() || c == '%')
        .unwrap_or(trimmed.len());
    let (number, unit) = trimmed.split_at(boundary);
    number.trim().parse::<f64>().ok().map(|n| (n, unit))
}

/// Converts a length to points for arithmetic, with `em` resolved against the context.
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

/// Converts a length to points with an explicit font basis, before a [`LengthContext`] exists.
pub(crate) fn css_length_to_pt_with_font_base(value: &str, base_font_pt: f64) -> Option<f64> {
    let (n, unit) = split_number_unit(value)?;
    match unit {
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

/// A CSS `line-height`: either a multiple of the font size or an absolute length.
pub(crate) enum LineHeight {
    /// Multiple of the font size.
    Multiple(f64),
    /// Absolute length in points.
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
        // CSS allows a bare zero, but Typst needs `0pt`.
        "" if n == 0.0 => ("0pt".to_owned(), 0.0),
        "" => return Err(err()),
        // Native units keep their literal; `em` resolves against the root font size.
        "pt" => (format!("{}{}", number_literal(n), unit), n),
        "mm" => (format!("{}{}", number_literal(n), unit), n * 72.0 / 25.4),
        "cm" => (format!("{}{}", number_literal(n), unit), n * 72.0 / 2.54),
        "in" => (format!("{}{}", number_literal(n), unit), n * 72.0),
        "em" => (
            format!("{}{}", number_literal(n), unit),
            n * ctx.root_font_size_pt,
        ),
        // CSS px is 1/96 inch while Typst pt is 1/72 inch.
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

/// Splits the argument list of a `name(a, b, c)` call, matching the name case-insensitively.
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

    // Typst `rgb()` accepts "#rgb", "#rrggbb" and "#rrggbbaa" directly.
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
                // A channel is either 0–255 or a percentage.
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

// `color.hsl` takes its alpha as a ratio, unlike `rgb()`, which takes 0–255.

/// CSS generic family keywords, which Typst has no concept of and would look up in vain.
//
// fangsong/songti/heiti/kaiti are omitted because they clash with real font names.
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

/// Splits a CSS font stack into concrete names, dropping quotes, generics and duplicates.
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

/// Merges Latin and CJK font stacks into a Typst font array, Latin first.
pub fn font_stack_to_typst(latin: &str, cjk: &str) -> String {
    let mut names: Vec<String> = Vec::new();
    for name in [latin, cjk].into_iter().flat_map(font_family_names) {
        if !names.contains(&name) {
            names.push(name);
        }
    }

    let quoted: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    // A single-element array needs a trailing comma: `("A")` is a parenthesised string.
    if quoted.len() == 1 {
        format!("({},)", quoted[0])
    } else {
        format!("({})", quoted.join(", "))
    }
}

/// Converts CSS paragraph spacing to Typst, with `Nlines` multiplied by the line height.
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
        // `parse_line_height` decides whether the line height is relative or absolute.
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
        // `rem` must not collapse into `em`, which resolves against the current font size.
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
        assert_eq!(css_length_to_typst("16pt", &ctx()).unwrap().value_pt, 16.0);
        assert_eq!(
            css_length_to_typst("10mm", &ctx()).unwrap().value_pt,
            10.0 * 72.0 / 25.4
        );
        assert_eq!(css_length_to_typst("16px", &ctx()).unwrap().value_pt, 12.0);
        assert_eq!(css_length_to_typst("2rem", &ctx()).unwrap().value_pt, 32.0);
        // `value_pt` stays exact; `literal` is rounded by `number_literal`.
        assert_eq!(
            css_length_to_typst("50%", &ctx()).unwrap().value_pt,
            0.5 * 442.204724409
        );
        // `em` resolves against the root font size, matching how `set text` evaluates it.
        assert_eq!(css_length_to_typst("2em", &ctx()).unwrap().value_pt, 32.0);
    }

    #[test]
    fn font_base_helper_resolves_relative_and_absolute_units() {
        // Relative units use the given basis; absolute units share the `css_length_to_pt` table.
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
        // CSS alpha is 0–1 while Typst `rgb()` takes 0–255.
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
        // Named colour keywords are rejected, matching the schema.
        assert!(css_color_to_typst("red").is_err());
        assert!(css_color_to_typst("rgb(1, 2)").is_err());
    }

    #[test]
    fn builds_font_stack_latin_first() {
        // Latin first, then CJK, so Typst falls back in that order.
        assert_eq!(
            font_stack_to_typst("Times New Roman, serif", "仿宋_GB2312, FangSong"),
            r#"("Times New Roman", "仿宋_GB2312", "FangSong")"#
        );
    }

    #[test]
    fn drops_css_generic_families() {
        // Typst has no generic families and would look these names up as real fonts.
        assert_eq!(font_stack_to_typst("sans-serif", "黑体"), r#"("黑体",)"#);
    }

    #[test]
    fn single_name_keeps_trailing_comma() {
        // `("A")` is a parenthesised string, so a single element keeps its trailing comma.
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
        assert_eq!(
            paragraph_spacing_to_typst("2lines", "28.95pt", &ctx()).unwrap(),
            "57.9pt"
        );
    }

    #[test]
    fn spacing_lines_keep_em_line_height_relative() {
        // A relative line height keeps `lines` spacing in `em`.
        assert_eq!(
            paragraph_spacing_to_typst("2lines", "1.5em", &ctx()).unwrap(),
            "3em"
        );
    }

    #[test]
    fn spacing_lines_treat_percent_line_height_as_font_multiple() {
        // `%` line height is relative to the font size, not the content width.
        assert_eq!(
            paragraph_spacing_to_typst("2lines", "150%", &ctx()).unwrap(),
            "3em"
        );
    }

    #[test]
    fn spacing_lines_convert_millimetre_line_height() {
        // A millimetre line height converts to points before multiplication.
        assert_eq!(
            paragraph_spacing_to_typst("2lines", "10mm", &ctx()).unwrap(),
            "56.6929pt"
        );
    }

    #[test]
    fn spacing_lines_use_em_when_line_height_is_unitless() {
        // A unitless line height is a multiple, so the result stays in `em`.
        assert_eq!(
            paragraph_spacing_to_typst("2lines", "1.5", &ctx()).unwrap(),
            "3em"
        );
    }

    #[test]
    fn empty_spacing_is_zero() {
        // An empty spacing string means no added spacing.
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
