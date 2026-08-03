/**
 * 从块 HTML 推导分页属性。纯字符串判断，不碰 DOM。
 */

import type { BlockFlags } from "./types"

/**
 * H1 既强制换页也不允许切分：标题跨页会把编号与正文拆到两页上。
 * 用正则而非解析，是因为块 HTML 由引擎生成，标签形态可控，
 * 且这个判断在每次分页里对每块都要跑一遍。
 */
function isH1Block(block: string): boolean {
  return /<h1(\s|>)/.test(block)
}

export function deriveBlockFlags(blocks: readonly string[]): BlockFlags[] {
  return blocks.map((block) => {
    const h1 = isH1Block(block)
    return { forcesBreakBefore: h1, splittable: !h1 }
  })
}
