import { describe, expect, it } from "vitest"
import { createCoalescingScheduler } from "../coalescing-scheduler"

/**
 * Deterministic clock: advance timers and frames by hand instead of relying on
 * jsdom's real rAF.
 */
function createTestClock() {
  const timers = new Map<number, { fn: () => void; at: number }>()
  const frames = new Map<number, () => void>()
  let nextHandle = 1
  let now = 0

  return {
    hooks: {
      setTimer: (fn: () => void, ms: number) => {
        const handle = nextHandle++
        timers.set(handle, { fn, at: now + ms })
        return handle
      },
      clearTimer: (handle: number) => {
        timers.delete(handle)
      },
      requestFrame: (fn: () => void) => {
        const handle = nextHandle++
        frames.set(handle, fn)
        return handle
      },
      cancelFrame: (handle: number) => {
        frames.delete(handle)
      },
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
    flushFrames() {
      for (const [handle, fn] of [...frames]) {
        frames.delete(handle)
        fn()
      }
    },
    get pendingFrames() {
      return frames.size
    },
  }
}

/** Wire a scheduler to the deterministic clock and return the run log for assertions. */
function setup(immediateFirst?: boolean) {
  const clock = createTestClock()
  const runs: string[] = []
  const scheduler = createCoalescingScheduler<string>((p) => runs.push(p), {
    delayMs: 120,
    ...(immediateFirst === undefined ? {} : { immediateFirst }),
    ...clock.hooks,
  })
  return { clock, runs, scheduler }
}

describe("createCoalescingScheduler", () => {
  it("immediateFirst controls whether the first round skips the debounce", () => {
    // Default true: the first round waits only one frame
    const immediate = setup()
    immediate.scheduler.schedule("a")
    expect(immediate.runs).toEqual([])
    immediate.clock.flushFrames()
    expect(immediate.runs).toEqual(["a"])

    // false: the first round also waits out the debounce window
    const debounced = setup(false)
    debounced.scheduler.schedule("a")
    debounced.clock.flushFrames()
    expect(debounced.runs).toEqual([])
    debounced.clock.advance(120)
    debounced.clock.flushFrames()
    expect(debounced.runs).toEqual(["a"])
  })

  it("coalesces several inputs in the window into one run with the last payload", () => {
    const { clock, runs, scheduler } = setup()

    // Use up the first-round exemption
    scheduler.schedule("init")
    clock.flushFrames()
    runs.length = 0

    scheduler.schedule("a")
    clock.advance(40)
    scheduler.schedule("ab")
    clock.advance(40)
    scheduler.schedule("abc")
    expect(runs).toEqual([])

    clock.advance(120)
    clock.flushFrames()
    expect(runs).toEqual(["abc"])
  })

  it("a new input after the window triggers a second run", () => {
    const { clock, runs, scheduler } = setup()

    scheduler.schedule("init")
    clock.flushFrames()
    scheduler.schedule("a")
    clock.advance(120)
    clock.flushFrames()
    scheduler.schedule("b")
    clock.advance(120)
    clock.flushFrames()

    expect(runs).toEqual(["init", "a", "b"])
  })

  it("drops a frame callback superseded by a newer round", () => {
    const { clock, runs, scheduler } = setup()

    // Queue a frame without flushing, then reschedule: the old frame is cancelled
    // and the new round takes over
    scheduler.schedule("stale")
    scheduler.schedule("fresh")
    clock.advance(120)
    clock.flushFrames()

    expect(runs).toEqual(["fresh"])
  })

  it("re-evaluates delayMs on every schedule when it is a function", () => {
    const clock = createTestClock()
    const runs: string[] = []
    let delay = 100
    const scheduler = createCoalescingScheduler<string>((p) => runs.push(p), {
      delayMs: () => delay,
      immediateFirst: false,
      ...clock.hooks,
    })

    scheduler.schedule("a")
    clock.advance(100)
    clock.flushFrames()
    expect(runs).toEqual(["a"])

    // After the window widens, the previously sufficient 100ms no longer fires
    delay = 250
    scheduler.schedule("b")
    clock.advance(100)
    clock.flushFrames()
    expect(runs).toEqual(["a"])

    clock.advance(150)
    clock.flushFrames()
    expect(runs).toEqual(["a", "b"])
  })

  it("cancel drops the pending round", () => {
    const { clock, runs, scheduler } = setup()

    scheduler.schedule("init")
    clock.flushFrames()
    runs.length = 0

    scheduler.schedule("dropped")
    scheduler.cancel()
    clock.advance(120)
    clock.flushFrames()

    expect(runs).toEqual([])
    expect(clock.pendingFrames).toBe(0)
  })
})
