//! Host-agnostic engine protocol: one request enum, one dispatch entry and one error shape.
//!
//! Tauri and web hosts only receive JSON, call [`Api::call_json`] and return JSON.
//! A new capability is one `Request` variant and one match arm, with no host-shell change.
//! The CLI bypasses this layer and calls the typed `ezdoc_typeset` API directly.
//!
//! Two capabilities stay outside `Request` as typed methods since hosts transport differently:
//! - binary output (`export_pdf`): desktop writes it to disk in Rust, web hands JS a byte array;
//! - preview page bytes (`page_svg`): desktop uses a custom protocol and web uses worker messages.

use std::sync::Arc;

use ezdoc_typeset::{
    Diagnostic, Engine, EngineError, PreviewSession, RuleConfig, RuleYamlError, builtin_rules,
    export, parse_rule_yaml, rule_schema, rule_to_yaml, validate_rule,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Wire format: `{ "method": "...", "params": { ... } }`; methods without arguments omit `params`.
#[derive(Debug, Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "camelCase")]
pub enum Request {
    /// Returns `[{ id, rule }]` in display order.
    BuiltinRules,
    /// Returns the rule field tree that drives the settings form.
    Schema,
    /// Parses rule YAML or JSON text into `RuleConfig` structurally.
    ParseRuleYaml { text: String },
    /// Serializes `RuleConfig` to YAML text.
    RuleToYaml { config: RuleConfig },
    /// Runs value validation and returns `ValidationResult`.
    ValidateRule { config: RuleConfig },
    /// Compiles a preview into `PageManifest`; page bytes are fetched through [`Api::page_svg`].
    Preview {
        markdown: String,
        config: RuleConfig,
    },
    /// Resolves font names to `[{ name, found, path }]`.
    ListFonts { names: Vec<String> },
}

/// Unified failure shape with a stable i18n-free `code`, a `message` for logs and `diagnostics`.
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
            // Rule issues lack spans, so spanless diagnostics reuse the frontend's per-issue UI.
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

/// Engine entry for one frontend session: a shared `Engine` plus a per-session preview cache.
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

    /// Sole host entry point; malformed requests return `BAD_REQUEST`, keeping one error shape.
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

    /// Produces PDF bytes through the preview's compile pipeline; persistence belongs to the host.
    pub fn export_pdf(&self, markdown: &str, config: &RuleConfig) -> Result<Vec<u8>, ApiError> {
        let doc = self.engine.compile(markdown, config)?;
        Ok(export::pdf::to_pdf(&doc)?)
    }

    /// SVG bytes for zero-based page `page` at version `hash` in the preview manifest.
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

    // Wire format is tested here; capabilities are tested in `ezdoc-rules` and `ezdoc-typeset`.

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
