import { describe, expect, it } from "vitest"
import { pdfErrorCodeToI18nKey } from "../pdf-error-codes"

describe("pdfErrorCodeToI18nKey", () => {
  it("maps known codes to i18n keys", () => {
    expect(pdfErrorCodeToI18nKey("COMPILE_FAILED")).toBe(
      "pdfExport.errors.compileFailed",
    )
    expect(pdfErrorCodeToI18nKey("PDF_GENERATE_FAILED")).toBe(
      "pdfExport.errors.pdfGenerateFailed",
    )
    expect(pdfErrorCodeToI18nKey("WRITE_FAILED")).toBe(
      "pdfExport.errors.writeFailed",
    )
    expect(pdfErrorCodeToI18nKey("ENGINE_LOCK_FAILED")).toBe(
      "pdfExport.errors.unknown",
    )
  })

  it("falls back for unknown or empty codes", () => {
    expect(pdfErrorCodeToI18nKey("SOMETHING_ELSE")).toBe(
      "pdfExport.errors.unknown",
    )
    expect(pdfErrorCodeToI18nKey("")).toBe("pdfExport.errors.unknown")
  })
})
