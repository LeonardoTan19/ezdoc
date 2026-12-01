//! 宿主无关的引擎协议：一个请求枚举 + 一个分发入口 + 统一错误形状。
//!
//! 桌面（Tauri command）与 Web（WASM 导出）都只做「收 JSON → `Api::call_json`
//! → 回 JSON」，新增引擎能力只改这里（加一个 `Request` 变体 + 一个分支），
//! 宿主外壳不动。CLI 不走这层：它在 Rust 里直接用 `ezdoc_typeset` 的类型化 API。
//!
//! 不进 `Request` 的两类能力以类型化方法暴露，因为各宿主的传输方式不同：
//! - 二进制产物（`export_pdf`）：桌面在 Rust 侧落盘，Web 交给 JS 一个字节数组；
//! - 预览页字节（`page_svg`）：桌面走自定义协议，Web 走 Worker 消息。

use std::sync::Arc;

use ezdoc_typeset::{
    builtin_rules, export, parse_rule_yaml, rule_schema, rule_to_yaml, validate_rule, Diagnostic,
    Engine, EngineError, PreviewSession, RuleConfig, RuleYamlError,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 线上格式：`{ "method": "...", "params": { ... } }`，无参方法可省略 `params`。
#[derive(Debug, Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "camelCase")]
pub enum Request {
    /// → `[{ id, rule }]`，按展示顺序。
    BuiltinRules,
    /// → 规则字段树（设置面板的渲染依据，前端不再自带 schema）。
    Schema,
    /// 规则 YAML/JSON 文本 → `RuleConfig`（只做结构解析）。
    ParseRuleYaml { text: String },
    /// `RuleConfig` → YAML 文本。
    RuleToYaml { config: RuleConfig },
    /// 值级校验 → `ValidationResult`。
    ValidateRule { config: RuleConfig },
    /// 编译预览 → `PageManifest`；页字节经 `Api::page_svg` 取。
    Preview {
        markdown: String,
        config: RuleConfig,
    },
    /// 字体名 → `[{ name, found, path }]`。
    ListFonts { names: Vec<String> },
}

/// 所有失败的统一形状。`code` 稳定、i18n-free，前端按它翻译；`message` 给
/// 日志与详情；编译/规则失败额外带逐条 `diagnostics`。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnostics: Option<Vec<Diagnostic>>,
}

impl ApiError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            diagnostics: None,
        }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ApiError {}

impl From<EngineError> for ApiError {
    fn from(e: EngineError) -> Self {
        let code = match &e {
            EngineError::InvalidRule(_) => "RULE_INVALID",
            EngineError::Preamble(_)
            | EngineError::Emit(_)
            | EngineError::Compile(_)
            | EngineError::FontScan => "COMPILE_FAILED",
            EngineError::Pdf(_) => "PDF_GENERATE_FAILED",
        };
        let message = e.to_string();
        let diagnostics = match e {
            EngineError::Compile(diags) => Some(diags),
            // 规则 issue 没有源码 span，塞进 diagnostics 只为复用前端的
            // 「逐条错误」呈现；message 已是 `path: CODE` 形态。
            EngineError::InvalidRule(v) => Some(
                v.errors
                    .into_iter()
                    .map(|message| Diagnostic {
                        severity: "error".to_owned(),
                        message,
                        start: None,
                        end: None,
                    })
                    .collect(),
            ),
            _ => None,
        };
        Self {
            code,
            message,
            diagnostics,
        }
    }
}

impl From<RuleYamlError> for ApiError {
    fn from(e: RuleYamlError) -> Self {
        Self::new("RULE_PARSE_FAILED", e.message)
    }
}

/// 一个前端会话的引擎入口：共享 `Engine` + 本会话的预览缓存。
pub struct Api {
    engine: Arc<Engine>,
    preview: PreviewSession,
}

impl Api {
    pub fn new(engine: Arc<Engine>) -> Self {
        Self {
            preview: PreviewSession::new(engine.clone()),
            engine,
        }
    }

