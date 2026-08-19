export type PdfErrorCode =
  | "COMPILE_FAILED"
  | "PDF_GENERATE_FAILED"
  | "WRITE_FAILED"
  | "ENGINE_LOCK_FAILED"

const CODE_TO_KEY: Record<PdfErrorCode, string> = {
  COMPILE_FAILED: "pdfExport.errors.compileFailed",
  PDF_GENERATE_FAILED: "pdfExport.errors.pdfGenerateFailed",
  WRITE_FAILED: "pdfExport.errors.writeFailed",
  ENGINE_LOCK_FAILED: "pdfExport.errors.unknown",
}

export function pdfErrorCodeToI18nKey(code: string): string {
  return CODE_TO_KEY[code as PdfErrorCode] ?? "pdfExport.errors.unknown"
}
