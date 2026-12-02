//! Value-level validation for [`RuleConfig`].
//!
//! Error codes are i18n-free, so the app translates them by `code`.
//! Issue paths are stable and returned to the frontend as serialized.
//! Structural errors such as missing fields or wrong types belong to serde, not this module.
//! The structural codes remain so an adapter can wrap a serde failure as a [`ValidationIssue`].

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use super::rule::{ContentItemConfig, RuleConfig, TextFontConfig};

/// i18n-free error code serialized as a SCREAMING_SNAKE_CASE string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ValidationErrorCode {
    RuleConfigEmpty,
    RuleConfigObject,
    NonEmptyString,
    CssLength,
    CssLineHeight,
    CssParagraphSpacing,
    CssColor,
    FontWeight,
    TextAlign,
    Boolean,
    EnterStyle,
    PageOrientation,
    PageDimensionsRequired,
    VerticalAnchor,
    HorizontalAnchor,
    PaginationNumberStyle,
    MissingOrInvalidField,
    InvalidExpression,
    Array,
    InvalidSyntaxItem,
    Object,
    String,
    CharsPerLine,
    ConvertibleCssLength,
    AliasKeyEmpty,
    AliasTargetString,
    AliasTargetFormat,
    AliasTargetScope,
    AliasTargetUnsafe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IssueLevel {
    Error,
    Warning,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationIssue {
    pub level: IssueLevel,
    pub path: String,
    pub code: ValidationErrorCode,
    /// Always empty; the app fills in localized text, and the field keeps the wire shape.
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationResult {
    pub valid: bool,
    pub errors: Vec<String>,
    pub issues: Vec<ValidationIssue>,
}

static CSS_LENGTH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^0$|^-?\d+(\.\d+)?(mm|cm|in|pt|px|em|rem|%)$").unwrap());

static CSS_LINE_HEIGHT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^-?\d+(\.\d+)?$|^0$|^-?\d+(\.\d+)?(mm|cm|in|pt|px|em|rem|%)$").unwrap()
});

static CSS_PARAGRAPH_SPACING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^0$|^-?\d+(\.\d+)?(mm|cm|in|pt|px|em|rem|%)$|^-?\d+(\.\d+)?lines$").unwrap()
});

static CSS_COLOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(#([0-9a-fA-F]{3}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})|rgb\(.+\)|rgba\(.+\)|hsl\(.+\)|hsla\(.+\))$",
    )
    .unwrap()
});

/// Units convertible to absolute length for page sizes and margins; `em`, `rem` and `%` fail.
static CONVERTIBLE_LENGTH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(-?(?:\d+\.?\d*|\.\d+))(mm|cm|in|pt|px)$").unwrap());

static PAGINATION_EXPRESSION_ALLOWED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9()+\-*/.\sA-Za-z_]+$").unwrap());

static LOCAL_STYLE_TARGET_PATH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-zA-Z_]\w*(\.[a-zA-Z_]\w*)+$").unwrap());

static PAGINATION_EXPRESSION_BRACES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{([^{}]+)\}").unwrap());

const FONT_WEIGHTS: [u16; 9] = [100, 200, 300, 400, 500, 600, 700, 800, 900];
// The value domain also feeds the schema enums in [`crate::schema`], so it is crate-visible.
pub(crate) const ALIGNS: [&str; 4] = ["left", "center", "right", "justify"];
pub(crate) const ENTER_STYLES: [&str; 2] = ["paragraph", "lineBreak"];
pub(crate) const PAGE_ORIENTATIONS: [&str; 2] = ["portrait", "landscape"];
pub(crate) const VERTICAL_ANCHORS: [&str; 2] = ["top", "bottom"];
pub(crate) const HORIZONTAL_ANCHORS: [&str; 5] = ["left", "center", "right", "outside", "inside"];
pub(crate) const NUMBER_STYLES: [&str; 4] = ["arabic", "roman", "zhHans", "zhHant"];
const UNSAFE_PATH_SEGMENTS: [&str; 3] = ["__proto__", "prototype", "constructor"];
const LOCAL_STYLE_SCOPE_PREFIX: &str = "content.";

