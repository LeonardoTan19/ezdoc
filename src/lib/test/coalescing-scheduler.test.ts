import { describe, expect, it } from "vitest"
import { createCoalescingScheduler } from "../coalescing-scheduler"

/**
 * 确定性时钟：手工推进计时器与帧，避免依赖 jsdom 的真实 rAF。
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

/** 装配调度器与其确定性时钟，返回执行记录便于断言。 */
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
  it("immediateFirst 决定首轮是否跳过防抖", () => {
    // 默认 true：首轮只等一帧
    const immediate = setup()
    immediate.scheduler.schedule("a")
    expect(immediate.runs).toEqual([])
    immediate.clock.flushFrames()
    expect(immediate.runs).toEqual(["a"])

    // false：首轮也要先走完防抖窗口
    const debounced = setup(false)
    debounced.scheduler.schedule("a")
    debounced.clock.flushFrames()
    expect(debounced.runs).toEqual([])
    debounced.clock.advance(120)
    debounced.clock.flushFrames()
    expect(debounced.runs).toEqual(["a"])
  })

  it("缓冲窗口内的多次输入合并为一次执行，且取最后一次载荷", () => {
    const { clock, runs, scheduler } = setup()

    // 消耗掉首轮豁免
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

  it("窗口过后再次输入触发第二次执行", () => {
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

  it("帧回调醒来时若已被新一轮取代则丢弃", () => {
    const { clock, runs, scheduler } = setup()

    // 首轮排入一帧但不 flush，随即再次调度：旧帧被取消，新一轮接管
    scheduler.schedule("stale")
    scheduler.schedule("fresh")
    clock.advance(120)
    clock.flushFrames()

    expect(runs).toEqual(["fresh"])
  })

  it("delayMs 传函数时每轮重新求值", () => {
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

    // 窗口放宽后，原先够用的 100ms 不再触发
    delay = 250
    scheduler.schedule("b")
    clock.advance(100)
    clock.flushFrames()
    expect(runs).toEqual(["a"])

    clock.advance(150)
    clock.flushFrames()
    expect(runs).toEqual(["a", "b"])
  })

  it("cancel 丢弃待处理的一轮", () => {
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
