//! Layout geometry regression tests that measure real ink positions from compiled frames.

#![cfg(test)]

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use ezdoc_rules::rule::{CssLength, CssParagraphSpacing, RuleConfig};
use typst::layout::{Frame, FrameItem};
use typst_kit::fonts::FontStore;
use typst_layout::PagedDocument;

use super::compiler::world::EzdocWorld;
use super::fonts::load_font_store;
use super::preamble::generate_preamble;
use super::preamble::value::css_length_to_pt_with_font_base;

/// Measured geometry of one line of text.
struct InkLine {
    /// Page index; baselines on different pages are not comparable.
    page: usize,
    baseline_pt: f64,
    size_pt: f64,
    ink_top_pt: f64,
    ink_bottom_pt: f64,
    text: String,
    /// Left edge of the text run, used to assert first-line indents.
    x_pt: f64,
}

/// Shares one font store across the test binary because scanning system fonts is expensive.
fn font_store() -> Arc<FontStore> {
    static STORE: OnceLock<Arc<FontStore>> = OnceLock::new();
    STORE.get_or_init(|| Arc::new(load_font_store(&[]))).clone()
}

/// Compiles source into a paged document and panics on failure.
fn compile_doc(source: &str) -> PagedDocument {
    let world = EzdocWorld::new(source, font_store(), PathBuf::from("/tmp"));
    typst::compile(&world)
        .output
        .unwrap_or_else(|e| panic!("compile must succeed: {e:?}"))
}

/// Recursively walks a frame, accumulating offsets, and collects the ink bounds of every text item.
fn collect_lines(frame: &Frame, page: usize, offset_x: f64, offset_y: f64, out: &mut Vec<InkLine>) {
    for (pos, item) in frame.items() {
        let x = offset_x + pos.x.to_pt();
        let y = offset_y + pos.y.to_pt();
        match item {
            FrameItem::Group(g) => collect_lines(
                &g.frame,
                page,
                x + g.transform.tx.to_pt(),
                y + g.transform.ty.to_pt(),
                out,
            ),
            FrameItem::Text(t) => {
                let m = t.font.metrics();
                let size = t.size.to_pt();
                out.push(InkLine {
                    page,
                    baseline_pt: y,
                    size_pt: size,
                    // y grows downward, so ink top = baseline - ascender and descender is negative.
                    ink_top_pt: y - m.ascender.get() * size,
                    ink_bottom_pt: y - m.descender.get() * size,
                    text: t.text.to_string(),
                    x_pt: x,
                });
            }
            _ => {}
        }
    }
}

fn gb_rule() -> RuleConfig {
    serde_yaml::from_str(include_str!(
        "../../../../src/engine/schema/test/rule-config-full.yaml"
    ))
    .expect("fixture must parse")
}

/// Compiles source and collects all lines, sorted by page then baseline.
fn measure(source: &str) -> Vec<InkLine> {
    let doc = compile_doc(source);
    let mut lines = Vec::new();
    for (page, p) in doc.pages().iter().enumerate() {
        collect_lines(&p.frame, page, 0.0, 0.0, &mut lines);
    }
    lines.sort_by(|a, b| {
        a.page
            .cmp(&b.page)
            .then(a.baseline_pt.total_cmp(&b.baseline_pt))
    });
    lines
}

/// Converts a CSS length to points; the fixture's margins and font sizes are absolute.
fn length_pt(length: &CssLength) -> f64 {
    css_length_to_pt_with_font_base(&length.0, 16.0)
        .unwrap_or_else(|| panic!("无法换算成 pt 的长度：{}", length.0))
}

/// Left edge of the text area (the fixture uses a 28mm left margin).
fn left_margin_pt(config: &RuleConfig) -> f64 {
    length_pt(&config.page.margins.left)
}

/// Top edge of the text area (the fixture uses a 37mm top margin).
fn top_margin_pt(config: &RuleConfig) -> f64 {
    length_pt(&config.page.margins.top)
}

fn build_source(config: &RuleConfig, markdown: &str) -> String {
    let preamble = generate_preamble(config).unwrap();
    let body = super::markdown::emit::emit(markdown, &config.parser).unwrap();
    format!("{preamble}\n{body}")
}

/// Adjacent same-size lines as (baseline pitch, ink gap), skipping runs on the same baseline.
fn same_size_gaps(lines: &[InkLine]) -> Vec<(f64, f64)> {
    lines
        .windows(2)
        .filter(|w| w[0].page == w[1].page && w[0].size_pt == w[1].size_pt)
        .filter(|w| (w[1].baseline_pt - w[0].baseline_pt).abs() > 0.01)
        .map(|w| {
            (
                w[1].baseline_pt - w[0].baseline_pt,
                w[1].ink_top_pt - w[0].ink_bottom_pt,
            )
        })
        .collect()
}

