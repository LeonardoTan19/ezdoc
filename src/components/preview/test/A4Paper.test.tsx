import { beforeEach, describe, it, expect, vi } from "vitest"
import { render } from "@testing-library/react"
import { useDocStore } from "@/stores/doc-store"
import type { PageManifest } from "@/lib/types"

// A4Paper is host-agnostic: swap in a fake host, and let each host test its URL format.
vi.mock("@/host", () => ({
  engine: {
    preview: vi.fn(),
    pageSrc: (page: number, hash: string) => `test-page://${page}?v=${hash}`,
  },
}))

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

const { A4Paper } = await import("../A4Paper")

function makeManifest(overrides: Partial<PageManifest> = {}): PageManifest {
  return {
    revision: 1,
    pageCount: 1,
    pageWidthPt: 595.28,
    pageHeightPt: 841.89,
    pageHashes: ["h1"],
    diagnostics: [],
    ...overrides,
  }
}

/** Renders a manifest-driven <img> sequence; nothing renders until the manifest exists. */
describe("A4Paper", () => {
  beforeEach(() => {
    useDocStore.setState({ manifest: null })
  })

  it("sizes the sheet and image from pageWidthPt × zoom when the manifest is ready", () => {
    useDocStore.setState({ manifest: makeManifest() })
    const { container } = render(<A4Paper content="" />)

    const sheet = container.querySelector<HTMLElement>(
      ".paper-stack .paper-sheet"
    )
    expect(sheet).not.toBeNull()
    // zoom 100 means scale 1, giving A4 portrait width 595.28pt
    expect(sheet!.style.width).toBe("595.28pt")
    expect(sheet!.style.minHeight).toBe("841.89pt")

    const img = sheet!.querySelector<HTMLImageElement>(".preview-page")
    expect(img).not.toBeNull()
    // The image src comes straight from the host engine.pageSrc (0-based page)
    expect(img!.getAttribute("src")).toBe("test-page://0?v=h1")
  })

  it("renders no pages before the manifest is ready", () => {
    const { container } = render(<A4Paper content="" />)

    expect(container.querySelector(".paper-stack .paper-sheet")).toBeNull()
  })

  it("does not keep hard-coded A4 portrait size classes", () => {
    const { container } = render(<A4Paper content="" />)

    expect(container.innerHTML).not.toContain("w-[210mm]")
    expect(container.innerHTML).not.toContain("min-h-[297mm]")
  })
})
