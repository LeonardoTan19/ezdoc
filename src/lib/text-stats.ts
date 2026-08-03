/**
 * 文档字数统计。
 *
 * 从 doc-store 的 selector 里搬出来：selector 会在每次 store 通知时执行，
 * 而一次按键会产生多次 set，等于每按一个键就全文扫好几遍。
 *
 * 计数走单趟扫描而不是 match 建数组：原实现要为每个中文字符和每个单词各分配
 * 一个数组元素，长文档下纯属浪费。
 */

const IMAGE_RE = /!\[.*?\]\(.*?\)/g
const LINK_RE = /\[(.*?)\]\(.*?\)/g
const MARKUP_RE = /[#*_`~]/g

/** 剥掉图片、把链接压成其文字、去掉行内标记符号。 */
function toPlainText(markdown: string): string {
  return markdown
    .replace(IMAGE_RE, "")
    .replace(LINK_RE, "$1")
    .replace(MARKUP_RE, "")
    .trim()
}

function isChinese(code: number): boolean {
  return code >= 0x4e00 && code <= 0x9fa5
}

function isAlnum(code: number): boolean {
  return (
    (code >= 48 && code <= 57) || // 0-9
    (code >= 65 && code <= 90) || // A-Z
    (code >= 97 && code <= 122) // a-z
  )
}

/**
 * 中文按字计、西文按词计，两者相加。
 *
 * 中文字符对西文断词是**透明**的：`ab中cd` 算一个词，因为原实现先抽走中文
 * 再断词，两段字母会接在一起。
 */
export function countWords(markdown: string): number {
  if (!markdown) return 0
  const text = toPlainText(markdown)

  let chinese = 0
  let words = 0
  let inWord = false

  for (let i = 0; i < text.length; i += 1) {
    const code = text.charCodeAt(i)
    if (isChinese(code)) {
      chinese += 1
      continue // 透明：不打断当前词
    }
    if (isAlnum(code)) {
      if (!inWord) {
        words += 1
        inWord = true
      }
      continue
    }
    inWord = false
  }

  return chinese + words
}

export function countChars(markdown: string): number {
  return markdown.length
}
