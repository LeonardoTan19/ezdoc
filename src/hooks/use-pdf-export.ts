import { useCallback } from "react"
import { useTranslation } from "react-i18next"
import { engine, platform } from "@/host"
import { pdfErrorCodeToI18nKey } from "@/lib/export/pdf-error-codes"
import { useRuleStore } from "@/stores/rule-store"
import { useDocStore } from "@/stores/doc-store"

/** PDF export shares the preview's Typst pipeline, so what you see is what you get. */
export function usePdfExport() {
  const { t } = useTranslation()
  const title = useDocStore((s) => s.title)
  const content = useDocStore((s) => s.content)
  const currentRule = useRuleStore((s) => s.currentRule)

  const exportPdf = useCallback(async () => {
    if (!currentRule || !content.trim()) {
      window.alert(t("pdfExport.errors.unknown"))
      return
    }
    const defaultName = `${title || "document"}.pdf`
    const target = await platform.pickSaveTarget({
      suggestedName: defaultName,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    })
    if (!target) return // User cancelled

    try {
      const result = await engine.exportPdf(content, currentRule, target)
      window.alert(t("pdfExport.success", { path: result.location }))
    } catch (err) {
      // Rust returns `{ code, message }`; older string errors are still accepted.
      const code =
        typeof err === "object" && err !== null && "code" in err
          ? String((err as { code?: unknown }).code ?? "")
          : String(err).split(": ")[0]
      const detail =
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message?: unknown }).message ?? "")
          : String(err).split(": ").slice(1).join(": ")
      const message = t(pdfErrorCodeToI18nKey(code))
      window.alert(detail ? `${message}\n${detail}` : message)
    }
  }, [title, content, currentRule, t])

  return { exportPdf, isSupported: true }
}
