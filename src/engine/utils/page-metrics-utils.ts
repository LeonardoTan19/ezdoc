type ConvertibleCssLengthUnit = "mm" | "cm" | "in" | "pt" | "px"

const CONVERTIBLE_LENGTH_PATTERN = /^(-?(?:\d+\.?\d*|\.\d+))(mm|cm|in|pt|px)$/

function parseConvertibleCssLength(
  value: unknown
): { numericText: string; unit: ConvertibleCssLengthUnit } | null {
  if (value === 0 || value === "0") {
    return { numericText: "0", unit: "px" }
  }

  const matched = String(value).trim().match(CONVERTIBLE_LENGTH_PATTERN)
  if (!matched) {
    return null
  }

  return {
    numericText: matched[1] ?? "0",
    unit: matched[2] as ConvertibleCssLengthUnit,
  }
}

export function isConvertibleCssLength(value: unknown): boolean {
  return parseConvertibleCssLength(value) !== null
}
