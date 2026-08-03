import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { act, renderHook } from "@testing-library/react"

/**
 * 记录 parse / paginate 的调用顺序。第 4 条要保证的正是「一轮内两者各跑一次、
 * parse 在前」，顺序本身就是断言对象，所以用一个共享数组而不是各自的 mock 计数。
 */
const calls: string[] = []

const parse = vi.fn((markdown: string) => {
  calls.push(`parse:${markdown}`)
  return `<p>${markdown}</p>`
})

const paginate = vi.fn(async (html: string) => {
  calls.push(`paginate:${html}`)
})

vi.mock("@/hooks/use-markdown", () => ({
  useMarkdown: () => ({ parse, setOptions: vi.fn() }),
}))

vi.mock("@/hooks/use-paginator", () => ({
  usePaginator: () => ({
    paginate,
    pages: [""],
    pageMetas: [],
    pageCount: 1,
    currentPage: 1,
    measureRef: { current: null },
    schedule: vi.fn(),
    goToPage: vi.fn(),
    nextPage: vi.fn(),
    previousPage: vi.fn(),
  }),
}))

const { usePreviewPipeline } = await import("../use-preview-pipeline")
const { useDocStore } = await import("@/stores/doc-store")

/** 推进到调度器落地：窗口 + 一帧 + 微任务。 */
async function settle(ms = 200) {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms)
  })
}

describe("usePreviewPipeline", () => {
  beforeEach(() => {
    vi.useFakeTimers()
    calls.length = 0
    parse.mockClear()
    // 恢复默认实现：注入耗时的用例会替换它
    paginate.mockReset()
    paginate.mockImplementation(async (html: string) => {
      calls.push(`paginate:${html}`)
    })
    useDocStore.setState({ html: "" })
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it("首轮豁免防抖，一轮内 parse 在前、paginate 在后", async () => {
    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("hello"))
    // 还没推进：重活不该同步落在调用栈上
    expect(calls).toEqual([])

    await settle()
    expect(calls).toEqual(["parse:hello", "paginate:<p>hello</p>"])
  })

  it("paginate 收到的正是本轮 parse 的产物", async () => {
    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("abc"))
    await settle()

    expect(parse).toHaveBeenCalledExactlyOnceWith("abc")
    expect(paginate).toHaveBeenCalledExactlyOnceWith("<p>abc</p>")
  })

  it("非首轮是纯 trailing：窗口未满时一帧过去也不执行", async () => {
    const { result } = renderHook(() => usePreviewPipeline())

    // 消耗掉首轮豁免
    act(() => result.current.schedule("init"))
    await settle()
    calls.length = 0

    act(() => result.current.schedule("typing"))
    // 只推进一帧的量（远小于 120ms 窗口）。leading 实现会在这里就跑完，
    // 纯 trailing 必须继续等窗口。
    await settle(20)
    expect(calls).toEqual([])

    await settle(200)
    expect(calls).toEqual(["parse:typing", "paginate:<p>typing</p>"])
  })

  it("窗口内的多次输入合并为一轮，取最后一次载荷", async () => {
    const { result } = renderHook(() => usePreviewPipeline())

    // 消耗掉首轮豁免
    act(() => result.current.schedule("init"))
    await settle()
    calls.length = 0
    parse.mockClear()
    paginate.mockClear()

    act(() => {
      result.current.schedule("a")
      result.current.schedule("ab")
      result.current.schedule("abc")
    })
    expect(calls).toEqual([])

    await settle()
    expect(parse).toHaveBeenCalledExactlyOnceWith("abc")
    expect(calls).toEqual(["parse:abc", "paginate:<p>abc</p>"])
  })

  it("连打 N 次只产生一轮 parse + 一轮分页", async () => {
    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("init"))
    await settle()
    parse.mockClear()
    paginate.mockClear()

    act(() => {
      for (let i = 0; i < 50; i += 1) result.current.schedule(`v${i}`)
    })
    await settle()

    expect(parse).toHaveBeenCalledTimes(1)
    expect(paginate).toHaveBeenCalledTimes(1)
    expect(parse).toHaveBeenCalledWith("v49")
  })

  it("html 写进 store，供导出链路按需读取", async () => {
    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("doc"))
    await settle()

    expect(useDocStore.getState().html).toBe("<p>doc</p>")
  })

  it("parse 抛错时不分页，且不影响后续轮次", async () => {
    const error = new Error("boom")
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => {})
    parse.mockImplementationOnce(() => {
      throw error
    })

    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("bad"))
    await settle()

    expect(paginate).not.toHaveBeenCalled()
    expect(consoleError).toHaveBeenCalled()

    // 下一轮仍能正常跑完
    act(() => result.current.schedule("good"))
    await settle()
    expect(paginate).toHaveBeenCalledExactlyOnceWith("<p>good</p>")

    consoleError.mockRestore()
  })

  /**
   * 注入一轮的实测耗时。
   *
   * 不在 paginate 里推进假时钟：那是在 rAF 回调内部再触发一次时钟推进，属于重入，
   * 行为不可靠。直接控制 performance.now 的返回值，把「耗时」与「计时器机制」解耦。
   */
  function withRoundDuration(ms: number) {
    let nowValue = 0
    const spy = vi.spyOn(performance, "now").mockImplementation(() => nowValue)
    paginate.mockImplementation(async (html: string) => {
      calls.push(`paginate:${html}`)
      nowValue += ms
    })
    return () => spy.mockRestore()
  }

  it("窗口随实测耗时放宽", async () => {
    const restore = withRoundDuration(200)
    const { result } = renderHook(() => usePreviewPipeline())

    // 首轮（豁免防抖）产出一个 200ms 的样本：EMA 截在 200，窗口 200*1.5 → 撞上限 300
    act(() => result.current.schedule("init"))
    await settle()
    expect(result.current.getWindowMs()).toBe(300)
    calls.length = 0

    act(() => result.current.schedule("next"))
    // 固定 120ms 窗口在这里就跑完了；自适应到 300ms 之后不该跑
    await settle(150)
    expect(calls).toEqual([])

    await settle(200)
    expect(calls).toEqual(["parse:next", "paginate:<p>next</p>"])

    restore()
  })

  it("窗口随实测耗时收紧", async () => {
    const restore = withRoundDuration(0)
    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("init"))
    await settle()
    expect(result.current.getWindowMs()).toBe(10)
    calls.length = 0

    act(() => result.current.schedule("next"))
    // 下限 10ms 已经小于 rAF 的帧粒度，没法在窗口内断言「还没跑」。
    // 推进 40ms（含一帧余量）断言跑完，足以排除 120ms 默认值。
    await settle(40)
    expect(calls).toEqual(["parse:next", "paginate:<p>next</p>"])

    restore()
  })

  it("卸载后待处理的一轮被丢弃", async () => {
    const { result, unmount } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("init"))
    await settle()
    parse.mockClear()
    paginate.mockClear()

    act(() => result.current.schedule("dropped"))
    unmount()
    await settle()

    expect(parse).not.toHaveBeenCalled()
    expect(paginate).not.toHaveBeenCalled()
  })
})
