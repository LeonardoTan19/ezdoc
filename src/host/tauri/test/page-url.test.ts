import { beforeEach, describe, expect, it, vi } from "vitest"

// Tauri 的 convertFileSrc 从 window.__TAURI_INTERNALS__ 读取平台分支，jsdom 下
// 不存在 → mock 它，用官方 core.js 注入的同款逻辑模拟各平台。这样 pageUrl 的
// 契约被锁定为"经由官方 API"，而不是自己手拼平台格式（手拼会在未来 Tauri 改
// 协议重写规则时再次漂移成 Windows 白屏）。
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

  it("webkit（macOS/Linux）用 ezdoc-page://localhost/<page> 并携带 ?v=hash", async () => {
    const { pageUrl } = await import("../page-url")
    install("other")

    expect(pageUrl(0, "abc")).toBe("ezdoc-page://localhost/0?v=abc")
    expect(pageUrl(4, "d0d0")).toBe("ezdoc-page://localhost/4?v=d0d0")
    // 平台判断完全交给官方 API：页号与协议名原样传过去
    expect(convertFileSrc).toHaveBeenLastCalledWith("4", "ezdoc-page")
  })

  it("windows 用 http://ezdoc-page.localhost/<page> 并携带 ?v=hash", async () => {
    const { pageUrl } = await import("../page-url")
    install("windows")

    expect(pageUrl(2, "beef")).toBe("http://ezdoc-page.localhost/2?v=beef")
  })

  it("android 用 http://ezdoc-page.localhost/<page> 并携带 ?v=hash", async () => {
    const { pageUrl } = await import("../page-url")
    install("android")

    expect(pageUrl(1, "face")).toBe("http://ezdoc-page.localhost/1?v=face")
  })
})
