import type { RuleConfig, SchemaFieldDescriptor } from "@/engine"
import type { PageManifest, RuleValidationResult } from "@/lib/types"
import type {
  BuiltinRule,
  EngineClient,
  ExportResult,
  SaveTarget,
} from "./types"

/**
 * 引擎协议（Rust 侧 `ezdoc-api::Request`）的 TS 镜像：method → params / result。
 * 线上格式 `{ method, params }`，无参方法省略 params。改这里要同步 Rust 枚举。
 */
export interface EngineMethods {
  builtinRules: { params: undefined; result: BuiltinRule[] }
  schema: { params: undefined; result: SchemaFieldDescriptor[] }
  parseRuleYaml: { params: { text: string }; result: RuleConfig }
  ruleToYaml: { params: { config: RuleConfig }; result: string }
  validateRule: { params: { config: RuleConfig }; result: RuleValidationResult }
  preview: {
    params: { markdown: string; config: RuleConfig }
    result: PageManifest
  }
}

export type EngineMethod = keyof EngineMethods

export type EngineRequest = {
  [M in EngineMethod]: EngineMethods[M]["params"] extends undefined
    ? { method: M }
    : { method: M; params: EngineMethods[M]["params"] }
}[EngineMethod]

/**
 * 宿主各自提供的部分：怎么把请求送到引擎（IPC / Worker 消息），以及两样
 * 二进制相关、传输方式因宿主而异的能力。失败须 reject 成 `ApiError` 形状。
 */
export interface EngineTransport {
  call(request: EngineRequest): Promise<unknown>
  pageSrc(page: number, hash: string): string
  exportPdf(
    markdown: string,
    rule: RuleConfig,
    target: SaveTarget
  ): Promise<ExportResult>
}

/** 所有宿主共用的 EngineClient：协议映射只写这一份。 */
export function createEngineClient(transport: EngineTransport): EngineClient {
  // 结果类型由协议保证（Rust 侧序列化），这里只做静态标注。
  const call = <M extends EngineMethod>(
    request: EngineRequest & { method: M }
  ) => transport.call(request) as Promise<EngineMethods[M]["result"]>

  return {
    builtinRules: () => call({ method: "builtinRules" }),
    schema: () => call({ method: "schema" }),
    parseRuleYaml: (text) =>
      call({ method: "parseRuleYaml", params: { text } }),
    ruleToYaml: (config) => call({ method: "ruleToYaml", params: { config } }),
    validateRule: (config) =>
      call({ method: "validateRule", params: { config } }),
    preview: (markdown, config) =>
      call({ method: "preview", params: { markdown, config } }),
    pageSrc: (page, hash) => transport.pageSrc(page, hash),
    exportPdf: (markdown, rule, target) =>
      transport.exportPdf(markdown, rule, target),
  }
}
