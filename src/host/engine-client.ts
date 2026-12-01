import type { RuleConfig, SchemaFieldDescriptor } from "@/engine"
import type { PageManifest, RuleValidationResult } from "@/lib/types"
import type {
  BuiltinRule,
  EngineClient,
  ExportResult,
  SaveTarget,
} from "./types"

/**
 * TS mirror of the engine protocol (`ezdoc-api::Request`): method → params / result.
 * Wire format is `{ method, params }`, with `params` omitted for parameterless
 * methods. Keep this in sync with the Rust enum.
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
 * Host-supplied piece: how requests reach the engine (IPC / Worker messages) plus
 * the two binary capabilities whose transport differs per host. Failures must
 * reject with an `ApiError` shape.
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

/** EngineClient shared by all hosts; this is the only protocol mapping. */
export function createEngineClient(transport: EngineTransport): EngineClient {
  // Result types are guaranteed by the protocol (serialized in Rust); this is a static annotation.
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
