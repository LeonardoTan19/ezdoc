import { describe, expect, it } from "vitest"

import { createCutPlan, sliceBlock } from "../split-plan"

function el(html: string): Element {
  const host = document.createElement("div")
  host.innerHTML = html
  return host.firstElementChild!
}

/** 切成两段并返回 outerHTML，便于断言。 */
function cutAt(html: string, cut: number): [string, string] {
  const element = el(html)
  const plan = createCutPlan(element)!
  const head = sliceBlock(element, plan, 0, cut)
  const tail = sliceBlock(element, plan, cut, plan.count)
  return [head?.outerHTML ?? "", tail?.outerHTML ?? ""]
}

describe("createCutPlan 模式选择", () => {
  it("按块类型选择切分粒度：文本按字符、列表按 li、表格按 tbody 行", () => {
    expect(createCutPlan(el("<p>abcdef</p>"))?.count).toBe(6)
    expect(
      createCutPlan(el("<ul><li>a</li><li>b</li><li>c</li></ul>"))?.count
    ).toBe(3)
    expect(
      createCutPlan(
        el(
          "<table><thead><tr><th>h</th></tr></thead>" +
            "<tbody><tr><td>1</td></tr><tr><td>2</td></tr></tbody></table>"
        )
      )?.count
    ).toBe(2)
  })

  it("不足一个切点的块不可切：原子块、单字符、单行表格", () => {
    expect(createCutPlan(el('<p><img src="a.png"></p>'))).toBeNull()
    expect(createCutPlan(el("<p>a</p>"))).toBeNull()
    expect(
      createCutPlan(el("<table><tbody><tr><td>1</td></tr></tbody></table>"))
    ).toBeNull()
  })
})

describe("sliceBlock 切分", () => {
  it("在纯文本中间切开并保留标签", () => {
    expect(cutAt("<p>abcdef</p>", 3)).toEqual(["<p>abc</p>", "<p>def</p>"])
  })

  it("跨行内标签切分时两侧都重开该标签", () => {
    const [head, tail] = cutAt("<p>ab<em>cdef</em>gh</p>", 4)
    expect(head).toBe("<p>ab<em>cd</em></p>")
    expect(tail).toBe("<p><em>ef</em>gh</p>")
  })

  it("切点正好落在行内标签边界时不产生空标签", () => {
    const [head, tail] = cutAt("<p>ab<em>cd</em></p>", 2)
    expect(head).toBe("<p>ab</p>")
    expect(tail).toBe("<p><em>cd</em></p>")
  })

  it("保留块自身的属性与内联样式", () => {
    const [head, tail] = cutAt('<p class="x" style="color:red">abcd</p>', 2)
    expect(head).toBe('<p class="x" style="color:red">ab</p>')
    expect(tail).toBe('<p class="x" style="color:red">cd</p>')
  })

  it("嵌套多层时结构完整", () => {
    const [head, tail] = cutAt(
      "<blockquote><p>abcd</p><p>efgh</p></blockquote>",
      6
    )
    expect(head).toBe("<blockquote><p>abcd</p><p>ef</p></blockquote>")
    expect(tail).toBe("<blockquote><p>gh</p></blockquote>")
  })

  it("列表在 li 边界切开", () => {
    const [head, tail] = cutAt("<ul><li>a</li><li>b</li><li>c</li></ul>", 2)
    expect(head).toBe("<ul><li>a</li><li>b</li></ul>")
    expect(tail).toBe("<ul><li>c</li></ul>")
  })

  it("表格切分时表头在两侧都保留", () => {
    const [head, tail] = cutAt(
      "<table><thead><tr><th>h</th></tr></thead>" +
        "<tbody><tr><td>1</td></tr><tr><td>2</td></tr></tbody></table>",
      1
    )
    expect(head).toContain("<thead><tr><th>h</th></tr></thead>")
    expect(head).toContain("<td>1</td>")
    expect(head).not.toContain("<td>2</td>")
    expect(tail).toContain("<thead><tr><th>h</th></tr></thead>")
    expect(tail).toContain("<td>2</td>")
    expect(tail).not.toContain("<td>1</td>")
  })
})

describe("sliceBlock 退化输入", () => {
  it("空区间返回 null，全区间等于原块", () => {
    const element = el("<p>abcd</p>")
    const plan = createCutPlan(element)!
    expect(sliceBlock(element, plan, 2, 2)).toBeNull()
    expect(sliceBlock(element, plan, 3, 1)).toBeNull()
    expect(sliceBlock(element, plan, 0, plan.count)?.outerHTML).toBe(
      "<p>abcd</p>"
    )
  })

  it("不改动源元素", () => {
    const element = el("<p>abcdef</p>")
    const plan = createCutPlan(element)!
    sliceBlock(element, plan, 0, 3)
    sliceBlock(element, plan, 3, plan.count)
    expect(element.outerHTML).toBe("<p>abcdef</p>")
  })
})
