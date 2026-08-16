import { useEffect, useRef } from "react"
import { pageUrl } from "@/lib/page-url"
import { usePreviewPipeline } from "@/hooks/use-preview-pipeline"
import { useRuleStore } from "@/stores/rule-store"
import { useSettingsStore } from "@/stores/settings-store"

interface A4PaperProps {
  /** Markdown 原文。编译（preview_compile IPC）在 use-preview-pipeline 内统一调度。 */
  content: string
}

/**
 * 纸张几何完全由 Typst 报告的 pageWidthPt/pageHeightPt 驱动（spec §3）：
 * 前端按 zoom 算宽度，不再依赖 HTML 管线算出的 CSS 变量。manifest 未就绪时
 * 没有任何页面可渲染（pageHashes 为空），预览为空白直到首轮编译返回。
 */

/** A4 纵向兜底（pt）。有页面但 manifest 宽度字段缺失时避免 NaN 宽度。 */
const FALLBACK_PAGE_WIDTH_PT = 595.28
const FALLBACK_PAGE_HEIGHT_PT = 841.89

export function A4Paper({ content }: A4PaperProps) {
  const compiledRule = useRuleStore((s) => s.compiledRule)
  const paginationConfig = useRuleStore((s) => s.currentRule?.pagination)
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

  // 前端按 zoom 算宽度（spec §3）：<img> 宽度 = pageWidthPt × scale。
  // 不再设 --preview-scale：CSS zoom 与显式宽度二选一，这里用显式宽度，避免双重缩放。
  const scale = previewZoom / 100
  const pageHashes = manifest?.pageHashes ?? []
  const pageWidthPt = manifest?.pageWidthPt ?? FALLBACK_PAGE_WIDTH_PT
  const pageHeightPt = manifest?.pageHeightPt ?? FALLBACK_PAGE_HEIGHT_PT
  const pageWidth = `${pageWidthPt * scale}pt`
  const pageHeight = `${pageHeightPt * scale}pt`

  // schedule 而非直接跑：编译走 IPC（异步），调度器负责合并 + 防抖；规则或分页
  // 设置变化时 effect 重跑，触发一轮新编译。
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
            // 同一 hash 的页（内容相同的两页）不能共用 React key，否则首页
            // 外的重复页会复用同一 DOM 节点 → 多页预览错乱。key 里带页号。
            key={`${idx}-${hash}`}
            data-page-index={idx + 1}
            className="paper-sheet relative bg-background shadow-lg"
            style={{ width: pageWidth, minHeight: pageHeight }}
          >
            {/* SVG 字节走 ezdoc-page:// 协议（pageUrl 内 convertFileSrc 处理
                Windows 重写）；URL 含 hash，改动只在末页时前 N−1 页 URL 不变，
                webview 缓存命中零字节重取（spec §3）。 */}
            <img
              src={pageUrl(idx, hash)}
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
