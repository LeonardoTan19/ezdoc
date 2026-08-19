import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { act, renderHook } from "@testing-library/react"
import type { PageManifest } from "@/lib/types"
import type { RuleConfig } from "@/engine"

const { trackedInvoke } = vi.hoisted(() => ({ trackedInvoke: vi.fn() }))
vi.mock("@/lib/tauri", () => ({ trackedInvoke }))

// jsdom 不把 localStorage 暴露到 globalThis（与 A4Paper.test 同因）。rule-store 的
// persist 中间件在「模块加载时」就求值 storage getter，必须在本模块任何 store 导入
// 之前补好 mock，所以下面用动态导入。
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

const { useRuleStore } = await import("@/stores/rule-store")
const { useDocStore } = await import("@/stores/doc-store")

const testRule = { name: "test", version: "1.0.0" } as unknown as RuleConfig

function makeManifest(revision: number): PageManifest {
  return {
    revision,
    pageCount: 1,
    pageWidthPt: 595.28,
    pageHeightPt: 841.89,
    pageHashes: [`h${revision}`],
    diagnostics: [],
  }
}

const { usePreviewPipeline } = await import("../use-preview-pipeline")

/** 推进到调度器落地：窗口 + 一帧 + 微任务。 */
async function settle(ms = 200) {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms)
  })
}

