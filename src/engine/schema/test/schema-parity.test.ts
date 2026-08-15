import { describe, expect, it } from "vitest"
import { RuleConfigSchema, traverseSchemaAsRoot } from "@/engine/schema"
import type { SchemaFieldDescriptor } from "@/engine/schema"
import committedPaths from "./rule-config-paths.json"
import fullFixture from "./rule-config-full.json"

function collectLeafPaths(node: SchemaFieldDescriptor, out: string[]): void {
  if (node.fieldType === "object" && node.children) {
    for (const child of node.children) collectLeafPaths(child, out)
    return
  }
  if (node.path) out.push(node.path)
}

function getByPath(root: unknown, path: string): unknown {
  let cursor: unknown = root
  for (const segment of path.split(".")) {
    if (cursor === null || typeof cursor !== "object") return undefined
    cursor = (cursor as Record<string, unknown>)[segment]
  }
  return cursor
}

describe("rule config schema parity", () => {
  it("zod leaf paths match the committed fixture", () => {
    const paths: string[] = []
    collectLeafPaths(traverseSchemaAsRoot(RuleConfigSchema), paths)
    paths.sort()
    // 失败时说明 Zod schema 动过：跑 bun run scripts/gen-schema-fixtures.ts 重新生成
    expect(paths).toEqual(committedPaths)
  })

  it("full fixture populates every leaf path with a non-null value", () => {
    const missing = (committedPaths as string[]).filter(
      (path) => getByPath(fullFixture, path) === undefined
    )
    expect(missing).toEqual([])
    const nulls = (committedPaths as string[]).filter(
      (path) => getByPath(fullFixture, path) === null
    )
    // Rust 侧的值级 round-trip 要求可选字段非 null，否则 skip_serializing_if 会抹掉键
    expect(nulls).toEqual([])
  })

  it("full fixture is accepted by the zod schema", () => {
    const result = RuleConfigSchema.safeParse(fullFixture)
    expect(result.success).toBe(true)
  })
})
