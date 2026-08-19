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
import { trackedInvoke } from "@/lib/tauri"
import type { PageManifest } from "@/lib/types"
import { useDocStore } from "@/stores/doc-store"
import { useRuleStore } from "@/stores/rule-store"

/**
 * 预览管线：content → preview_compile IPC → manifest 写进 store，一轮出结果。
 *
 * 此前是两级串联的两套调度 —— useMarkdown 一档（100ms 节流）产出 HTML 写进
 * store，A4Paper 再看着 HTML 走 usePaginator 一档（120ms 防抖）。两个问题：
 *
 *   1. 延迟叠加。最坏要两档窗口之和才看到分页结果。
 *   2. 中间态。第一档结束会渲染一次「HTML 已更新、分页还是旧的」的画面。
 *
 * 合成一轮之后，一次窗口内只发一轮 IPC 编译（spec §4），store 收到 manifest 即
 * 渲染一次。
 *
 * 窗口是纯 trailing：连打期间一次都不跑，停手后跑一次。首轮豁免防抖，否则打开
 * 文档时预览会先空白一段。
 *
 * 窗口长度自适应：本轮含 await，实测耗时在 await 之后采样（覆盖 IPC 往返 + 编译），
 * EMA 平滑后取 1.5 倍并夹在 10~300ms。
 *
 * revision 单调递增（spec §3）：store 只接受 manifest.revision 大于当前接受值的
 * 结果，乱序返回的过期 IPC 响应被整份丢弃。调度器只做「合并 + 防抖」，不再负责
 * 判重 —— 判重交给 store 的 revision 守卫。
 */

export function usePreviewPipeline(options: AdaptiveWindowOptions = {}) {
  const updateManifest = useDocStore((state) => state.updateManifest)
  const manifest = useDocStore((state) => state.manifest)

  // 一轮的执行体。放进 ref 是因为调度器要保持稳定身份（重建会丢掉待处理载荷）。
  // 规则在执行时读取（useRuleStore.getState()），不闭包捕获：调度器载荷只带
  // markdown，切换样式由 A4Paper 的 effect 重新 schedule 触发新一轮。
  const windowRef = useRef<AdaptiveWindow | null>(null)
  const optionsRef = useRef(options)
  useEffect(() => {
    optionsRef.current = options
  })

  const runRef = useRef<(markdown: string) => void>(() => {})
  useEffect(() => {
    runRef.current = (markdown: string) => {
      const rule = useRuleStore.getState().currentRule
      if (!rule) return
      const startedAt = performance.now()
      void trackedInvoke<PageManifest>("preview_compile", {
        markdown,
        config: rule,
        preambleEpoch: useRuleStore.getState().preambleEpoch,
      })
        .then((compiled) => {
          // 采样放 await 之后：窗口 = 实测 1.5 倍，覆盖 IPC 往返 + 编译耗时。
          // store 内部按 revision 拒绝过期响应；被拒的耗时不计入采样。
          updateManifest(compiled)
          windowRef.current?.record(performance.now() - startedAt)
        })
        .catch((error) => {
          console.error("Preview compile failed:", error)
          // 失败不计入采样：不表示一轮的正常成本。
        })
    }
  }, [updateManifest])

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
    /** 最近一次被接受的 manifest；随 store 更新触发渲染。 */
    manifest,
  }
}
