import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { act, renderHook } from "@testing-library/react"
import type { PageManifest } from "@/lib/types"
import type { RuleConfig } from "@/engine"

const { preview } = vi.hoisted(() => ({ preview: vi.fn() }))
vi.mock("@/host", () => ({ engine: { preview } }))

// jsdom doesn't expose localStorage on globalThis. The persist middleware evaluates
// its storage getter at module load, so install the shim before importing any store
// (hence the dynamic imports below).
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

/** Advance past the window, one frame and the microtasks. */
async function settle(ms = 200) {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms)
  })
}

describe("usePreviewPipeline", () => {
  beforeEach(() => {
    vi.useFakeTimers()
    preview.mockReset()
    // Default implementation: revision increments each call, like the engine's.
    let nextRevision = 1
    preview.mockImplementation(async () => makeManifest(nextRevision++))
    useDocStore.setState({ manifest: null })
    useRuleStore.setState({ currentRule: testRule })
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it("skips debounce on the first round and compiles once", async () => {
    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("hello"))
    // Not advanced yet: heavy work must not run synchronously.
    expect(preview).not.toHaveBeenCalled()

    await settle()
    expect(preview).toHaveBeenCalledExactlyOnceWith("hello", testRule)
  })

  it("writes the manifest into the store", async () => {
    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("doc"))
    await settle()

    expect(useDocStore.getState().manifest?.revision).toBe(1)
    expect(result.current.manifest?.pageHashes).toEqual(["h1"])
  })

  it("is pure trailing after the first round: a frame alone does not run it", async () => {
    const { result } = renderHook(() => usePreviewPipeline())

    // Consume the first-round exemption
    act(() => result.current.schedule("init"))
    await settle()
    preview.mockClear()

    act(() => result.current.schedule("typing"))
    // Advance one frame only; a leading implementation would fire, pure trailing waits.
    await settle(20)
    expect(preview).not.toHaveBeenCalled()

    await settle(200)
    expect(preview).toHaveBeenCalledExactlyOnceWith("typing", testRule)
  })

  it("coalesces several inputs in a window into one round with the last payload", async () => {
    const { result } = renderHook(() => usePreviewPipeline())

    // Consume the first-round exemption
    act(() => result.current.schedule("init"))
    await settle()
    preview.mockClear()

    act(() => {
      result.current.schedule("a")
      result.current.schedule("ab")
      result.current.schedule("abc")
    })
    expect(preview).not.toHaveBeenCalled()

    await settle()
    expect(preview).toHaveBeenCalledExactlyOnceWith("abc", testRule)
  })

  it("sends one preview_compile for N rapid inputs", async () => {
    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("init"))
    await settle()
    preview.mockClear()

    act(() => {
      for (let i = 0; i < 50; i += 1) result.current.schedule(`v${i}`)
    })
    await settle()

    expect(preview).toHaveBeenCalledTimes(1)
    expect(preview).toHaveBeenCalledWith("v49", testRule)
  })

  it("skips compiling when no rule is loaded", async () => {
    useRuleStore.setState({ currentRule: null })
    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("doc"))
    await settle()

    expect(preview).not.toHaveBeenCalled()
  })

  it("writes nothing on IPC failure and recovers on the next round", async () => {
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => {})
    preview.mockRejectedValueOnce(new Error("boom"))

    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("bad"))
    await settle()

    expect(useDocStore.getState().manifest).toBeNull()
    expect(consoleError).toHaveBeenCalled()

    // The next round still completes normally
    act(() => result.current.schedule("good"))
    await settle()
    expect(useDocStore.getState().manifest?.revision).toBe(1)

    consoleError.mockRestore()
  })

  it("drops stale revisions out of order", () => {
    useDocStore.getState().updateManifest(makeManifest(2))
    expect(useDocStore.getState().manifest?.revision).toBe(2)

    // A stale response (non-increasing revision) must not overwrite a newer result
    useDocStore.getState().updateManifest(makeManifest(1))
    expect(useDocStore.getState().manifest?.revision).toBe(2)

    useDocStore.getState().updateManifest(makeManifest(3))
    expect(useDocStore.getState().manifest?.revision).toBe(3)
  })

  /**
   * Inject a round's measured duration by controlling performance.now directly.
   */
  function withRoundDuration(ms: number) {
    let nowValue = 0
    const spy = vi.spyOn(performance, "now").mockImplementation(() => nowValue)
    let nextRevision = 1
    preview.mockImplementation(async () => {
      nowValue += ms
      return makeManifest(nextRevision++)
    })
    return () => spy.mockRestore()
  }

  it("widens the window for slower rounds (sampled after the await)", async () => {
    const restore = withRoundDuration(200)
    const { result } = renderHook(() => usePreviewPipeline())

    // First round yields a 200ms sample: EMA 200, 200*1.5 clamps to the 300ms cap
    act(() => result.current.schedule("init"))
    await settle()
    expect(result.current.getWindowMs()).toBe(300)
    preview.mockClear()

    act(() => result.current.schedule("next"))
    // A fixed 120ms window would fire here; at 300ms it must not.
    await settle(150)
    expect(preview).not.toHaveBeenCalled()

    await settle(200)
    expect(preview).toHaveBeenCalledExactlyOnceWith("next", testRule)

    restore()
  })

  it("tightens the window for faster rounds", async () => {
    const restore = withRoundDuration(0)
    const { result } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("init"))
    await settle()
    expect(result.current.getWindowMs()).toBe(10)
    preview.mockClear()

    act(() => result.current.schedule("next"))
    // The 10ms floor is below the rAF frame granularity, so assert completion instead:
    // advance 40ms, enough to rule out the 120ms default.
    await settle(40)
    expect(preview).toHaveBeenCalledExactlyOnceWith("next", testRule)

    restore()
  })

  it("drops a pending round after unmount", async () => {
    const { result, unmount } = renderHook(() => usePreviewPipeline())

    act(() => result.current.schedule("init"))
    await settle()
    preview.mockClear()

    act(() => result.current.schedule("dropped"))
    unmount()
    await settle()

    expect(preview).not.toHaveBeenCalled()
  })
})