pub fn validate_rule(rule: &RuleConfig) -> ValidationResult {
    let mut issues = Vec::new();

    validate_non_empty(&rule.name, "name", &mut issues);
    validate_non_empty(&rule.version, "version", &mut issues);

    validate_content_item(&rule.content.body, "content.body", &mut issues);
    validate_content_item(&rule.content.h1, "content.h1", &mut issues);
    validate_content_item(&rule.content.h2, "content.h2", &mut issues);
    validate_content_item(&rule.content.h3, "content.h3", &mut issues);
    validate_content_item(&rule.content.h4, "content.h4", &mut issues);
    for (level, item) in &rule.content.extra {
        validate_content_item(item, &format!("content.{level}"), &mut issues);
    }

    validate_page(rule, &mut issues);
    validate_pagination(rule, &mut issues);
    validate_parser(rule, &mut issues);

    build_result(issues)
}

fn build_result(issues: Vec<ValidationIssue>) -> ValidationResult {
    let errors = issues
        .iter()
        .filter(|i| i.level == IssueLevel::Error)
        .map(|i| {
            format!(
                "{}: {}",
                i.path,
                serde_json::to_value(i.code)
                    .expect("code serializes")
                    .as_str()
                    .expect("code is a string")
            )
        })
        .collect::<Vec<_>>();

    ValidationResult {
        valid: errors.is_empty(),
        errors,
        issues,
    }
}

fn push_error(issues: &mut Vec<ValidationIssue>, path: &str, code: ValidationErrorCode) {
    issues.push(ValidationIssue {
        level: IssueLevel::Error,
        path: path.to_owned(),
        code,
        message: String::new(),
        params: None,
    });
}

fn push_error_with_params(
    issues: &mut Vec<ValidationIssue>,
    path: &str,
    code: ValidationErrorCode,
    params: BTreeMap<String, String>,
) {
    issues.push(ValidationIssue {
        level: IssueLevel::Error,
        path: path.to_owned(),
        code,
        message: String::new(),
        params: Some(params),
    });
}

fn validate_non_empty(value: &str, path: &str, issues: &mut Vec<ValidationIssue>) {
    if value.trim().is_empty() {
        push_error(issues, path, ValidationErrorCode::NonEmptyString);
    }
}

fn validate_css_length(value: &str, path: &str, issues: &mut Vec<ValidationIssue>) {
    if !CSS_LENGTH.is_match(value.trim()) {
        push_error(issues, path, ValidationErrorCode::CssLength);
    }
}

fn validate_css_line_height(value: &str, path: &str, issues: &mut Vec<ValidationIssue>) {
    if !CSS_LINE_HEIGHT.is_match(value.trim()) {
        push_error(issues, path, ValidationErrorCode::CssLineHeight);
    }
}

fn validate_css_color(value: &str, path: &str, issues: &mut Vec<ValidationIssue>) {
    if !CSS_COLOR.is_match(value.trim()) {
        push_error(issues, path, ValidationErrorCode::CssColor);
    }
}

fn validate_font_weight(value: u16, path: &str, issues: &mut Vec<ValidationIssue>) {
    if !FONT_WEIGHTS.contains(&value) {
        push_error(issues, path, ValidationErrorCode::FontWeight);
    }
}

fn validate_in_set(
    value: &str,
    set: &[&str],
    path: &str,
    code: ValidationErrorCode,
    issues: &mut Vec<ValidationIssue>,
) {
    if !set.contains(&value) {
        push_error(issues, path, code);
    }
}

/// Both `''` and `'0'` are valid spacing values.
fn validate_css_paragraph_spacing(value: &str, path: &str, issues: &mut Vec<ValidationIssue>) {
    if value.is_empty() {
        return;
    }
    if !CSS_PARAGRAPH_SPACING.is_match(value.trim()) {
        push_error(issues, path, ValidationErrorCode::CssParagraphSpacing);
    }
}

fn is_convertible_css_length(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed == "0" || CONVERTIBLE_LENGTH.is_match(trimmed)
}

fn validate_convertible_length(value: &str, path: &str, issues: &mut Vec<ValidationIssue>) {
    if !is_convertible_css_length(value) {
        push_error(issues, path, ValidationErrorCode::ConvertibleCssLength);
    }
}

fn validate_fonts(fonts: &TextFontConfig, path: &str, issues: &mut Vec<ValidationIssue>) {
    validate_non_empty(&fonts.latin_family, &format!("{path}.latinFamily"), issues);
    validate_non_empty(&fonts.cjk_family, &format!("{path}.cjkFamily"), issues);
    if let Some(v) = &fonts.cn_quote_family {
        validate_non_empty(v, &format!("{path}.cnQuoteFamily"), issues);
    }
    if let Some(v) = &fonts.cn_book_title_family {
        validate_non_empty(v, &format!("{path}.cnBookTitleFamily"), issues);
    }
}

