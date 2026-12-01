// src-tauri/crates/ezdoc-rules/src/rule.rs
//
// Hand-written serde definitions for `RuleConfig`; `deserialize_present` keeps three states.

use indexmap::IndexMap;
use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;

/// Wraps every present field in `Some`, keeping missing/`null`/value apart as `Option<Option<T>>`.
fn deserialize_present<'de, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

/// CSS length stored as a string, since JSON may carry the number `0` or a value like `16pt`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CssLength(pub String);

/// Paragraph spacing stored as a string, also accepting `""` and `"Nlines"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CssParagraphSpacing(pub String);

/// Implements identical string-or-number deserialization for both newtypes, avoiding duplication.
macro_rules! string_or_number {
    ($name:ident, $expecting:literal) => {
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                struct V;
                impl<'de> Visitor<'de> for V {
                    type Value = $name;
                    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                        f.write_str($expecting)
                    }
                    fn visit_str<E: de::Error>(self, v: &str) -> Result<$name, E> {
                        Ok($name(v.to_owned()))
                    }
                    fn visit_i64<E: de::Error>(self, v: i64) -> Result<$name, E> {
                        Ok($name(v.to_string()))
                    }
                    fn visit_u64<E: de::Error>(self, v: u64) -> Result<$name, E> {
                        Ok($name(v.to_string()))
                    }
                    fn visit_f64<E: de::Error>(self, v: f64) -> Result<$name, E> {
                        Ok($name(v.to_string()))
                    }
                }
                deserializer.deserialize_any(V)
            }
        }
    };
}

