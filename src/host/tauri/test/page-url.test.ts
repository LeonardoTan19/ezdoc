import { beforeEach, describe, expect, it, vi } from "vitest"

// Tauri's convertFileSrc reads its platform branch from window.__TAURI_INTERNALS__,
// which jsdom lacks; mock it with the same logic core.js injects to simulate each
// platform. This locks pageUrl's contract to the official API instead of
// hand-built platform formats that drift into a blank Windows preview.
vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: vi.fn(),
}))

import { convertFileSrc } from "@tauri-apps/api/core"

type Platform = "windows" | "android" | "other"

function install(platform: Platform, protocolScheme = "http") {
  vi.mocked(convertFileSrc).mockImplementation(
    (filePath, protocol = "asset") => {
      const path = encodeURIComponent(filePath)
      return platform === "windows" || platform === "android"
        ? `${protocolScheme}://${protocol}.localhost/${path}`
        : `${protocol}://localhost/${path}`
    }
  )
}

describe("pageUrl", () => {
  beforeEach(() => install("other"))

  it("webkit (macOS/Linux) uses ezdoc-page://localhost/<page> with ?v=hash", async () => {
    const { pageUrl } = await import("../page-url")
    install("other")

    expect(pageUrl(0, "abc")).toBe("ezdoc-page://localhost/0?v=abc")
    expect(pageUrl(4, "d0d0")).toBe("ezdoc-page://localhost/4?v=d0d0")
    // Platform detection is left to the official API; page and protocol pass through.
    expect(convertFileSrc).toHaveBeenLastCalledWith("4", "ezdoc-page")
  })

  it("windows uses http://ezdoc-page.localhost/<page> with ?v=hash", async () => {
    const { pageUrl } = await import("../page-url")
    install("windows")

    expect(pageUrl(2, "beef")).toBe("http://ezdoc-page.localhost/2?v=beef")
  })

  it("android uses http://ezdoc-page.localhost/<page> with ?v=hash", async () => {
    const { pageUrl } = await import("../page-url")
    install("android")

    expect(pageUrl(1, "face")).toBe("http://ezdoc-page.localhost/1?v=face")
  })
})