const LONG_BODY: &str = "这是一段足够长的正文用来强制换行观察相邻两行之间墨迹的实际间隙有没有重叠现象发生请继续写满这一行并溢出到第二行第三行。";

/// Sets body line height and asserts wrapped lines keep `expected_pt` pitch without ink overlap.
fn assert_body_line_pitch(line_height: Option<&str>, expected_pt: f64) {
    let mut config = gb_rule();
    if let Some(lh) = line_height {
        config.content.body.paragraph.spacing.line_height = lh.into();
    }
    let lines = measure(&build_source(&config, LONG_BODY));
    let gaps = same_size_gaps(&lines);
    assert!(!gaps.is_empty(), "正文必须换行才量得到间距");
    for (pitch, gap) in gaps {
        assert!(
            (pitch - expected_pt).abs() < 0.05,
            "基线距应为 {expected_pt}pt，实测 {pitch}"
        );
        assert!(gap > 0.0, "墨迹不得重叠，实测间隙 {gap}");
    }
}

#[test]
fn absolute_line_height_gives_configured_pitch_without_overlap() {
    assert_body_line_pitch(None, 28.95);
}

#[test]
fn percent_line_height_gives_configured_pitch_without_overlap() {
    assert_body_line_pitch(Some("150%"), 24.0);
}

#[test]
fn millimetre_line_height_gives_configured_pitch_without_overlap() {
    assert_body_line_pitch(Some("10mm"), 28.3465);
}

#[test]
fn long_unbroken_run_breaks_instead_of_overflowing() {
    // U+200B break opportunities let a long unbroken run wrap, which hyphenation cannot do.
    let config = gb_rule();
    let lines = measure(&build_source(&config, &"A".repeat(86)));
    let runs: Vec<_> = lines.iter().filter(|l| l.text.contains('A')).collect();
    let mut baselines: Vec<f64> = runs.iter().map(|l| l.baseline_pt).collect();
    baselines.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    assert!(
        baselines.len() > 1,
        "86 个连续字母必须断行，实测只有 {} 条基线",
        baselines.len()
    );
}

#[test]
fn container_document_compiles_and_heading_after_renders() {
    let config = gb_rule();
    let md = ":::content.style.colors.text: '#ff0000'\n\n容器内正文。\n\n:::\n\n# 容器后标题\n\n后续正文。\n";
    let lines = measure(&build_source(&config, md));
    let heading = lines
        .iter()
        .find(|l| l.text.contains("容器后标题"))
        .expect("容器后标题必须出现且渲染");
    assert!(
        (heading.size_pt - 22.0).abs() < 0.01,
        "容器后 h1 应为 22pt，实测 {}",
        heading.size_pt
    );
}

#[test]
fn heading_renders_larger_than_body() {
    let config = gb_rule();
    let lines = measure(&build_source(&config, "# 标题\n\n正文内容\n"));
    let heading = lines
        .iter()
        .find(|l| l.text.contains('标'))
        .expect("标题必须出现");
    let body = lines
        .iter()
        .find(|l| l.text.contains('正'))
        .expect("正文必须出现");
    assert!(
        heading.size_pt > body.size_pt,
        "标题字号 {} 应大于正文 {}",
        heading.size_pt,
        body.size_pt
    );
    assert!(
        (heading.size_pt - 22.0).abs() < 0.01,
        "h1 应为 22pt，实测 {}",
        heading.size_pt
    );
}

/// Minimum x across runs of a given size, tracking the start of a first line across runs.
fn min_x_of_size(lines: &[InkLine], size_pt: f64) -> f64 {
    lines
        .iter()
        .filter(|l| (l.size_pt - size_pt).abs() < 0.01)
        .map(|l| l.x_pt)
        .fold(f64::INFINITY, f64::min)
}

mod first_line_indent {
    use super::*;

    #[test]
    fn every_body_paragraph_is_indented_including_first_after_heading() {
        let config = gb_rule();
        let doc = "## 二级标题\n\n正文第一段。\n\n正文第二段。\n";
        let lines = measure(&build_source(&config, doc));
        let margin = left_margin_pt(&config);
        let first = lines
            .iter()
            .find(|l| l.text.contains("正文第一段"))
            .expect("首段必须出现");
        let second = lines
            .iter()
            .find(|l| l.text.contains("正文第二段"))
            .expect("次段必须出现");
        assert!(
            (first.x_pt - margin - 32.0).abs() < 0.05,
            "标题后的首段应缩进 2em（32pt），实测 {:.2}",
            first.x_pt - margin
        );
        assert!(
            (second.x_pt - margin - 32.0).abs() < 0.05,
            "连续段落应缩进 2em（32pt），实测 {:.2}",
            second.x_pt - margin
        );
    }

