import { useEffect, useRef } from "react"
import { usePreviewPipeline } from "@/hooks/use-preview-pipeline"
import {
  getPaginationText,
  getPaginationInlineStyle,
} from "@/hooks/use-pagination-display"
import { useRuleStore } from "@/stores/rule-store"
import { useSettingsStore } from "@/stores/settings-store"

interface A4PaperProps {
  /** Markdown 原文。解析与分页在同一轮调度内完成，见 use-preview-pipeline。 */
  content: string
}

/**
 * 纸张几何取自编译产物的 token，而不是写死 210mm × 297mm。
 *
 * `--page-dimension-*` 由 token-generator 经 resolvePageDimensions 产出，横向
 * 时宽高已经交换过；写死尺寸会让预览在 orientation 切到 landscape 后仍是纵向，
 * 而分页（getPageContent*Px 走同一函数）和打印（print-builder 用同两个变量）
 * 都已按横向计算，三者就此对不上。回退值是 A4 纵向，覆盖规则尚未注入的首帧。
 */
const PAPER_GEOMETRY: React.CSSProperties = {
  width: "var(--page-dimension-width, 210mm)",
  minHeight: "var(--page-dimension-height, 297mm)",
}

export function A4Paper({ content }: A4PaperProps) {
  const compiledRule = useRuleStore((s) => s.compiledRule)
  const paginationConfig = useRuleStore((s) => s.currentRule?.pagination)
  const paginationEnabled = paginationConfig?.enabled === true
  const previewZoom = useSettingsStore((s) => s.previewSettings.zoom)
  const { pages, pageMetas, schedule, measureRef } = usePreviewPipeline()
  const stageRef = useRef<HTMLDivElement>(null)

  const drag = useRef({
    active: false,
    startX: 0,
    startY: 0,
    startLeft: 0,
    startTop: 0,
  })

  // Preview scale is the user zoom only. The paper deliberately does NOT
  // fit-to-width: resizing the split pane must not change the rendered size,
  // since the preview mirrors a fixed-width printed page.
  const scale = previewZoom / 100

  // schedule 而非直接跑：重活不再落在 effect 的同步 flush 路径上，按键得以
  // 先提交先绘制；窗口内的多次输入合并为一次 parse + 分页。
  useEffect(() => {
    schedule(content)
  }, [content, compiledRule, paginationConfig, schedule])

  const handlePointerDown = (e: React.PointerEvent) => {
    if (e.pointerType !== "mouse" || e.button !== 0) return
    const stage = stageRef.current
    if (!stage) return
    drag.current = {
      active: true,
      startX: e.clientX,
      startY: e.clientY,
      startLeft: stage.scrollLeft,
      startTop: stage.scrollTop,
    }
    stage.setPointerCapture(e.pointerId)
  }

  const handlePointerMove = (e: React.PointerEvent) => {
    if (!drag.current.active) return
    const stage = stageRef.current
    if (!stage) return
    stage.scrollLeft =
      drag.current.startLeft - (e.clientX - drag.current.startX)
    stage.scrollTop = drag.current.startTop - (e.clientY - drag.current.startY)
  }

  const handlePointerUp = (e: React.PointerEvent) => {
    drag.current.active = false
    stageRef.current?.releasePointerCapture(e.pointerId)
  }

  return (
    <>
      <div
        ref={stageRef}
        className="paper-stage h-full overflow-auto bg-muted p-6"
        style={{ "--preview-scale": scale } as React.CSSProperties}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerCancel={handlePointerUp}
      >
        <div className="paper-stack flex flex-col items-center gap-6">
          {pages.map((pageHtml, idx) => {
            const meta = pageMetas[idx]
            return (
              <article
                key={idx}
                data-page-index={idx + 1}
                className="paper-sheet preview-content relative bg-background shadow-lg"
                style={PAPER_GEOMETRY}
              >
                <div dangerouslySetInnerHTML={{ __html: pageHtml }} />
                {paginationEnabled && meta?.pagination && (
                  <div
                    className="paper-pagination absolute"
                    style={getPaginationInlineStyle(meta, idx)}
                  >
                    {getPaginationText(meta)}
                  </div>
                )}
              </article>
            )
          })}
        </div>
      </div>

      <div
        className="paper-measure pointer-events-none fixed top-0 left-[-9999px] opacity-0"
        aria-hidden="true"
      >
        <article
          className="paper-sheet"
          style={{ width: PAPER_GEOMETRY.width }}
        >
          <div ref={measureRef} className="preview-content" />
        </article>
      </div>
    </>
  )
}

export default A4Paper
