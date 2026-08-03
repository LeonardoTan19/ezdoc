import { describe, expect, it } from "vitest"
import { createAdaptiveWindow } from "../adaptive-window"

/** 默认参数：min 10 / max 300 / factor 1.5 / alpha 0.3 / initial 120。 */
describe("createAdaptiveWindow", () => {
  it("没有样本时用初始窗口", () => {
    const w = createAdaptiveWindow()
    expect(w.current()).toBe(120)
    expect(w.averageMs()).toBeNull()

    expect(createAdaptiveWindow({ initialMs: 200 }).current()).toBe(200)
  })

  it("首个样本直接采用，不与初值混合", () => {
    const w = createAdaptiveWindow()
    w.record(100)
    // 混合过的话会是 120*0.7 + 100*0.3 = 114
    expect(w.averageMs()).toBe(100)
    expect(w.current()).toBe(150)
  })

  it("窗口 = EMA * factor，夹在上下限之间", () => {
    const fast = createAdaptiveWindow()
    fast.record(2)
    expect(fast.current()).toBe(10) // 2*1.5=3 → 撞下限

    const mid = createAdaptiveWindow()
    mid.record(80)
    expect(mid.current()).toBe(120) // 80*1.5

    const slow = createAdaptiveWindow()
    slow.record(500)
    expect(slow.current()).toBe(300) // 撞上限
  })

  it("后续样本按 alpha 加权，单次异常值不独占决策", () => {
    const w = createAdaptiveWindow()
    w.record(40)
    expect(w.averageMs()).toBe(40)

    // 一次 200ms 的异常轮：取上一轮值会直接把窗口顶到 300，EMA 只走三成
    w.record(200)
    expect(w.averageMs()).toBeCloseTo(88, 6) // 40*0.7 + 200*0.3
    expect(w.current()).toBeCloseTo(132, 6)
  })

  it("alpha 越小越平滑", () => {
    const twitchy = createAdaptiveWindow({ alpha: 0.9 })
    const steady = createAdaptiveWindow({ alpha: 0.1 })
    twitchy.record(40)
    steady.record(40)
    twitchy.record(200)
    steady.record(200)

    expect(twitchy.averageMs()).toBeCloseTo(184, 6)
    expect(steady.averageMs()).toBeCloseTo(56, 6)
  })

  it("EMA 收敛到稳定耗时", () => {
    const w = createAdaptiveWindow()
    for (let i = 0; i < 40; i += 1) w.record(100)
    expect(w.averageMs()).toBeCloseTo(100, 3)
    expect(w.current()).toBeCloseTo(150, 3)
  })

  it("极慢的一轮不会拖长恢复：EMA 截在 maxMs / factor", () => {
    const w = createAdaptiveWindow()
    w.record(10_000)
    // 没有截断的话 EMA 会是 10000，之后要二十来轮才降回来
    expect(w.averageMs()).toBe(200)
    expect(w.current()).toBe(300)

    // 文档删空后十几轮就该回到下限
    for (let i = 0; i < 20; i += 1) w.record(1)
    expect(w.current()).toBe(10)
  })

  it("忽略非有限值与负值，避免永久污染 EMA", () => {
    const w = createAdaptiveWindow()
    w.record(100)
    w.record(Number.NaN)
    w.record(Number.POSITIVE_INFINITY)
    w.record(-5)

    expect(w.averageMs()).toBe(100)
    expect(w.current()).toBe(150)
  })

  it("接受 0 耗时", () => {
    const w = createAdaptiveWindow()
    w.record(0)
    expect(w.averageMs()).toBe(0)
    expect(w.current()).toBe(10)
  })

  it("reset 回到初始窗口", () => {
    const w = createAdaptiveWindow()
    w.record(200)
    expect(w.current()).toBe(300)

    w.reset()
    expect(w.averageMs()).toBeNull()
    expect(w.current()).toBe(120)
  })

  it("自定义上下限生效", () => {
    const w = createAdaptiveWindow({ minMs: 16, maxMs: 1000, factor: 2 })
    w.record(4)
    expect(w.current()).toBe(16)

    w.reset()
    w.record(600)
    expect(w.current()).toBe(1000)
  })
})
