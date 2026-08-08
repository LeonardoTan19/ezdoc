import type { RuleConfig } from "@/engine"
import { resolvePdfPageFormatMm } from "@/engine/utils/page-metrics-utils"

export interface BuildExportHtmlOptions {
  pages: string[]
  ruleCssText: string
  /**
   * 页面配置。@page 的纸张尺寸由它经 resolvePdfPageFormatMm 解析而来 —— 具名
   * 尺寸（A4/A3/…）与自定义 dimensions 都走这一条路径，横向的宽高交换也在其中。
   * 省略时按 A4 纵向。
   */
  page?: RuleConfig["page"]
  lang?: string
}

// 强制分页:每个 sheet 一页,最后一页不留多余空白页。
// 抵消预览容器样式(缩放/flex),对齐 gov-draft weasy-export 的 print_override_css。
const PRINT_OVERRIDE_CSS = `
*, *::before, *::after { box-sizing: border-box; }
.paper-stack { display: block; width: auto; min-width: 0; transform: none; zoom: 1; }
.paper-sheet { break-after: page; page-break-after: always; position: relative; }
.paper-sheet:last-child { break-after: auto; page-break-after: auto; }
.paper-pagination { position: absolute; }
html, body { writing-mode: horizontal-tb; margin: 0; padding: 0; }
`

export function buildExportHtml(options: BuildExportHtmlOptions): string {
  const { pages, ruleCssText, page: pageConfig, lang = "zh-CN" } = options

  const sheets = pages
    .map(
      (page) => `<article class="paper-sheet preview-content">${page}</article>`
    )
    .join("\n")

  // 发实测宽高而非「具名尺寸 + 关键字」：后者表达不了自定义 dimensions，此前
  // 在只给 dimensions 的规则上会静默退成 A4。宽高已含横向交换，所以不再附加
  // landscape 关键字 —— 附加会让浏览器在已交换的尺寸上再转一次。
  const format = resolvePdfPageFormatMm(pageConfig)
  const pageRule = `@page { size: ${format.width}mm ${format.height}mm; margin: 0; }`

  return `<!DOCTYPE html>
<html lang="${lang}">
<head>
<meta charset="UTF-8">
<style>
${ruleCssText}
${pageRule}
${PRINT_OVERRIDE_CSS}
</style>
</head>
<body>
<div class="paper-stack">
${sheets}
</div>
</body>
</html>`
}