fn validate_content_item(item: &ContentItemConfig, path: &str, issues: &mut Vec<ValidationIssue>) {
    validate_fonts(&item.fonts, &format!("{path}.fonts"), issues);

    validate_css_length(&item.style.size.0, &format!("{path}.style.size"), issues);
    validate_font_weight(item.style.weight, &format!("{path}.style.weight"), issues);
    validate_css_color(
        &item.style.colors.text,
        &format!("{path}.style.colors.text"),
        issues,
    );
    validate_css_color(
        &item.style.colors.background,
        &format!("{path}.style.colors.background"),
        issues,
    );

    validate_in_set(
        &item.paragraph.align,
        &ALIGNS,
        &format!("{path}.paragraph.align"),
        ValidationErrorCode::TextAlign,
        issues,
    );
    validate_css_length(
        &item.paragraph.indent.0,
        &format!("{path}.paragraph.indent"),
        issues,
    );
    // Grid target must be a positive integer, so serde rejects non-integers and 0 is checked here.
    if let Some(Some(0)) = item.paragraph.chars_per_line {
        push_error(
            issues,
            &format!("{path}.paragraph.charsPerLine"),
            ValidationErrorCode::CharsPerLine,
        );
    }
    validate_css_line_height(
        &item.paragraph.spacing.line_height,
        &format!("{path}.paragraph.spacing.lineHeight"),
        issues,
    );
    validate_css_paragraph_spacing(
        &item.paragraph.spacing.before.0,
        &format!("{path}.paragraph.spacing.before"),
        issues,
    );
    validate_css_paragraph_spacing(
        &item.paragraph.spacing.after.0,
        &format!("{path}.paragraph.spacing.after"),
        issues,
    );
}

fn validate_page(rule: &RuleConfig, issues: &mut Vec<ValidationIssue>) {
    let page = &rule.page;

    validate_in_set(
        &page.orientation,
        &PAGE_ORIENTATIONS,
        "page.orientation",
        ValidationErrorCode::PageOrientation,
        issues,
    );

    for (value, path) in [
        (&page.dimensions.width, "page.dimensions.width"),
        (&page.dimensions.height, "page.dimensions.height"),
        (&page.margins.top, "page.margins.top"),
        (&page.margins.right, "page.margins.right"),
        (&page.margins.bottom, "page.margins.bottom"),
        (&page.margins.left, "page.margins.left"),
    ] {
        validate_css_length(&value.0, path, issues);
        validate_convertible_length(&value.0, path, issues);
    }
}

fn validate_pagination(rule: &RuleConfig, issues: &mut Vec<ValidationIssue>) {
    let Some(pagination) = &rule.pagination else {
        return;
    };
    // When `enabled` is false the remaining fields are not validated, allowing drafts to be saved.
    if !pagination.enabled {
        return;
    }

    if let Some(style) = &pagination.number_style {
        validate_in_set(
            style,
            &NUMBER_STYLES,
            "pagination.numberStyle",
            ValidationErrorCode::PaginationNumberStyle,
            issues,
        );
    }

    validate_pagination_format(&pagination.format, "pagination.format", issues);

    validate_fonts(&pagination.style.fonts, "pagination.style.fonts", issues);
    validate_css_length(&pagination.style.size.0, "pagination.style.size", issues);
    validate_font_weight(pagination.style.weight, "pagination.style.weight", issues);
    validate_css_color(
        &pagination.style.colors.text,
        "pagination.style.colors.text",
        issues,
    );

    validate_in_set(
        &pagination.position.vertical.anchor,
        &VERTICAL_ANCHORS,
        "pagination.position.vertical.anchor",
        ValidationErrorCode::VerticalAnchor,
        issues,
    );
    validate_css_length(
        &pagination.position.vertical.offset.0,
        "pagination.position.vertical.offset",
        issues,
    );
    validate_in_set(
        &pagination.position.horizontal.anchor,
        &HORIZONTAL_ANCHORS,
        "pagination.position.horizontal.anchor",
        ValidationErrorCode::HorizontalAnchor,
        issues,
    );
    validate_css_length(
        &pagination.position.horizontal.offset.0,
        "pagination.position.horizontal.offset",
        issues,
    );
}

