/**
 * Trailing-only debounce that coalesces payloads and invalidates stale rounds.
 *
 * Differences from a plain debounce:
 *   - a new payload **replaces** the pending one, so N inputs in the window run once;
 *   - each round carries a generation, and a delayed callback superseded by a
 *     newer round is dropped instead of overwriting newer results;
 *   - the body runs inside an animation frame, letting the trigger (a keypress,
 *     say) commit and paint first.
 *
 * Timers and frame scheduling are injectable for deterministic tests under jsdom.
 */
export interface CoalescingSchedulerOptions {
  /**
   * Debounce window in milliseconds; a function is evaluated per schedule —
   * adaptive windows need this, or the window would be frozen at creation time.
   */
  delayMs: number | (() => number)
  /** Skip the debounce on the first schedule to avoid a blank first paint. Defaults to true. */
  immediateFirst?: boolean
  setTimer?: (fn: () => void, ms: number) => number
  clearTimer?: (handle: number) => void
  requestFrame?: (fn: () => void) => number
  cancelFrame?: (handle: number) => void
}

export interface CoalescingScheduler<T> {
  schedule: (payload: T) => void
  /** Cancel the pending round (does not affect one already running). */
  cancel: () => void
}

export function createCoalescingScheduler<T>(
  run: (payload: T) => void,
  options: CoalescingSchedulerOptions
): CoalescingScheduler<T> {
  const {
    delayMs,
    immediateFirst = true,
    setTimer = (fn, ms) => setTimeout(fn, ms) as unknown as number,
    clearTimer = (handle) => clearTimeout(handle),
    requestFrame = (fn) => requestAnimationFrame(fn),
    cancelFrame = (handle) => cancelAnimationFrame(handle),
  } = options

  let pending: { payload: T } | null = null
  let timer: number | null = null
  let frame: number | null = null
  let generation = 0
  let hasRun = false

  const clearPendingHandles = () => {
    if (timer !== null) {
      clearTimer(timer)
      timer = null
    }
    if (frame !== null) {
      cancelFrame(frame)
      frame = null
    }
  }

  const runInFrame = (generationAtSchedule: number) => {
    frame = requestFrame(() => {
      frame = null
      if (generationAtSchedule !== generation) return
      const current = pending
      if (current === null) return
      pending = null
      hasRun = true
      run(current.payload)
    })
  }

  return {
    schedule(payload: T) {
      pending = { payload }
      const generationAtSchedule = ++generation
      clearPendingHandles()

      if (immediateFirst && !hasRun) {
        runInFrame(generationAtSchedule)
        return
      }

      const wait = typeof delayMs === "function" ? delayMs() : delayMs
      timer = setTimer(() => {
        timer = null
        runInFrame(generationAtSchedule)
      }, wait)
    },

    cancel() {
      clearPendingHandles()
      pending = null
      generation += 1
    },
  }
}
