/**
 * 影子流测量器：把整篇文档一次性放进离屏容器，一次布局读出全部块几何。
 *
 * 与旧实现的根本差别在于布局次数。旧实现按"试放一块 → 重写整页 innerHTML →
 * 读溢出"的循环推进，每个页边界十几次整页重建；这里整轮分页只有一次强制布局，
 * 之后的几何读取和跨页探测全部命中同一份布局缓存。
 */

import { splitBlockByHeight } from "./split-block"
import type {
  BlockGeometry,
  BlockMeasurer,
  MeasuredFlow,
  SplitRequest,
} from "./types"

export interface DomBlockMeasurerOptions {
  /**
   * 影子容器。必须处于与真实页面相同的 CSS 上下文中（同样的祖先类名），
   * 否则选择器不命中，测出来的高度与实际排版不符。
   */
  container: HTMLElement
  /** 页内容区宽度 px。断行依赖它，必须与真实页面一致。 */
  pageWidth: number
  tolerancePx: number
}

function toPx(value: string): number {
  const parsed = Number.parseFloat(value || "0")
  return Number.isFinite(parsed) ? parsed : 0
}

/** 让容器成为一个自然高度的 BFC 根：首块的上 margin 不会折叠到容器外。 */
function applyFlowStyles(container: HTMLElement, pageWidth: number): void {
  const style = container.style
  style.display = "flow-root"
  style.boxSizing = "content-box"
  style.width = `${pageWidth}px`
  style.height = "auto"
  style.overflow = "visible"
}

/** 公共前缀长度。 */
function commonPrefix(a: readonly string[], b: readonly string[]): number {
  const limit = Math.min(a.length, b.length)
  let i = 0
  while (i < limit && a[i] === b[i]) i += 1
  return i
}

/** 公共后缀长度，且不与已匹配的前缀重叠。 */
function commonSuffix(
  a: readonly string[],
  b: readonly string[],
  prefix: number
): number {
  const limit = Math.min(a.length, b.length) - prefix
  let i = 0
  while (i < limit && a[a.length - 1 - i] === b[b.length - 1 - i]) i += 1
  return i
}

export function createDomBlockMeasurer(
  options: DomBlockMeasurerOptions
): BlockMeasurer {
  const { container, pageWidth, tolerancePx } = options
  /** 上一轮的块内容，用于定位变更区间。 */
  let previous: string[] = []

  const rebuild = (blocks: readonly string[]): void => {
    container.innerHTML = blocks.join("")
  }

  /** 只替换变更区间。DOM 结构与记录不一致时退回整体重建。 */
  const patch = (blocks: readonly string[]): void => {
    if (container.children.length !== previous.length) {
      rebuild(blocks)
      return
    }
    const prefix = commonPrefix(previous, blocks)
    const suffix = commonSuffix(previous, blocks, prefix)
    const oldEnd = previous.length - suffix
    const newEnd = blocks.length - suffix
    if (prefix === oldEnd && prefix === newEnd) return

    const children = Array.from(container.children)
    const anchor = children[oldEnd] ?? null
    for (let i = prefix; i < oldEnd; i += 1) children[i]?.remove()
    if (newEnd > prefix) {
      const template = document.createElement("template")
      template.innerHTML = blocks.slice(prefix, newEnd).join("")
      container.insertBefore(template.content, anchor)
    }
  }

  const measure = (blocks: readonly string[]): MeasuredFlow => {
    applyFlowStyles(container, pageWidth)
    patch(blocks)
    if (container.children.length !== blocks.length) rebuild(blocks)
    previous = blocks.slice()

    const children = Array.from(container.children) as HTMLElement[]
    if (children.length === 0) {
      return { geometries: [], split: () => null }
    }

    // 唯一的强制布局点。此后所有 rect 读取都命中同一份布局缓存，
    // 因此下面的批量读取与切分探测都不再触发重排。
    const containerRect = container.getBoundingClientRect()
    const containerStyle = window.getComputedStyle(container)
    const contentTop =
      containerRect.top +
      toPx(containerStyle.borderTopWidth) +
      toPx(containerStyle.paddingTop)

    const rects = children.map((child) => child.getBoundingClientRect())
    const geometries: BlockGeometry[] = rects.map((rect, index) => ({
      // 相邻块的 margin 已在这次布局里折叠完毕，坐标差天然是折叠后的结果
      gapBefore:
        index === 0
          ? rect.top - contentTop
          : rect.top - rects[index - 1]!.bottom,
      height: rect.height,
    }))

    /**
     * 续切进度。打包器切开某块后会立刻处理它的余段，因此每个下标只需要
     * 记住"上次切到哪"，就能把余段表达为原元素上的一段子区间 —— 余段不必
     * 进 DOM，也就不需要为它再布一次局。
     */
    const resume = new Map<number, { cut: number; y: number }>()

    const split: SplitRequest = ({ index, availableHeight }) => {
      const element = children[index]
      if (element === undefined) return null
      const state = resume.get(index)
      const result = splitBlockByHeight({
        element,
        startCut: state?.cut ?? 0,
        startY: state?.y ?? 0,
        availableHeight,
        tolerancePx,
      })
      if (result === null) return null
      resume.set(index, { cut: result.cut, y: result.cutY })
      return {
        fittingHtml: result.fittingHtml,
        remainingHtml: result.remainingHtml,
        remainingHeight: result.remainingHeight,
      }
    }

    return { geometries, split }
  }

  return {
    measure,
    dispose: () => {
      container.innerHTML = ""
      previous = []
    },
  }
}
