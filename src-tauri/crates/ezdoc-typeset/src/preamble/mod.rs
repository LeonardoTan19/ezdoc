pub mod content;
pub mod expression;
pub mod numbering;
pub mod page;
pub mod value;

pub use page::PreambleError;

/// Emits a visible diagnostic instead of failing compilation for unrecognised constructs.
const EZDOC_UNKNOWN_DEFINITION: &str =
    "#let ezdoc-unknown(tag: \"\") = text(fill: rgb(\"#d00\"))[ezdoc-unknown: #tag]\n";

use crate::preamble::content::{render_body_rules, render_heading_rules};
use crate::preamble::numbering::render_numbering_functions;
use crate::preamble::page::render_page_rule;
use crate::preamble::value::{LengthContext, css_length_to_pt_with_font_base};
use ezdoc_rules::rule::{
    CssLength, PaginationAnchor, PaginationConfig, PaginationPositionConfig, PaginationStyleColors,
    PaginationStyleConfig, RuleConfig, TextFontConfig,
};

/// Disabled pagination fallback; [`render_page_rule`] emits nothing for it.
fn disabled_pagination() -> PaginationConfig {
    PaginationConfig {
        enabled: false,
        format: String::new(),
        number_style: None,
        style: PaginationStyleConfig {
            fonts: TextFontConfig {
                latin_family: String::new(),
                cjk_family: String::new(),
                cn_quote_family: None,
                cn_book_title_family: None,
            },
            size: CssLength("12pt".into()),
            weight: 400,
            colors: PaginationStyleColors {
                text: String::new(),
            },
        },
        position: PaginationPositionConfig {
            vertical: PaginationAnchor {
                anchor: "bottom".into(),
                offset: CssLength("0pt".into()),
            },
            horizontal: PaginationAnchor {
                anchor: "center".into(),
                offset: CssLength("0pt".into()),
            },
        },
    }
}

/// Preamble stages, ordered so that [`assemble`] emits dependencies before their users.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreambleStage {
    /// `#let` function definitions.
    Definitions,
    /// `#set page(...)`.
    Page,
    /// `#set text`, `#set par` and `#set align` for body text.
    Content,
    /// `#set heading` and `#show heading` rules.
    Headings,
}

/// One preamble fragment; rule sources are collected and passed to [`assemble`].
#[derive(Debug, Clone)]
pub struct PreambleFragment {
    pub stage: PreambleStage,
    pub code: String,
}

impl PreambleFragment {
    pub fn new(stage: PreambleStage, code: String) -> Self {
        Self { stage, code }
    }
}

/// Joins fragments in stage order, keeping input order within a stage.
pub fn assemble(fragments: Vec<PreambleFragment>) -> String {
    let mut fragments = fragments;
    fragments.sort_by_key(|f| f.stage);
    let mut out = String::new();
    for f in fragments {
        out.push_str(&f.code);
    }
    out
}

/// Renders the full Typst preamble from a rule configuration.
pub fn generate_preamble(config: &RuleConfig) -> Result<String, PreambleError> {
    // Bootstraps context from the body font size and the page width minus side margins.
    let root_font_size_pt =
        css_length_to_pt_with_font_base(&config.content.body.style.size.0, 16.0).unwrap_or(16.0);
    let pt_of = |value: &str| css_length_to_pt_with_font_base(value, root_font_size_pt);
    let w = pt_of(&config.page.dimensions.width.0).unwrap_or(0.0);
    let ml = pt_of(&config.page.margins.left.0).unwrap_or(0.0);
    let mr = pt_of(&config.page.margins.right.0).unwrap_or(0.0);
    let content_width_pt = w - ml - mr;
    let ctx = LengthContext {
        root_font_size_pt,
        content_width_pt,
    };

    let disabled = disabled_pagination();
    let pagination = config.pagination.as_ref().unwrap_or(&disabled);

    // The text fallback stays first; eager `#set` rules need the `#let` definitions below.
    let mut out = String::from("#set text(cjk-latin-spacing: none)\n");
    let fragments = vec![
        PreambleFragment::new(
            PreambleStage::Definitions,
            render_numbering_functions(&config.content, &config.parser, pagination),
        ),
        // Sugar definitions come from the registry; `ezdoc-unknown` is the emitter fallback.
        PreambleFragment::new(
            PreambleStage::Definitions,
            super::markdown::sugar::SugarRegistry::builtin().preamble_definitions(),
        ),
        PreambleFragment::new(
            PreambleStage::Definitions,
            EZDOC_UNKNOWN_DEFINITION.to_owned(),
        ),
        PreambleFragment::new(
            PreambleStage::Page,
            render_page_rule(&config.page, pagination, &ctx)?,
        ),
        PreambleFragment::new(
            PreambleStage::Content,
            render_body_rules(&config.content.body, &ctx)?,
        ),
        PreambleFragment::new(
            PreambleStage::Headings,
            render_heading_rules(&config.content, &config.parser, &ctx)?,
        ),
    ];
    out.push_str(&assemble(fragments));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ezdoc_rules::rule::RuleConfig;

    /// Parses the shared full rule fixture.
    fn gb_rule() -> RuleConfig {
        serde_yaml::from_str(include_str!(
            "../../../../../src/engine/schema/test/rule-config-full.yaml"
        ))
        .expect("fixture must parse")
    }

    #[test]
    fn preamble_includes_all_sections() {
        let config = gb_rule();
        let out = generate_preamble(&config).unwrap();
        assert!(out.contains("#set page("), "page rule: {out}");
        assert!(out.contains("#set text("), "text rule: {out}");
        assert!(
            out.contains("cjk-latin-spacing: none"),
            "cjk-latin-spacing: {out}"
        );
        assert!(
            out.contains("#set heading(numbering: ezdoc-num-h)"),
            "heading numbering: {out}"
        );
        assert!(out.contains("#let ezdoc-num-page("), "num page fn: {out}");
        assert!(out.contains("#let ezdoc-num-h("), "num h fn: {out}");
    }

    #[test]
    fn assemble_sorts_out_of_order_fragments_by_stage() {
        // Out-of-order fragments converge to stage order, keeping input order within each stage.
        let out = assemble(vec![
            PreambleFragment::new(PreambleStage::Headings, "H".to_owned()),
            PreambleFragment::new(PreambleStage::Definitions, "D".to_owned()),
            PreambleFragment::new(PreambleStage::Content, "C".to_owned()),
            PreambleFragment::new(PreambleStage::Page, "P".to_owned()),
            PreambleFragment::new(PreambleStage::Headings, "H2".to_owned()),
        ]);
        assert_eq!(out, "DPCHH2");
    }

    #[test]
    fn generate_preamble_prepends_global_text_rule() {
        // The global text rule comes first, followed immediately by the `#let` definitions.
        // The numbering output starts with a lookup table, so only the `#let` prefix is checked.
        let config = gb_rule();
        let out = generate_preamble(&config).unwrap();
        assert!(
            out.starts_with("#set text(cjk-latin-spacing: none)\n#let "),
            "{out}"
        );
    }
}
