/**
 * Document word and character counts.
 *
 * Lifted out of the doc-store selector, which ran on every store notification
 * while a single keypress triggers several sets, rescanning the full text each
 * time.
 *
 * A single pass replaces the match-and-allocate reference approach, which
 * allocated an array element per Chinese character and per word.
 */

const IMAGE_RE = /!\[.*?\]\(.*?\)/g
const LINK_RE = /\[(.*?)\]\(.*?\)/g
const MARKUP_RE = /[#*_`~]/g

/** Strip images, reduce links to their text, and drop inline markup. */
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
 * Chinese counts per character and Latin per word; the two are added.
 *
 * Chinese characters are transparent to Latin word breaks: a Chinese character
 * between two letters still joins them into one word, because the reference
 * counts after stripping Chinese first.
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
      continue // Transparent: does not break the current word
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
