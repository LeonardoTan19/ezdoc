//! SVG 导出：`CompiledDocument` → 逐页 SVG 字符串 + 页面尺寸。
//! 预览会话在此之上包缓存 / revision / manifest，见 `preview`。

use super::super::compiler::CompiledDocument;

/// 逐页 SVG 导出结果：SVG 字符串 + 页面尺寸。
pub struct SvgPages {
    pub pages: Vec<String>,
    pub page_width_pt: f64,
    pub page_height_pt: f64,
}

/// 编译产物 → 逐页 SVG。
pub fn to_svg_pages(doc: &CompiledDocument) -> SvgPages {
    let pages = doc.doc.pages();
    // findings §3.1：PagedDocument::pages() 是方法；Page 持有 pub `frame` 字段。
    let page_width_pt = pages
        .first()
        .map(|p| p.frame.width().to_pt())
        .unwrap_or(0.0);
    let page_height_pt = pages
        .first()
        .map(|p| p.frame.height().to_pt())
        .unwrap_or(0.0);
    SvgPages {
        pages: pages
            .iter()
            .map(|page| typst_svg::svg(page, &typst_svg::SvgOptions::default()))
            .collect(),
        page_width_pt,
        page_height_pt,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::compiler::Compiler;
    use crate::engine::rule::RuleConfig;
    use std::path::PathBuf;

    fn gb_rule() -> RuleConfig {
        serde_json::from_str(include_str!(
            "../../../../src/engine/schema/test/rule-config-full.json"
        ))
        .expect("fixture must parse")
    }

    #[test]
    fn to_svg_pages_produces_pages() {
        let config = gb_rule();
        let compiler = Compiler::new_for_test(vec![], PathBuf::from("/tmp"));
        let source = compiler.build_source("正文段落测试", &config).unwrap();
        let doc = compiler.compile(&source).unwrap();
        let svg = to_svg_pages(&doc);
        assert!(!svg.pages.is_empty(), "at least one page");
        assert!(svg.pages[0].starts_with("<svg"), "SVG content");
        assert!(svg.page_width_pt > 0.0 && svg.page_height_pt > 0.0);
    }
}
