import { describe, it, expect, vi } from "vitest"
import { fireEvent, render, screen } from "@testing-library/react"
import { PAGE_SIZE_NAMES, PAGE_SIZE_DIMENSIONS } from "../page-size-options"

// jsdom lacks scrollIntoView, which Radix Select calls when opening a dropdown.
if (typeof Element !== "undefined" && !Element.prototype.scrollIntoView) {
  Element.prototype.scrollIntoView = () => {}
}

// `@/locales` reads localStorage at module evaluation, so the shim must precede its import.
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
const { SchemaFormContext } = await import("../schema-form-context")
const { PageSizeField } = await import("../PageSizeField")

const PATH = "page.dimensions"

function renderField(current: unknown) {
  const setValue = vi.fn()
  render(
    <I18nextProvider i18n={i18n}>
      <SchemaFormContext.Provider
        value={{
          getValue: (path) => (path === PATH ? current : undefined),
          setValue,
          getBaseline: () => undefined,
        }}
      >
        <PageSizeField path={PATH} />
      </SchemaFormContext.Provider>
    </I18nextProvider>
  )
  return { setValue, trigger: screen.getByRole("combobox") }
}

describe("PageSizeField", () => {
  it("shows the current named size", () => {
    const { trigger } = renderField({ width: "297mm", height: "420mm" })
    expect(trigger.textContent).toBe("A3")
  })

  it("reads unset dimensions as custom rather than blank", () => {
    const { trigger } = renderField(undefined)
    expect(trigger.textContent).toBe(i18n.t("pageSize.custom"))
  })

  it("shows custom for dimensions that match no named size", () => {
    // Custom dimensions (e.g. 120mm × 180mm) must show as custom, not be silently rewritten.
    const { trigger } = renderField({ width: "120mm", height: "180mm" })
    expect(trigger.textContent).toBe(i18n.t("pageSize.custom"))
  })

  it("selecting a named size writes the resolved dimensions", async () => {
    const { setValue, trigger } = renderField(undefined)

    fireEvent.click(trigger)
    const option = await screen.findByRole("option", { name: "A3" })
    fireEvent.click(option)

    expect(setValue).toHaveBeenCalledWith(PATH, {
      width: "297mm",
      height: "420mm",
    })
  })

  it("selecting custom keeps the current dimensions untouched", async () => {
    const { setValue, trigger } = renderField({
      width: "120mm",
      height: "180mm",
    })

    fireEvent.click(trigger)
    const option = await screen.findByRole("option", {
      name: i18n.t("pageSize.custom"),
    })
    fireEvent.click(option)

    expect(setValue).not.toHaveBeenCalled()
  })
})

describe("PAGE_SIZE_NAMES", () => {
  it("is the single source for the dropdown options", () => {
    // The name list comes only from here, so the UI cannot miss an entry.
    expect(PAGE_SIZE_NAMES).toContain("A3")
    expect(PAGE_SIZE_NAMES).toContain("Legal")
    expect(PAGE_SIZE_NAMES).toContain("JIS-B5")
    // A6 is not a CSS keyword, so it is deliberately absent.
    expect(PAGE_SIZE_NAMES).not.toContain("A6")
  })

  it("resolves every named size to engine-consistent mm values", () => {
    // Width/height must match the engine's output so dropdown and typed values coincide.
    const expected: Record<string, [string, string]> = {
      A5: ["148mm", "210mm"],
      A4: ["210mm", "297mm"],
      A3: ["297mm", "420mm"],
      B5: ["176mm", "250mm"],
      B4: ["250mm", "353mm"],
      "JIS-B5": ["182mm", "257mm"],
      "JIS-B4": ["257mm", "364mm"],
      Letter: ["215.9mm", "279.4mm"],
      Legal: ["215.9mm", "355.6mm"],
      Ledger: ["279.4mm", "431.8mm"],
    }

    expect([...PAGE_SIZE_NAMES]).toEqual(Object.keys(expected))
    for (const [name, [width, height]] of Object.entries(expected)) {
      expect(PAGE_SIZE_DIMENSIONS[name]).toEqual({ width, height })
    }
  })
})
