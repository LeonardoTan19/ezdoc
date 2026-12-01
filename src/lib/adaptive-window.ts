/**
 * Adaptive debounce window driven by measured compile time.
 *
 * The window widens on slow machines or large documents so repeated keystrokes
 * don't restart work that never finishes, and narrows to the floor on fast ones.
 * An EMA (rather than the last duration) stops one outlier from pinning the
 * window at the ceiling.
 */
export interface AdaptiveWindowOptions {
  /** Lower bound; a faster window would amount to no debounce. */
  minMs?: number
  /** Upper bound; a slower window would delay results after typing stops. */
  maxMs?: number
  /** Window = EMA * factor, leaving headroom for the previous run to finish. */
  factor?: number
  /** EMA weight of a new sample; smaller is smoother but slower. */
  alpha?: number
  /** Window used before any sample has been recorded. */
  initialMs?: number
}

export interface AdaptiveWindow {
  /** Window in milliseconds to use now. */
  current: () => number
  /** Record one measured run duration in milliseconds. */
  record: (durationMs: number) => void
  /** Current EMA, or null before any sample; for diagnostics. */
  averageMs: () => number | null
  /** Discard learned samples and return to the initial window. */
  reset: () => void
}

const DEFAULTS = {
  minMs: 10,
  maxMs: 300,
  factor: 1.5,
  alpha: 0.3,
  initialMs: 120,
}

export function createAdaptiveWindow(
  options: AdaptiveWindowOptions = {}
): AdaptiveWindow {
  const {
    minMs = DEFAULTS.minMs,
    maxMs = DEFAULTS.maxMs,
    factor = DEFAULTS.factor,
    alpha = DEFAULTS.alpha,
    initialMs = DEFAULTS.initialMs,
  } = options

  /**
   * Cap on the stored EMA. Durations above it no longer affect the window (the
   * output is already clamped by maxMs) but would stretch recovery, so capping
   * keeps the memory of "once slow" bounded.
   */
  const emaCeiling = maxMs / factor

  let ema: number | null = null

  return {
    current() {
      if (ema === null) return initialMs
      const target = ema * factor
      return Math.min(Math.max(target, minMs), maxMs)
    },

    record(durationMs: number) {
      // Reject non-finite values: one NaN would poison the EMA permanently.
      if (!Number.isFinite(durationMs) || durationMs < 0) return
      const sample = Math.min(durationMs, emaCeiling)
      // Adopt the first sample outright; mixing it with a guess would skew the
      // early rounds even though a real measurement already exists.
      ema = ema === null ? sample : ema * (1 - alpha) + sample * alpha
    },

    averageMs() {
      return ema
    },

    reset() {
      ema = null
    },
  }
}
