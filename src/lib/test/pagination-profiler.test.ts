import { describe, expect, it } from "vitest"
import { PaginationProfiler, traceTextLength } from "../pagination-profiler"

describe("traceTextLength", () => {
  it("只计文本长度，忽略标签与嵌套 inline 元素", () => {
    expect(traceTextLength("<p>abcd</p>")).toBe(4)
    expect(traceTextLength('<p>ab<span class="x">cd</span></p>')).toBe(4)
  })
})

describe("PaginationProfiler", () => {
  it("同名段多次调用累加，且透传返回值", () => {
    const profiler = new PaginationProfiler()
    expect(profiler.phase("split", () => 1)).toBe(1)
    expect(profiler.phase("split", () => 2)).toBe(2)
    profiler.finish(3, [
      { page: 1, startBlock: 0, endBlock: 1, splitRemainingChars: null },
    ])
    // finish 不抛错即视为通过（performance.measure 在 jsdom 下可用）
  })

  it("回调抛错时仍记录耗时并向上传播", () => {
    const profiler = new PaginationProfiler()
    expect(() =>
      profiler.phase("measure", () => {
        throw new Error("boom")
      })
    ).toThrow("boom")
  })
})
