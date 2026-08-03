import { describe, expect, it, vi } from "vitest"
import { packPages } from "../pack-pages"
import type {
  BlockFlags,
  BlockGeometry,
  PackedPage,
  SplitRequest,
} from "../types"

const PAGE_HEIGHT = 100
const TOLERANCE = 0.35

function geo(height: number, gapBefore = 0): BlockGeometry {
  return { height, gapBefore }
}

function flags(
  count: number,
  overrides: Record<number, Partial<BlockFlags>> = {}
) {
  return Array.from({ length: count }, (_, i) => ({
    forcesBreakBefore: overrides[i]?.forcesBreakBefore ?? false,
    splittable: overrides[i]?.splittable ?? true,
  }))
}

/** 从不切分的切分器，用于验证「切不开就换页」的路径。 */
const neverSplit: SplitRequest = () => null

/** 把页结构压成便于断言的紧凑形式。 */
function summarize(pages: PackedPage[]): string[] {
  return pages.map((page) =>
    page.parts
      .map((part) =>
        part.kind === "block"
          ? `b${part.index}`
          : `f${part.index}(${part.html})`
      )
      .join(",")
  )
}

function pack(
  geometries: BlockGeometry[],
  split: SplitRequest = neverSplit,
  overrides: Record<number, Partial<BlockFlags>> = {}
) {
  return packPages(geometries, flags(geometries.length, overrides), split, {
    pageHeight: PAGE_HEIGHT,
    tolerancePx: TOLERANCE,
  })
}

describe("packPages 基本装填", () => {
  it("空输入返回空页数组", () => {
    expect(pack([])).toEqual([])
  })

  it("按容差判定是否放得下", () => {
    // 恰好填满：40 + 60 = 100
    expect(summarize(pack([geo(40), geo(60)]))).toEqual(["b0,b1"])
    // 正好等于容差：40 + 60.35 = 100.35 → 仍视为放得下
    expect(summarize(pack([geo(40), geo(60.35)]))).toEqual(["b0,b1"])
    // 超出容差：40 + 60.5 = 100.5 → 换页
    expect(summarize(pack([geo(40), geo(60.5)]))).toEqual(["b0", "b1"])
  })

  it("间距计入占用", () => {
    // 40 + 间距 30 + 40 = 110 > 100，第二块换页
    expect(summarize(pack([geo(40), geo(40, 30)]))).toEqual(["b0", "b1"])
  })
})

describe("packPages margin 语义", () => {
  it("第 1 页保留首块前导 margin", () => {
    // 前导 20 + 高 85 = 105 > 100 → 单块就超页
    // 用不可切分块避免走切分路径，从而只验证 margin 计入
    const pages = pack([geo(85, 20)], neverSplit, {
      0: { splittable: false },
    })
    expect(summarize(pages)).toEqual(["b0"])
  })

  it("续页页首丢弃前导 margin", () => {
    // b0 占满一页；b1 前导 50、高 100。
    // 若续页保留前导 margin 则 b1 需 150 而放不下并再次换页；
    // 丢弃后恰好 100，应与 b2 分列两页而非产生空页。
    const pages = pack([geo(100), geo(100, 50), geo(10)])
    expect(summarize(pages)).toEqual(["b0", "b1", "b2"])
  })

  it("页尾末块 margin-bottom 不计入占用", () => {
    // 间距只在下一块生效：b0 高 100 填满页，其后的间距 40 不导致溢出
    const pages = pack([geo(100), geo(20, 40)])
    expect(summarize(pages)).toEqual(["b0", "b1"])
  })
})

