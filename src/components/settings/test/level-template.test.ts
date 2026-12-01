import { describe, it, expect } from "vitest"
import type { ContentItemConfig } from "@/engine/schema"
import { fixtureRule } from "@/engine/schema/test/fixture-rule"
import { buildLevelTemplate } from "../level-template"

const builtin = fixtureRule()

function isContentLevel(value: unknown): value is ContentItemConfig {
  if (typeof value !== "object" || value === null) return false
  const level = value as Record<string, unknown>
  return (
    typeof level.fonts === "object" &&
    typeof level.style === "object" &&
    typeof level.paragraph === "object"
  )
}

describe("buildLevelTemplate", () => {
  it("clones the body level when present", () => {
    const template = buildLevelTemplate(
      builtin.content as unknown as Record<string, unknown>
    )
    expect(template).toEqual(builtin.content.body)
  })

  it("returns a deep copy, not a reference into the source", () => {
    const content = builtin.content as unknown as Record<string, unknown>
    const template = buildLevelTemplate(content)
    expect(template).not.toBe(content.body)
    expect(template.fonts).not.toBe(builtin.content.body.fonts)
  })

  it("produces a complete level", () => {
    const template = buildLevelTemplate(
      builtin.content as unknown as Record<string, unknown>
    )
    expect(isContentLevel(template)).toBe(true)
  })

  it("falls back to a complete level when content holds none", () => {
    // 值级校验只有引擎一份，这里只保证结构（fonts + style + paragraph）齐全，
    // 否则新增层级在保存时会被引擎拒绝。
    const template = buildLevelTemplate({})
    expect(isContentLevel(template)).toBe(true)
  })

  it("keeps the whole rule complete when added as a custom level", () => {
    const content = builtin.content as unknown as Record<string, unknown>
    const next = {
      ...builtin,
      content: { ...content, custom1: buildLevelTemplate(content) },
    }
    expect(isContentLevel(next.content.custom1)).toBe(true)
    // 内置层级原样保留，只多一个键。
    expect(Object.keys(next.content)).toEqual([
      ...Object.keys(builtin.content),
      "custom1",
    ])
  })
})
