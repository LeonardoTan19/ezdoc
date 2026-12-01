//! Tauri transport layer that only wires IPC to `ezdoc_api::Api`.
//!
//! Engine capabilities all dispatch through one `engine` command, so new ones skip this file.
//! Only desktop-specific I/O stays here, such as writing an exported PDF to the user-chosen path.

use std::sync::Arc;

use ezdoc_api::{Api, ApiError};
use ezdoc_typeset::RuleConfig;
use serde_json::Value;

/// Dispatches `{ method, params }` to a result JSON or `ApiError`.
#[tauri::command]
pub fn engine(api: tauri::State<Arc<Api>>, request: Value) -> Result<Value, ApiError> {
    api.call_json(request)
}

/// Exports a PDF to `output_path` from the desktop save dialog, keeping bytes out of IPC.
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
