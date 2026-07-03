import { useCallback } from "react"
import { save } from "@tauri-apps/plugin-dialog"
import { useTranslation } from "react-i18next"
import { isTauri, trackedInvoke } from "@/lib/tauri"
import { buildExportHtml } from "@/lib/export/build-export-html"
import { pdfErrorCodeToI18nKey } from "@/lib/export/pdf-error-codes"
import { useRuleStore } from "@/stores/rule-store"
import { useDocStore } from "@/stores/doc-store"

interface ExportPdfResult {
  outputPath: string
  bytesWritten: number
}

/**
 * 从已渲染的预览 DOM 收集每页内容 HTML(每个 .paper-sheet 的内容 div 与
 * .paper-pagination 页码 div 的 outerHTML 拼接)。查询范围限定在 .paper-stack
 * 内,避免命中 A4Paper 中用于测量分页的隐藏 .paper-sheet(off-screen
 * measurement sheet,不在 .paper-stack 内)。页码 div 的定位由内联 style
 * 在运行时计算得出,必须保留其 outerHTML 才能在导出的 PDF 中正确显示页码。
 */
export function collectRenderedPages(root: ParentNode): string[] {
  const sheets = Array.from(root.querySelectorAll(".paper-stack .paper-sheet"))
  return sheets
    .map((sheet) => {
      const content = sheet.querySelector(":scope > div:not(.paper-pagination)")
      const pagination = sheet.querySelector(":scope > .paper-pagination")
      return (content?.outerHTML ?? "") + (pagination?.outerHTML ?? "")
    })
    .filter((html) => html.length > 0)
}

export function usePdfExport() {
  const { t } = useTranslation()
  const getRuleCssText = useRuleStore((s) => s.getRuleCssText)
  const pageConfig = useRuleStore((s) => s.currentRule?.page)
  const title = useDocStore((s) => s.title)
  const isSupported = isTauri()

  const exportPdf = useCallback(async () => {
    if (!isSupported) {
      window.alert(t("pdfExport.errors.unknown"))
      return
    }
    const pages = collectRenderedPages(document)
    if (pages.length === 0) {
      window.alert(t("pdfExport.errors.unknown"))
      return
    }
    const html = buildExportHtml({
      pages,
      ruleCssText: getRuleCssText(),
      pageSize: pageConfig?.size,
      orientation: pageConfig?.orientation,
    })
    const defaultName = `${title || "document"}.pdf`
    const outputPath = await save({
      defaultPath: defaultName,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    })
    if (!outputPath) return // 用户取消

    try {
      const result = await trackedInvoke<ExportPdfResult>("export_pdf", {
        args: {
          html,
          outputPath,
          chromiumPath: undefined,
          orientation: pageConfig?.orientation ?? "portrait",
          printBackground: true,
        },
      })
      window.alert(t("pdfExport.success", { path: result.outputPath }))
    } catch (err) {
      const code = typeof err === "string" ? err : String(err)
      window.alert(t(pdfErrorCodeToI18nKey(code)))
    }
  }, [isSupported, getRuleCssText, pageConfig, title, t])

  return { exportPdf, isSupported }
}