string_or_number!(CssLength, "a CSS length string or the number 0");
string_or_number!(
    CssParagraphSpacing,
    "a spacing string, an empty string, or the number 0"
);

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextFontConfig {
    pub latin_family: String,
    pub cjk_family: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cn_quote_family: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cn_book_title_family: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextStyleColors {
    pub text: String,
    pub background: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextStyleConfig {
    pub size: CssLength,
    pub weight: u16,
    pub colors: TextStyleColors,
    /// Heading number template; `null` and the `"0lines"` sentinel both suppress numbering.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_present"
    )]
    pub index: Option<Option<String>>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParagraphSpacingConfig {
    pub line_height: String,
    pub before: CssParagraphSpacing,
    pub after: CssParagraphSpacing,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParagraphConfig {
    pub align: String,
    pub indent: CssLength,
    pub spacing: ParagraphSpacingConfig,
    /// Characters per line; `null` requests natural wrapping while absent means unset.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_present"
    )]
    pub chars_per_line: Option<Option<u32>>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentItemConfig {
    pub fonts: TextFontConfig,
    pub style: TextStyleConfig,
    pub paragraph: ParagraphConfig,
}

/// Body and h1–h4 are required headings; any other heading level lands in `extra`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ContentConfig {
    pub body: ContentItemConfig,
    pub h1: ContentItemConfig,
    pub h2: ContentItemConfig,
    pub h3: ContentItemConfig,
    pub h4: ContentItemConfig,
    /// `IndexMap` keeps author order so levels are not alphabetized when serializing back.
    #[serde(flatten)]
    pub extra: IndexMap<String, ContentItemConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageDimensions {
    pub width: CssLength,
    pub height: CssLength,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageMargins {
    pub top: CssLength,
    pub right: CssLength,
    pub bottom: CssLength,
    pub left: CssLength,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageConfig {
    #[serde(default = "default_orientation")]
    pub orientation: String,
    pub dimensions: PageDimensions,
    pub margins: PageMargins,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaginationStyleColors {
    pub text: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaginationStyleConfig {
    pub fonts: TextFontConfig,
    pub size: CssLength,
    pub weight: u16,
    pub colors: PaginationStyleColors,
}

/// Shared by vertical and horizontal pagination anchors, which differ only in allowed values.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaginationAnchor {
    pub anchor: String,
    pub offset: CssLength,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaginationPositionConfig {
    pub vertical: PaginationAnchor,
    pub horizontal: PaginationAnchor,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaginationConfig {
    pub enabled: bool,
    pub format: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number_style: Option<String>,
    pub style: PaginationStyleConfig,
    pub position: PaginationPositionConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParserConfig {
    #[serde(default)]
    pub html: bool,
    #[serde(default = "default_enter_style")]
    pub enter_style: String,
    #[serde(default = "default_true")]
    pub linkify: bool,
    #[serde(default = "default_true")]
    pub typographer: bool,
    #[serde(default)]
    pub heading_numbering: bool,
    #[serde(default)]
    pub disabled_syntax: Vec<String>,
    #[serde(default)]
    pub local_style_aliases: IndexMap<String, String>,
    /// When present, overrides `content.hN.style.index` for matching heading levels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heading_styles: Option<IndexMap<String, String>>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorSettings {
    #[serde(default = "default_font_size")]
    pub font_size: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(default = "default_true")]
    pub line_numbers: bool,
    #[serde(default = "default_true")]
    pub word_wrap: bool,
    #[serde(default = "default_tab_size")]
    pub tab_size: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSettings {
    #[serde(default = "default_zoom")]
    pub zoom: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoSaveConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_auto_save_interval")]
    pub interval: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleConfig {
    pub name: String,
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub content: ContentConfig,
    pub page: PageConfig,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pagination: Option<PaginationConfig>,
    pub parser: ParserConfig,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub editor: Option<EditorSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview: Option<PreviewSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_save: Option<AutoSaveConfig>,
}

fn default_true() -> bool {
    true
}
fn default_orientation() -> String {
    "portrait".to_owned()
}
fn default_enter_style() -> String {
    "paragraph".to_owned()
}
fn default_font_size() -> u32 {
    18
}
fn default_tab_size() -> u32 {
    2
}
fn default_zoom() -> u32 {
    100
}
fn default_auto_save_interval() -> u64 {
    30000
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixture shared with the TS side; the path is relative to `src-tauri/`.
    const FULL: &str = include_str!("../../../../src/engine/schema/test/rule-config-full.yaml");

    #[test]
    fn full_fixture_round_trips_without_loss() {
        // Parse into `serde_json::Value` so the round-trip comparison stays at the value level.
        let original: serde_json::Value =
            serde_yaml::from_str(FULL).expect("fixture must be valid YAML");
        let typed: RuleConfig = serde_json::from_value(original.clone())
            .expect("fixture must deserialize into RuleConfig");
        let round_tripped = serde_json::to_value(&typed).expect("RuleConfig must serialize");
        // A mismatch means field drift: check the diff for which paths are missing or extra.
        assert_eq!(original, round_tripped);
    }

    #[test]
    fn catchall_captures_extra_heading_levels() {
        let typed: RuleConfig = serde_yaml::from_str(FULL).unwrap();
        assert!(
            typed.content.extra.contains_key("h5"),
            "h5 must land in the catchall map, not be dropped"
        );
    }

    #[test]
    fn css_length_accepts_bare_zero_number() {
        // Covers the bare-number branch: YAML/JSON may write `0` instead of `"0"`.
        let parsed: CssLength = serde_json::from_str("0").unwrap();
        assert_eq!(parsed, CssLength("0".to_owned()));
    }

    #[test]
    fn paragraph_spacing_accepts_empty_string() {
        let parsed: CssParagraphSpacing = serde_json::from_str("\"\"").unwrap();
        assert_eq!(parsed, CssParagraphSpacing(String::new()));
    }

    /// The shared fixture omits `null`, so the three states need a dedicated round-trip test.
    #[test]
    fn nullable_optional_index_distinguishes_missing_null_and_value() {
        let missing: TextStyleConfig = serde_json::from_str(
            r##"{"size":"16pt","weight":400,"colors":{"text":"#000","background":"#fff"}}"##,
        )
        .unwrap();
        assert_eq!(missing.index, None);
        assert_eq!(
            serde_json::to_value(&missing).unwrap().get("index"),
            None,
            "missing key must stay missing after round-trip"
        );

        let explicit_null: TextStyleConfig = serde_json::from_str(
            r##"{"size":"16pt","weight":400,"colors":{"text":"#000","background":"#fff"},"index":null}"##,
        )
        .unwrap();
        assert_eq!(explicit_null.index, Some(None));
        assert_eq!(
            serde_json::to_value(&explicit_null).unwrap().get("index"),
            Some(&serde_json::Value::Null),
            "explicit null must round-trip as null, not vanish into a missing key"
        );

        let with_value: TextStyleConfig = serde_json::from_str(
            r##"{"size":"16pt","weight":400,"colors":{"text":"#000","background":"#fff"},"index":"{arabicIndex}."}"##,
        )
        .unwrap();
        assert_eq!(with_value.index, Some(Some("{arabicIndex}.".to_owned())));
    }

    #[test]
    fn nullable_optional_chars_per_line_distinguishes_missing_null_and_value() {
        let missing: ParagraphConfig = serde_json::from_str(
            r#"{"align":"left","indent":"0","spacing":{"lineHeight":"1.5","before":"0","after":"0"}}"#,
        )
        .unwrap();
        assert_eq!(missing.chars_per_line, None);
        assert_eq!(
            serde_json::to_value(&missing).unwrap().get("charsPerLine"),
            None
        );

        let explicit_null: ParagraphConfig = serde_json::from_str(
            r#"{"align":"left","indent":"0","spacing":{"lineHeight":"1.5","before":"0","after":"0"},"charsPerLine":null}"#,
        )
        .unwrap();
        assert_eq!(explicit_null.chars_per_line, Some(None));
        assert_eq!(
            serde_json::to_value(&explicit_null)
                .unwrap()
                .get("charsPerLine"),
            Some(&serde_json::Value::Null)
        );

        let with_value: ParagraphConfig = serde_json::from_str(
            r#"{"align":"left","indent":"0","spacing":{"lineHeight":"1.5","before":"0","after":"0"},"charsPerLine":28}"#,
        )
        .unwrap();
        assert_eq!(with_value.chars_per_line, Some(Some(28)));
    }
}
