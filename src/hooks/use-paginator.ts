import { useState, useRef, useCallback, useEffect, useMemo } from "react"
import type { PaginationConfig } from "@/engine/schema"
import { getBuiltinRules } from "@/engine"
import {
  getPageContentHeightPx,
  getPageContentWidthPx,
} from "@/engine/utils/page-metrics-utils"
import {
  collectBlocks,
  DEFAULT_LOCAL_STYLE_CONTAINER_CLASS_NAME,
  DEFAULT_STYLE_WRAPPER_TAG_NAMES,
} from "@/lib/pagination-block-utils"
import {
  PaginationProfiler,
  traceTextLength,
  type PageTrace,
} from "@/lib/pagination-profiler"
import {
  createCoalescingScheduler,
  type CoalescingScheduler,
} from "@/lib/coalescing-scheduler"
import { createDomBlockMeasurer } from "@/lib/pagination/dom-measurer"
import { deriveBlockFlags } from "@/lib/pagination/block-flags"
import { packPages } from "@/lib/pagination/pack-pages"
import type { BlockMeasurer, PackedPage } from "@/lib/pagination/types"
import { useRuleStore } from "@/stores/rule-store"

export interface PageRenderMeta {
  globalPage: number
  globalTotal: number
  pagination: PaginationConfig | null
}

interface UsePaginatorOptions {
  overflowTolerancePx?: number
  maxPackIterations?: number
  styleWrapperTagNames?: ReadonlySet<string>
  localStyleContainerClassName?: string
  /** 分页防抖窗口（纯 trailing）。窗口内的多次输入合并为一次分页。 */
  debounceMs?: number
}

interface ResolvedPaginatorOptions {
  overflowTolerancePx: number
  maxPackIterations: number
  styleWrapperTagNames: ReadonlySet<string>
  localStyleContainerClassName: string
}

const DEFAULT_OPTIONS: ResolvedPaginatorOptions = {
  overflowTolerancePx: 0.35,
  maxPackIterations: 10_000,
  styleWrapperTagNames: DEFAULT_STYLE_WRAPPER_TAG_NAMES,
  localStyleContainerClassName: DEFAULT_LOCAL_STYLE_CONTAINER_CLASS_NAME,
}

const DEFAULT_DEBOUNCE_MS = 120

const DEFAULT_PAGE_CONFIG = getBuiltinRules()[0]!.page

/**
 * 抹掉续页页首块的上 margin。
 *
 * 打包器按打印语义计算：断点处的前导 margin 不占续页高度。渲染必须跟着抹掉，
 * 否则算出来的位置与画出来的位置差一个 margin，页尾会溢出。
 *
 * 写成内联样式而不是 [data-page-top] 选择器，是因为 PDF 导出会把页面重新包一层
 * （见 lib/export/build-export-html.ts），选择器未必跟着走，内联样式跟着 HTML 走。
 */
function suppressLeadingMargin(html: string): string {
  const template = document.createElement("template")
  template.innerHTML = html
  const element = template.content.firstElementChild
  if (element === null) return html
  ;(element as HTMLElement).style.setProperty("margin-top", "0")
  element.setAttribute("data-page-top", "")
  return element.outerHTML
}

interface SerializedPages {
  pages: string[]
  pageTraces: PageTrace[]
}

/**
 * 第 index 块被推到 pageIndex 之后的字符数；该块未跨页时返回 null。
 *
 * 从页区间反推而不是在切分时旁路记录：以片段结尾的页不一定来自本页的切分
 * （超高余块放不下又切不开时会整段落到一页），旁路计数会错位。
 */
function remainingCharsAfter(
  packed: readonly PackedPage[],
  pageIndex: number,
  index: number
): number | null {
  let total = 0
  let found = false
  for (let page = pageIndex + 1; page < packed.length; page += 1) {
    const first = packed[page]!.parts[0]
    if (first === undefined || first.kind !== "fragment") break
    if (first.index !== index) break
    const chars = traceTextLength(first.html)
    if (chars === null) return null
    total += chars
    found = true
  }
  return found ? total : null
}

/**
 * 把页区间还原成 HTML。整块直接取原串，切分片段取切分器给出的串。
 */
function serializePages(
  packed: readonly PackedPage[],
  blocks: readonly string[]
): SerializedPages {
  const pages: string[] = []
  const pageTraces: PageTrace[] = []

  packed.forEach((page, pageIndex) => {
    const htmlParts = page.parts.map((part, partIndex) => {
      const raw = part.kind === "block" ? (blocks[part.index] ?? "") : part.html
      // 第 1 页保留首块前导 margin（标题上间距靠它），续页页首抹掉
      return pageIndex > 0 && partIndex === 0 ? suppressLeadingMargin(raw) : raw
    })
    const lastPart = page.parts[page.parts.length - 1]
    pages.push(htmlParts.join(""))
    pageTraces.push({
      page: pageIndex + 1,
      startBlock: page.parts[0]?.index ?? 0,
      endBlock: lastPart?.index ?? 0,
      splitRemainingChars:
        lastPart === undefined
          ? null
          : remainingCharsAfter(packed, pageIndex, lastPart.index),
    })
  })

  return { pages, pageTraces }
}

