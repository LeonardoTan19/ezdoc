//! Exports a [`CompiledDocument`] to PDF bytes; writing the file is the adapter's job.

use super::super::compiler::CompiledDocument;
use super::super::error::EngineError;

/// Renders the document as PDF bytes.
pub fn to_pdf(doc: &CompiledDocument) -> Result<Vec<u8>, EngineError> {
    typst_pdf::pdf(&doc.doc, &typst_pdf::PdfOptions::default())
        .map_err(|e| EngineError::Pdf(format!("{e:?}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::Compiler;
    use std::path::PathBuf;

    #[test]
    fn to_pdf_exports_valid_pdf() {
        // PDF output starts with the %PDF- header.
        let compiler = Compiler::new_for_test(vec![], PathBuf::from("/tmp"));
        let doc = compiler
            .compile("#set page(width: 100mm, height: 50mm)\n正文段落\n")
            .expect("compile should succeed");
        let bytes = to_pdf(&doc).expect("pdf export should succeed");
        assert!(bytes.starts_with(b"%PDF-"), "output should be a PDF");
        assert!(!bytes.is_empty());
    }
}
