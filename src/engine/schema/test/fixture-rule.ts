import { parse } from "yaml"
import type { RuleConfig } from "../index"
import fixtureYaml from "./rule-config-full.yaml?raw"

/**
 * 测试用的完整规则（与 Rust 侧共用的 parity fixture）。内置规则已归引擎所有，
 * 前端测试不再能同步拿到它们，需要一份「真实形状」的规则时用这个。
 * 每次返回新对象，调用方可随意改。
 *
 * 只做 YAML 解析（不做校验）：结构由 `rule-config-paths.json` 与 Rust 侧测试
 * 共同保证，真值校验只有引擎一份。
 */
export function fixtureRule(): RuleConfig {
  return parse(fixtureYaml) as RuleConfig
}