fn validate_pagination_format(value: &str, path: &str, issues: &mut Vec<ValidationIssue>) {
    if value.trim().is_empty() {
        push_error(issues, path, ValidationErrorCode::NonEmptyString);
        return;
    }

    for captures in PAGINATION_EXPRESSION_BRACES.captures_iter(value) {
        let expression = captures.get(1).map_or("", |m| m.as_str()).trim();
        if !is_valid_pagination_expression(expression) {
            let mut params = BTreeMap::new();
            params.insert("expression".to_owned(), format!("{{{expression}}}"));
            push_error_with_params(issues, path, ValidationErrorCode::InvalidExpression, params);
        }
    }
}

fn validate_parser(rule: &RuleConfig, issues: &mut Vec<ValidationIssue>) {
    let parser = &rule.parser;

    validate_in_set(
        &parser.enter_style,
        &ENTER_STYLES,
        "parser.enterStyle",
        ValidationErrorCode::EnterStyle,
        issues,
    );

    for (index, item) in parser.disabled_syntax.iter().enumerate() {
        if item.trim().is_empty() {
            push_error(
                issues,
                &format!("parser.disabledSyntax.{index}"),
                ValidationErrorCode::InvalidSyntaxItem,
            );
        }
    }

    for (alias, target) in &parser.local_style_aliases {
        if alias.trim().is_empty() {
            push_error(
                issues,
                "parser.localStyleAliases",
                ValidationErrorCode::AliasKeyEmpty,
            );
            continue;
        }

        let path = format!("parser.localStyleAliases.{alias}");
        let normalized = target.trim();

        if !LOCAL_STYLE_TARGET_PATH.is_match(normalized) {
            push_error(issues, &path, ValidationErrorCode::AliasTargetFormat);
            continue;
        }
        if !normalized.starts_with(LOCAL_STYLE_SCOPE_PREFIX) {
            push_error(issues, &path, ValidationErrorCode::AliasTargetScope);
            continue;
        }
        if normalized
            .split('.')
            .any(|seg| UNSAFE_PATH_SEGMENTS.contains(&seg))
        {
            push_error(issues, &path, ValidationErrorCode::AliasTargetUnsafe);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(f64),
    Ident(String),
    Op(char),
    Paren(char),
}

fn tokenize(expression: &str) -> Option<Vec<Token>> {
    let chars: Vec<char> = expression.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if matches!(c, '+' | '-' | '*' | '/') {
            tokens.push(Token::Op(c));
            i += 1;
        } else if matches!(c, '(' | ')') {
            tokens.push(Token::Paren(c));
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            // A malformed number like `1..2` becomes `NaN`, so the whole expression is invalid.
            let value: f64 = text.parse().ok()?;
            tokens.push(Token::Num(value));
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            tokens.push(Token::Ident(chars[start..i].iter().collect()));
        } else {
            return None;
        }
    }

    Some(tokens)
}

/// Validation is evaluation: with page variables at 1, the expression must yield a finite value.
struct ExpressionParser {
    tokens: Vec<Token>,
    pos: usize,
}

impl ExpressionParser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn parse_primary(&mut self) -> Option<f64> {
        match self.peek()? {
            Token::Op(op @ ('+' | '-')) => {
                let negate = *op == '-';
                self.pos += 1;
                let operand = self.parse_primary()?;
                Some(if negate { -operand } else { operand })
            }
            Token::Num(v) => {
                let v = *v;
                self.pos += 1;
                Some(v)
            }
            Token::Ident(name) => {
                let value = match name.as_str() {
                    "currentPage" | "CurrentPage" | "totalPage" | "TotalPage" => Some(1.0),
                    _ => None,
                }?;
                self.pos += 1;
                Some(value)
            }
            Token::Paren('(') => {
                self.pos += 1;
                let inner = self.parse_expression(0)?;
                match self.peek() {
                    Some(Token::Paren(')')) => {
                        self.pos += 1;
                        Some(inner)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn parse_expression(&mut self, min_precedence: u8) -> Option<f64> {
        let mut left = self.parse_primary()?;

        while let Some(Token::Op(op)) = self.peek() {
            let op = *op;
            let precedence = match op {
                '+' | '-' => 1,
                _ => 2,
            };
            if precedence < min_precedence {
                break;
            }
            self.pos += 1;
            let right = self.parse_expression(precedence + 1)?;
            left = match op {
                '+' => left + right,
                '-' => left - right,
                '*' => left * right,
                _ => left / right,
            };
        }

        Some(left)
    }
}

fn is_valid_pagination_expression(expression: &str) -> bool {
    if expression.is_empty() || !PAGINATION_EXPRESSION_ALLOWED.is_match(expression) {
        return false;
    }
    let Some(tokens) = tokenize(expression) else {
        return false;
    };
    let mut parser = ExpressionParser { tokens, pos: 0 };
    let Some(value) = parser.parse_expression(0) else {
        return false;
    };
    if parser.pos != parser.tokens.len() {
        return false;
    }
    value.is_finite()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rule::{CssLength, CssParagraphSpacing};

    const GB_9704: &str = include_str!("../builtin/gb-t-9704.yaml");
    const GB_33476: &str = include_str!("../builtin/gb-t-33476.yaml");

    fn parse(yaml: &str) -> RuleConfig {
        serde_yaml::from_str(yaml).expect("builtin rule must deserialize")
    }

    #[test]
    fn builtin_rules_validate_clean() {
        for yaml in [GB_9704, GB_33476] {
            let result = validate_rule(&parse(yaml));
            assert!(result.valid, "unexpected issues: {:?}", result.errors);
        }
    }

    #[test]
    fn invalid_color_reports_code_and_path() {
        let mut rule = parse(GB_9704);
        rule.content.body.style.colors.text = "not-a-color".to_owned();
        let result = validate_rule(&rule);
        assert!(!result.valid);
        assert!(
            result
                .errors
                .contains(&"content.body.style.colors.text: CSS_COLOR".to_owned())
        );
    }

    #[test]
    fn empty_paragraph_spacing_is_valid() {
        let mut rule = parse(GB_9704);
        rule.content.body.paragraph.spacing.before = CssParagraphSpacing(String::new());
        assert!(validate_rule(&rule).valid);
    }

    #[test]
    fn em_page_margin_fails_convertible_check() {
        let mut rule = parse(GB_9704);
        rule.page.margins.top = CssLength("2em".to_owned());
        let result = validate_rule(&rule);
        assert!(
            result
                .errors
                .contains(&"page.margins.top: CONVERTIBLE_CSS_LENGTH".to_owned())
        );
    }

    #[test]
    fn pagination_expression_validation() {
        assert!(is_valid_pagination_expression("currentPage"));
        assert!(is_valid_pagination_expression(
            "totalPage - currentPage + 1"
        ));
        assert!(is_valid_pagination_expression("(currentPage) * 2"));
        assert!(!is_valid_pagination_expression("unknownVar"));
        assert!(!is_valid_pagination_expression("currentPage +"));
        assert!(!is_valid_pagination_expression("1..2"));
        assert!(!is_valid_pagination_expression("currentPage / 0")); // Infinity
        assert!(!is_valid_pagination_expression(""));
    }

    #[test]
    fn invalid_pagination_format_reports_expression_param() {
        let mut rule = parse(GB_9704);
        let pagination = rule.pagination.as_mut().unwrap();
        pagination.format = "第 {bogus} 页".to_owned();
        let result = validate_rule(&rule);
        let issue = result
            .issues
            .iter()
            .find(|i| i.code == ValidationErrorCode::InvalidExpression)
            .expect("expression issue");
        assert_eq!(
            issue.params.as_ref().unwrap().get("expression").unwrap(),
            "{bogus}"
        );
    }

    #[test]
    fn alias_scope_and_unsafe_segments_rejected() {
        let mut rule = parse(GB_9704);
        rule.parser
            .local_style_aliases
            .insert("bad".to_owned(), "page.margins.top".to_owned());
        rule.parser
            .local_style_aliases
            .insert("evil".to_owned(), "content.__proto__.x".to_owned());
        let result = validate_rule(&rule);
        assert!(
            result
                .errors
                .contains(&"parser.localStyleAliases.bad: ALIAS_TARGET_SCOPE".to_owned())
        );
        assert!(
            result
                .errors
                .contains(&"parser.localStyleAliases.evil: ALIAS_TARGET_UNSAFE".to_owned())
        );
    }

    #[test]
    fn zero_chars_per_line_rejected() {
        let mut rule = parse(GB_9704);
        rule.content.body.paragraph.chars_per_line = Some(Some(0));
        let result = validate_rule(&rule);
        assert!(
            result
                .errors
                .contains(&"content.body.paragraph.charsPerLine: CHARS_PER_LINE".to_owned())
        );
    }

    #[test]
    fn error_codes_serialize_screaming_snake() {
        let json = serde_json::to_string(&ValidationErrorCode::CssLineHeight).unwrap();
        assert_eq!(json, "\"CSS_LINE_HEIGHT\"");
        let json = serde_json::to_string(&ValidationErrorCode::AliasTargetUnsafe).unwrap();
        assert_eq!(json, "\"ALIAS_TARGET_UNSAFE\"");
    }
}
