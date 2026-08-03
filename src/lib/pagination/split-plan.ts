/**
 * 切分计划：把"块能在哪些位置切开"这件事与"切在哪"分开。
 *
 * 计划只描述候选切点与切片方式，全部是 DOM 结构操作，不读布局，
 * 因此可以在 jsdom 下完整测试。选点需要真实行盒几何，在 split-block.ts。
 */

/** 块内一个可切位置。offset 语义随 node 类型而定：文本节点=字符偏移，元素=子节点下标。 */
export interface CutPosition {
  node: Node
  offset: number
}

export interface CutPlan {
  /** 候选切点数量。cut ∈ [0, count]，0 表示不含任何内容。 */
  count: number
  /**
   * 切点划分的是这个节点的内容范围。表格为 tbody —— thead 在范围之外，
   * 因此切分时它会留在两侧克隆里。
   */
  container: Node
  /** 把 cut 映射到相对活元素的 DOM 位置。 */
  positionAt(cut: number): CutPosition
}

/** 空着也有意义的标签：占位、结构、原子内容。其余空元素在切分后剪掉。 */
const KEEP_WHEN_EMPTY = new Set([
  "BR",
  "IMG",
  "HR",
  "INPUT",
  "TD",
  "TH",
  "COL",
  "COLGROUP",
  "AREA",
  "EMBED",
  "SOURCE",
  "SVG",
  "VIDEO",
  "AUDIO",
  "CANVAS",
  "IFRAME",
])

/** 从 root 到 node 的 childNodes 下标路径；node 不在 root 内时返回 null。 */
function pathTo(root: Node, node: Node): number[] | null {
  const path: number[] = []
  let current: Node | null = node
  while (current !== root) {
    const parent: Node | null = current?.parentNode ?? null
    if (parent === null || current === null) return null
    path.unshift(Array.prototype.indexOf.call(parent.childNodes, current))
    current = parent
  }
  return path
}

/** 在 root 的深拷贝里按路径找回对应节点。 */
function resolvePath(root: Node, path: readonly number[]): Node | null {
  let current: Node = root
  for (const index of path) {
    const next: Node | undefined = current.childNodes[index]
    if (next === undefined) return null
    current = next
  }
  return current
}

/** 行级容器：这些块在子元素边界切，切在字符上会破坏结构。 */
function boundaryContainer(element: Element): Element | null {
  const tag = element.tagName.toUpperCase()
  if (tag === "UL" || tag === "OL") return element
  if (tag !== "TABLE") return null
  // 在 tbody 内按行切，thead 留在两侧克隆里 —— 续页自动重复表头。
  for (const child of Array.from(element.children)) {
    if (child.tagName.toUpperCase() === "TBODY") return child
  }
  return element
}

function createBoundaryPlan(container: Element): CutPlan | null {
  const rows = Array.from(container.children)
  if (rows.length < 2) return null
  const offsets = rows.map((row) =>
    Array.prototype.indexOf.call(container.childNodes, row)
  )
  return {
    count: rows.length,
    container,
    positionAt: (cut) => ({
      node: container,
      // cut === count 表示"到末尾"，取容器子节点总数
      offset: offsets[cut] ?? container.childNodes.length,
    }),
  }
}

function createTextPlan(element: Element): CutPlan | null {
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
  const nodes: Text[] = []
  /** starts[i] 为 nodes[i] 首字符的全局偏移。 */
  const starts: number[] = []
  let total = 0
  let node = walker.nextNode()
  while (node !== null) {
    const text = node as Text
    nodes.push(text)
    starts.push(total)
    total += text.data.length
    node = walker.nextNode()
  }
  if (total < 2) return null

  return {
    count: total,
    container: element,
    positionAt: (cut) => {
      // 找最后一个起点 <= cut 的文本节点，cut 落在它内部
      let low = 0
      let high = nodes.length - 1
      let found = 0
      while (low <= high) {
        const mid = (low + high) >> 1
        if (starts[mid]! <= cut) {
          found = mid
          low = mid + 1
        } else {
          high = mid - 1
        }
      }
      const target = nodes[found]!
      return {
        node: target,
        offset: Math.min(cut - starts[found]!, target.data.length),
      }
    },
  }
}

/**
 * 为块建立切分计划。返回 null 表示不可切（无文本、单行表格、图片等原子块）。
 */
export function createCutPlan(element: Element): CutPlan | null {
  const container = boundaryContainer(element)
  if (container !== null) return createBoundaryPlan(container)
  return createTextPlan(element)
}

/** 在克隆体上把某个位置之后（keep="before"）或之前（keep="after"）的内容删掉。 */
function deleteSide(
  clone: Element,
  source: Element,
  plan: CutPlan,
  cut: number,
  keep: "before" | "after"
): boolean {
  const position = plan.positionAt(cut)
  const path = pathTo(source, position.node)
  if (path === null) return false
  const target = resolvePath(clone, path)
  if (target === null) return false

  // 范围必须收在 plan.container 内：表格的切点在 tbody 里，若从 table
  // 开头起算，删头会把 thead 一并删掉。
  const containerPath = pathTo(source, plan.container)
  if (containerPath === null) return false
  const containerInClone = resolvePath(clone, containerPath)
  if (containerInClone === null) return false

  const range = document.createRange()
  range.selectNodeContents(containerInClone)
  // 边界可能因先删尾而落在被截短的文本节点上，夹一次更稳
  const limit =
    target.nodeType === Node.TEXT_NODE
      ? (target as Text).data.length
      : target.childNodes.length
  const offset = Math.min(position.offset, limit)
  if (keep === "before") {
    range.setStart(target, offset)
  } else {
    range.setEnd(target, offset)
  }
  range.deleteContents()
  return true
}

/**
 * 自底向上剪掉切分残留的空元素。
 *
 * 断点落在行内标签边界时，Range.deleteContents 会留下 <em></em> 这类空壳；
 * 断在段落边界时会留下空的 <p>，渲染成一个空行。后序遍历让级联清理一次完成。
 */
function pruneEmpty(root: Element): void {
  for (const child of Array.from(root.children)) {
    pruneEmpty(child)
    // 判"无可渲染内容"而非"无子节点"：deleteContents 截短文本节点时会留下
    // 空 Text，子节点数仍是 1。children 为空说明剩下的都已被本轮剪掉。
    if (
      (child.textContent ?? "").length === 0 &&
      child.children.length === 0 &&
      !KEEP_WHEN_EMPTY.has(child.tagName.toUpperCase())
    ) {
      child.remove()
    }
  }
}

/**
 * 取块的 [from, to) 切片，返回深拷贝后的元素。
 *
 * 用「整块深拷贝 + 删掉不要的部分」而不是「浅拷贝 + 搬运子节点」：
 * 后者要手工重建 table>tbody>tr 这类中间层，前者由 Range.deleteContents
 * 自动保持结构，跨行内标签的断点也会被正确重开。
 */
export function sliceBlock(
  element: Element,
  plan: CutPlan,
  from: number,
  to: number
): Element | null {
  if (from >= to) return null
  const clone = element.cloneNode(true) as Element
  // 必须先删尾：先删头会让尾部位置整体前移，路径与偏移都失效
  if (to < plan.count && !deleteSide(clone, element, plan, to, "before")) {
    return null
  }
  if (from > 0 && !deleteSide(clone, element, plan, from, "after")) {
    return null
  }
  // 整块切片没有断点，不剪 —— 保证 slice(0, count) 恒等于原块
  if (from > 0 || to < plan.count) pruneEmpty(clone)
  if (clone.childNodes.length === 0) return null
  return clone
}