describe("usePreviewPipeline", () => {
  beforeEach(() => {
    vi.useFakeTimers()
    trackedInvoke.mockReset()
    // 默认实现：revision 逐次递增，模拟 engine 单调 revision（spec §3）。
    let nextRevision = 1
    trackedInvoke.mockImplementation(async () => makeManifest(nextRevision++))
    useDocStore.setState({ html: "", manifest: null })
    useRuleStore.setState({ currentRule: testRule })
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it("首轮豁免防抖，一轮只发一次 preview_compile", async () => {
    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("hello"))
    // 还没推进：重活不该同步落在调用栈上
    expect(trackedInvoke).not.toHaveBeenCalled()

    await settle()
    expect(trackedInvoke).toHaveBeenCalledExactlyOnceWith("preview_compile", {
      markdown: "hello",
      config: testRule,
      preambleEpoch: 0,
    })
  })

  it("manifest 写进 store", async () => {
    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("doc"))
    await settle()

    expect(useDocStore.getState().manifest?.revision).toBe(1)
    expect(result.current.manifest?.pageHashes).toEqual(["h1"])
  })

  it("非首轮是纯 trailing：窗口未满时一帧过去也不执行", async () => {
    const { result } = renderHook(() => usePreviewPipeline())

    // 消耗掉首轮豁免
    act(() => result.current.schedule("init"))
    await settle()
    trackedInvoke.mockClear()

    act(() => result.current.schedule("typing"))
    // 只推进一帧的量。leading 实现会在这里就跑完，纯 trailing 必须继续等窗口。
    await settle(20)
    expect(trackedInvoke).not.toHaveBeenCalled()

    await settle(200)
    expect(trackedInvoke).toHaveBeenCalledExactlyOnceWith("preview_compile", {
      markdown: "typing",
      config: testRule,
      preambleEpoch: 0,
    })
  })

  it("窗口内的多次输入合并为一轮，取最后一次载荷", async () => {
    const { result } = renderHook(() => usePreviewPipeline())

    // 消耗掉首轮豁免
    act(() => result.current.schedule("init"))
    await settle()
    trackedInvoke.mockClear()

    act(() => {
      result.current.schedule("a")
      result.current.schedule("ab")
      result.current.schedule("abc")
    })
    expect(trackedInvoke).not.toHaveBeenCalled()

    await settle()
    expect(trackedInvoke).toHaveBeenCalledExactlyOnceWith("preview_compile", {
      markdown: "abc",
      config: testRule,
      preambleEpoch: 0,
    })
  })

  it("连打 N 次只发一轮 preview_compile", async () => {
    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("init"))
    await settle()
    trackedInvoke.mockClear()

    act(() => {
      for (let i = 0; i < 50; i += 1) result.current.schedule(`v${i}`)
    })
    await settle()

    expect(trackedInvoke).toHaveBeenCalledTimes(1)
    expect(trackedInvoke).toHaveBeenCalledWith("preview_compile", {
      markdown: "v49",
      config: testRule,
      preambleEpoch: 0,
    })
  })

  it("规则未加载时跳过编译", async () => {
    useRuleStore.setState({ currentRule: null })
    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("doc"))
    await settle()

    expect(trackedInvoke).not.toHaveBeenCalled()
  })

  it("IPC 失败时不写 store，且不影响后续轮次", async () => {
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => {})
    trackedInvoke.mockRejectedValueOnce(new Error("boom"))

    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("bad"))
    await settle()

    expect(useDocStore.getState().manifest).toBeNull()
    expect(consoleError).toHaveBeenCalled()

    // 下一轮仍能正常跑完
    act(() => result.current.schedule("good"))
    await settle()
    expect(useDocStore.getState().manifest?.revision).toBe(1)

    consoleError.mockRestore()
  })

  it("store 拒绝过期 revision（spec §3：乱序 IPC 响应整份丢弃）", () => {
    useDocStore.getState().updateManifest(makeManifest(2))
    expect(useDocStore.getState().manifest?.revision).toBe(2)

    // 过期响应（revision 不增）不得覆盖新结果
    useDocStore.getState().updateManifest(makeManifest(1))
    expect(useDocStore.getState().manifest?.revision).toBe(2)

    useDocStore.getState().updateManifest(makeManifest(3))
    expect(useDocStore.getState().manifest?.revision).toBe(3)
  })

  /**
   * 注入一轮的实测耗时。
   *
   * 不在 trackedInvoke 里推进假时钟：那是在 rAF 回调内部再触发一次时钟推进，
   * 属于重入，行为不可靠。直接控制 performance.now 的返回值，把「耗时」与
   * 「计时器机制」解耦。
   */
  function withRoundDuration(ms: number) {
    let nowValue = 0
    const spy = vi.spyOn(performance, "now").mockImplementation(() => nowValue)
    let nextRevision = 1
    trackedInvoke.mockImplementation(async () => {
      nowValue += ms
      return makeManifest(nextRevision++)
    })
    return () => spy.mockRestore()
  }

  it("窗口随实测耗时放宽（采样在 await 之后）", async () => {
    const restore = withRoundDuration(200)
    const { result } = renderHook(() => usePreviewPipeline())

    // 首轮（豁免防抖）产出一个 200ms 的样本：EMA 截在 200，窗口 200*1.5 → 撞上限 300
    act(() => result.current.schedule("init"))
    await settle()
    expect(result.current.getWindowMs()).toBe(300)
    trackedInvoke.mockClear()

    act(() => result.current.schedule("next"))
    // 固定 120ms 窗口在这里就跑完了；自适应到 300ms 之后不该跑
    await settle(150)
    expect(trackedInvoke).not.toHaveBeenCalled()

    await settle(200)
    expect(trackedInvoke).toHaveBeenCalledExactlyOnceWith("preview_compile", {
      markdown: "next",
      config: testRule,
      preambleEpoch: 0,
    })

    restore()
  })

  it("窗口随实测耗时收紧", async () => {
    const restore = withRoundDuration(0)
    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("init"))
    await settle()
    expect(result.current.getWindowMs()).toBe(10)
    trackedInvoke.mockClear()

    act(() => result.current.schedule("next"))
    // 下限 10ms 已经小于 rAF 的帧粒度，没法在窗口内断言「还没跑」。
    // 推进 40ms（含一帧余量）断言跑完，足以排除 120ms 默认值。
    await settle(40)
    expect(trackedInvoke).toHaveBeenCalledExactlyOnceWith("preview_compile", {
      markdown: "next",
      config: testRule,
      preambleEpoch: 0,
    })

    restore()
  })

  it("卸载后待处理的一轮被丢弃", async () => {
    const { result, unmount } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("init"))
    await settle()
    trackedInvoke.mockClear()

    act(() => result.current.schedule("dropped"))
    unmount()
    await settle()

    expect(trackedInvoke).not.toHaveBeenCalled()
  })
})
