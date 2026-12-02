import { describe, expect, it } from "vitest"
import { countChars, countWords } from "../text-stats"

/**
 * Straightforward per-call regex reference implementation. The single-pass
 * version must match it byte for byte, or the status bar numbers drift silently.
 */
function referenceCountWords(text: string): number {
  if (!text) return 0
  const plainText = text
    .replace(/!\[.*?\]\(.*?\)/g, "")
    .replace(/\[(.*?)\]\(.*?\)/g, "$1")
    .replace(/[#*_`~]/g, "")
    .trim()
  const chineseChars = plainText.match(/[一-龥]/g) || []
  const textWithoutChinese = plainText.replace(/[一-龥]/g, "")
  const englishWords = textWithoutChinese.match(/[a-zA-Z0-9]+/g) || []
  return chineseChars.length + englishWords.length
}

const CASES: Array<[string, string]> = [
  ["空串", ""],
  ["纯中文", "这是一份公文正文。"],
  ["纯英文", "hello world foo"],
  ["中英混排", "本文档 uses GB/T 9704 标准"],
  // Chinese is transparent to Latin word breaks: the reference strips Chinese first,
  // joining the letters
  ["中文夹在字母中间", "ab中cd"],
  ["数字与字母相连", "abc123 456def"],
  ["标点分隔", "a,b;c.d!e?f"],
  ["行内标记", "**加粗** 和 *斜体* 与 `code` 还有 ~~删除~~"],
  ["标题井号", "# 一级标题\n## 二级标题"],
  ["链接压成文字", "见 [参考文档](https://example.com/a-b-c) 一节"],
  ["图片整体剥除", "![alt text](https://example.com/img.png) 图一"],
  ["图片与链接混排", "![a](b.png)[真实文字](c.html)"],
  ["下划线连接的标识符", "snake_case_name"],
  ["首尾空白", "   \n  正文  \n  "],
  ["多行段落", "第一段文字\n\n第二段 with english\n\n第三段"],
  ["中日韩以外字符", "café naïve"],
  ["全角标点", "他说：“你好，世界。”"],
  ["空白与换行混合", "a\tb\nc\r\nd"],
]

describe("countWords", () => {
  it.each(CASES)(
    "matches the reference implementation: %s",
    (_label, input) => {
      expect(countWords(input)).toBe(referenceCountWords(input))
    }
  )

  it("counts Chinese per character and Latin per word", () => {
    expect(countWords("你好世界")).toBe(4)
    expect(countWords("hello world")).toBe(2)
    expect(countWords("你好 hello")).toBe(3)
  })

  it("does not break a Latin word at a Chinese character", () => {
    expect(countWords("ab中cd")).toBe(2) // 1 Chinese character + 1 word
  })

  it("returns 0 for an empty string", () => {
    expect(countWords("")).toBe(0)
  })
})

describe("countChars", () => {
  it("returns the raw character count without stripping", () => {
    expect(countChars("")).toBe(0)
    expect(countChars("**abc**")).toBe(7)
    expect(countChars("你好")).toBe(2)
  })
})
