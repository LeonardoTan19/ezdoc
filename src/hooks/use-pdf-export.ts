import { useCallback } from "react"
import { save } from "@tauri-apps/plugin-dialog"
import { useTranslation } from "react-i18next"
import { trackedInvoke } from "@/lib/tauri"
import { pdfErrorCodeToI18nKey } from "@/lib/export/pdf-error-codes"
import { useRuleStore } from "@/stores/rule-store"
import { useDocStore } from "@/stores/doc-store"

interface ExportPdfResult {
  outputPath: string
  bytesWritten: number
}

/**
 * PDF 导出走 typst 后端：与预览同一编译管线（markdown + RuleConfig），所见即
 * 所得。页面尺寸/边距/方向由 RuleConfig 的 page 配置决定。
 */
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
    const outputPath = await save({
      defaultPath: defaultName,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    })
    if (!outputPath) return // 用户取消

    try {
      const result = await trackedInvoke<ExportPdfResult>("export_pdf", {
        markdown: content,
        config: currentRule,
        outputPath,
      })
      window.alert(t("pdfExport.success", { path: result.outputPath }))
    } catch (err) {
      // Rust 返回统一结构 `{ code, message }`；兼容旧版字符串错误。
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
