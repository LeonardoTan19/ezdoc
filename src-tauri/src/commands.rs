//! Tauri 传输层：只把 IPC 接到 `ezdoc_api::Api` 上。
//!
//! 引擎能力全部经 `engine` 一个命令分发（协议见 `ezdoc-api`），新增能力不改
//! 这里。留在本文件的只有桌面特有的 I/O：导出 PDF 时按用户选的路径落盘。

use std::sync::Arc;

use ezdoc_api::{Api, ApiError};
use ezdoc_typeset::RuleConfig;
use serde_json::Value;

/// 引擎请求分发：`{ method, params }` → 结果 JSON 或 `ApiError`。
#[tauri::command]
pub fn engine(api: tauri::State<Arc<Api>>, request: Value) -> Result<Value, ApiError> {
    api.call_json(request)
}

/// 导出 PDF 并写到 `output_path`（桌面保存对话框给的路径）。字节不过 IPC。
#[tauri::command]
pub fn export_pdf(
    api: tauri::State<Arc<Api>>,
    markdown: String,
    config: RuleConfig,
    output_path: String,
) -> Result<ExportPdfResult, ApiError> {
    let bytes = api.export_pdf(&markdown, &config)?;
    std::fs::write(&output_path, &bytes)
        .map_err(|e| ApiError::new("WRITE_FAILED", e.to_string()))?;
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
