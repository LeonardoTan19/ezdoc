//! Renders `ContentConfig` into Typst `set text`, `set par` and `show heading` rules.

use super::page::PreambleError;
use super::value::{
    css_color_to_typst, css_length_to_typst, font_stack_to_typst, number_literal,
    paragraph_spacing_to_typst, parse_line_height, split_number_unit, LengthContext, LineHeight,
    ValueError,
};
use ezdoc_rules::rule::{ContentConfig, ContentItemConfig, ParserConfig};

/// Converts CSS `line-height` to Typst `leading`, given the 1em line box set in [`text_args`].
pub fn line_height_to_leading(
    line_height: &str,
    font_size_pt: f64,
    ctx: &LengthContext,
) -> Result<String, ValueError> {
    Ok(match parse_line_height(line_height, ctx)? {
        // The line box is 1em, so the gap is (m - 1)em.
        LineHeight::Multiple(m) => format!("{}em", number_literal(m - 1.0)),
        LineHeight::Absolute(pt) => format!("{}pt", number_literal(pt - font_size_pt)),
    })
}

/// Converts characters per line to Typst `tracking`, negative when glyphs exceed the grid cell.
pub fn chars_per_line_to_tracking(chars: f64, content_width_pt: f64, font_size_pt: f64) -> String {
    if chars <= 0.0 {
        return "0pt".to_owned();
    }
    format!(
        "{}pt",
        number_literal(content_width_pt / chars - font_size_pt)
    )
}

