import type {
  BlockFlags,
  BlockGeometry,
  PackedPage,
  PackOptions,
  PagePart,
  SplitRequest,
} from "./types"

const DEFAULT_MAX_ITERATIONS = 10_000

/**
 * 待放置的一项：原始块，或上一页切分后剩下的余块。
 */
interface PendingItem {
  index: number
  height: number
  /** 与前一项的折叠间距；余块位于页首，其间距由页边界决定，记 0。 */
  gapBefore: number
  /** 余块的 HTML；整块为 null。 */
  html: string | null
  splittable: boolean
  forcesBreakBefore: boolean
}

/**
 * 把块序列按高度打包成页。
 *
 * margin 语义（打印语义）：
 *   - 续页页首丢弃前导 margin —— 断点处不留悬空空白；
 *   - 第 1 页保留首块前导 margin（GB/T 规则的标题上间距靠它）；
 *   - 页尾末块的 margin-bottom 不计入占用。
 *
 * 时间复杂度 O(块数 + 页数)：每项要么被放置，要么触发一次换页后重试，
 * 而换页次数受页数约束。
 */
export function packPages(
  geometries: readonly BlockGeometry[],
  flags: readonly BlockFlags[],
  split: SplitRequest,
  options: PackOptions
): PackedPage[] {
  const { pageHeight, tolerancePx } = options
  const maxIterations = options.maxIterations ?? DEFAULT_MAX_ITERATIONS

  const pending: PendingItem[] = geometries.map((geometry, index) => ({
    index,
    height: geometry.height,
    gapBefore: geometry.gapBefore,
    html: null,
    splittable: flags[index]?.splittable ?? true,
    forcesBreakBefore: flags[index]?.forcesBreakBefore ?? false,
  }))

  const pages: PackedPage[] = []
  let parts: PagePart[] = []
  /** 当前页已占用高度（含第 1 页保留的首块前导 margin）。 */
  let used = 0
  let isFirstPage = true
  let iterations = 0

  const closePage = () => {
    if (parts.length === 0) return
    pages.push({ parts })
    parts = []
    used = 0
    isFirstPage = false
  }

  const toPart = (item: PendingItem): PagePart =>
    item.html === null
      ? { kind: "block", index: item.index }
      : { kind: "fragment", index: item.index, html: item.html }

  while (pending.length > 0) {
    iterations += 1
    if (iterations > maxIterations) {
      throw new Error(`packPages exceeded max iterations: ${maxIterations}`)
    }

    const item = pending.shift()!
    const isFirstOnPage = parts.length === 0

    if (item.forcesBreakBefore && !isFirstOnPage) {
      closePage()
      pending.unshift(item)
      continue
    }

    // 页首丢弃前导 margin；仅第 1 页的首项保留。
    const gap = isFirstOnPage
      ? isFirstPage
        ? item.gapBefore
        : 0
      : item.gapBefore
    const top = used + gap
    const bottom = top + item.height

    if (bottom - pageHeight <= tolerancePx) {
      parts.push(toPart(item))
      used = bottom
      continue
    }

    const availableHeight = pageHeight - top
    const outcome =
      item.splittable && availableHeight > 0
        ? split({ index: item.index, availableHeight })
        : null

    if (outcome !== null) {
      parts.push({
        kind: "fragment",
        index: item.index,
        html: outcome.fittingHtml,
      })
      closePage()
      pending.unshift({
        index: item.index,
        height: outcome.remainingHeight,
        gapBefore: 0,
        html: outcome.remainingHtml,
        // 余块沿用原块的可切分性：它可能仍超一页，需要继续切
        splittable: item.splittable,
        // 已经换过页，余块不再强制换页，否则会产生空页
        forcesBreakBefore: false,
      })
      continue
    }

    if (!isFirstOnPage) {
      // 当前页放不下且切不开 —— 换页后整块重试
      closePage()
      pending.unshift(item)
      continue
    }

    // 独占一页仍超高且无法切分：接受溢出，否则无法收敛
    parts.push(toPart(item))
    used = bottom
    closePage()
  }

  closePage()
  return pages
}
