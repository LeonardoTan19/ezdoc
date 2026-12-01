/**
 * 引擎协议的数据类型（Rust 侧 `ezdoc-api` / `ezdoc-typeset`）。
 *
 * `preview` 只回 manifest；页图字节由宿主另行提供（Tauri 走 `ezdoc-page://`
 * 协议），按 URL 缓存 → 改动只在末页时前 N−1 页零字节重取。
 * 字段命名与 Rust 侧 `PageManifest` 的 camelCase 序列化对齐。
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
 * 引擎调用失败的统一错误结构（Rust 侧 `ezdoc-api::ApiError`），所有宿主一致。
 * `code` 做 i18n 映射；编译/规则失败额外带 `diagnostics`（message + 源码字节
 * span），可直接用于编辑器内定位错误处。
 */
export type ApiError = {
  code: string
  message: string
  diagnostics?: TypstDiagnostic[]
}

/**
 * 规则值级校验结果（Rust 侧 `ezdoc-rules::validate_rule`）。
 * 错误码 i18n-free，文案由前端按 `code` 翻译；`message` 字段保留为空串，
 * 只为维持传输形状。
 */
export type RuleValidationIssue = {
  level: "error" | "warning"
  path: string
  code: string
  message: string
  params?: Record<string, string>
}

export type RuleValidationResult = {
  valid: boolean
  /** `path: CODE` 形态，可直接拼接展示。 */
  errors: string[]
  issues: RuleValidationIssue[]
}
