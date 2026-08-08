import { describe, it, expect } from "vitest"
import { render } from "@testing-library/react"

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

/**
 * 纸张几何必须来自 --page-dimension-*，不能写死 210mm / 297mm。
 *
 * jsdom 不解析 CSS 变量，所以这里断言的是「引用了变量」而非算出的宽度：
 * 横向切换的实际交换在 token 层（见 compile-rule.test.ts），此处守的是消费方
 * 没有绕开 token 自己写死尺寸 —— 那正是横向预览不转向的成因。
 */
describe("A4Paper 纸张几何", () => {
  it("可见纸张的宽高引用页面尺寸 token", () => {
    const { container } = render(<A4Paper content="" />)
    const sheet = container.querySelector<HTMLElement>(
      ".paper-stack .paper-sheet"
    )

    expect(sheet).not.toBeNull()
    expect(sheet!.style.width).toBe("var(--page-dimension-width, 210mm)")
    expect(sheet!.style.minHeight).toBe("var(--page-dimension-height, 297mm)")
  })

  it("离屏测量纸张的宽度与可见纸张同源", () => {
    // 测量宽度决定断行，与可见纸张不同源就会算出错误的分页。
    const { container } = render(<A4Paper content="" />)
    const measureSheet = container.querySelector<HTMLElement>(
      ".paper-measure .paper-sheet"
    )

    expect(measureSheet).not.toBeNull()
    expect(measureSheet!.style.width).toBe("var(--page-dimension-width, 210mm)")
  })

  it("不残留写死的 A4 纵向尺寸类名", () => {
    const { container } = render(<A4Paper content="" />)

    expect(container.innerHTML).not.toContain("w-[210mm]")
    expect(container.innerHTML).not.toContain("min-h-[297mm]")
  })
})
