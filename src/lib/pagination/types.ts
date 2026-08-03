/**
 * 分页打包的数据契约。
 *
 * 几何量与 DOM 测量分离：打包器只吃数字，不碰 DOM，因此可在 jsdom 下
 * 完整测试（jsdom 无布局引擎，getBoundingClientRect 恒返回 0，任何依赖
 * 真实布局的逻辑在那里都测不了）。
 */

/** 块的流内几何。单位 px，同一次 layout 内可比。 */
export interface BlockGeometry {
  /**
   * 该块与前一块之间折叠后的间距；下标 0 表示首块的前导 margin
   * （影子流用 flow-root，首块 margin 不会折叠出容器）。
   *
   * 用间距而非绝对坐标表达，是因为 margin 折叠只在相邻块间发生，
   * 一次 layout 后读到的坐标差天然含了折叠结果。
   */
  gapBefore: number
  /** border-box 高度，不含 margin。 */
  height: number
}

/** 块的分页属性。 */
export interface BlockFlags {
  /** 必须在其之前换页（H1）。 */
  forcesBreakBefore: boolean
  /** 允许跨页切分。H1 为 false。 */
  splittable: boolean
}

/** 切分请求的结果。余块高度由调用方重新测量后给出。 */
export interface SplitOutcome {
  fittingHtml: string
  remainingHtml: string
  /** 余块重新布局后的 border-box 高度。 */
  remainingHeight: number
}

/**
 * 请求把第 index 块切开，使其前段能放进 availableHeight。
 * 无法切分（放不下任何内容、或不含可切分文本）时返回 null。
 */
export type SplitRequest = (request: {
  index: number
  availableHeight: number
}) => SplitOutcome | null

/** 页面内容的一个片段。 */
export type PagePart =
  /** 整块，取 blocks[index]。 */
  | { kind: "block"; index: number }
  /** 切分产生的片段，html 为已序列化的部分内容。 */
  | { kind: "fragment"; index: number; html: string }

export interface PackedPage {
  parts: PagePart[]
}

/**
 * 一次测量的产物。geometries 与 split 必须来自同一次 layout：
 * split 依赖测量时建立的影子流与 Range 位置，换一批块就失效。
 * 把两者绑在同一个返回值里，避免调用方拿到错配的组合。
 */
export interface MeasuredFlow {
  /** 与输入 blocks 一一对应。 */
  geometries: BlockGeometry[]
  /** 针对本次测量的块集合有效的切分器。 */
  split: SplitRequest
}

/**
 * DOM 测量的注入点。唯一触碰布局的地方，因此也是 jsdom 测不到的地方 ——
 * 打包逻辑全部在 packPages 里，靠假实现覆盖。
 */
export interface BlockMeasurer {
  /**
   * 把整篇文档放进影子流，一次 layout 后批量读出每块几何。
   * 实现应复用常驻容器并只替换变更区间，避免整篇重建。
   */
  measure(blocks: readonly string[]): MeasuredFlow
  /** 释放影子容器等资源。 */
  dispose(): void
}

export interface PackOptions {
  /** 页内容区高度 px。 */
  pageHeight: number
  /** 溢出容差 px。 */
  tolerancePx: number
  /**
   * 上限保护：单块反复切分仍无进展时中止。正常文档远达不到，
   * 仅用于防御切分器返回空前段导致的死循环。
   */
  maxIterations?: number
}
