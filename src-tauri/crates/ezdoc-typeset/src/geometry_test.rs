//! 版面几何回归测试：从编译后的 Frame 量真实墨迹位置。
//!
//! 序言层的字符串断言证明不了排版正确 —— 行距公式在代数上自洽也可能渲染出
//! 重叠（`leading` 为负），长串不断行也只在版面上看得见。这里直接量渲染结果。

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

/// 一行文字的实测几何。
struct InkLine {
    /// 所在页。跨页的基线不可比，行距只在同页内量。
    page: usize,
    baseline_pt: f64,
    size_pt: f64,
    ink_top_pt: f64,
    ink_bottom_pt: f64,
    text: String,
    /// 文本 run 左缘；首行缩进断言用。
    x_pt: f64,
}

/// 系统字体扫描是重操作（数十秒），整个测试二进制共享一份。
fn font_store() -> Arc<FontStore> {
    static STORE: OnceLock<Arc<FontStore>> = OnceLock::new();
    STORE.get_or_init(|| Arc::new(load_font_store(&[]))).clone()
}

/// 编译源码为分页文档；失败直接 panic（这些测试只关心量到的几何）。
fn compile_doc(source: &str) -> PagedDocument {
    let world = EzdocWorld::new(source, font_store(), PathBuf::from("/tmp"));
    typst::compile(&world)
        .output
        .unwrap_or_else(|e| panic!("compile must succeed: {e:?}"))
}

/// 递归遍历 Frame，累加偏移，收集所有 TextItem 的墨迹范围。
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
                    // y 向下为正：墨迹上界 = 基线 − ascender；descender 本身是负值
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

/// 编译源码并收集所有行，按 (页, 基线) 排序。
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

/// CSS 长度 → pt。fixture 的页边距与字号都是绝对单位。
fn length_pt(length: &CssLength) -> f64 {
    css_length_to_pt_with_font_base(&length.0, 16.0)
        .unwrap_or_else(|| panic!("无法换算成 pt 的长度：{}", length.0))
}

/// 版心左缘（fixture 为 28mm 左边距）。
fn left_margin_pt(config: &RuleConfig) -> f64 {
    length_pt(&config.page.margins.left)
}

/// 版心上缘（fixture 为 37mm 上边距）。
fn top_margin_pt(config: &RuleConfig) -> f64 {
    length_pt(&config.page.margins.top)
}

fn build_source(config: &RuleConfig, markdown: &str) -> String {
    let preamble = generate_preamble(config).unwrap();
    let body = super::markdown::emit::emit(markdown, &config.parser).unwrap();
    format!("{preamble}\n{body}")
}

/// 同页、同字号的相邻行：(基线距, 墨迹间隙)。同一基线上的多个 run 是同一
/// 行被切成几段，不算换行。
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

/// 把正文行高设为 `line_height`（`None` 保留 fixture 默认的 28.95pt），断言
/// 换行后的基线距恒为 `expected_pt`，且墨迹之间有正间隙（不重叠）。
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
    // 正文 16pt / 行高 28.95pt（GB/T 9704）。行盒被钉成 1em，所以墨迹间隙
    // 恰等于 leading = 28.95 − 16 = 12.95pt。
    assert_body_line_pitch(None, 28.95);
}

#[test]
fn percent_line_height_gives_configured_pitch_without_overlap() {
    // 回归：`line_height_to_leading` 曾自造 `content_width_pt: 0.0` 的 ctx，
    // 把 `%` 当版心宽百分比算出 0pt → leading = −16pt → 基线距 0，整段字叠死。
    // 150% × 16pt = 24pt。
    assert_body_line_pitch(Some("150%"), 24.0);
}

