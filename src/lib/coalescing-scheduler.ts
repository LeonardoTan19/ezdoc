/**
 * 纯 trailing 防抖 + 载荷合并 + 作废旧轮的调度器。
 *
 * 与普通防抖的差别：
 *   - 新载荷**替换**待处理载荷而非排队，缓冲窗口内的 N 次输入只触发一次执行；
 *   - 每轮带 generation，延迟回调醒来时若已被新一轮取代则直接丢弃，
 *     避免过期结果覆盖新结果；
 *   - 执行体在 animation frame 内运行，让触发方（如按键）先提交先绘制。
 *
 * 计时器与帧调度可注入，便于在 jsdom 下确定性测试。
 */
export interface CoalescingSchedulerOptions {
  /**
   * 防抖窗口毫秒数。传函数则在每次调度时求值 —— 自适应窗口需要这样，
   * 否则窗口会被创建调度器那一刻的值锁死。
   */
  delayMs: number | (() => number)
  /** 首次调度是否跳过防抖（避免首屏空白）。默认 true。 */
  immediateFirst?: boolean
  setTimer?: (fn: () => void, ms: number) => number
  clearTimer?: (handle: number) => void
  requestFrame?: (fn: () => void) => number
  cancelFrame?: (handle: number) => void
}

export interface CoalescingScheduler<T> {
  schedule: (payload: T) => void
  /** 取消待处理的一轮（不影响已开始执行的）。 */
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
