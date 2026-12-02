import { describe, it, expect, vi } from "vitest"
import { render, screen, within, fireEvent } from "@testing-library/react"

// Use the parity fixture as the builtin rule, without its editor font, to model a fresh install.
vi.mock("@/host", async () => {
  const { fixtureRule } = await import("@/engine/schema/test/fixture-rule")
  const rule = fixtureRule()
  delete rule.editor?.fontFamily
  // Use the Rust-generated golden schema as the engine's response.
  const schema = (await import("@/engine/schema/test/rule-schema.json")).default
  return {
    engine: {
      builtinRules: async () => [{ id: "fixture", rule }],
      schema: async () => schema,
    },
  }
})

if (typeof globalThis.localStorage === "undefined") {
  const backing = new Map<string, string>()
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

const { I18nextProvider } = await import("react-i18next")
const i18n = (await import("@/locales")).default
const { SettingsOverlay } = await import("../SettingsOverlay")
const { useRuleStore } = await import("@/stores/rule-store")

// The rule store is initialized by App; the settings panel only reads it.
await useRuleStore.getState().initializeRule()

function renderOverlay(open: boolean) {
  return render(
    <I18nextProvider i18n={i18n}>
      <SettingsOverlay open={open} onOpenChange={() => {}} />
    </I18nextProvider>
  )
}

describe("SettingsOverlay smoke", () => {
  it("renders nothing when closed", () => {
    renderOverlay(false)
    expect(screen.queryByRole("dialog")).toBeNull()
  })

  it("renders the nav with a section per content level when open", () => {
    renderOverlay(true)

    expect(screen.getByRole("dialog")).toBeTruthy()
    const nav = screen.getByRole("navigation")
    const items = within(nav).getAllByRole("button")
    const labels = items.map((el) => el.textContent)

    // basic + the fixture's content levels + page/pagination/parser + editor
    expect(labels).toContain("基础")
    expect(labels).toContain("正文")
    expect(labels).toContain("标题 H1")
    expect(labels).toContain("页面")
    expect(labels).toContain("编辑器与预览")
  })

  it("opens on the basic section, showing its fields and no others", () => {
    renderOverlay(true)

    // The rule name field of the (first) builtin.
    expect(screen.getByDisplayValue("parity fixture")).toBeTruthy()
    // A content-level field must not be rendered while the basic section is selected.
    expect(screen.queryByText("每行字数")).toBeNull()
  })

  it("switches the detail pane when a nav section is selected", () => {
    renderOverlay(true)
    const nav = screen.getByRole("navigation")

    fireEvent.click(within(nav).getByRole("button", { name: "正文" }))

    expect(screen.getByText("每行字数")).toBeTruthy()
    expect(screen.getByText("字体")).toBeTruthy()
  })

  it("shows the editor font field, defaulting to the built-in stack", () => {
    renderOverlay(true)
    const nav = screen.getByRole("navigation")

    fireEvent.click(within(nav).getByRole("button", { name: "编辑器与预览" }))

    expect(screen.getByText("字体")).toBeTruthy()
    // A fresh install stores an empty stack, which reads as "default".
    expect(screen.getByRole("combobox").textContent).toBe(
      "默认字体（中英混排）"
    )
  })

  it("filters to matching fields when searching", () => {
    renderOverlay(true)
    const nav = screen.getByRole("navigation")

    fireEvent.change(screen.getByRole("searchbox"), {
      target: { value: "每行字数" },
    })

    // One hit per content level, and the section list is replaced by results.
    const levels = Object.keys(useRuleStore.getState().currentRule!.content)
    expect(within(nav).getAllByText("每行字数")).toHaveLength(levels.length)
    expect(within(nav).queryByRole("button", { name: "页面" })).toBeNull()
  })
})
