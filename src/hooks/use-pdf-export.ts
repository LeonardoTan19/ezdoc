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
 *
 * 仅浏览器模式使用(window.print());Tauri 模式走 typst 导出,不再收集 DOM。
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
  const content = useDocStore((s) => s.content)
  const currentRule = useRuleStore((s) => s.currentRule)
  const isTauriEnv = isTauri()

  const exportPdf = useCallback(async () => {
    if (isTauriEnv) {
      // Tauri 模式：typst 后端导出，与预览同一编译管线（markdown + RuleConfig），
      // 所见即所得。页面尺寸/边距/方向由 RuleConfig 的 page 配置决定。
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
          preambleEpoch: useRuleStore.getState().preambleEpoch,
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
    } else {
      // 浏览器模式：新窗口打开导出 HTML → 浏览器打印
      const pages = collectRenderedPages(document)
      if (pages.length === 0) {
        window.alert(t("pdfExport.errors.unknown"))
        return
      }
      const html = buildExportHtml({
        pages,
        ruleCssText: getRuleCssText(),
        page: pageConfig,
      })
      const w = window.open("", "_blank")
      if (!w) {
        window.alert(t("fileSystem.popupBlocked"))
        return
      }
      w.document.write(html)
      // 等待样式加载完成后自动弹出打印对话框
      // 注意：onload 必须在 close() 之前绑定，否则 Edge 等浏览器
      // 可能同步触发 load 事件，导致 print() 永远不会被调用。
      w.onload = () => w.print()
      w.document.close()
    }
  }, [isTauriEnv, getRuleCssText, pageConfig, title, content, currentRule, t])

  return { exportPdf, isSupported: true }
}
