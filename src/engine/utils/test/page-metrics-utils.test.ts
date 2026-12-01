import { describe, expect, it } from "vitest"
import { isConvertibleCssLength } from "../page-metrics-utils"

describe("page-metrics-utils", () => {
  it("checks whether css length is convertible by base unit rules", () => {
    expect(isConvertibleCssLength("16px")).toBe(true)
    expect(isConvertibleCssLength("2em")).toBe(false)
  })
})
