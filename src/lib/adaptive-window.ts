/**
 * 由实测耗时驱动的自适应防抖窗口。
 *
 * 目标：窗口跟目标机器的真实性能挂钩。慢机器或大文档上窗口自动放宽，避免连打
 * 期间反复启动一轮跑不完的重活；快机器上收到下限，保持响应。
 *
 * 用 EMA 而不是直接取上一轮耗时，原因是单次异常值（样式注入后的第一轮、一次
 * GC 停顿、图片加载引发的重排）会把窗口顶到上限，而取上一轮值意味着一次异常
 * 就能独占后续整个窗口决策。EMA 让异常值只贡献 alpha 的权重。
 */
export interface AdaptiveWindowOptions {
  /** 窗口下限。再快也不低于此值，否则等于没有防抖。 */
  minMs?: number
  /** 窗口上限。再慢也不高于此值，否则停手后迟迟不出结果。 */
  maxMs?: number
  /** 窗口 = EMA * factor。留出余量，让下一轮开始前上一轮已经画完。 */
  factor?: number
  /** EMA 平滑系数，新样本的权重。越小越平滑、越迟钝。 */
  alpha?: number
  /** 还没有任何实测数据时用的窗口。 */
  initialMs?: number
}

export interface AdaptiveWindow {
  /** 当前应采用的窗口毫秒数。 */
  current: () => number
  /** 记录一轮实测耗时（毫秒）。 */
  record: (durationMs: number) => void
  /** 当前 EMA，尚无样本时为 null。诊断用。 */
  averageMs: () => number | null
  /** 丢弃已学到的数据，回到初始窗口。 */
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
   * EMA 的存储上限。超出这个值的耗时对窗口决策不再有任何影响（输出已经被 maxMs
   * 截断），但会拖长恢复时间：EMA 从 5000 衰减到 200 要二十来轮，期间窗口一直
   * 贴在上限。截在这里让"曾经很慢"的记忆有界。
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
      // 防御非有限值：一次 NaN 会永久污染 EMA，之后每轮都算不出窗口。
      if (!Number.isFinite(durationMs) || durationMs < 0) return
      const sample = Math.min(durationMs, emaCeiling)
      // 首个样本直接采用而不与假想初值混合：跟初值混合等于让猜的数字影响前
      // 几轮的判断，而我们已经有真实测量了。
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
