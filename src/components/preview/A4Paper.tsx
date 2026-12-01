import { useEffect, useRef } from "react"
import { engine } from "@/host"
import { usePreviewPipeline } from "@/hooks/use-preview-pipeline"
import { useRuleStore } from "@/stores/rule-store"
import { useSettingsStore } from "@/stores/settings-store"

interface A4PaperProps {
  /** Markdown source; compilation is scheduled inside use-preview-pipeline. */
  content: string
}

/** Paper geometry comes from the Typst-reported pageWidthPt/pageHeightPt. */

/** A4 portrait fallback size in pt, used when manifest dimensions are missing. */
const FALLBACK_PAGE_WIDTH_PT = 595.28
const FALLBACK_PAGE_HEIGHT_PT = 841.89

export function A4Paper({ content }: A4PaperProps) {
  const currentRule = useRuleStore((s) => s.currentRule)
  const previewZoom = useSettingsStore((s) => s.previewSettings.zoom)
  const { manifest, schedule } = usePreviewPipeline()
  const stageRef = useRef<HTMLDivElement>(null)

  const drag = useRef({
    active: false,
    startX: 0,
    startY: 0,
    startLeft: 0,
    startTop: 0,
  })

  // Scale by zoom with explicit widths; setting --preview-scale too would double-scale.
  const scale = previewZoom / 100
  const pageHashes = manifest?.pageHashes ?? []
  const pageWidthPt = manifest?.pageWidthPt ?? FALLBACK_PAGE_WIDTH_PT
  const pageHeightPt = manifest?.pageHeightPt ?? FALLBACK_PAGE_HEIGHT_PT
  const pageWidth = `${pageWidthPt * scale}pt`
  const pageHeight = `${pageHeightPt * scale}pt`

  // schedule (not a direct compile): the pipeline debounces and coalesces IPC compiles.
  useEffect(() => {
    schedule(content)
  }, [content, currentRule, schedule])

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
    <div
      ref={stageRef}
      className="paper-stage h-full overflow-auto bg-muted p-6"
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={handlePointerUp}
    >
      <div className="paper-stack flex flex-col items-center gap-6">
        {pageHashes.map((hash, idx) => (
          <article
            // Pages sharing a hash need distinct keys, or duplicate pages reuse one DOM node.
            key={`${idx}-${hash}`}
            data-page-index={idx + 1}
            className="paper-sheet relative bg-background shadow-lg"
            style={{ width: pageWidth, minHeight: pageHeight }}
          >
            {/* The host supplies the page URL; the hash keeps unchanged pages cached. */}
            <img
              src={engine.pageSrc(idx, hash)}
              alt={`page ${idx + 1}`}
              className="preview-page block"
              style={{ width: pageWidth, height: "auto", display: "block" }}
            />
          </article>
        ))}
      </div>
    </div>
  )
}

export default A4Paper
