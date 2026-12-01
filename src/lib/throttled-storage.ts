import type { StateStorage } from "zustand/middleware"

/**
 * Write throttling for persistence: many `setItem` calls collapse into at most
 * one write per `intervalMs`, and the write itself is deferred to idle time.
 *
 * zustand persist serializes and writes synchronously after every set, and the
 * document store sets on every keystroke, so each key would block the main
 * thread on localStorage. Throttling (not debouncing) bounds the unwritten
 * window: continuous typing still persists each interval, so a crash loses only
 * bounded work.
 *
 * Timers and idle scheduling are injectable for deterministic tests.
 */
export interface ThrottledStorageOptions {
  /** Minimum interval between writes in milliseconds; writes within it are merged. */
  intervalMs?: number
  setTimer?: (fn: () => void, ms: number) => number
  clearTimer?: (handle: number) => void
  /** Defer a write to idle time. */
  scheduleWrite?: (fn: () => void) => number
  cancelWrite?: (handle: number) => void
  now?: () => number
}

export interface ThrottledStorage extends StateStorage {
  /** Write pending items synchronously, for page hide and unmount. */
  flush: () => void
  /** Drop pending items and clear timers without writing. */
  dispose: () => void
}

const DEFAULT_INTERVAL_MS = 800
/** Fallback delay when idle never arrives because typing keeps the thread busy. */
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

  /** Latest pending value per key; an older value for the same key is never worth writing. */
  const pending = new Map<string, string>()
  let timer: number | null = null
  let writeHandle: number | null = null
  /** null means no write yet; 0 would tie behavior to the clock's epoch. */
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

  /** Write synchronously and clear pending items. */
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
    // The first write skips the window and goes straight to idle.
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
      // The pending value is the latest state; falling back to backing reads a stale one.
      const buffered = pending.get(key)
      if (buffered !== undefined) return buffered
      return backing.getItem(key)
    },

    setItem(key, value) {
      pending.set(key, value)
      arm()
    },

    removeItem(key) {
      // Removal is rare, so do it synchronously instead of racing pending writes.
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
 * Flush pending writes when the page is hidden or unloaded.
 *
 * visibilitychange is the only reliable hook on mobile and on a direct window
 * close (pagehide/beforeunload do not fire everywhere); both are attached and
 * flush is idempotent.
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
