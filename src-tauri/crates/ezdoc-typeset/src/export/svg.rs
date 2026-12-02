//! Exports a [`CompiledDocument`] to one SVG string per page plus the page size.
//! Preview state such as caching and revisions lives in `preview`.

use super::super::compiler::CompiledDocument;

/// One SVG string per page, with the page dimensions in points.
pub struct SvgPages {
    pub pages: Vec<String>,
    pub page_width_pt: f64,
    pub page_height_pt: f64,
}

/// Renders one page of the document as an SVG string.
pub fn to_svg_page(page: &typst_layout::Page) -> String {
    typst_svg::svg(page, &typst_svg::SvgOptions::default())
}

/// Renders every page of the document as an SVG string.
pub fn to_svg_pages(doc: &CompiledDocument) -> SvgPages {
    let pages = doc.pages();
    let page_width_pt = pages
        .first()
        .map(|p| p.frame.width().to_pt())
        .unwrap_or(0.0);
    let page_height_pt = pages
        .first()
        .map(|p| p.frame.height().to_pt())
        .unwrap_or(0.0);
    SvgPages {
        pages: pages.iter().map(to_svg_page).collect(),
        page_width_pt,
        page_height_pt,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::Compiler;
    use ezdoc_rules::rule::RuleConfig;
    use std::path::PathBuf;

    fn gb_rule() -> RuleConfig {
        serde_yaml::from_str(include_str!(
            "../../../../../src/engine/schema/test/rule-config-full.yaml"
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
