import { describe, expect, it } from "vitest"

// 宿主边界：`@tauri-apps/*` 只允许出现在 src/host/tauri/ 下，UI 一律经 `@/host`。
// 守住这条，加 Web（WASM）宿主时才不用回头改 UI。

const sources = import.meta.glob<string>("/src/**/*.{ts,tsx}", {
  query: "?raw",
  import: "default",
  eager: true,
})

const ALLOWED_PREFIX = "/src/host/tauri/"
const TAURI_IMPORT = /["']@tauri-apps\//

describe("host boundary", () => {
  it("扫描到了源码（glob 没失效）", () => {
    expect(Object.keys(sources).length).toBeGreaterThan(50)
  })

  it("@tauri-apps 只在 src/host/tauri/ 内被引用", () => {
    const offenders = Object.entries(sources)
      .filter(([file]) => !file.startsWith(ALLOWED_PREFIX))
      .filter(([, text]) => TAURI_IMPORT.test(text))
      .map(([file]) => file)

    expect(offenders).toEqual([])
  })
})
