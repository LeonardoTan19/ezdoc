import { createContext, useContext } from "react"

/**
 * Dot-path read/write access to the working rule copy for the recursive field tree.
 */
export interface SchemaFormContextValue {
  getValue: (path: string) => unknown
  setValue: (path: string, value: unknown) => void
  /**
   * The pristine value at `path` from the builtin baseline, or `undefined` when there is none.
   */
  getBaseline: (path: string) => unknown
}

export const SchemaFormContext = createContext<SchemaFormContextValue | null>(
  null
)

export function useSchemaForm(): SchemaFormContextValue {
  const ctx = useContext(SchemaFormContext)
  if (!ctx) {
    throw new Error("useSchemaForm must be used within a SchemaFormContext")
  }
  return ctx
}
