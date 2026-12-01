import { create } from "zustand"
import { persist } from "zustand/middleware"
import type { RuleConfig, SchemaFieldDescriptor } from "@/engine"
import { engine } from "@/host"

const RULE_STORAGE_KEY = "ezdoc-rule"

/**
 * Where the current rule came from.
 *
 * `builtin` means it is identical to a shipped builtin rule, so a newer app
 * version may safely refresh it from the updated YAML. `custom` means the user
 * edited it (or authored it), and it must survive rehydration untouched.
 */
export type RuleOrigin = "builtin" | "custom"

/**
 * Builtin rules come from the engine (async: IPC on desktop, a worker on the
 * web). Fetch once per session; a failed fetch is not cached so a later
 * `initializeRule()` can retry.
 */
let builtinPromise: Promise<RuleConfig[]> | null = null

function fetchBuiltinRules(): Promise<RuleConfig[]> {
  builtinPromise ??= engine.builtinRules().then(
    (list) => list.map((b) => b.rule),
    (error: unknown) => {
      builtinPromise = null
      throw error
    }
  )
  return builtinPromise
}

/** 字段树是静态结构，一个会话只取一次。 */
let schemaPromise: Promise<SchemaFieldDescriptor[]> | null = null

function fetchRuleSchema(): Promise<SchemaFieldDescriptor[]> {
  schemaPromise ??= engine.schema().catch((error: unknown) => {
    schemaPromise = null
    throw error
  })
  return schemaPromise
}

/**
 * 持久化的规则没有 schema 把关：交给引擎做一次结构 + 值级校验（校验只有这一
 * 份实现）。结构不完整时引擎直接拒绝请求，同样算不可用。
 */
async function isUsableRule(rule: RuleConfig): Promise<boolean> {
  try {
    return (await engine.validateRule(rule)).valid
  } catch {
    return false
  }
}

/**
 * Key-order-insensitive serialization. The engine and the persisted/edited copy
 * can list the same fields in different orders; only the values matter here.
 */
function canonical(value: unknown): string {
  return JSON.stringify(value, (_key, v: unknown) =>
    v && typeof v === "object" && !Array.isArray(v)
      ? Object.fromEntries(
          Object.keys(v)
            .sort()
            .map((k) => [k, (v as Record<string, unknown>)[k]])
        )
      : v
  )
}

function sameRule(a: RuleConfig, b: RuleConfig): boolean {
  return canonical(a) === canonical(b)
}

interface RuleState {
  currentRule: RuleConfig | null
  ruleOrigin: RuleOrigin | null
  availableRules: RuleConfig[]
  /** 规则字段树（设置面板据此渲染）；初始化前为空数组。 */
  ruleSchema: SchemaFieldDescriptor[]

  loadRule: (rule: RuleConfig) => void
  /** Fetch builtins + schema from the engine and settle `currentRule`. Idempotent. */
  initializeRule: () => Promise<void>
}

export const useRuleStore = create<RuleState>()(
  persist(
    (set, get) => ({
      currentRule: null,
      ruleOrigin: null,
      availableRules: [],
      ruleSchema: [],

      loadRule(rule) {
        const isBuiltin = get().availableRules.some((r) => sameRule(r, rule))
        set({
          currentRule: rule,
          ruleOrigin: isBuiltin ? "builtin" : "custom",
        })
      },

      async initializeRule() {
        const [builtin, schema] = await Promise.all([
          fetchBuiltinRules().catch((error: unknown) => {
            console.error("[rule-store] Failed to load builtin rules:", error)
            return [] as RuleConfig[]
          }),
          fetchRuleSchema().catch((error: unknown) => {
            console.error("[rule-store] Failed to load rule schema:", error)
            return [] as SchemaFieldDescriptor[]
          }),
        ])
        set({ availableRules: builtin, ruleSchema: schema })

        const saved = get().currentRule
        if (saved) {
          // Zustand persist rehydrates from localStorage with no validation, so
          // re-check before use and fall back to a builtin rule if the persisted
          // value is corrupted or stale.
          if (!(await isUsableRule(saved))) {
            if (builtin.length > 0) {
              get().loadRule(builtin[0]!)
            }
            return
          }
          // A rule the user edited must survive rehydration as-is. Only a rule
          // still identical to a builtin (or one persisted before `ruleOrigin`
          // existed) may be refreshed from a newer builtin of the same name.
          if (get().ruleOrigin === "custom") {
            get().loadRule(saved)
            return
          }
          const builtinMatch = builtin.find((r) => r.name === saved.name)
          get().loadRule(builtinMatch ?? saved)
          return
        }

        if (builtin.length > 0) {
          get().loadRule(builtin[0]!)
        }
      },
    }),
    {
      name: RULE_STORAGE_KEY,
      partialize: (state) => ({
        currentRule: state.currentRule,
        ruleOrigin: state.ruleOrigin,
      }),
    }
  )
)