/// Builds the `set text` arguments shared by body text and headings.
fn text_args(item: &ContentItemConfig, ctx: &LengthContext) -> Result<Vec<String>, PreambleError> {
    let style = &item.style;
    let size = css_length_to_typst(&style.size.0, ctx)?;
    let size_pt = size.value_pt;

    let mut args = vec![
        format!(
            "font: {}",
            font_stack_to_typst(&item.fonts.latin_family, &item.fonts.cjk_family)
        ),
        format!("size: {}", size.literal),
        format!("weight: {}", style.weight),
        format!("fill: {}", css_color_to_typst(&style.colors.text)?),
        // Pins the line box to 1em, which `line_height_to_leading` relies on.
        "top-edge: 0.75em".to_owned(),
        "bottom-edge: -0.25em".to_owned(),
        // Typst's default 1/4em CJK-Latin gap would break the character grid.
        "cjk-latin-spacing: none".to_owned(),
    ];

    // Only an explicit count sets tracking; missing and null both mean natural line breaks.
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

/// Collapses before/after spacing like CSS vertical margins, keeping the larger one.
fn collapsed_before_after(
    item: &ContentItemConfig,
    ctx: &LengthContext,
) -> Result<String, PreambleError> {
    let p = &item.paragraph;
    let before = paragraph_spacing_to_typst(&p.spacing.before.0, &p.spacing.line_height, ctx)?;
    let after = paragraph_spacing_to_typst(&p.spacing.after.0, &p.spacing.line_height, ctx)?;
    let is_zero = |v: &str| split_number_unit(v).map(|(n, _)| n == 0.0).unwrap_or(false);
    match (is_zero(&before), is_zero(&after)) {
        (true, true) => Ok("0pt".to_owned()),
        (true, false) => Ok(after),
        (false, true) => Ok(before),
        (false, false) => match (split_number_unit(&before), split_number_unit(&after)) {
            (Some((bn, bu)), Some((an, au))) if bu == au => {
                Ok(if bn >= an { before } else { after })
            }
            // Mixed units fall back to before; real rules use one unit for both.
            _ => Ok(before),
        },
    }
}

/// Body paragraph spacing, based on `leading` so paragraph gaps match the line pitch.
fn par_spacing(item: &ContentItemConfig, ctx: &LengthContext) -> Result<String, PreambleError> {
    let size_pt = css_length_to_typst(&item.style.size.0, ctx)?.value_pt;
    let leading = line_height_to_leading(&item.paragraph.spacing.line_height, size_pt, ctx)?;
    let extra = collapsed_before_after(item, ctx)?;
    if extra == "0pt" {
        Ok(leading)
    } else {
        Ok(format!("{leading} + {extra}"))
    }
}

/// Builds the `set par` arguments; the caller picks `spacing` because body and headings differ.
fn par_args(
    item: &ContentItemConfig,
    ctx: &LengthContext,
    spacing: &str,
) -> Result<Vec<String>, PreambleError> {
    let p = &item.paragraph;
    let size_pt = css_length_to_typst(&item.style.size.0, ctx)?.value_pt;

    let mut args = vec![
        format!(
            "leading: {}",
            line_height_to_leading(&p.spacing.line_height, size_pt, ctx)?
        ),
        format!("spacing: {spacing}"),
        // `all: true` indents every paragraph like CSS, even the first after a heading.
        format!(
            "first-line-indent: (amount: {}, all: true)",
            css_length_to_typst(&p.indent.0, ctx)?.literal
        ),
    ];
    // `set par` has no `align`, so only `justify` goes here (see `align_set_statement`).
    if p.align == "justify" {
        args.push("justify: true".to_owned());
    }
    Ok(args)
}

/// Whether a before/after value is zero in any unit, or empty.
fn spacing_is_zero(value: &str) -> bool {
    let t = value.trim();
    t.is_empty() || split_number_unit(t).map(|(n, _)| n == 0.0).unwrap_or(false)
}

/// Heading `block(above:, below:)`, using `leading` for zero so neighbouring gaps survive.
fn block_spacing_args(
    item: &ContentItemConfig,
    ctx: &LengthContext,
) -> Result<Vec<String>, PreambleError> {
    let p = &item.paragraph;
    let size_pt = css_length_to_typst(&item.style.size.0, ctx)?.value_pt;
    let leading = line_height_to_leading(&p.spacing.line_height, size_pt, ctx)?;
    let above = paragraph_spacing_to_typst(&p.spacing.before.0, &p.spacing.line_height, ctx)?;
    let below = paragraph_spacing_to_typst(&p.spacing.after.0, &p.spacing.line_height, ctx)?;
    Ok(vec![
        format!(
            "above: {}",
            if spacing_is_zero(&p.spacing.before.0) {
                leading.clone()
            } else {
                above
            }
        ),
        format!(
            "below: {}",
            if spacing_is_zero(&p.spacing.after.0) {
                leading
            } else {
                below
            }
        ),
    ])
}

/// Heading block arguments, which never include `align` because `block` rejects it.
fn block_args(item: &ContentItemConfig, ctx: &LengthContext) -> Result<Vec<String>, PreambleError> {
    block_spacing_args(item, ctx)
}

/// Maps CSS `text-align` left/center/right to Typst `set align`; [`par_args`] handles `justify`.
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
    out.push_str(&format!(
        "#set text({})\n",
        text_args(body, ctx)?.join(", ")
    ));
    // `block(above/below)` ignores plain-text paragraphs, so body spacing uses `set par`.
    let spacing = par_spacing(body, ctx)?;
    out.push_str(&format!(
        "#set par({})\n",
        par_args(body, ctx, &spacing)?.join(", ")
    ));
    if let Some(align) = align_set_statement(body) {
        out.push_str(&format!("#set align({align})\n"));
    }
    Ok(out)
}

