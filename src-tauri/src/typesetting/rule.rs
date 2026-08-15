// src-tauri/src/typesetting/rule.rs
//
// serde 镜像：真相源是 TS 侧 `src/engine/schema/` 下的 Zod schema。见该目录下
// `schema-traversal.ts` 顶部注释，为何这里手写而非 codegen。

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// Zod 的 `.nullable().optional()` 有三种状态：缺省 / `null` / 值，JSON 里
/// 这三者不同。plain `Option<T>` 只能表达两种（serde 反序列化时会把 `null`
/// 和缺省都收成 `None`），round-trip 会把 `null` 丢成缺省键。用
/// `Option<Option<T>>`（外层=是否出现在 JSON 里，内层=是否为 null）保留三态，
/// 配合此 helper 强制"字段出现即包一层 Some"，区别于 serde 默认的
/// "反序列化 Option<Option<T>> 遇 null 会拍扁成 None" 行为。
fn deserialize_present<'de, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

/// CSS 长度。Zod 侧是 `z.union([z.literal(0), z.string().regex(...)])`，
/// 所以 JSON 里既可能是数字 0 也可能是 "16pt"。统一收成字符串。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CssLength(pub String);

/// 段落间距。Zod 侧另允许 "" 与 "Nlines"，同样收成字符串。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CssParagraphSpacing(pub String);

/// 两个 newtype 的反序列化逻辑相同（接受字符串或数字），用宏避免重复。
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

// ─── Content ────────────────────────────────────────────────────────────────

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
    /// 标题编号模板。Zod: `z.string().nullable().optional()`。三态：缺省 /
    /// `null`（显式不编号）/ 值。`哨兵值 "0lines"`（parser 侧沿用同一套语义）
    /// 也表示该级不编号，但那是字符串值，不是这里的 None（见 spec §5 第 2 条）。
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
    /// Zod: `z.number().int().positive().nullable().optional()`。同 `index`
    /// 的三态问题：`null`（显式自然换行）与缺省（未设置）在 JSON 里不同，
    /// 用 `Option<Option<u32>>` 保留区分。是整数不是浮点。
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

/// 对位 Zod 的 `.catchall(ContentItemConfigSchema)`：body + h1–h4 必需，其余落进 extra。
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ContentConfig {
    pub body: ContentItemConfig,
    pub h1: ContentItemConfig,
    pub h2: ContentItemConfig,
    pub h3: ContentItemConfig,
    pub h4: ContentItemConfig,
    #[serde(flatten)]
    pub extra: BTreeMap<String, ContentItemConfig>,
}

// ─── Page ───────────────────────────────────────────────────────────────────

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

// ─── Pagination ─────────────────────────────────────────────────────────────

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

/// vertical 与 horizontal 共用：Zod 侧是两个匿名内联对象，字段名与形状完全
/// 相同（anchor + offset），合成一个类型不改变 JSON 形状。取值域不同
/// （垂直只有 top/bottom，水平有五个），差异在 Task 7 用时判别。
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

// ─── Parser / editor / preview / autosave ──────────────────────────────────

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
    pub local_style_aliases: BTreeMap<String, String>,
    /// 存在时覆盖同级的 content.hN.style.index（见 spec §5 第 2 条）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heading_styles: Option<BTreeMap<String, String>>,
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

// ─── Root ───────────────────────────────────────────────────────────────────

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

    /// fixture 与 TS 侧共用，路径相对 src-tauri/
    const FULL: &str = include_str!("../../../src/engine/schema/test/rule-config-full.json");

    #[test]
    fn full_fixture_round_trips_without_loss() {
        let original: serde_json::Value =
            serde_json::from_str(FULL).expect("fixture must be valid JSON");
        let typed: RuleConfig = serde_json::from_value(original.clone())
            .expect("fixture must deserialize into RuleConfig");
        let round_tripped = serde_json::to_value(&typed).expect("RuleConfig must serialize");
        // 不等即意味着字段漂移：Rust 少字段则被丢掉，多字段则凭空多出。
        // 断言前先看 diff 里缺的是哪条路径。
        assert_eq!(original, round_tripped);
    }

    #[test]
    fn catchall_captures_extra_heading_levels() {
        let typed: RuleConfig = serde_json::from_str(FULL).unwrap();
        assert!(
            typed.content.extra.contains_key("h5"),
            "h5 must land in the catchall map, not be dropped"
        );
    }

    #[test]
    fn css_length_accepts_bare_zero_number() {
        // Zod 的 z.literal(0) 分支：YAML/JSON 里写裸数字 0 而非 "0"
        let parsed: CssLength = serde_json::from_str("0").unwrap();
        assert_eq!(parsed, CssLength("0".to_owned()));
    }

    #[test]
    fn paragraph_spacing_accepts_empty_string() {
        let parsed: CssParagraphSpacing = serde_json::from_str("\"\"").unwrap();
        assert_eq!(parsed, CssParagraphSpacing(String::new()));
    }

    /// 共享 fixture 按 Step 3 的约束不含 null（round-trip 值级相等的前提），
    /// 所以 null 状态的三态区分要单独测：缺省 / null / 值必须各自 round-trip
    /// 保真，不能被 serde 拍扁成同一种。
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