describe("packPages 强制换页(H1)", () => {
  it("非页首的 H1 前换页", () => {
    const pages = pack([geo(20), geo(20)], neverSplit, {
      1: { forcesBreakBefore: true, splittable: false },
    })
    expect(summarize(pages)).toEqual(["b0", "b1"])
  })

  it("页首的 H1 不产生空页", () => {
    const pages = pack([geo(20), geo(20)], neverSplit, {
      0: { forcesBreakBefore: true, splittable: false },
    })
    expect(summarize(pages)).toEqual(["b0,b1"])
  })

  it("H1 超高时独占一页并接受溢出", () => {
    const pages = pack([geo(150)], neverSplit, {
      0: { forcesBreakBefore: true, splittable: false },
    })
    expect(summarize(pages)).toEqual(["b0"])
  })
})

describe("packPages 切分", () => {
  /** 按高度比例切分的假切分器：前段占满可用高度，余下留给下一页。 */
  function proportionalSplit(heights: Record<number, number>): SplitRequest {
    const remaining = { ...heights }
    return ({ index, availableHeight }) => {
      const total = remaining[index]
      if (total === undefined) return null
      if (availableHeight <= 0) return null
      const taken = Math.min(availableHeight, total)
      const left = total - taken
      if (left <= 0) return null
      remaining[index] = left
      return {
        fittingHtml: `fit${index}@${taken}`,
        remainingHtml: `rest${index}@${left}`,
        remainingHeight: left,
      }
    }
  }

  it("非页首块放不下时切分，余块进下一页", () => {
    // b0 高 60；b1 高 80 放不下剩余 40 → 切走 40，余 40 进第 2 页
    const pages = pack([geo(60), geo(80)], proportionalSplit({ 1: 80 }))
    expect(summarize(pages)).toEqual(["b0,f1(fit1@40)", "f1(rest1@40)"])
  })

  it("首块即超页时切分", () => {
    const pages = pack([geo(250)], proportionalSplit({ 0: 250 }))
    expect(summarize(pages)).toEqual([
      "f0(fit0@100)",
      "f0(fit0@100)",
      "f0(rest0@50)",
    ])
  })

  it("余块二次溢出时继续切分", () => {
    // b0 高 30；b1 高 320：先切 70，余 250 仍超页 → 再切两次
    const pages = pack([geo(30), geo(320)], proportionalSplit({ 1: 320 }))
    expect(summarize(pages)).toEqual([
      "b0,f1(fit1@70)",
      "f1(fit1@100)",
      "f1(fit1@100)",
      "f1(rest1@50)",
    ])
  })

  it("切分失败时换页整块重试", () => {
    const split = vi.fn<SplitRequest>(() => null)
    const pages = pack([geo(60), geo(80)], split)
    expect(summarize(pages)).toEqual(["b0", "b1"])
    // 只在非页首那次尝试切分；换页后 80 能放下，不再尝试
    expect(split).toHaveBeenCalledTimes(1)
    expect(split.mock.calls[0]![0]).toEqual({ index: 1, availableHeight: 40 })
  })

  it("可用高度为 0 或块不可切分时直接换页，不请求切分", () => {
    // b0 恰好占满，b1 前导 0 → 可用高度 0
    const zeroRoom = vi.fn<SplitRequest>(() => null)
    pack([geo(100), geo(50)], zeroRoom)
    expect(zeroRoom).not.toHaveBeenCalled()

    const unsplittable = vi.fn<SplitRequest>(() => null)
    const pages = pack([geo(60), geo(80)], unsplittable, {
      1: { splittable: false },
    })
    expect(summarize(pages)).toEqual(["b0", "b1"])
    expect(unsplittable).not.toHaveBeenCalled()
  })
})

describe("packPages 收敛保护", () => {
  it("切分器无进展时抛错而非死循环", () => {
    // 前段为空、余块与原块同高 —— 违反切分器契约
    const stuck: SplitRequest = () => ({
      fittingHtml: "",
      remainingHtml: "same",
      remainingHeight: 500,
    })
    expect(() =>
      packPages([geo(500)], flags(1), stuck, {
        pageHeight: PAGE_HEIGHT,
        tolerancePx: TOLERANCE,
        maxIterations: 50,
      })
    ).toThrow(/exceeded max iterations/)
  })
})