    #[test]
    fn first_paragraph_of_document_is_indented() {
        let config = gb_rule();
        let doc = "文档首段观察首行缩进。\n\n文档次段。\n";
        let lines = measure(&build_source(&config, doc));
        let margin = left_margin_pt(&config);
        for l in lines.iter().filter(|l| (l.size_pt - 16.0).abs() < 0.01) {
            assert!(
                (l.x_pt - margin - 32.0).abs() < 0.05,
                "段落 {:?} 应缩进 2em（32pt），实测 {:.2}",
                l.text,
                l.x_pt - margin
            );
        }
    }

    #[test]
    fn heading_paragraph_with_indent_indents_its_own_line() {
        // Wrapping heading content in `#par[...]` makes first-line-indent apply inside the block.
        let mut config = gb_rule();
        config.content.h2.paragraph.indent = CssLength("2em".into());
        let lines = measure(&build_source(&config, "## 二级标题\n\n正文。\n"));
        let margin = left_margin_pt(&config);
        let heading_start = min_x_of_size(&lines, 18.0);
        assert!(
            (heading_start - margin - 36.0).abs() < 0.05,
            "h2 标题行应缩进 2em（36pt），实测 {:.2}",
            heading_start - margin
        );
    }

    #[test]
    fn heading_with_zero_indent_stays_flush() {
        // A heading with zero indent must stay flush despite the `all: true` body indent.
        let config = gb_rule();
        let lines = measure(&build_source(&config, "## 二级标题\n\n正文。\n"));
        let margin = left_margin_pt(&config);
        let heading_start = min_x_of_size(&lines, 18.0);
        assert!(
            (heading_start - margin).abs() < 0.05,
            "h2（indent 0）应顶格，实测缩进 {:.2}",
            heading_start - margin
        );
    }
}

/// Asserts every adjacent 16pt baseline, including paragraph boundaries, matches expected pitch.
fn assert_uniform_pitch(config: &RuleConfig, doc: &str, expected_pt: f64) {
    let lines = measure(&build_source(config, doc));
    let mut prev: Option<&InkLine> = None;
    let mut checked = 0;
    for l in lines.iter().filter(|l| (l.size_pt - 16.0).abs() < 0.01) {
        if let Some(p) = prev {
            let delta = l.baseline_pt - p.baseline_pt;
            // Baselines on different pages are not comparable, nor are runs sharing a baseline.
            if p.page == l.page && delta.abs() > 0.01 {
                assert!(
                    (delta - expected_pt).abs() < 0.05,
                    "16pt 相邻行基线距应为 {expected_pt}pt，实测 {delta:.2}（{:?} → {:?}）",
                    p.text.chars().take(8).collect::<String>(),
                    l.text.chars().take(8).collect::<String>()
                );
                checked += 1;
            }
        }
        prev = Some(l);
    }
    assert!(checked >= 2, "必须量到至少两处行距，实测 {checked}");
}

mod paragraph_transition_pitch {
    use super::*;

    #[test]
    fn paragraph_break_pitch_matches_line_pitch() {
        let config = gb_rule();
        let doc = "正文第一段内容足够长以便换行观察行距正文第一段内容足够长以便换行观察行距正文第一段内容足够长以便换行观察行距正文第一段内容足够长以便换行。\n\n正文第二段。\n";
        assert_uniform_pitch(&config, doc, 28.95);
    }
}

/// Line height of the gb-t-33476 rule.
const GB33476_LINE_HEIGHT: &str = "10.39mm";
/// The same line height in points.
const GB33476_PITCH_PT: f64 = 10.39 * 72.0 / 25.4;
/// Distance from the top of Typst's line box to the baseline, as a fraction of 1em.
const LINE_BOX_TOP_EM: f64 = 0.75;

