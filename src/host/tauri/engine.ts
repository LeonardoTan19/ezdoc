import { createEngineClient } from "../engine-client"
import type { SaveTarget } from "../types"
import { trackedInvoke } from "./invoke"
import { pageUrl } from "./page-url"

interface ExportPdfResponse {
  outputPath: string
  bytesWritten: number
}

/** Tauri 下的 SaveTarget 就是 dialog 返回的文件路径（见 ./platform）。 */
export function pathFromTarget(target: SaveTarget): string {
  return target as unknown as string
}

/**
 * Tauri 传输：引擎请求全部经 `engine` 一个命令分发（Rust `commands::engine`）；
 * 页图走 `ezdoc-page://` 协议；PDF 由 Rust 直接写到用户选的路径。
 */
export const tauriEngine = createEngineClient({
  call: (request) =>
    trackedInvoke("engine", { request }, `engine:${request.method}`),

  pageSrc: pageUrl,

  async exportPdf(markdown, rule, target) {
    const result = await trackedInvoke<ExportPdfResponse>("export_pdf", {
      markdown,
      config: rule,
      outputPath: pathFromTarget(target),
    })
    return { location: result.outputPath, bytesWritten: result.bytesWritten }
  },
})
