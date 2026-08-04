import { describe, it, expect, beforeEach } from "vitest"

// zustand-persist reads localStorage while the store module is evaluated, and
// this jsdom environment exposes none. Install a shim, seed it with a payload
// written by an older app version, then import the store (hence the dynamic
// import) so rehydration runs against that payload.
const backing = new Map<string, string>()
if (typeof globalThis.localStorage === "undefined") {
  Object.defineProperty(globalThis, "localStorage", {
    configurable: true,
    value: {
      getItem: (k: string) => backing.get(k) ?? null,
      setItem: (k: string, v: string) => void backing.set(k, v),
      removeItem: (k: string) => void backing.delete(k),
      clear: () => backing.clear(),
    },
  })
}

/** Settings as persisted before `fontFamily` existed — note the missing key. */
const LEGACY_PERSISTED = {
  state: {
    editorSettings: {
      fontSize: 22,
      lineNumbers: false,
      wordWrap: true,
      tabSize: 4,
    },
    previewSettings: { zoom: 120 },
    autoSave: true,
    autoSaveInterval: 30000,
    chromiumPath: "",
  },
  version: 0,
}
globalThis.localStorage.setItem(
  "ezdoc-settings",
  JSON.stringify(LEGACY_PERSISTED)
)

const { useSettingsStore } = await import("../settings-store")

describe("settings-store rehydration", () => {
  it("fills in a setting the persisted payload predates", () => {
    // The default `merge` would replace `editorSettings` wholesale, leaving
    // `fontFamily` undefined and the editor theme reading a missing value.
    expect(useSettingsStore.getState().editorSettings.fontFamily).toBe("")
  })

  it("keeps the values the payload does carry", () => {
    const { editorSettings, previewSettings } = useSettingsStore.getState()
    expect(editorSettings.fontSize).toBe(22)
    expect(editorSettings.lineNumbers).toBe(false)
    expect(editorSettings.tabSize).toBe(4)
    expect(previewSettings.zoom).toBe(120)
  })
})

describe("updateEditorSettings fontFamily", () => {
  beforeEach(() => {
    useSettingsStore.getState().resetSettings()
  })

  it("stores a font stack verbatim apart from surrounding whitespace", () => {
    useSettingsStore
      .getState()
      .updateEditorSettings({ fontFamily: "  JetBrains Mono, monospace " })
    expect(useSettingsStore.getState().editorSettings.fontFamily).toBe(
      "JetBrains Mono, monospace"
    )
  })

  it("normalizes a whitespace-only stack to the empty default", () => {
    useSettingsStore.getState().updateEditorSettings({ fontFamily: "   " })
    expect(useSettingsStore.getState().editorSettings.fontFamily).toBe("")
  })

  it("leaves the stack alone when another setting changes", () => {
    useSettingsStore
      .getState()
      .updateEditorSettings({ fontFamily: "Fira Code" })
    useSettingsStore.getState().updateEditorSettings({ fontSize: 20 })
    expect(useSettingsStore.getState().editorSettings.fontFamily).toBe(
      "Fira Code"
    )
  })

  it("resets to the default stack", () => {
    useSettingsStore
      .getState()
      .updateEditorSettings({ fontFamily: "Fira Code" })
    useSettingsStore.getState().resetSettings()
    expect(useSettingsStore.getState().editorSettings.fontFamily).toBe("")
  })
})
