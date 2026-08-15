import { writeFileSync } from "node:fs"
import { RuleConfigSchema, traverseSchemaAsRoot } from "../src/engine/schema"
import type { SchemaFieldDescriptor } from "../src/engine/schema"

/** 叶子 = 非 object。record 与 array 都算叶子，不往里走。 */
function collectLeafPaths(node: SchemaFieldDescriptor, out: string[]): void {
  if (node.fieldType === "object" && node.children) {
    for (const child of node.children) collectLeafPaths(child, out)
    return
  }
  if (node.path) out.push(node.path)
}

const root = traverseSchemaAsRoot(RuleConfigSchema)
const paths: string[] = []
collectLeafPaths(root, paths)
paths.sort()

writeFileSync(
  "src/engine/schema/test/rule-config-paths.json",
  JSON.stringify(paths, null, 2) + "\n"
)
console.log(`wrote ${paths.length} leaf paths`)
