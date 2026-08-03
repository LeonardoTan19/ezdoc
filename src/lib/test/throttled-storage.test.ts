import { describe, expect, it } from "vitest"
import type { StateStorage } from "zustand/middleware"
import { createThrottledStorage } from "../throttled-storage"

/** 手工推进的时钟 + 空闲队列，避免依赖真实计时器与 requestIdleCallback。 */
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

/** 记录每一次落到后端的写入，便于断言写盘次数。 */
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
  it("窗口内的多次写入合并为一次，只落最后的值", () => {
    const { clock, storage, writes } = setup()

    storage.setItem("k", "v1")
    storage.setItem("k", "v2")
    storage.setItem("k", "v3")
    expect(writes).toEqual([])

    // 首轮 lastWriteAt=0，elapsed 已达 interval，直接排进 idle
    clock.flushIdle()
    expect(writes).toEqual([["k", "v3"]])
  })

  it("写入不在调用栈上同步发生", () => {
    const { storage, writes } = setup()
    storage.setItem("k", "v")
    // 没有推进任何队列，后端应当还没被碰过
    expect(writes).toEqual([])
  })

  it("距上次写盘不足 interval 时先等窗口，够了才写", () => {
    const { clock, storage, writes } = setup()

    storage.setItem("k", "first")
    clock.flushIdle()
    expect(writes).toHaveLength(1)

    // 紧接着再写：必须等满 interval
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

  it("getItem 读到待写入的值而非后端旧值", () => {
    const { clock, storage } = setup()

    storage.setItem("k", "old")
    clock.flushIdle()
    storage.setItem("k", "new")

    // 后端此刻仍是 old，但对外必须表现为 new
    expect(storage.getItem("k")).toBe("new")
  })

  it("getItem 无待写入项时回落到后端", () => {
    const { clock, storage } = setup()
    storage.setItem("k", "v")
    clock.flushIdle()
    expect(storage.getItem("k")).toBe("v")
    expect(storage.getItem("missing")).toBeNull()
  })

  it("flush 同步写出待处理项", () => {
    const { storage, writes } = setup()

    storage.setItem("k", "v")
    storage.flush()
    expect(writes).toEqual([["k", "v"]])
  })

  it("flush 后无残留，重复 flush 不重复写", () => {
    const { storage, writes } = setup()

    storage.setItem("k", "v")
    storage.flush()
    storage.flush()
    expect(writes).toHaveLength(1)
  })

  it("多个 key 各自保留最新值", () => {
    const { clock, storage, writes } = setup()

    storage.setItem("a", "a1")
    storage.setItem("b", "b1")
    storage.setItem("a", "a2")
    clock.flushIdle()

    expect(writes).toHaveLength(2)
    expect(Object.fromEntries(writes)).toEqual({ a: "a2", b: "b1" })
  })

  it("removeItem 同步生效并丢弃该 key 的待写入项", () => {
    const { clock, storage, writes, removals } = setup()

    storage.setItem("k", "v")
    storage.removeItem("k")
    clock.flushIdle()

    expect(removals).toEqual(["k"])
    expect(writes).toEqual([])
    expect(storage.getItem("k")).toBeNull()
  })

  it("dispose 丢弃待写入项且不落盘", () => {
    const { clock, storage, writes } = setup()

    storage.setItem("k", "v")
    storage.dispose()
    clock.advance(800)
    clock.flushIdle()

    expect(writes).toEqual([])
    expect(clock.pendingIdle).toBe(0)
  })

  it("连续 N 次写入只产生一次落盘", () => {
    const { clock, storage, writes } = setup()

    // 模拟连打：100 次按键落在同一个窗口内
    for (let i = 0; i < 100; i += 1) storage.setItem("doc", `v${i}`)
    clock.flushIdle()

    expect(writes).toEqual([["doc", "v99"]])
  })
})
