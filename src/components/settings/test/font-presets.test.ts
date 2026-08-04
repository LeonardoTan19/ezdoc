import { describe, it, expect } from "vitest"
import {
  presetsForPath,
  matchPreset,
  CJK_FONT_PRESETS,
  EDITOR_FONT_PRESETS,
  LATIN_FONT_PRESETS,
} from "../font-presets"

describe("presetsForPath", () => {
  it("maps CJK font fields to the CJK presets", () => {
    for (const field of ["cjkFamily", "cnQuoteFamily", "cnBookTitleFamily"]) {
      expect(presetsForPath(`content.h1.fonts.${field}`)).toBe(CJK_FONT_PRESETS)
    }
  })

  it("maps latinFamily to the Latin presets", () => {
    expect(presetsForPath("content.body.fonts.latinFamily")).toBe(
      LATIN_FONT_PRESETS
    )
  })

  it("returns null for non-font fields", () => {
    expect(presetsForPath("content.body.style.size")).toBeNull()
    expect(presetsForPath("name")).toBeNull()
  })
})

describe("matchPreset", () => {
  it("matches an exact stack", () => {
    const preset = CJK_FONT_PRESETS[0]!
    expect(matchPreset(CJK_FONT_PRESETS, preset.stack)?.id).toBe(preset.id)
  })

  it("ignores spacing and case differences", () => {
    expect(matchPreset(LATIN_FONT_PRESETS, "times new roman,SERIF")?.id).toBe(
      "timesNewRoman"
    )
  })

  it("returns null for a custom stack", () => {
    expect(matchPreset(CJK_FONT_PRESETS, "Foo Sans, sans-serif")).toBeNull()
  })

  it("returns null for an empty value", () => {
    expect(matchPreset(CJK_FONT_PRESETS, "")).toBeNull()
  })
})

describe("EDITOR_FONT_PRESETS", () => {
  it("round-trips every stack through matchPreset", () => {
    for (const preset of EDITOR_FONT_PRESETS) {
      expect(matchPreset(EDITOR_FONT_PRESETS, preset.stack)?.id).toBe(preset.id)
    }
  })

  it("has unique ids, so the select never renders a duplicate key", () => {
    const ids = EDITOR_FONT_PRESETS.map((p) => p.id)
    expect(new Set(ids).size).toBe(ids.length)
  })

  it("is not reachable from a rule field path", () => {
    // The editor font is a UI preference, not part of the rule schema.
    for (const field of ["cjkFamily", "latinFamily", "cnQuoteFamily"]) {
      expect(presetsForPath(`content.body.fonts.${field}`)).not.toBe(
        EDITOR_FONT_PRESETS
      )
    }
  })
})
