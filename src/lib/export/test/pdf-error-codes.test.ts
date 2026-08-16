import { describe, it, expect } from "vitest"
import { pdfErrorCodeToI18nKey } from "../pdf-error-codes"

describe("pdfErrorCodeToI18nKey", () => {
  it("已知错误码映射到对应 i18n key", () => {
    expect(pdfErrorCodeToI18nKey("COMPILE_FAILED")).toBe(
      "pdfExport.errors.compileFailed"
    )
    expect(pdfErrorCodeToI18nKey("PDF_GENERATE_FAILED")).toBe(
      "pdfExport.errors.pdfGenerateFailed"
    )
    expect(pdfErrorCodeToI18nKey("WRITE_FAILED")).toBe(
      "pdfExport.errors.writeFailed"
    )
  })

  it("未知错误码回退到通用 key", () => {
    expect(pdfErrorCodeToI18nKey("SOMETHING_ELSE")).toBe(
      "pdfExport.errors.unknown"
    )
    expect(pdfErrorCodeToI18nKey("")).toBe("pdfExport.errors.unknown")
  })
})
