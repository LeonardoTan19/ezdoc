import { useCallback, useEffect, useRef } from "react"
import {
  createCoalescingScheduler,
  type CoalescingScheduler,
} from "@/lib/coalescing-scheduler"
import {
  createAdaptiveWindow,
  type AdaptiveWindow,
  type AdaptiveWindowOptions,
} from "@/lib/adaptive-window"
import { useDocStore } from "@/stores/doc-store"
import { useMarkdown } from "./use-markdown"
import { usePaginator } from "./use-paginator"

/**
 * 预览管线：content → parse → paginate，一轮出结果。
 *
 * 此前是两级串联的两套调度 —— useMarkdown 一档（100ms 节流）产出 HTML 写进
 * store，A4Paper 再看着 HTML 走 usePaginator 一档（120ms 防抖）。两个问题：
 *
 *   1. 延迟叠加。最坏要两档窗口之和才看到分页结果。
 *   2. 中间态。第一档结束会渲染一次「HTML 已更新、分页还是旧的」的画面。
 *
 * 合成一轮之后，一次窗口内 parse 与 paginate 连着跑完，两次 setState 落在同一
 * 个 rAF 回调里由 React 自动批处理，只重渲染一次。
 *
 * 窗口是纯 trailing：连打期间一次都不跑，停手后跑一次。首轮豁免防抖，否则打开
 * 文档时预览会先空白一段。
 *
 * 窗口长度自适应：每轮实测耗时喂给 EMA，窗口取平滑值的 1.5 倍并夹在 10~300ms。
 * 一轮全程同步（parse 与 paginate 内都没有 await），所以两次 performance.now()
 * 就能量全，开销在纳秒级，相对一轮的毫秒级可以忽略。
 */

export function usePreviewPipeline(options: AdaptiveWindowOptions = {}) {
  const { parse } = useMarkdown()
  const paginator = usePaginator()
  const updateHtml = useDocStore((state) => state.updateHtml)

  // 一轮的执行体。放进 ref 是因为调度器要保持稳定身份（重建会丢掉待处理载荷），
  // 而 parse / paginate 的身份会随规则变化。
  const windowRef = useRef<AdaptiveWindow | null>(null)
  const optionsRef = useRef(options)
  useEffect(() => {
    optionsRef.current = options
  })

  const paginate = paginator.paginate
  const runRef = useRef<(markdown: string) => void>(() => {})
  useEffect(() => {
    runRef.current = (markdown: string) => {
      const startedAt = performance.now()
      let html: string
      try {
        html = parse(markdown)
      } catch (error) {
        console.error("Markdown parse failed:", error)
        // 不计入采样：解析失败会提前返回，这个耗时不代表一轮的真实成本。
        return
      }
      // html 已无组件订阅（导出链路按需 getState 读取），这次 set 不触发渲染。
      updateHtml(html)
      void paginate(html)
      windowRef.current?.record(performance.now() - startedAt)
    }
  }, [parse, paginate, updateHtml])

  const schedulerRef = useRef<CoalescingScheduler<string> | null>(null)

  // 首次调度时才建调度器：schedule 只从 effect / 事件里调用，避免在 render
  // 期间读写 ref。
  const schedule = useCallback((markdown: string) => {
    let scheduler = schedulerRef.current
    if (scheduler === null) {
      const adaptive = createAdaptiveWindow(optionsRef.current)
      windowRef.current = adaptive
      scheduler = createCoalescingScheduler<string>(
        (payload) => runRef.current(payload),
        { delayMs: () => adaptive.current() }
      )
      schedulerRef.current = scheduler
    }
    scheduler.schedule(markdown)
  }, [])

  useEffect(() => () => schedulerRef.current?.cancel(), [])

  return {
    schedule,
    /** 当前自适应窗口毫秒数。诊断用，不触发重渲染。 */
    getWindowMs: () => windowRef.current?.current() ?? null,
    pages: paginator.pages,
    pageMetas: paginator.pageMetas,
    pageCount: paginator.pageCount,
    currentPage: paginator.currentPage,
    measureRef: paginator.measureRef,
    goToPage: paginator.goToPage,
    nextPage: paginator.nextPage,
    previousPage: paginator.previousPage,
  }
}
