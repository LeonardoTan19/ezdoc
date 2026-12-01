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
import { engine } from "@/host"
import { useDocStore } from "@/stores/doc-store"
import { useRuleStore } from "@/stores/rule-store"

/** Preview pipeline: content → one compile per window → manifest in the store. */

export function usePreviewPipeline(options: AdaptiveWindowOptions = {}) {
  const updateManifest = useDocStore((state) => state.updateManifest)
  const manifest = useDocStore((state) => state.manifest)

  // Kept in a ref so the scheduler keeps a stable identity (rebuilding drops payloads).
  // The rule is read at run time, not captured, so switching styles re-schedules.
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
      void engine
        .preview(markdown, rule)
        .then((compiled) => {
          // Sample after the await: the window must cover IPC round-trip plus compile.
          updateManifest(compiled)
          windowRef.current?.record(performance.now() - startedAt)
        })
        .catch((error) => {
          console.error("Preview compile failed:", error)
          // Failures are not sampled; they don't reflect a round's normal cost.
        })
    }
  }, [updateManifest])

  const schedulerRef = useRef<CoalescingScheduler<string> | null>(null)

  // Build the scheduler lazily; schedule only runs from effects and events.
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
    /** Current adaptive window in ms; for diagnostics only, no re-render. */
    getWindowMs: () => windowRef.current?.current() ?? null,
    /** Latest accepted manifest, updated with the store to trigger rendering. */
    manifest,
  }
}
