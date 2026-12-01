/**
 * Data types for the engine protocol (Rust `ezdoc-api` / `ezdoc-typeset`).
 *
 * `preview` returns only a manifest; the host serves page bytes separately
 * (`ezdoc-page://` on Tauri), so a change touching only the last page refetches
 * no bytes for the rest. Field names match the camelCase serialization of the
 * Rust `PageManifest`.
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
 * Unified shape for engine call failures (Rust `ezdoc-api::ApiError`), the same
 * across hosts. `code` drives i18n; compile and rule failures also carry
 * `diagnostics` whose source spans let the editor jump to the error.
 */
export type ApiError = {
  code: string
  message: string
  diagnostics?: TypstDiagnostic[]
}

/**
 * Rule value validation result (Rust `ezdoc-rules::validate_rule`). `code` is
 * i18n-free and translated by the UI; `message` stays an empty string only to
 * keep the wire shape stable.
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
  /** `path: CODE` form, ready to display as-is. */
  errors: string[]
  issues: RuleValidationIssue[]
}
