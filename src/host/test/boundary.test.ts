import { describe, expect, it } from "vitest"

// Host boundary: `@tauri-apps/*` only under src/host/tauri/; UI goes through `@/host`.
// Keeping this rule lets a Web (WASM) host be added without touching the UI.

const sources = import.meta.glob<string>("/src/**/*.{ts,tsx}", {
  query: "?raw",
  import: "default",
  eager: true,
})

const ALLOWED_PREFIX = "/src/host/tauri/"
const TAURI_IMPORT = /["']@tauri-apps\//

describe("host boundary", () => {
  it("discovers source files (glob works)", () => {
    expect(Object.keys(sources).length).toBeGreaterThan(50)
  })

  it("imports @tauri-apps only under src/host/tauri/", () => {
    const offenders = Object.entries(sources)
      .filter(([file]) => !file.startsWith(ALLOWED_PREFIX))
      .filter(([, text]) => TAURI_IMPORT.test(text))
      .map(([file]) => file)

    expect(offenders).toEqual([])
  })
})
