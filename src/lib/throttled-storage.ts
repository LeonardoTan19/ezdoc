import type { StateStorage } from "zustand/middleware"

/**
 * 写盘节流：把高频 setItem 合并成「最多每 intervalMs 一次」，并把实际写入
 * 排到空闲时段执行。
 *
 * 为什么需要：zustand persist 在每次 set 之后同步 JSON.stringify + setItem。
 * 文档 store 每按一个键就 set，于是「全文序列化 + localStorage 写入」落在按键
 * 的关键路径上 —— localStorage 是同步 API，直接阻塞主线程。
 *
 * 为什么是节流而不是防抖：防抖在持续输入时一次都不写盘，未落盘窗口没有上限。
 * 节流保证最多 intervalMs 就落一次盘，崩溃时的损失是有界的。
 *
 * 为什么写入还要再排进 idle：窗口到点的那一刻可能正好压在某次按键上，把
 * setItem 推到空闲时段（带 timeout 兜底）就不占那一帧。
 *
 * 计时器与空闲调度可注入，便于确定性测试。
 */
export interface ThrottledStorageOptions {
  /** 最小写盘间隔毫秒数。窗口内的多次写入合并为一次。 */
  intervalMs?: number
  setTimer?: (fn: () => void, ms: number) => number
  clearTimer?: (handle: number) => void
  /** 把写盘排到空闲时段。 */
  scheduleWrite?: (fn: () => void) => number
  cancelWrite?: (handle: number) => void
  now?: () => number
}

export interface ThrottledStorage extends StateStorage {
  /** 立即同步写出待处理项。页面隐藏、卸载时用。 */
  flush: () => void
  /** 丢弃待处理项并清理计时器。不写盘。 */
  dispose: () => void
}

const DEFAULT_INTERVAL_MS = 800
/** idle 迟迟不来时的兜底延迟（持续输入会一直抢占主线程）。 */
const IDLE_TIMEOUT_MS = 200

function defaultScheduleWrite(fn: () => void): number {
  if (typeof requestIdleCallback === "function") {
    return requestIdleCallback(fn, { timeout: IDLE_TIMEOUT_MS })
  }
  return setTimeout(fn, 0) as unknown as number
}

function defaultCancelWrite(handle: number): void {
  if (typeof cancelIdleCallback === "function") {
    cancelIdleCallback(handle)
    return
  }
  clearTimeout(handle)
}

export function createThrottledStorage(
  backing: StateStorage,
  options: ThrottledStorageOptions = {}
): ThrottledStorage {
  const {
    intervalMs = DEFAULT_INTERVAL_MS,
    setTimer = (fn, ms) => setTimeout(fn, ms) as unknown as number,
    clearTimer = (handle) => clearTimeout(handle),
    scheduleWrite = defaultScheduleWrite,
    cancelWrite = defaultCancelWrite,
    now = () => Date.now(),
  } = options

  /** 待写入的最新值，按 key 覆盖 —— 同一 key 的旧值没有写出的意义。 */
  const pending = new Map<string, string>()
  let timer: number | null = null
  let writeHandle: number | null = null
  /** null 表示还没写过。不用 0：那等于宣称「时刻 0 写过一次」，把行为绑在时钟纪元上。 */
  let lastWriteAt: number | null = null

  const clearHandles = () => {
    if (timer !== null) {
      clearTimer(timer)
      timer = null
    }
    if (writeHandle !== null) {
      cancelWrite(writeHandle)
      writeHandle = null
    }
  }

  /** 同步写出并清空待处理项。 */
  const writeNow = () => {
    clearHandles()
    if (pending.size === 0) return
    const entries = [...pending]
    pending.clear()
    lastWriteAt = now()
    for (const [key, value] of entries) {
      void backing.setItem(key, value)
    }
  }

  const arm = () => {
    if (timer !== null || writeHandle !== null) return
    // 首次写入不等窗口：直接排进空闲时段。
    const wait =
      lastWriteAt === null ? 0 : Math.max(0, intervalMs - (now() - lastWriteAt))
    if (wait === 0) {
      writeHandle = scheduleWrite(() => {
        writeHandle = null
        writeNow()
      })
      return
    }
    timer = setTimer(() => {
      timer = null
      writeHandle = scheduleWrite(() => {
        writeHandle = null
        writeNow()
      })
    }, wait)
  }

  return {
    getItem(key) {
      // 待写入的值才是最新状态，回落到 backing 会读到上一轮的旧值。
      const buffered = pending.get(key)
      if (buffered !== undefined) return buffered
      return backing.getItem(key)
    },

    setItem(key, value) {
      pending.set(key, value)
      arm()
    },

    removeItem(key) {
      // 删除是低频操作，直接同步走，免得和待写入项打架。
      pending.delete(key)
      if (pending.size === 0) clearHandles()
      return backing.removeItem(key)
    },

    flush: writeNow,

    dispose() {
      clearHandles()
      pending.clear()
    },
  }
}

/**
 * 页面隐藏或卸载时把待写入项落盘。
 *
 * visibilitychange 是移动端与「直接关窗」唯一可靠的时机（pagehide/beforeunload
 * 在部分平台不触发）；两个都挂上，flush 本身是幂等的。
 */
export function attachFlushOnPageHide(storage: ThrottledStorage): () => void {
  if (typeof window === "undefined" || typeof document === "undefined") {
    return () => {}
  }
  const onHide = () => {
    if (document.visibilityState === "hidden") storage.flush()
  }
  const onPageHide = () => storage.flush()
  document.addEventListener("visibilitychange", onHide)
  window.addEventListener("pagehide", onPageHide)
  return () => {
    document.removeEventListener("visibilitychange", onHide)
    window.removeEventListener("pagehide", onPageHide)
  }
}