/// Reshapes the fixture to the gb-t-33476 layout of equal body and h2–h4 metrics and zero margins.
fn to_33476(config: &mut RuleConfig) {
    for item in [
        &mut config.content.body,
        &mut config.content.h2,
        &mut config.content.h3,
        &mut config.content.h4,
    ] {
        item.style.size = CssLength("16pt".into());
        item.paragraph.spacing.line_height = GB33476_LINE_HEIGHT.into();
        item.paragraph.spacing.before = CssParagraphSpacing("0lines".into());
        item.paragraph.spacing.after = CssParagraphSpacing("0lines".into());
    }
    config.content.h1.style.size = CssLength("22pt".into());
    config.content.h1.paragraph.spacing.line_height = GB33476_LINE_HEIGHT.into();
    config.content.h1.paragraph.spacing.before = CssParagraphSpacing("2lines".into());
    config.content.h1.paragraph.spacing.after = CssParagraphSpacing("1lines".into());
}

mod gb33476_transition_pitch {
    use super::*;

    #[test]
    fn gb33476_zero_margin_boundaries_flow_at_line_pitch() {
        let mut config = gb_rule();
        to_33476(&mut config);
        let doc = "## 二级标题文字足够长需要换行观察标题行距二级标题文字足够长需要换行观察标题行距二级标题文字足够长需要换行观察标题行距二级标题文字足够长需要换行\n\n正文第一段内容足够长以便换行观察行距正文第一段内容足够长以便换行观察行距正文第一段内容足够长以便换行观察行距正文第一段内容足够长以便换行。\n\n正文第二段。\n";
        assert_uniform_pitch(&config, doc, GB33476_PITCH_PT);
    }
}

/// Baseline offset of h1 below the text-area top: its before spacing plus the line-box top.
fn h1_baseline_below_top(config: &RuleConfig) -> f64 {
    top_margin_pt(config)
        + 2.0 * GB33476_PITCH_PT
        + LINE_BOX_TOP_EM * length_pt(&config.content.h1.style.size)
}

mod heading_before_spacing {
    use super::*;

    #[test]
    fn title_before_spacing_renders_at_document_start() {
        let mut config = gb_rule();
        to_33476(&mut config);
        let lines = measure(&build_source(&config, "# 标题\n\n正文第二段。\n"));
        let title = lines
            .iter()
            .find(|l| l.text.contains('标'))
            .expect("标题必须出现");
        let expected = h1_baseline_below_top(&config);
        assert!(
            (title.baseline_pt - expected).abs() < 0.1,
            "标题应距版心上缘 2 行（基线 {expected:.2}），实测 {:.2}",
            title.baseline_pt
        );
    }

    #[test]
    fn title_before_spacing_survives_page_break() {
        // Before spacing moves with the block to the next page instead of stranding blank space.
        let mut config = gb_rule();
        to_33476(&mut config);
        let long = "正文段落内容足够长以便换行观察行距正文段落内容足够长以便换行观察行距正文段落内容足够长以便换行观察行距正文段落内容足够长以便换行。\n\n".repeat(6);
        let doc = compile_doc(&build_source(
            &config,
            &format!("{long}# 标题\n\n正文第二段。\n"),
        ));
        assert!(doc.pages().len() >= 2, "测试文档必须跨页");
        let mut page2_lines = Vec::new();
        collect_lines(&doc.pages()[1].frame, 1, 0.0, 0.0, &mut page2_lines);
        let title = page2_lines
            .iter()
            .find(|l| l.text.contains('标'))
            .expect("第二页必须有标题");
        let expected = h1_baseline_below_top(&config);
        assert!(
            (title.baseline_pt - expected).abs() < 0.1,
            "第二页顶部的标题仍应保留 before 2 行（基线 {expected:.2}），实测 {:.2}",
            title.baseline_pt
        );
    }
}

mod container_eval_branch {
    use super::*;

    #[test]
    fn container_indent_eval_rule_renders() {
        // Container length values use the eval branch, so only container paragraphs are indented.
        let config = gb_rule();
        let md = ":::content.body.paragraph.indent: 4em\n\n容器内正文。\n\n:::\n\n容器外正文。\n";
        let lines = measure(&build_source(&config, md));
        let margin = left_margin_pt(&config);
        let inner = lines
            .iter()
            .find(|l| l.text.contains("容器内正文"))
            .expect("容器内正文必须出现");
        let outer = lines
            .iter()
            .find(|l| l.text.contains("容器外正文"))
            .expect("容器外正文必须出现");
        assert!(
            (inner.x_pt - margin - 64.0).abs() < 0.05,
            "容器内应缩进 4em（64pt），实测 {:.2}",
            inner.x_pt - margin
        );
        assert!(
            (outer.x_pt - margin - 32.0).abs() < 0.05,
            "容器外应缩进 2em（32pt），实测 {:.2}",
            outer.x_pt - margin
        );
    }
}
