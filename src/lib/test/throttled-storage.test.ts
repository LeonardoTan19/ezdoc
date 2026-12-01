import { describe, expect, it } from "vitest"
import type { StateStorage } from "zustand/middleware"
import { createThrottledStorage } from "../throttled-storage"

/** Hand-advanced clock and idle queue, avoiding real timers and requestIdleCallback. */
function createTestClock() {
  const timers = new Map<number, { fn: () => void; at: number }>()
  const idles = new Map<number, () => void>()
  let nextHandle = 1
  let now = 0

  return {
    hooks: {
      setTimer: (fn: () => void, ms: number) => {
        const handle = nextHandle++
        timers.set(handle, { fn, at: now + ms })
        return handle
      },
      clearTimer: (handle: number) => void timers.delete(handle),
      scheduleWrite: (fn: () => void) => {
        const handle = nextHandle++
        idles.set(handle, fn)
        return handle
      },
      cancelWrite: (handle: number) => void idles.delete(handle),
      now: () => now,
    },
    advance(ms: number) {
      now += ms
      for (const [handle, timer] of [...timers]) {
        if (timer.at <= now) {
          timers.delete(handle)
          timer.fn()
        }
      }
    },
    flushIdle() {
      for (const [handle, fn] of [...idles]) {
        idles.delete(handle)
        fn()
      }
    },
    get pendingIdle() {
      return idles.size
    },
  }
}

/** Record every write that reaches the backing store so write counts can be asserted. */
function createBackingSpy() {
  const store = new Map<string, string>()
  const writes: Array<[string, string]> = []
  const removals: string[] = []
  const backing: StateStorage = {
    getItem: (key) => store.get(key) ?? null,
    setItem: (key, value) => {
      writes.push([key, value])
      store.set(key, value)
    },
    removeItem: (key) => {
      removals.push(key)
      store.delete(key)
    },
  }
  return { backing, writes, removals, store }
}

function setup(intervalMs = 800) {
  const clock = createTestClock()
  const spy = createBackingSpy()
  const storage = createThrottledStorage(spy.backing, {
    intervalMs,
    ...clock.hooks,
  })
  return { clock, storage, ...spy }
}

describe("createThrottledStorage", () => {
  it("merges writes in the window into one, keeping only the last value", () => {
    const { clock, storage, writes } = setup()

    storage.setItem("k", "v1")
    storage.setItem("k", "v2")
    storage.setItem("k", "v3")
    expect(writes).toEqual([])

    // On the first round there is no prior write, so it goes straight to idle
    clock.flushIdle()
    expect(writes).toEqual([["k", "v3"]])
  })

  it("does not write synchronously on the call stack", () => {
    const { storage, writes } = setup()
    storage.setItem("k", "v")
    // No queue has advanced, so the backing store must be untouched
    expect(writes).toEqual([])
  })

  it("waits out the remaining interval after the last write before writing", () => {
    const { clock, storage, writes } = setup()

    storage.setItem("k", "first")
    clock.flushIdle()
    expect(writes).toHaveLength(1)

    // Writing again right away must wait out the interval
    clock.advance(100)
    storage.setItem("k", "second")
    clock.flushIdle()
    expect(writes).toHaveLength(1)

    clock.advance(700)
    clock.flushIdle()
    expect(writes).toEqual([
      ["k", "first"],
      ["k", "second"],
    ])
  })

  it("getItem reads the pending value instead of the stale backing one", () => {
    const { clock, storage } = setup()

    storage.setItem("k", "old")
    clock.flushIdle()
    storage.setItem("k", "new")

    // The backing store still holds old, but the storage must report new
    expect(storage.getItem("k")).toBe("new")
  })

  it("getItem falls back to the backing store when nothing is pending", () => {
    const { clock, storage } = setup()
    storage.setItem("k", "v")
    clock.flushIdle()
    expect(storage.getItem("k")).toBe("v")
    expect(storage.getItem("missing")).toBeNull()
  })

  it("flush writes pending items synchronously", () => {
    const { storage, writes } = setup()

    storage.setItem("k", "v")
    storage.flush()
    expect(writes).toEqual([["k", "v"]])
  })

  it("leaves nothing after flush, and a repeated flush writes nothing", () => {
    const { storage, writes } = setup()

    storage.setItem("k", "v")
    storage.flush()
    storage.flush()
    expect(writes).toHaveLength(1)
  })

  it("keeps the latest value per key", () => {
    const { clock, storage, writes } = setup()

    storage.setItem("a", "a1")
    storage.setItem("b", "b1")
    storage.setItem("a", "a2")
    clock.flushIdle()

    expect(writes).toHaveLength(2)
    expect(Object.fromEntries(writes)).toEqual({ a: "a2", b: "b1" })
  })

  it("removeItem applies synchronously and drops that key's pending write", () => {
    const { clock, storage, writes, removals } = setup()

    storage.setItem("k", "v")
    storage.removeItem("k")
    clock.flushIdle()

    expect(removals).toEqual(["k"])
    expect(writes).toEqual([])
    expect(storage.getItem("k")).toBeNull()
  })

  it("dispose drops pending items without writing", () => {
    const { clock, storage, writes } = setup()

    storage.setItem("k", "v")
    storage.dispose()
    clock.advance(800)
    clock.flushIdle()

    expect(writes).toEqual([])
    expect(clock.pendingIdle).toBe(0)
  })

  it("N consecutive writes produce a single disk write", () => {
    const { clock, storage, writes } = setup()

    // Simulate fast typing: 100 keystrokes in one window
    for (let i = 0; i < 100; i += 1) storage.setItem("doc", `v${i}`)
    clock.flushIdle()

    expect(writes).toEqual([["doc", "v99"]])
  })
})
