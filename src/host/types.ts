import type { RuleConfig, SchemaFieldDescriptor } from "@/engine"
import type { PageManifest, RuleValidationResult } from "@/lib/types"

/**
 * 宿主边界：UI 只依赖这两个接口，不感知自己跑在 Tauri、浏览器（WASM）还是别处。
 *
 * - `EngineClient` —— 排版引擎的能力（编译、校验、导出）。Tauri 实现走 IPC +
 *   `ezdoc-page://` 协议；Web 实现走 Worker 里的 WASM。
 * - `Platform` —— 宿主环境的能力（文件对话框、打开外链）。
 *
 * 协议映射只有一份（./engine-client 的 `createEngineClient`），宿主只提供传输。
 * 失败统一抛 `ApiError`（`@/lib/types`）形状的 `{ code, message }`，UI 只按
 * `code` 做 i18n。
 */

/**
 * 导出目标：由 `Platform.pickSaveTarget` 产出、只交给同一宿主的
 * `EngineClient.exportPdf` 消费的不透明句柄。Tauri 下是文件路径（Rust 侧落盘，
 * 字节不经 JS）；Web 下可以是 FileSystemFileHandle 或下载文件名。UI 不拆它。
 */
export type SaveTarget = { readonly __brand: "SaveTarget" }

export interface SaveTargetOptions {
  suggestedName: string
  filters: Array<{ name: string; extensions: string[] }>
}

export interface ExportResult {
  /** 给用户看的落盘位置（路径或文件名）。 */
  location: string
  bytesWritten: number
}

export interface BuiltinRule {
  /** 稳定短名，如 `gb-t-9704`。 */
  id: string
  rule: RuleConfig
}

export interface EngineClient {
  /** 内置规则，按展示顺序；第一条是新用户的默认规则。 */
  builtinRules(): Promise<BuiltinRule[]>
  /** 规则字段树，设置面板据此渲染表单（结构只有引擎一份）。 */
  schema(): Promise<SchemaFieldDescriptor[]>
  /** 规则 YAML/JSON 文本 → RuleConfig（只做结构解析，值级校验见 validateRule）。 */
  parseRuleYaml(text: string): Promise<RuleConfig>
  /** RuleConfig → YAML 文本（规则导出）。 */
  ruleToYaml(rule: RuleConfig): Promise<string>

  /** markdown + 规则 → 分页 manifest。revision 单调递增，过期结果由 store 丢弃。 */
  preview(markdown: string, rule: RuleConfig): Promise<PageManifest>
  /** 第 `page` 页（0 起）的图片地址。`hash` 进 URL，内容不变则缓存命中。 */
  pageSrc(page: number, hash: string): string
  /** 规则值级（语义）校验，实现只有 Rust 一份。 */
  validateRule(rule: RuleConfig): Promise<RuleValidationResult>
  exportPdf(
    markdown: string,
    rule: RuleConfig,
    target: SaveTarget
  ): Promise<ExportResult>
}

export interface Platform {
  /** 让用户选保存位置；取消返回 null。 */
  pickSaveTarget(options: SaveTargetOptions): Promise<SaveTarget | null>
  openExternal(url: string): Promise<void>
}
