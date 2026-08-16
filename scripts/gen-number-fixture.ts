// 把 TS 侧 formatByStyle 的产出固化成 JSON，供 Rust 侧逐值对照。
// spec §6：heading-numbering.ts 与 number-format-utils.ts 降级为测试基准。
// buildFixture 在 src/engine/utils/number-fixture-builder.ts（脚本与漂移测试共用）；
// 本文件只是 CLI 壳，靠 `import.meta.main` 判定是否被直接执行。
import { writeFileSync } from "node:fs"
import { buildFixture } from "../src/engine/utils/number-fixture-builder"

if (import.meta.main) {
  const fixture = buildFixture()
  const target = new URL(
    "../src/engine/utils/test/number-fixture.json",
    import.meta.url
  )
  writeFileSync(target, `${JSON.stringify(fixture, null, 2)}\n`)
  const entries = fixture.arabic.length - 1
  const styles = Object.keys(fixture).length
  console.log(`wrote ${entries} × ${styles} entries`)
}
