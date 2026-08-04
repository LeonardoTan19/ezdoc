import { describe, it, expect, vi } from "vitest"
import { EditorState } from "@codemirror/state"
import { EditorView } from "@codemirror/view"
import {
  applyEditorSettings,
  fontFamilyExtension,
  tabSizeExtension,
} from "../editor-config"
import type { EditorSettings } from "@/stores/settings-store"

const BASE: EditorSettings = {
  fontSize: 16,
  fontFamily: "",
  lineNumbers: true,
  wordWrap: true,
  tabSize: 2,
}

/** Minimal EditorView stand-in: only `dispatch` is exercised. */
function fakeView() {
  const dispatch = vi.fn()
  return { view: { dispatch } as unknown as EditorView, dispatch }
}

describe("applyEditorSettings", () => {
  it("dispatches every compartment on first apply (prev = null)", () => {
    const { view, dispatch } = fakeView()
    applyEditorSettings(view, null, BASE)
    expect(dispatch).toHaveBeenCalledTimes(1)
    const { effects } = dispatch.mock.calls[0]![0]
    expect(effects).toHaveLength(5)
  })

  it("does not dispatch when nothing changed", () => {
    const { view, dispatch } = fakeView()
    applyEditorSettings(view, BASE, { ...BASE })
    expect(dispatch).not.toHaveBeenCalled()
  })

  it("dispatches only the changed compartment", () => {
    const { view, dispatch } = fakeView()
    applyEditorSettings(view, BASE, { ...BASE, fontSize: 20 })
    expect(dispatch).toHaveBeenCalledTimes(1)
    const { effects } = dispatch.mock.calls[0]![0]
    expect(effects).toHaveLength(1)
  })

  it("dispatches multiple compartments when several change", () => {
    const { view, dispatch } = fakeView()
    applyEditorSettings(view, BASE, {
      ...BASE,
      lineNumbers: false,
      wordWrap: false,
    })
    const { effects } = dispatch.mock.calls[0]![0]
    expect(effects).toHaveLength(2)
  })

  it("reconfigures the font family when only the stack changes", () => {
    const { view, dispatch } = fakeView()
    applyEditorSettings(view, BASE, {
      ...BASE,
      fontFamily: "JetBrains Mono, monospace",
    })
    expect(dispatch).toHaveBeenCalledTimes(1)
    const { effects } = dispatch.mock.calls[0]![0]
    expect(effects).toHaveLength(1)
  })
})

describe("fontFamilyExtension", () => {
  /** The `font-family` declarations the extension contributes, if any. */
  function fontFamilyRules(fontFamily: string): string[] {
    const state = EditorState.create({
      extensions: fontFamilyExtension(fontFamily),
    })
    // A theme extension surfaces as a StyleModule + class facet; assert on the
    // generated CSS text rather than reaching into EditorView internals.
    return state.facet(EditorView.styleModule).flatMap((mod) =>
      mod
        .getRules()
        .split("}")
        .filter((rule) => rule.includes("font-family"))
    )
  }

  it("emits a font-family rule for a non-empty stack", () => {
    const rules = fontFamilyRules("JetBrains Mono, monospace")
    expect(rules).toHaveLength(1)
    expect(rules[0]).toContain("JetBrains Mono, monospace")
    // Must land on the scroller: baseTheme pins font-family there.
    expect(rules[0]).toContain(".cm-scroller")
  })

  it("emits nothing for an empty stack, leaving the baseTheme default", () => {
    expect(fontFamilyRules("")).toHaveLength(0)
    expect(fontFamilyRules("   ")).toHaveLength(0)
  })
})

describe("tabSizeExtension", () => {
  it("keeps the configured tab size", () => {
    const state = EditorState.create({ extensions: tabSizeExtension(4) })
    expect(state.tabSize).toBe(4)
  })

  it("clamps 0 to 1 so column arithmetic never divides by zero", () => {
    const state = EditorState.create({ extensions: tabSizeExtension(0) })
    expect(state.tabSize).toBe(1)
  })
})
