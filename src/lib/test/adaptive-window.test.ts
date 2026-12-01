import { describe, expect, it } from "vitest"
import { createAdaptiveWindow } from "../adaptive-window"

/** Defaults: min 10 / max 300 / factor 1.5 / alpha 0.3 / initial 120. */
describe("createAdaptiveWindow", () => {
  it("uses the initial window with no samples", () => {
    const w = createAdaptiveWindow()
    expect(w.current()).toBe(120)
    expect(w.averageMs()).toBeNull()

    expect(createAdaptiveWindow({ initialMs: 200 }).current()).toBe(200)
  })

  it("adopts the first sample instead of mixing it with the initial guess", () => {
    const w = createAdaptiveWindow()
    w.record(100)
    // Mixing would give 120*0.7 + 100*0.3 = 114
    expect(w.averageMs()).toBe(100)
    expect(w.current()).toBe(150)
  })

  it("clamps EMA * factor between the bounds", () => {
    const fast = createAdaptiveWindow()
    fast.record(2)
    expect(fast.current()).toBe(10) // 2*1.5=3 → hits the floor

    const mid = createAdaptiveWindow()
    mid.record(80)
    expect(mid.current()).toBe(120) // 80*1.5

    const slow = createAdaptiveWindow()
    slow.record(500)
    expect(slow.current()).toBe(300) // hits the ceiling
  })

  it("weights later samples by alpha so one outlier does not dominate", () => {
    const w = createAdaptiveWindow()
    w.record(40)
    expect(w.averageMs()).toBe(40)

    // A 200ms outlier: using the last value would pin the window at 300; the EMA
    // moves only 30%
    w.record(200)
    expect(w.averageMs()).toBeCloseTo(88, 6) // 40*0.7 + 200*0.3
    expect(w.current()).toBeCloseTo(132, 6)
  })

  it("smaller alpha is smoother", () => {
    const twitchy = createAdaptiveWindow({ alpha: 0.9 })
    const steady = createAdaptiveWindow({ alpha: 0.1 })
    twitchy.record(40)
    steady.record(40)
    twitchy.record(200)
    steady.record(200)

    expect(twitchy.averageMs()).toBeCloseTo(184, 6)
    expect(steady.averageMs()).toBeCloseTo(56, 6)
  })

  it("converges to a steady duration", () => {
    const w = createAdaptiveWindow()
    for (let i = 0; i < 40; i += 1) w.record(100)
    expect(w.averageMs()).toBeCloseTo(100, 3)
    expect(w.current()).toBeCloseTo(150, 3)
  })

  it("a very slow round does not stretch recovery: the EMA is capped at maxMs / factor", () => {
    const w = createAdaptiveWindow()
    w.record(10_000)
    // Without the cap the EMA would be 10000 and take ~20 rounds to drop back
    expect(w.averageMs()).toBe(200)
    expect(w.current()).toBe(300)

    // After emptying the document it should return to the floor within ~20 rounds
    for (let i = 0; i < 20; i += 1) w.record(1)
    expect(w.current()).toBe(10)
  })

  it("ignores non-finite and negative values to keep the EMA clean", () => {
    const w = createAdaptiveWindow()
    w.record(100)
    w.record(Number.NaN)
    w.record(Number.POSITIVE_INFINITY)
    w.record(-5)

    expect(w.averageMs()).toBe(100)
    expect(w.current()).toBe(150)
  })

  it("accepts a zero duration", () => {
    const w = createAdaptiveWindow()
    w.record(0)
    expect(w.averageMs()).toBe(0)
    expect(w.current()).toBe(10)
  })

  it("reset returns to the initial window", () => {
    const w = createAdaptiveWindow()
    w.record(200)
    expect(w.current()).toBe(300)

    w.reset()
    expect(w.averageMs()).toBeNull()
    expect(w.current()).toBe(120)
  })

  it("honors custom bounds", () => {
    const w = createAdaptiveWindow({ minMs: 16, maxMs: 1000, factor: 2 })
    w.record(4)
    expect(w.current()).toBe(16)

    w.reset()
    w.record(600)
    expect(w.current()).toBe(1000)
  })
})