#[test]
fn millimetre_line_height_gives_configured_pitch_without_overlap() {
    // 回归：`css_length_to_typst` 对 mm 原样返回，直接相减等于把 10mm 当 10pt，
    // leading = −6pt。10mm = 28.3465pt。
    assert_body_line_pitch(Some("10mm"), 28.3465);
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

#[test]
fn container_document_compiles_and_heading_after_renders() {
    // 含 `:::` 容器的文档必须编译通过（`#let ezdoc-local` 已落地），且容器后
    // 的标题渲染正确（不为字面量文本、字号命中 h1 的 22pt）。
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
    // 标题真的成了标题（而不是被当字面量的 `= 标题`）。h1 22pt vs 正文 16pt。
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

// ─── 首行缩进 ────────────────────────────────────────────────────────────────
//
// `first-line-indent` 默认 `all: false`，标题后/块内行内内容的首行不缩进；
// 序言层已用 `all: true` + 标题内容包 `#par[...]` 修正，下面从渲染结果量
// 墨迹位置验证（等价于 CSS `p { text-indent }`）。

/// 该字号下所有文本 run 的最小 x（同一条首行的起点，跨 run 的标题也适用）。
fn min_x_of_size(lines: &[InkLine], size_pt: f64) -> f64 {
    lines
        .iter()
        .filter(|l| (l.size_pt - size_pt).abs() < 0.01)
        .map(|l| l.x_pt)
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn every_body_paragraph_is_indented_including_first_after_heading() {
    // 标题后的首段（ParSituation::Other）与连续段（Consecutive）都必须缩进
    // 2em —— 之前首段顶格，只有第二段起才缩进。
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
    // 文档开头第一段（ParSituation::First）同样缩进，不能顶格。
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
    // `block(...)` 内容是行内内容，`set par(first-line-indent:)` 原本完全无效；
    // 标题内容包 `#par[...]` 后，h2（indent 2em、18pt → 36pt）整行首行缩进。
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
    // indent 为 0 的标题（fixture 的 h2 就是 0）不得因 `all: true` 被缩进。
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

// ─── 段落衔接行距 ────────────────────────────────────────────────────────────
//
// 段距由 `par.spacing` 控制（默认 1.2em），`#show par: set block(above/below)`
// 对纯文本段落无效；行盒钉成 1em 后相邻首行基线距 = 字号 + spacing。序言层把
// 正文 spacing 与标题零间距 above/below 都设为 leading，使衔接与段内行距一致
// —— 等价于 margin 为 0 的 `p`/`hN`。

/// 该规则下同字号 16pt 的相邻行基线距（含段落衔接处）是否都是期望行距。
fn assert_uniform_pitch(config: &RuleConfig, doc: &str, expected_pt: f64) {
    let lines = measure(&build_source(config, doc));
    let mut prev: Option<&InkLine> = None;
    let mut checked = 0;
    for l in lines.iter().filter(|l| (l.size_pt - 16.0).abs() < 0.01) {
        if let Some(p) = prev {
            let delta = l.baseline_pt - p.baseline_pt;
            // 跨页的基线不可比；同一基线上的 run 也不是换行。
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

#[test]
fn paragraph_break_pitch_matches_line_pitch() {
    // 之前段落衔接处 35.2pt（默认 1.2em 段距）而段内 28.95pt —— 段落之间
    // 凭空多出一段"新行距"。正文 spacing = leading 后应同为 28.95pt。
    let config = gb_rule();
    let doc = "正文第一段内容足够长以便换行观察行距正文第一段内容足够长以便换行观察行距正文第一段内容足够长以便换行观察行距正文第一段内容足够长以便换行。\n\n正文第二段。\n";
    assert_uniform_pitch(&config, doc, 28.95);
}

/// gb-t-33476 的行高：10.39mm。
const GB33476_LINE_HEIGHT: &str = "10.39mm";
/// 其 pt 值（10.39 × 72 / 25.4 ≈ 29.452pt）。
const GB33476_PITCH_PT: f64 = 10.39 * 72.0 / 25.4;
/// Typst 行盒顶到基线的距离占 1em 的固定比例。
const LINE_BOX_TOP_EM: f64 = 0.75;

/// 把 fixture 调成 gb-t-33476.yaml 的形状：正文与 h2–h4 同字号 16pt、同行高
/// 10.39mm（29.452pt）、before/after 全 0；h1 22pt、2lines/1lines。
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

#[test]
fn gb33476_zero_margin_boundaries_flow_at_line_pitch() {
    // 之前：正文段衔接 35.2pt、标题紧贴正文只有 16.5pt —— 标题行距与正文
    // 不一致、换段多出行距。33476 的 h2/h3/h4 与正文同字号同行高、零段距，
    // 多行标题内部、标题↔正文、正文↔正文的衔接都应同为 29.452pt。
    let mut config = gb_rule();
    to_33476(&mut config);
    let doc = "## 二级标题文字足够长需要换行观察标题行距二级标题文字足够长需要换行观察标题行距二级标题文字足够长需要换行观察标题行距二级标题文字足够长需要换行\n\n正文第一段内容足够长以便换行观察行距正文第一段内容足够长以便换行观察行距正文第一段内容足够长以便换行观察行距正文第一段内容足够长以便换行。\n\n正文第二段。\n";
    assert_uniform_pitch(&config, doc, GB33476_PITCH_PT);
}

// ─── 标题前段距（页面顶部保留）──────────────────────────────────────────────
//
// block 的 `above` 是 weak spacing（weakness 3），页面开头不保留（标题开篇时
// 「前空两行」消失）；序言层把非零 before 以 `#v(...)`（weakness 0）塞进标题
// 块内随块移动 —— 等价于 `h1 { margin-top: 2lines }`。

/// 33476 形状下 h1 基线应距版心上缘的偏移：2 行 before + 行盒顶部 0.75em。
fn h1_baseline_below_top(config: &RuleConfig) -> f64 {
    top_margin_pt(config)
        + 2.0 * GB33476_PITCH_PT
        + LINE_BOX_TOP_EM * length_pt(&config.content.h1.style.size)
}

#[test]
fn title_before_spacing_renders_at_document_start() {
    // 文档以 h1 开篇：标题应位于版心上缘 + 2 行（58.9pt）+ 行盒顶部 0.75em
    // 处，而不是贴版心上缘（修复前实测贴边）。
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
    // 标题落在第二页顶部时 before 仍要保留，且第一页底部不能留下孤悬空白
    // （v 随块移动，而不是被留在上一页）。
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

// ─── 容器 eval 分支（docs §7：长度类 value 经 ezdoc-local-eval 求值） ───────

#[test]
fn container_indent_eval_rule_renders() {
    // `:::content.body.paragraph.indent: 4em` 走 ezdoc-local 的 eval 分支：
    // 容器内段落首行应缩进 4em（64pt），容器外正文走正常段落规则 2em（32pt）。
    // 此前 eval 分支从未被渲染级测试覆盖（现有容器测试只走 rgb 分支）。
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
