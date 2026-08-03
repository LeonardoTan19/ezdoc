/**
 * 分页分段计时与结果快照（仅 DEV 生效）。
 *
 * 存在的理由：分页无法在 jsdom 下测试(无布局引擎,
 * getBoundingClientRect 恒返回 0),也没有 bun 基准
 * (bench/engine-bench.ts 注明 node 无布局引擎不可测)。
 * 重构分页核心前后需要可复现的数字与逐页结果比对依据,
 * 这里提供最小的运行期度量。
 *
 * 用法(浏览器控制台):
 *   __ezdocPagination.last()      查看最近一次 trace
 *   __ezdocPagination.snapshot()  复制逐页结果 JSON 供比对
 *   __ezdocPagination.summary()   多次运行的分段耗时汇总
 */

export type PaginationPhase =
  | "collect"
  | "measure"
  | "pack"
  | "split"
  | "serialize"

export interface PageTrace {
  /** 1-based 页码 */
  page: number
  /** 该页起始块在 collectBlocks 输出中的下标 */
  startBlock: number
  /** 该页末块下标(含)。跨页切分时指被切分的那个块 */
  endBlock: number
  /** 页尾发生切分时,余块的字符数;未切分为 null */
  splitRemainingChars: number | null
}

export interface PaginationTrace {
  ts: number
  totalMs: number
  phases: Partial<Record<PaginationPhase, number>>
  blockCount: number
  pageCount: number
  pages: PageTrace[]
}

const MAX_HISTORY = 20
const ENABLED = import.meta.env.DEV
const GLOBAL_KEY = "__ezdocPagination"

const history: PaginationTrace[] = []

/**
 * 单次分页运行的计时累加器。`phase()` 可嵌套调用同名段并累加,
 * 用于统计散布在循环里的 split 探测总耗时。
 */
export class PaginationProfiler {
  private readonly phases: Partial<Record<PaginationPhase, number>> = {}
  private readonly startedAt = ENABLED ? performance.now() : 0

  /** 计时一段同步代码,返回其返回值。禁用时零开销透传。 */
  phase<T>(name: PaginationPhase, fn: () => T): T {
    if (!ENABLED) return fn()
    const t0 = performance.now()
    try {
      return fn()
    } finally {
      const elapsed = performance.now() - t0
      this.phases[name] = (this.phases[name] ?? 0) + elapsed
    }
  }

  /** 手工累加一段耗时(用于无法包成回调的场景)。 */
  add(name: PaginationPhase, ms: number): void {
    if (!ENABLED) return
    this.phases[name] = (this.phases[name] ?? 0) + ms
  }

  finish(blockCount: number, pages: PageTrace[]): void {
    if (!ENABLED) return
    const totalMs = performance.now() - this.startedAt
    const trace: PaginationTrace = {
      ts: Date.now(),
      totalMs,
      phases: { ...this.phases },
      blockCount,
      pageCount: pages.length,
      pages,
    }
    history.push(trace)
    if (history.length > MAX_HISTORY) history.shift()
    // performance.measure 让 DevTools 时间线上能直接看到分段
    performance.measure(`paginate (${pages.length}p)`, {
      start: this.startedAt,
      duration: totalMs,
    })
  }
}

function formatMs(ms: number): string {
  return `${ms.toFixed(2)}ms`
}

const TAG_PATTERN = /<[^>]*>/g

/**
 * 快照用的文本长度(去标签)。禁用时返回 null,避免在生产路径上
 * 为纯度量目的做字符串扫描。
 */
export function traceTextLength(html: string): number | null {
  if (!ENABLED) return null
  return html.replace(TAG_PATTERN, "").length
}

interface PaginationDebugApi {
  last: () => PaginationTrace | undefined
  history: () => PaginationTrace[]
  summary: () => void
  snapshot: () => string
  clear: () => void
}

function buildDebugApi(): PaginationDebugApi {
  return {
    last: () => history[history.length - 1],
    history: () => [...history],

    summary() {
      if (history.length === 0) {
        console.info("[pagination] 暂无运行记录")
        return
      }
      const rows = history.map((t) => ({
        总耗时: formatMs(t.totalMs),
        collect: formatMs(t.phases.collect ?? 0),
        measure: formatMs(t.phases.measure ?? 0),
        pack: formatMs(t.phases.pack ?? 0),
        split: formatMs(t.phases.split ?? 0),
        serialize: formatMs(t.phases.serialize ?? 0),
        块数: t.blockCount,
        页数: t.pageCount,
      }))
      console.table(rows)
      console.info(
        "measure 为独立阶段(整轮唯一一次强制布局)；" +
          "split 嵌套在 pack 内，pack - split = 纯装填开销",
      )
    },

    /** 逐页结果快照,用于重构前后比对。 */
    snapshot() {
      const last = history[history.length - 1]
      if (!last) return "[]"
      return JSON.stringify(last.pages, null, 2)
    },

    clear() {
      history.length = 0
    },
  }
}

if (ENABLED && typeof window !== "undefined") {
  ;(window as unknown as Record<string, unknown>)[GLOBAL_KEY] = buildDebugApi()
}
