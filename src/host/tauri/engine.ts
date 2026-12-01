import { createEngineClient } from "../engine-client"
import type { SaveTarget } from "../types"
import { trackedInvoke } from "./invoke"
import { pageUrl } from "./page-url"

interface ExportPdfResponse {
  outputPath: string
  bytesWritten: number
}

/** On Tauri, SaveTarget is just the file path returned by the dialog (see ./platform). */
export function pathFromTarget(target: SaveTarget): string {
  return target as unknown as string
}

/**
 * Tauri transport: engine requests all dispatch through the single `engine`
 * command (Rust `commands::engine`); page images use the `ezdoc-page://`
 * protocol; PDFs are written by Rust straight to the chosen path.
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
