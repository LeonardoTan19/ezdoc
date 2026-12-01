import { describe, it, expect, vi } from "vitest"
import { render, screen, within, fireEvent } from "@testing-library/react"

// 内置规则来自引擎（异步）；用 parity fixture 充当内置规则。fixture 设了编辑器
// 字体，内置规则不设——去掉它，让「全新安装」的默认值断言成立。
vi.mock("@/host", async () => {
  const { fixtureRule } = await import("@/engine/schema/test/fixture-rule")
  const rule = fixtureRule()
  delete rule.editor?.fontFamily
  // 字段树本来由引擎提供；用 Rust 生成的 golden 充当引擎的返回。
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

// 规则 store 由 App 挂载时初始化，设置面板只读它。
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
    // A content-level field must not be rendered while 基础 is selected.
    expect(screen.queryByText("每行字数")).toBeNull()
  })

  it("switches the detail pane when a nav section is selected", () => {
    renderOverlay(true)
    const nav = screen.getByRole("navigation")

    fireEvent.click(within(nav).getByRole("button", { name: "正文" }))

    expect(screen.getByText("每行字数")).toBeTruthy()
    expect(screen.getByText("字体")).toBeTruthy()
  })

  it("shows the editor font field, defaulting to the monospace fallback", () => {
    renderOverlay(true)
    const nav = screen.getByRole("navigation")

    fireEvent.click(within(nav).getByRole("button", { name: "编辑器与预览" }))

    expect(screen.getByText("字体")).toBeTruthy()
    // A fresh install stores an empty stack, which reads as "default".
    expect(screen.getByRole("combobox").textContent).toBe("默认等宽字体")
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
