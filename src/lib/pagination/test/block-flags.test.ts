import { describe, expect, it } from "vitest"

import { deriveBlockFlags } from "../block-flags"

const H1 = { forcesBreakBefore: true, splittable: false }
const ORDINARY = { forcesBreakBefore: false, splittable: true }

describe("deriveBlockFlags", () => {
  it("H1 强制换页且不可切分，带属性也识别", () => {
    expect(deriveBlockFlags(["<h1>标题</h1>", '<h1 id="a">标题</h1>'])).toEqual(
      [H1, H1]
    )
  })

  it("其余块可切分且不强制换页，文本里的 h1 不误判", () => {
    expect(
      deriveBlockFlags([
        "<p>正文</p>",
        "<h2>二级</h2>",
        "<table><tr><td>x</td></tr></table>",
        "<p>用 h1 表示标题</p>",
      ])
    ).toEqual([ORDINARY, ORDINARY, ORDINARY, ORDINARY])
  })

  it("空输入返回空数组", () => {
    expect(deriveBlockFlags([])).toEqual([])
  })
})
