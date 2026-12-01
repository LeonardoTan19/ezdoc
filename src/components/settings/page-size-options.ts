/**
 * Named paper sizes (portrait width/height) offered by the settings page-size dropdown.
 */
export const PAGE_SIZE_DIMENSIONS: Record<
  string,
  { width: string; height: string }
> = {
  // ISO A series
  A5: { width: "148mm", height: "210mm" },
  A4: { width: "210mm", height: "297mm" },
  A3: { width: "297mm", height: "420mm" },
  // ISO B series
  B5: { width: "176mm", height: "250mm" },
  B4: { width: "250mm", height: "353mm" },
  // JIS B series (same names as ISO B, different dimensions)
  "JIS-B5": { width: "182mm", height: "257mm" },
  "JIS-B4": { width: "257mm", height: "364mm" },
  // North America
  Letter: { width: "215.9mm", height: "279.4mm" },
  Legal: { width: "215.9mm", height: "355.6mm" },
  Ledger: { width: "279.4mm", height: "431.8mm" },
}

export const PAGE_SIZE_NAMES: readonly string[] =
  Object.keys(PAGE_SIZE_DIMENSIONS)

/** Resolve a named size to a fresh explicit width/height object. */
export function resolveNamedPageSize(name: string): {
  width: string
  height: string
} {
  const dimensions = PAGE_SIZE_DIMENSIONS[name]
  if (!dimensions) {
    throw new Error(`Unknown page size name: ${name}`)
  }
  return { width: dimensions.width, height: dimensions.height }
}

/**
 * The named size matching these dimensions exactly (no unit normalization), or null.
 */
export function matchNamedPageSize(
  dimensions: { width: string; height: string } | undefined
): string | null {
  if (!dimensions) {
    return null
  }

  return (
    PAGE_SIZE_NAMES.find(
      (name) =>
        PAGE_SIZE_DIMENSIONS[name].width === dimensions.width &&
        PAGE_SIZE_DIMENSIONS[name].height === dimensions.height
    ) ?? null
  )
}
