// src-tauri/src/pdf/render.rs
use super::{ExportPdfArgs, ExportPdfResult, PdfError};

pub async fn export(args: ExportPdfArgs) -> Result<ExportPdfResult, PdfError> {
    let _ = args;
    Err(PdfError::ChromiumNotFound)
}
