/**
 * 跨页切分的几何部分：在一次干净的布局上用 Range 探测断点。
 *
 * 全程零 DOM 变更 —— 探测只读行盒坐标，切片在离屏克隆上做。这是本轮重构的
 * 关键：旧实现每探一次就重写 measure.innerHTML，一个页边界要触发十几次整页
 * 重建与强制重排；这里所有探测复用同一次布局，代价降到 log2(内容长度) 次读。
 */

import { createCutPlan, sliceBlock } from "./split-plan"

/** 块的垂直非内容盒尺寸。切片会带着它们，算高度时要加回。 */
interface BoxMetrics {
  borderTop: number
  borderBottom: number
  paddingTop: number
  paddingBottom: number
}

function toPx(value: string): number {
  const parsed = Number.parseFloat(value || "0")
  return Number.isFinite(parsed) ? parsed : 0
}

function readBoxMetrics(element: Element): BoxMetrics {
  const computed = window.getComputedStyle(element)
  return {
    borderTop: toPx(computed.borderTopWidth),
    borderBottom: toPx(computed.borderBottomWidth),
    paddingTop: toPx(computed.paddingTop),
    paddingBottom: toPx(computed.paddingBottom),
  }
}

export interface SplitBlockRequest {
  /** 影子流中的活元素。只读，不会被修改。 */
  element: Element
  /** 本次从哪个切点续切。首次切分为 0。 */
  startCut: number
  /**
   * startCut 处内容的绝对 y（视口坐标）。首次切分传 0，由本函数按内容盒顶推算。
   * 续切时传上一次返回的 cutY。
   */
  startY: number
  /** 前段可用高度（border-box）。 */
  availableHeight: number
  tolerancePx: number
}

export interface SplitBlockResult {
  fittingHtml: string
  remainingHtml: string
  /** 余段在续页重新布局后的 border-box 高度。 */
  remainingHeight: number
  /** 新切点，供下一次续切。 */
  cut: number
  /** 新切点处内容的绝对 y。 */
  cutY: number
}

/**
 * 把块切成"放得进 availableHeight 的前段"与"余段"。
 * 返回 null 表示切不动（无可切位置、放不下任何内容、或整块本就放得下）。
 *
 * 余段高度是算出来的而不是重新测的：切点落在浏览器已经断好的行边界上，
 * 余段在续页的宽度相同、首行同样不缩进，因此断行方式与原布局的尾部一致，
 * 高度等于「内容盒底 − 切点 y」加上垂直非内容盒尺寸。省掉一次布局。
 */
export function splitBlockByHeight(
  request: SplitBlockRequest
): SplitBlockResult | null {
  const { element, startCut, availableHeight, tolerancePx } = request
  const plan = createCutPlan(element)
  if (plan === null || startCut >= plan.count) return null

  const box = readBoxMetrics(element)
  const rect = element.getBoundingClientRect()
  const contentTop = rect.top + box.borderTop + box.paddingTop
  const contentBottom = rect.bottom - box.borderBottom - box.paddingBottom
  const vExtra =
    box.borderTop + box.paddingTop + box.borderBottom + box.paddingBottom

  const range = document.createRange()
  /** 内容起点到 cut 的最后一个**字框**底部，原布局坐标。 */
  const textBottomAt = (cut: number): number => {
    const position = plan.positionAt(cut)
    range.selectNodeContents(plan.container)
    range.setEnd(position.node, position.offset)
    return range.getBoundingClientRect().bottom
  }

  const lastTextBottom = textBottomAt(plan.count)
  const lineBoxOffset =
    lastTextBottom < contentTop || lastTextBottom > contentBottom
      ? 0
      : contentBottom - lastTextBottom
  /** 内容起点到 cut 的最后一个行盒底部，原布局坐标。 */
  const bottomAt = (cut: number): number => textBottomAt(cut) + lineBoxOffset

  const originY = startCut === 0 ? contentTop : request.startY
  const limitY = originY + availableHeight - vExtra + tolerancePx

  // 上界取 count - 1：切点等于 count 意味着整块都放得下，那是打包器该走的
  // 换页路径，不是切分。这样也保证余段非空，打包器每轮必有进展。
  let low = startCut + 1
  let high = plan.count - 1
  let best = startCut
  while (low <= high) {
    const mid = (low + high) >> 1
    if (bottomAt(mid) <= limitY) {
      best = mid
      low = mid + 1
    } else {
      high = mid - 1
    }
  }
  if (best <= startCut) return null

  const fitting = sliceBlock(element, plan, startCut, best)
  const remaining = sliceBlock(element, plan, best, plan.count)
  if (fitting === null || remaining === null) return null

  // 续段首行不再缩进，否则跨页处出现二次缩进
  remaining.setAttribute("data-split-from", "continuation")
  ;(remaining as HTMLElement).style.setProperty("text-indent", "0")

  const cutY = bottomAt(best)
  return {
    fittingHtml: fitting.outerHTML,
    remainingHtml: remaining.outerHTML,
    remainingHeight: Math.max(0, contentBottom - cutY) + vExtra,
    cut: best,
    cutY,
  }
}
