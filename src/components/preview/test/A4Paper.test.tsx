import { beforeEach, describe, it, expect, vi } from "vitest"
import { render } from "@testing-library/react"
import { useDocStore } from "@/stores/doc-store"
import type { PageManifest } from "@/lib/types"

// jsdom 无 Tauri 注入（window.__TAURI_INTERNALS__）→ mock convertFileSrc 为
// webkit 平台（非 windows/android）的官方格式：`<protocol>://localhost/<path>`。
// 其余 core 导出保留原样（trackedInvoke 等仍走真实模块）。
vi.mock("@tauri-apps/api/core", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@tauri-apps/api/core")>()
  return {
    ...actual,
    convertFileSrc: (filePath: string, protocol = "asset") =>
      `${protocol}://localhost/${encodeURIComponent(filePath)}`,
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

/**
 * 预览已改为 manifest 驱动的 <img> 序列（spec §3）：SVG 字节走
 * `ezdoc-page://N?v=hash` 协议，宽度由 manifest.pageWidthPt 与 zoom 决定。
 * 纸张几何不再依赖 HTML 管线算出的 CSS 变量；manifest 未就绪时无页面可渲染。
 */
describe("A4Paper", () => {
  beforeEach(() => {
    useDocStore.setState({ manifest: null })
  })

  it("manifest 就绪时按 pageWidthPt × zoom 定纸张与图片宽度", () => {
    useDocStore.setState({ manifest: makeManifest() })
    const { container } = render(<A4Paper content="" />)

    const sheet = container.querySelector<HTMLElement>(
      ".paper-stack .paper-sheet"
    )
    expect(sheet).not.toBeNull()
    // zoom 100 → scale 1，A4 纵向宽 595.28pt
    expect(sheet!.style.width).toBe("595.28pt")
    expect(sheet!.style.minHeight).toBe("841.89pt")

    const img = sheet!.querySelector<HTMLImageElement>(".preview-page")
    expect(img).not.toBeNull()
    // 官方 convertFileSrc webkit 格式：页号在 path，host 是 localhost
    expect(img!.getAttribute("src")).toBe("ezdoc-page://localhost/0?v=h1")
  })

  it("manifest 未就绪时不渲染任何页面", () => {
    const { container } = render(<A4Paper content="" />)

    expect(container.querySelector(".paper-stack .paper-sheet")).toBeNull()
  })

  it("不残留写死的 A4 纵向尺寸类名", () => {
    const { container } = render(<A4Paper content="" />)

    expect(container.innerHTML).not.toContain("w-[210mm]")
    expect(container.innerHTML).not.toContain("min-h-[297mm]")
  })
})
