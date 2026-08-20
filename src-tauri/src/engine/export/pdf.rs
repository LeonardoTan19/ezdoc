//! PDF 导出：`CompiledDocument` → PDF 字节。不写盘，落盘由适配层决定。

use super::super::compiler::CompiledDocument;
use super::super::error::EngineError;

/// 编译产物 → PDF 字节。
pub fn to_pdf(doc: &CompiledDocument) -> Result<Vec<u8>, EngineError> {
    typst_pdf::pdf(&doc.doc, &typst_pdf::PdfOptions::default())
        .map_err(|e| EngineError::Pdf(format!("{e:?}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::compiler::Compiler;
    use std::path::PathBuf;

    #[test]
    fn to_pdf_exports_valid_pdf() {
        // PDF 导出回归：与 SVG 导出同一编译入口，typst_pdf 产出 %PDF- 头。
        let compiler = Compiler::new_for_test(vec![], PathBuf::from("/tmp"));
        let doc = compiler
            .compile("#set page(width: 100mm, height: 50mm)\n正文段落\n")
            .expect("compile should succeed");
        let bytes = to_pdf(&doc).expect("pdf export should succeed");
        assert!(bytes.starts_with(b"%PDF-"), "output should be a PDF");
        assert!(!bytes.is_empty());
    }
}
