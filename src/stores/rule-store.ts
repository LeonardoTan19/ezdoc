import { create } from "zustand"
import { persist } from "zustand/middleware"
import type { RuleConfig } from "@/engine"
import { getBuiltinRules, validateRule } from "@/engine"
import type { ValidationResult } from "@/engine"
import { RuleConfigSchema } from "@/engine/schema"

const RULE_STORAGE_KEY = "ezdoc-rule"

/**
 * Where the current rule came from.
 *
 * `builtin` means it is byte-identical to a shipped builtin rule, so a newer
 * app version may safely refresh it from the updated YAML. `custom` means the
 * user edited it (or authored it), and it must survive rehydration untouched.
 */
export type RuleOrigin = "builtin" | "custom"

/**
 * `getBuiltinRules()` re-parses every builtin YAML on each call, and `loadRule`
 * needs the list to classify origin — memoize it for the session.
 */
let builtinCache: RuleConfig[] | null = null

function builtinRules(): RuleConfig[] {
  builtinCache ??= getBuiltinRules()
  return builtinCache
}

/** Byte-compare against the shipped builtins to classify a rule's origin. */
function classifyOrigin(rule: RuleConfig): RuleOrigin {
  const serialized = JSON.stringify(rule)
  return builtinRules().some((r) => JSON.stringify(r) === serialized)
    ? "builtin"
    : "custom"
}

interface RuleState {
  currentRule: RuleConfig | null
  ruleOrigin: RuleOrigin | null
  availableRules: RuleConfig[]

  loadRule: (rule: RuleConfig) => void
  saveRule: (rule: RuleConfig) => ValidationResult
  initializeRule: () => void
}

export const useRuleStore = create<RuleState>()(
  persist(
    (set, get) => ({
      currentRule: null,
      ruleOrigin: null,
      availableRules: [],

      loadRule(rule) {
        const validation = validateRule(rule)
        if (!validation.valid) {
          throw new Error(`Invalid rule: ${validation.errors.join(", ")}`)
        }
        set({
          currentRule: rule,
          ruleOrigin: classifyOrigin(rule),
        })
      },

      saveRule(rule) {
        const validation = validateRule(rule)
        if (!validation.valid) {
          throw new Error(`Invalid rule: ${validation.errors.join(", ")}`)
        }
        // Persistence only fires when `set` is called below, which happens
        // solely for the current rule. Saving a non-current rule validates
        // but does NOT persist.
        const current = get().currentRule
        if (current && current.name === rule.name) {
          set({
            currentRule: rule,
            ruleOrigin: classifyOrigin(rule),
          })
        }
        return validation
      },

      initializeRule() {
        const builtin = builtinRules()
        set({ availableRules: builtin })

        const saved = get().currentRule
        if (saved) {
          // Zustand persist rehydrates from localStorage with no schema
          // validation, so re-validate before use and fall back to a builtin
          // rule if the persisted value is corrupted or stale.
          const parsed = RuleConfigSchema.safeParse(saved)
          if (!parsed.success) {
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
          if (
            builtinMatch &&
            JSON.stringify(saved) !== JSON.stringify(builtinMatch)
          ) {
            get().loadRule(builtinMatch)
          } else {
            get().loadRule(saved)
          }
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
