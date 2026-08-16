//! 版面几何回归测试：从编译后的 Frame 量真实墨迹位置。
//!
//! 序言层的字符串断言证明不了排版正确 —— 行距公式在代数上自洽也可能渲染出
//! 重叠（`leading` 为负），长串不断行也只在版面上看得见。这里直接量渲染结果。

#![cfg(test)]

use std::path::PathBuf;
use typst::layout::{Frame, FrameItem};
use typst_layout::PagedDocument;

use super::preamble::generate_preamble;
use super::rule::RuleConfig;

/// 一行文字的实测几何。
struct InkLine {
    baseline_pt: f64,
    size_pt: f64,
    ink_top_pt: f64,
    ink_bottom_pt: f64,
    text: String,
}

/// 递归遍历 Frame，累加偏移，收集所有 TextItem 的墨迹范围。
fn collect_lines(frame: &Frame, offset_y: f64, out: &mut Vec<InkLine>) {
    for (pos, item) in frame.items() {
        let y = offset_y + pos.y.to_pt();
        match item {
            FrameItem::Group(g) => collect_lines(&g.frame, y + g.transform.ty.to_pt(), out),
            FrameItem::Text(t) => {
                let m = t.font.metrics();
                let size = t.size.to_pt();
                out.push(InkLine {
                    baseline_pt: y,
                    size_pt: size,
                    // y 向下为正：墨迹上界 = 基线 − ascender；descender 本身是负值
                    ink_top_pt: y - m.ascender.get() * size,
                    ink_bottom_pt: y - m.descender.get() * size,
                    text: t.text.to_string(),
                });
            }
            _ => {}
        }
    }
}

fn gb_rule() -> RuleConfig {
    serde_json::from_str(include_str!("../../../src/engine/schema/test/rule-config-full.json"))
        .expect("fixture must parse")
}

/// 编译源码并收集所有行，按基线排序。
fn measure(source: &str) -> Vec<InkLine> {
    let font_store = super::fonts::load_font_store(&[]);
    let mut world = super::world::EzdocWorld::new("", font_store, PathBuf::from("/tmp"));
    world.set_source(source);
    let doc: PagedDocument = typst::compile(&world)
        .output
        .unwrap_or_else(|e| panic!("compile must succeed: {e:?}"));
    let mut lines = Vec::new();
    for page in doc.pages() {
        collect_lines(&page.frame, 0.0, &mut lines);
    }
    lines.sort_by(|a, b| a.baseline_pt.partial_cmp(&b.baseline_pt).unwrap());
    lines
}

fn build_source(config: &RuleConfig, markdown: &str) -> String {
    let preamble = generate_preamble(config).unwrap();
    let body = super::markdown::emit::emit(markdown, &config.parser).unwrap();
    format!("{preamble}\n{body}")
}

/// 同字号的相邻行：(基线距, 墨迹间隙)。
fn same_size_gaps(lines: &[InkLine]) -> Vec<(f64, f64)> {
    lines
        .windows(2)
        .filter(|w| {
            (w[0].baseline_pt - w[1].baseline_pt).abs() > 0.01 && w[0].size_pt == w[1].size_pt
        })
        .map(|w| (w[1].baseline_pt - w[0].baseline_pt, w[1].ink_top_pt - w[0].ink_bottom_pt))
        .collect()
}

const LONG_BODY: &str = "这是一段足够长的正文用来强制换行观察相邻两行之间墨迹的实际间隙有没有重叠现象发生请继续写满这一行并溢出到第二行第三行。";

#[test]
fn absolute_line_height_gives_configured_pitch_without_overlap() {
    // 正文 16pt / 行高 28.95pt（GB/T 9704）。行盒被钉成 1em，所以墨迹间隙
    // 恰等于 leading = 28.95 − 16 = 12.95pt。
    let config = gb_rule();
    let lines = measure(&build_source(&config, LONG_BODY));
    let gaps = same_size_gaps(&lines);
    assert!(!gaps.is_empty(), "正文必须换行才量得到间距");
    for (pitch, gap) in gaps {
        assert!((pitch - 28.95).abs() < 0.05, "基线距应为 28.95pt，实测 {pitch}");
        assert!(gap > 0.0, "墨迹不得重叠，实测间隙 {gap}");
    }
}

#[test]
fn percent_line_height_gives_configured_pitch_without_overlap() {
    // 回归：`line_height_to_leading` 曾自造 `content_width_pt: 0.0` 的 ctx，
    // 把 `%` 当版心宽百分比算出 0pt → leading = −16pt → 基线距 0，整段字叠死。
    // 150% × 16pt = 24pt。
    let mut config = gb_rule();
    config.content.body.paragraph.spacing.line_height = "150%".into();
    let lines = measure(&build_source(&config, LONG_BODY));
    let gaps = same_size_gaps(&lines);
    assert!(!gaps.is_empty(), "正文必须换行才量得到间距");
    for (pitch, gap) in gaps {
        assert!((pitch - 24.0).abs() < 0.05, "基线距应为 24pt，实测 {pitch}");
        assert!(gap > 0.0, "墨迹不得重叠，实测间隙 {gap}");
    }
}

#[test]
fn millimetre_line_height_gives_configured_pitch_without_overlap() {
    // 回归：`css_length_to_typst` 对 mm 原样返回，直接相减等于把 10mm 当 10pt，
    // leading = −6pt。10mm = 28.3465pt。
    let mut config = gb_rule();
    config.content.body.paragraph.spacing.line_height = "10mm".into();
    let lines = measure(&build_source(&config, LONG_BODY));
    let gaps = same_size_gaps(&lines);
    assert!(!gaps.is_empty(), "正文必须换行才量得到间距");
    for (pitch, gap) in gaps {
        assert!((pitch - 28.3465).abs() < 0.05, "基线距应为 28.3465pt，实测 {pitch}");
        assert!(gap > 0.0, "墨迹不得重叠，实测间隙 {gap}");
    }
}

#[test]
fn long_unbroken_run_breaks_instead_of_overflowing() {
    // 问题 4：Typst 遵循 UAX #14，无断点长串整体成一行冲出版心。
    // `hyphenate: true` 救不了（重复字母无词典断点，实测仍单行）；
    // emit 层插 U+200B 给断点机会。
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

// 「容器后的标题」的渲染级验证暂缺：序言层还没有 `#let ezdoc-local`，
// 含 `:::` 容器的文档目前一律编译失败（`unknown variable: ezdoc-local`）。
// 换行修复本身由 emit 层的 `block_after_container_starts_on_its_own_line`
// 锁定；等 local-style 的序言侧落地后，这里再补渲染级断言。

#[test]
fn heading_renders_larger_than_body() {
    // 标题真的成了标题（而不是被当字面量的 `= 标题`）。h1 22pt vs 正文 16pt。
    let config = gb_rule();
    let lines = measure(&build_source(&config, "# 标题\n\n正文内容\n"));
    let heading = lines.iter().find(|l| l.text.contains('标')).expect("标题必须出现");
    let body = lines.iter().find(|l| l.text.contains('正')).expect("正文必须出现");
    assert!(
        heading.size_pt > body.size_pt,
        "标题字号 {} 应大于正文 {}",
        heading.size_pt,
        body.size_pt
    );
    assert!((heading.size_pt - 22.0).abs() < 0.01, "h1 应为 22pt，实测 {}", heading.size_pt);
}
