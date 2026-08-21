/**
 * Typst 排版预览的 IPC 契约类型（spec §3）。
 *
 * preview_compile command 只回 manifest；SVG 字节走 `ezdoc-page://N?v=hash`
 * 自定义协议，webview 按 URL 缓存 → 改动只在末页时前 N−1 页零字节重取。
 * 字段命名与 Rust 侧 `typesetting::engine::PageManifest` 的 camelCase 序列化对齐。
 */

export type TypstDiagnostic = {
  severity: string
  message: string
  start?: number
  end?: number
}

export type PageManifest = {
  revision: number
  pageCount: number
  pageWidthPt: number
  pageHeightPt: number
  pageHashes: string[]
  diagnostics: TypstDiagnostic[]
}

/**
 * Tauri command 失败时的统一错误结构（Rust 侧 `CommandError`）。
 * `code` 做 i18n 映射；编译失败额外带 `diagnostics`（message + 源码字节
 * span），可直接用于编辑器内定位错误处。
 */
export type CommandError = {
  code: string
  message: string
  diagnostics?: TypstDiagnostic[]
}
