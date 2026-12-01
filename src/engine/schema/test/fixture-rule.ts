import { parse } from "yaml"
import type { RuleConfig } from "../index"
import fixtureYaml from "./rule-config-full.yaml?raw"

/**
 * Full rule for tests (parity fixture shared with the Rust side). Use it when a
 * frontend test needs a realistically shaped rule, since builtins now live in
 * the engine and are not available synchronously.
 *
 * Parses YAML only, with no validation: `rule-config-paths.json` and Rust tests
 * together maintain the shape, and the engine alone does value validation.
 */
export function fixtureRule(): RuleConfig {
  return parse(fixtureYaml) as RuleConfig
}
