import type { RuleConfig, SchemaFieldDescriptor } from "@/engine"
import type { PageManifest, RuleValidationResult } from "@/lib/types"

/**
 * Host boundary: the UI depends only on these two interfaces and does not care
 * which host it runs on.
 *
 * `EngineClient` is the typesetting engine API (compile, validate, export);
 * `Platform` is the host environment API (file dialogs, opening external links).
 *
 * Protocol mapping lives in one place (`createEngineClient` in ./engine-client);
 * hosts only supply transport, and failures throw an `ApiError`-shaped
 * `{ code, message }` that the UI localizes by `code`.
 */

/**
 * Opaque export target produced by `Platform.pickSaveTarget` and consumed only
 * by the same host's `EngineClient.exportPdf`.
 *
 * On Tauri it is a file path (Rust writes the bytes); on the Web it may be a
 * FileSystemFileHandle or a download filename. The UI never unwraps it.
 */
export type SaveTarget = { readonly __brand: "SaveTarget" }

export interface SaveTargetOptions {
  suggestedName: string
  filters: Array<{ name: string; extensions: string[] }>
}

export interface ExportResult {
  /** User-facing output location (path or filename). */
  location: string
  bytesWritten: number
}

export interface BuiltinRule {
  /** Stable short id, e.g. `gb-t-9704`. */
  id: string
  rule: RuleConfig
}

export interface EngineClient {
  /** Builtin rules in display order; the first is the default for new users. */
  builtinRules(): Promise<BuiltinRule[]>
  /** Rule field tree the settings panel renders its form from. */
  schema(): Promise<SchemaFieldDescriptor[]>
  /** Parses rule YAML/JSON text into a RuleConfig (structure only; see validateRule). */
  parseRuleYaml(text: string): Promise<RuleConfig>
  /** Serializes a RuleConfig to YAML text (rule export). */
  ruleToYaml(rule: RuleConfig): Promise<string>

  /** Markdown + rule → page manifest; revision increases monotonically, stale results dropped. */
  preview(markdown: string, rule: RuleConfig): Promise<PageManifest>
  /** Image URL for page `page` (0-based); `hash` makes the URL content-addressed. */
  pageSrc(page: number, hash: string): string
  /** Rule value (semantic) validation; only Rust implements it. */
  validateRule(rule: RuleConfig): Promise<RuleValidationResult>
  exportPdf(
    markdown: string,
    rule: RuleConfig,
    target: SaveTarget
  ): Promise<ExportResult>
}

export interface Platform {
  /** Asks the user where to save; returns null if cancelled. */
  pickSaveTarget(options: SaveTargetOptions): Promise<SaveTarget | null>
  openExternal(url: string): Promise<void>
}
