// fixture 构造器，脚本与漂移测试共用。放在 `src/` 下而不是 `scripts/` 里，
// 因为 `scripts/` 不在任何 tsconfig 的 include 中且没有 node types —— 测试
// import 它会让 tsc -b 以 app 的 tsconfig（无 node types）去编译整个脚本。
import { formatByStyle } from "./number-format-utils"
import type { NumberStyle } from "../schema"

const STYLES: NumberStyle[] = ["arabic", "zhHans", "zhHant", "roman"]
const LIMIT = 500

export function buildFixture(): Record<string, string[]> {
  const out: Record<string, string[]> = {}
  for (const style of STYLES) {
    // 下标 0 占位，使 fixture[style][n] 就是 n 的编号文本
    const values: string[] = [""]
    for (let n = 1; n <= LIMIT; n++) {
      values.push(formatByStyle(n, style))
    }
    out[style] = values
  }
  return out
}
