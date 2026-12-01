//! Tauri command 适配层。
//!
//! 只做薄封装：从 `State` 取共享 `Engine` / `PreviewSession`、组合门面方法，
//! 把 `EngineError` 映射成前端可消费的 `CommandError { code, message }`。
//! 文件 I/O（导出落盘）也在这一层，引擎只产字节。

use std::sync::Arc;

use ezdoc_typeset::{
    export, Diagnostic, Engine, EngineError, FontLookup, PageManifest, PreviewSession, RuleConfig,
    ValidationResult,
};

/// Tauri command 的统一错误返回。`code` 给前端做 i18n 映射，`message` 给日志/
/// 详情；编译失败额外带结构化 `diagnostics`（message + 源码 span），前端可以
/// 精确定位错误处，不必解析 message 字符串。
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnostics: Option<Vec<Diagnostic>>,
}

impl CommandError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            diagnostics: None,
        }
    }
}

impl From<EngineError> for CommandError {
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

/// 预览编译（spec §4）：markdown + RuleConfig → Typst 排版 → PageManifest +
/// 逐页 SVG 缓存。TS 侧只拿 manifest，SVG 走 `ezdoc-page://N?v=hash` 协议；
/// revision 单调递增，前端据此丢弃过期响应（spec §3）。
#[tauri::command]
pub fn preview_compile(
    state: tauri::State<Arc<PreviewSession>>,
    markdown: String,
    config: RuleConfig,
) -> Result<PageManifest, CommandError> {
    state
        .compile(&markdown, &config)
        .map_err(CommandError::from)
}

/// 规则值级校验（语义层）。结构层由 `RuleConfig` 反序列化兜住：形状不对时
/// 这个命令直接以 IPC 错误返回。预览/导出在 Rust 内部同样校验，这里只给前端
/// 保存前的即时反馈——校验实现只有 `ezdoc-rules` 一份。
#[tauri::command]
pub fn validate_rule(config: RuleConfig) -> ValidationResult {
    ezdoc_typeset::validate_rule(&config)
}

/// 检查规则声明的字体名在本机找不找得到。走常驻 `Engine` 的 FontManager，
/// 不再收 `font_dirs` 每次重扫（~27s）。
#[tauri::command]
pub fn list_fonts(
    state: tauri::State<Arc<Engine>>,
    names: Vec<String>,
) -> Result<Vec<FontLookup>, CommandError> {
    state.lookup_fonts(&names).map_err(CommandError::from)
}

/// 导出 PDF：markdown + RuleConfig → 与预览同一编译管线 → `export::pdf` →
/// 本层写文件。页面尺寸/边距/方向由 RuleConfig 决定，所见即所得。
#[tauri::command]
pub fn export_pdf(
    state: tauri::State<Arc<Engine>>,
    markdown: String,
    config: RuleConfig,
    output_path: String,
) -> Result<ExportPdfResult, CommandError> {
    let doc = state
        .compile(&markdown, &config)
        .map_err(CommandError::from)?;
    let bytes = export::pdf::to_pdf(&doc).map_err(CommandError::from)?;
    std::fs::write(&output_path, &bytes)
        .map_err(|e| CommandError::new("WRITE_FAILED", e.to_string()))?;
    Ok(ExportPdfResult {
        output_path,
        bytes_written: bytes.len() as u64,
    })
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPdfResult {
    pub output_path: String,
    pub bytes_written: u64,
}