function buildPageMetas(
  pageCount: number,
  pagination: PaginationConfig | undefined
): PageRenderMeta[] {
  const resolved = pagination?.enabled ? pagination : null
  return Array.from({ length: pageCount }, (_, i) => ({
    globalPage: i + 1,
    globalTotal: pageCount,
    pagination: resolved,
  }))
}

interface MeasurerSlot {
  key: string
  container: HTMLElement
  instance: BlockMeasurer
}

export function usePaginator(options: UsePaginatorOptions = {}) {
  const {
    overflowTolerancePx = DEFAULT_OPTIONS.overflowTolerancePx,
    maxPackIterations = DEFAULT_OPTIONS.maxPackIterations,
    styleWrapperTagNames = DEFAULT_OPTIONS.styleWrapperTagNames,
    localStyleContainerClassName = DEFAULT_OPTIONS.localStyleContainerClassName,
    debounceMs = DEFAULT_DEBOUNCE_MS,
  } = options
  const resolved = useMemo<ResolvedPaginatorOptions>(
    () => ({
      overflowTolerancePx,
      maxPackIterations,
      styleWrapperTagNames,
      localStyleContainerClassName,
    }),
    [
      overflowTolerancePx,
      maxPackIterations,
      styleWrapperTagNames,
      localStyleContainerClassName,
    ]
  )
  // 精确订阅：整体订阅会让任何规则字段变化都重渲染宿主（A4Paper）。
  const currentRule = useRuleStore((s) => s.currentRule)
  const [pages, setPages] = useState<string[]>([""])
  const [pageMetas, setPageMetas] = useState<PageRenderMeta[]>([])
  const [currentPage, setCurrentPage] = useState(1)
  const measureRef = useRef<HTMLDivElement | null>(null)
  const measurerRef = useRef<MeasurerSlot | null>(null)
  /** 最近一次分页的输入，供图片加载后重排时复用。 */
  const lastHtmlRef = useRef<string | null>(null)
  /** 上一次分页结束时影子流的总高，用来识别"非我们改动引起的"高度变化。 */
  const flowHeightRef = useRef(0)
  const scheduleRef = useRef<(html: string) => void>(() => {})
  const observerRef = useRef<{
    observer: ResizeObserver
    container: HTMLElement
  } | null>(null)

  const getPageHeight = useCallback(() => {
    const pageConfig = currentRule?.page ?? DEFAULT_PAGE_CONFIG
    return getPageContentHeightPx(pageConfig)
  }, [currentRule])

  const getPageWidth = useCallback(() => {
    const pageConfig = currentRule?.page ?? DEFAULT_PAGE_CONFIG
    return getPageContentWidthPx(pageConfig)
  }, [currentRule])

  const goToPage = useCallback(
    (page: number) => {
      const count = pages.length
      const clamped = count > 0 ? Math.min(Math.max(page, 1), count) : 1
      setCurrentPage(clamped)
      const target = document.querySelector(
        `[data-page-index="${clamped}"]`
      ) as HTMLElement | null
      target?.scrollIntoView({ behavior: "smooth", block: "start" })
    },
    [pages.length]
  )

  /**
   * 测量器跨轮复用 —— 影子流常驻，靠前后缀比对只替换变更区间。
   * 页宽或容器变了就重建：几何全部失效，增量已无意义。
   */
  const acquireMeasurer = useCallback(
    (container: HTMLElement, pageWidth: number, tolerancePx: number) => {
      const key = `${pageWidth}|${tolerancePx}`
      const slot = measurerRef.current
      if (slot !== null && slot.key === key && slot.container === container) {
        return slot.instance
      }
      slot?.instance.dispose()
      const instance = createDomBlockMeasurer({
        container,
        pageWidth,
        tolerancePx,
      })
      measurerRef.current = { key, container, instance }
      return instance
    },
    []
  )

  /**
   * 图片等异步内容加载完会改变块高，而测量发生在加载之前 —— 影子流高度随后
   * 变化，此时已算好的分页就过时了。观察影子流总高，变化了就重排一次。
   *
   * 只比对"上一次分页结束时记下的高度"：测量本身也会改高度，但那之后我们会
   * 立即更新记录，因此不会自触发。
   */
  const ensureFlowObserver = useCallback((container: HTMLElement) => {
    const existing = observerRef.current
    if (existing !== null && existing.container === container) return
    existing?.observer.disconnect()
    if (typeof ResizeObserver === "undefined") return

    const observer = new ResizeObserver(() => {
      const html = lastHtmlRef.current
      if (html === null) return
      if (Math.abs(container.scrollHeight - flowHeightRef.current) < 0.5) return
      flowHeightRef.current = container.scrollHeight
      scheduleRef.current(html)
    })
    observer.observe(container)
    observerRef.current = { observer, container }
  }, [])

  const paginate = useCallback(
    async (html: string) => {
      const container = measureRef.current
      if (!container) return
      lastHtmlRef.current = html
      const pageHeight = getPageHeight()
      const pageWidth = getPageWidth()
      const profiler = new PaginationProfiler()

      const blocks = profiler.phase("collect", () =>
        collectBlocks(html, {
          styleWrapperTagNames: resolved.styleWrapperTagNames,
          localStyleContainerClassName: resolved.localStyleContainerClassName,
        })
      )
      if (blocks.length === 0) {
        setPages([""])
        setPageMetas([])
        profiler.finish(0, [])
        return
      }

      const measurer = acquireMeasurer(
        container,
        pageWidth,
        resolved.overflowTolerancePx
      )
      // 整轮分页只有这一次强制布局
      const flow = profiler.phase("measure", () => measurer.measure(blocks))
      const flags = deriveBlockFlags(blocks)

      const packed = profiler.phase("pack", () =>
        packPages(
          flow.geometries,
          flags,
          (request) => profiler.phase("split", () => flow.split(request)),
          {
            pageHeight,
            tolerancePx: resolved.overflowTolerancePx,
            maxIterations: resolved.maxPackIterations,
          }
        )
      )

      const { pages: paginated, pageTraces } = profiler.phase("serialize", () =>
        serializePages(packed, blocks)
      )
      const metas = buildPageMetas(
        paginated.length,
        currentRule?.pagination
      )
      setPages(paginated.length > 0 ? paginated : [""])
      setPageMetas(metas)
      setCurrentPage((prev) =>
        Math.max(1, Math.min(prev, paginated.length || 1))
      )
      profiler.finish(blocks.length, pageTraces)

      // 记录本轮结束时的高度后再挂观察器，避免把自己的改动当成外部变化
      flowHeightRef.current = container.scrollHeight
      ensureFlowObserver(container)
    },
    [
      acquireMeasurer,
      ensureFlowObserver,
      getPageHeight,
      getPageWidth,
      resolved,
      currentRule,
    ]
  )

  // --- 调度 ----------------------------------------------------------------
  //
  // 分页此前在 A4Paper 的 effect 里同步调用。React 对离散输入事件会在 paint
  // 前同步 flush passive effect，于是分页耗时直接计入按键延迟。
  //
  // 这里做三件事：
  //   1. 纯 trailing 防抖 —— 新载荷替换待处理载荷而非排队，缓冲窗口内的
  //      多次输入合并为一次分页；
  //   2. generation token —— 新一轮调度作废旧轮，避免过期结果覆盖；
  //   3. 在 rAF 内执行 —— 让按键先提交先绘制。
  //
  // 首轮不走防抖，否则打开文档时预览会先空白一段。
  const paginateRef = useRef(paginate)
  useEffect(() => {
    paginateRef.current = paginate
  }, [paginate])

  const schedulerRef = useRef<CoalescingScheduler<string> | null>(null)
  const debounceRef = useRef(debounceMs)
  useEffect(() => {
    debounceRef.current = debounceMs
  }, [debounceMs])

  // 首次调度时才建调度器：schedule 只从 effect / 事件里调用，避免在 render
  // 期间读写 ref。调度器保持稳定身份，否则待处理载荷会随重建丢失。
  const schedule = useCallback((html: string) => {
    let scheduler = schedulerRef.current
    if (scheduler === null) {
      scheduler = createCoalescingScheduler<string>(
        (payload) => {
          void paginateRef.current(payload)
        },
        { delayMs: debounceRef.current }
      )
      schedulerRef.current = scheduler
    }
    scheduler.schedule(html)
  }, [])

  useEffect(() => {
    scheduleRef.current = schedule
  }, [schedule])

  useEffect(
    () => () => {
      schedulerRef.current?.cancel()
      observerRef.current?.observer.disconnect()
      observerRef.current = null
      measurerRef.current?.instance.dispose()
      measurerRef.current = null
    },
    []
  )

  return {
    pages,
    pageMetas,
    pageCount: pages.length,
    currentPage,
    measureRef,
    /** 立即分页（同步）。常规路径请用 schedule。 */
    paginate,
    /** 防抖 + 合并 + 作废旧轮的分页调度入口。 */
    schedule,
    goToPage,
    nextPage: () => goToPage(currentPage + 1),
    previousPage: () => goToPage(currentPage - 1),
  }
}