    /// 宿主外壳的唯一入口：请求形状不对（未知 method、缺字段、规则结构错）
    /// 也以 `BAD_REQUEST` 的 `ApiError` 返回，前端只需处理一种错误形状。
    pub fn call_json(&self, request: Value) -> Result<Value, ApiError> {
        let request = serde_json::from_value(request)
            .map_err(|e| ApiError::new("BAD_REQUEST", e.to_string()))?;
        self.call(request)
    }

    pub fn call(&self, request: Request) -> Result<Value, ApiError> {
        match request {
            Request::BuiltinRules => json(builtin_rules()),
            Request::Schema => json(rule_schema()),
            Request::ParseRuleYaml { text } => json(parse_rule_yaml(&text)?),
            Request::RuleToYaml { config } => json(rule_to_yaml(&config)?),
            Request::ValidateRule { config } => json(validate_rule(&config)),
            Request::Preview { markdown, config } => {
                json(self.preview.compile(&markdown, &config)?)
            }
            Request::ListFonts { names } => json(self.engine.lookup_fonts(&names)?),
        }
    }

    /// 与预览同一编译管线 → PDF 字节。落盘归宿主。
    pub fn export_pdf(&self, markdown: &str, config: &RuleConfig) -> Result<Vec<u8>, ApiError> {
        let doc = self.engine.compile(markdown, config)?;
        Ok(export::pdf::to_pdf(&doc)?)
    }

    /// 预览 manifest 里第 `page` 页（0 起）、`hash` 版本的 SVG 字节。
    pub fn page_svg(&self, page: usize, hash: &str) -> Option<Arc<[u8]>> {
        self.preview.svg_for(page, hash)
    }
}

fn json<T: Serialize>(value: T) -> Result<Value, ApiError> {
    serde_json::to_value(value).map_err(|e| ApiError::new("INTERNAL", e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // 这里只测线上格式（请求反序列化、响应/错误序列化）。各能力本身的行为在
    // ezdoc-rules / ezdoc-typeset 里测；构造 `Api` 需要真实字体扫描，不在此处。

    fn parse(value: Value) -> Result<Request, serde_json::Error> {
        serde_json::from_value(value)
    }

    #[test]
    fn method_without_params_may_omit_params() {
        assert!(matches!(
            parse(json!({ "method": "builtinRules" })).unwrap(),
            Request::BuiltinRules
        ));
    }

    #[test]
    fn methods_are_camel_case() {
        let req = parse(json!({ "method": "parseRuleYaml", "params": { "text": "x" } }));
        assert!(matches!(req.unwrap(), Request::ParseRuleYaml { text } if text == "x"));
        assert!(parse(json!({ "method": "parse_rule_yaml", "params": { "text": "x" } })).is_err());
    }

    #[test]
    fn rule_params_round_trip_through_json() {
        let rule = &builtin_rules()[0].rule;
        let req = parse(json!({
            "method": "validateRule",
            "params": { "config": serde_json::to_value(rule).unwrap() },
        }))
        .unwrap();
        let Request::ValidateRule { config } = req else {
            panic!("wrong variant")
        };
        assert!(validate_rule(&config).valid);
    }

    #[test]
    fn builtin_rules_serialize_as_id_and_rule() {
        let value = json(builtin_rules()).unwrap();
        let first = &value[0];
        assert!(first["id"].is_string());
        assert!(first["rule"]["content"]["body"].is_object());
    }

    #[test]
    fn errors_serialize_without_empty_diagnostics() {
        let value = serde_json::to_value(ApiError::from(RuleYamlError {
            message: "bad".into(),
        }))
        .unwrap();
        assert_eq!(
            value,
            json!({ "code": "RULE_PARSE_FAILED", "message": "bad" })
        );
    }

    #[test]
    fn invalid_rule_carries_per_issue_diagnostics() {
        let mut rule = builtin_rules()[0].rule.clone();
        rule.content.body.style.colors.text = "not-a-color".into();
        let err = ApiError::from(EngineError::InvalidRule(validate_rule(&rule)));
        assert_eq!(err.code, "RULE_INVALID");
        assert!(!err.diagnostics.unwrap().is_empty());
    }
}
