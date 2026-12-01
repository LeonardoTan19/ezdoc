// engine/index.ts — public API entry point

// Pure functions
export { validateRule } from "./validation/validator"
export { getBuiltinRules } from "./builtin-rules"

// Types
export type { RuleConfig } from "./schema"
export type {
  ValidationResult,
  ValidationIssue,
  ValidationErrorCode,
} from "./validation/types"