/// Collects `(level, item)` for h1–h4 and any `hN` keys in `extra`, sorted by level.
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

    if parser.heading_numbering {
        out.push_str("#set heading(numbering: ezdoc-num-h)\n");
    }

    for (level, item) in heading_targets(content) {
        let text = text_args(item, ctx)?.join(", ");
        // The block's above/below spaces the heading, so its paragraph spacing is zero.
        let par = par_args(item, ctx, "0pt")?.join(", ");
        let mut block = block_args(item, ctx)?;
        // Keeps a heading on the same page as the content that follows it.
        block.push("sticky: true".to_owned());

        // Block `above` vanishes at a page top, so a non-zero before becomes `#v()` inside.
        let v_inside = if spacing_is_zero(&item.paragraph.spacing.before.0) {
            String::new()
        } else {
            let value = paragraph_spacing_to_typst(
                &item.paragraph.spacing.before.0,
                &item.paragraph.spacing.line_height,
                ctx,
            )?;
            if let Some(above) = block.iter_mut().find(|a| a.starts_with("above:")) {
                *above = "above: 0pt".to_owned();
            }
            format!("#v({value}) ")
        };

        // Separate set-show rules let containers override styles; sets inside the show can't.
        out.push_str(&format!(
            "#show heading.where(level: {level}): set text({text})\n"
        ));
        out.push_str(&format!(
            "#show heading.where(level: {level}): set par({par})\n"
        ));
        if let Some(align) = align_set_statement(item) {
            out.push_str(&format!(
                "#show heading.where(level: {level}): set align({align})\n"
            ));
        }

        // `it.body` lacks the number, and `#par` makes first-line-indent apply.
        out.push_str(&format!(
            "#show heading.where(level: {level}): it => {{\n  \
             block({})[{v_inside}#par[#if it.numbering != none [#counter(heading).display(it.numbering) ]#it.body]]\n\
             }}\n",
            block.join(", ")
        ));
    }

    Ok(out)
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

    /// Extracts the full `show heading.where(level: N)` function rule.
    fn rule_body(out: &str, level: u32) -> String {
        let start = out
            .find(&format!("heading.where(level: {level}):"))
            .unwrap_or_else(|| panic!("level {level} rule missing"));
        let body = &out[start..];
        let end = body.find("\n}\n").map(|i| i + 3).unwrap_or(body.len());
        body[..end].to_owned()
    }

    #[test]
    fn absolute_line_height_becomes_pitch_minus_one_em() {
        assert_eq!(
            line_height_to_leading("28.95pt", 16.0, &ctx()).unwrap(),
            "12.95pt"
        );
    }

    #[test]
    fn unitless_line_height_becomes_relative_leading() {
        assert_eq!(
            line_height_to_leading("1.5", 16.0, &ctx()).unwrap(),
            "0.5em"
        );
    }

    #[test]
    fn single_line_height_yields_zero_leading() {
        assert_eq!(line_height_to_leading("1", 16.0, &ctx()).unwrap(), "0em");
    }

    #[test]
    fn percent_line_height_is_relative_to_font_size_not_content_width() {
        assert_eq!(
            line_height_to_leading("150%", 16.0, &ctx()).unwrap(),
            "0.5em"
        );
    }

    #[test]
    fn millimetre_line_height_converts_before_subtracting() {
        // 10mm = 28.3465pt
        assert_eq!(
            line_height_to_leading("10mm", 16.0, &ctx()).unwrap(),
            "12.3465pt"
        );
    }

    #[test]
    fn rem_line_height_resolves_against_root_font_size() {
        // 1.5rem = 1.5 x 16pt root, not 1.5 x 22pt heading size.
        assert_eq!(
            line_height_to_leading("1.5rem", 22.0, &ctx()).unwrap(),
            "2pt"
        );
    }

    #[test]
    fn em_line_height_stays_relative() {
        assert_eq!(
            line_height_to_leading("1.5em", 16.0, &ctx()).unwrap(),
            "0.5em"
        );
    }

    #[test]
    fn chars_per_line_becomes_tracking() {
        // GB/T 9704: 156mm text width, 28 characters at 16pt.
        assert_eq!(
            chars_per_line_to_tracking(28.0, 442.204724409, 16.0),
            "-0.207pt"
        );
    }

    #[test]
    fn zero_chars_per_line_is_not_a_division_by_zero() {
        assert_eq!(chars_per_line_to_tracking(0.0, 442.0, 16.0), "0pt");
    }

    #[test]
    fn body_rules_pin_line_box_and_disable_cjk_latin_spacing() {
        let rule = gb_rule();
        let out = render_body_rules(&rule.content.body, &ctx()).unwrap();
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
    fn body_par_spacing_equals_leading_when_margins_are_zero() {
        // Fixture body: 16pt text, 28.95pt line height, zero before/after.
        let rule = gb_rule();
        let out = render_body_rules(&rule.content.body, &ctx()).unwrap();
        assert!(out.contains("spacing: 12.95pt"), "{out}");
        assert!(!out.contains("#show par: set block"), "{out}");
    }

    #[test]
    fn body_par_spacing_folds_before_after_on_top_of_leading() {
        let mut rule = gb_rule();
        rule.content.body.paragraph.spacing.before =
            ezdoc_rules::rule::CssParagraphSpacing("1lines".into());
        rule.content.body.paragraph.spacing.after =
            ezdoc_rules::rule::CssParagraphSpacing("0lines".into());
        let out = render_body_rules(&rule.content.body, &ctx()).unwrap();
        assert!(out.contains("spacing: 12.95pt + 28.95pt"), "{out}");
    }

    #[test]
    fn heading_par_spacing_is_zero_so_block_owns_the_gap() {
        let rule = gb_rule();
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        assert!(out.contains("set par("), "{out}");
        assert!(out.contains("spacing: 0pt"), "{out}");
    }

    #[test]
    fn zero_margin_heading_block_uses_leading_not_zero() {
        // Fixture h3: 16pt text, 22pt line height, zero before/after.
        let rule = gb_rule();
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        let h3 = rule_body(&out, 3);
        assert!(h3.contains("above: 6pt"), "{h3}");
        assert!(h3.contains("below: 6pt"), "{h3}");
        assert!(!h3.contains("above: 0pt"), "{h3}");
    }

    #[test]
    fn nonzero_margin_heading_block_keeps_config_value() {
        // Fixture h1: before/after 1lines = 1.5em.
        let rule = gb_rule();
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        let h1 = rule_body(&out, 1);
        assert!(h1.contains("#v(1.5em)"), "{h1}");
        assert!(h1.contains("above: 0pt"), "{h1}");
        assert!(h1.contains("below: 1.5em"), "{h1}");
    }

    #[test]
    fn zero_margin_heading_emits_no_v() {
        let rule = gb_rule();
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        let h3 = rule_body(&out, 3);
        assert!(!h3.contains("#v("), "{h3}");
        let h4 = rule_body(&out, 4);
        assert!(!h4.contains("#v("), "{h4}");
    }

    #[test]
    fn center_align_goes_to_set_align_not_par_or_block() {
        // Fixture h1 is centered; `set par` and `block` both reject `align`.
        let rule = gb_rule();
        let par = par_args(&rule.content.h1, &ctx(), "0pt").unwrap();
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

        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        assert!(out.contains("set align(center)"), "{out}");
        assert!(!out.contains("align: center"), "{out}");
    }

    #[test]
    fn justify_body_emits_no_set_align() {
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
        assert!(!out.contains("set heading(numbering"), "{out}");
    }

    #[test]
    fn heading_numbering_is_set_when_enabled() {
        let rule = gb_rule();
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        assert!(
            out.contains("#set heading(numbering: ezdoc-num-h)"),
            "{out}"
        );
    }

    #[test]
    fn headings_are_sticky_to_following_content() {
        let rule = gb_rule();
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        assert!(out.contains("sticky: true"), "{out}");
    }

    #[test]
    fn extra_heading_levels_beyond_h4_render_their_own_rule() {
        // The fixture's `content.extra` carries an h5.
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
        let note = rule.content.h1.clone();
        rule.content.extra.insert("note".to_owned(), note);
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        assert!(!out.contains("level: 0"), "{out}");
        assert!(!out.contains("note"), "{out}");
        assert!(out.contains("heading.where(level: 5)"), "{out}");
    }

    #[test]
    fn h0_heading_key_is_skipped() {
        let mut rule = gb_rule();
        let h0 = rule.content.h1.clone();
        rule.content.extra.insert("h0".to_owned(), h0);
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        assert!(!out.contains("heading.where(level: 0)"), "{out}");
        assert!(out.contains("heading.where(level: 1)"), "{out}");
        assert!(out.contains("heading.where(level: 5)"), "{out}");
    }

    #[test]
    fn heading_show_rule_reconciles_numbering_outside_body() {
        // Without this, a custom show rule silently drops the heading number.
        let rule = gb_rule();
        let out = render_heading_rules(&rule.content, &rule.parser, &ctx()).unwrap();
        assert!(
            out.contains("#counter(heading).display(it.numbering)"),
            "numbering reconciliation missing from {out}"
        );
    }
}
