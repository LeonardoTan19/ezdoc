/**
 * Font-family presets for the settings form: CSS stacks for rule fields and the editor.
 */

export interface FontPreset {
  /** Stable id, also the i18n key suffix under `fontPreset.`. */
  id: string
  /** The full CSS font stack written into the field. */
  stack: string
}

/** Chinese (CJK) stacks — used by cjkFamily, cnQuoteFamily, cnBookTitleFamily. */
export const CJK_FONT_PRESETS: FontPreset[] = [
  {
    id: "fangsong",
    stack: "仿宋_GB2312, 仿宋, FangSong, FangSong_GB2312, STFangsong, serif",
  },
  {
    id: "heiti",
    stack: "黑体, SimHei, STHeiti, Microsoft YaHei, sans-serif",
  },
  {
    id: "kaiti",
    stack: "楷体_GB2312, 楷体, KaiTi, KaiTi_GB2312, STKaiti, serif",
  },
  {
    id: "xiaobiaosong",
    stack:
      "方正小标宋_GBK, 方正小标宋简体, FZXiaoBiaoSong-B05, 黑体, SimHei, STHeiti, sans-serif",
  },
  {
    id: "songti",
    stack: "宋体, SimSun, Songti SC, STSong, serif",
  },
]

/** Latin stacks — used by latinFamily. */
export const LATIN_FONT_PRESETS: FontPreset[] = [
  { id: "timesNewRoman", stack: "Times New Roman, serif" },
  { id: "arial", stack: "Arial, Helvetica, sans-serif" },
  { id: "georgia", stack: "Georgia, serif" },
  { id: "courier", stack: "Courier New, Courier, monospace" },
]

/**
 * Monospace-first stacks for the Markdown editor text, with a CJK fallback appended.
 */
export const EDITOR_FONT_PRESETS: FontPreset[] = [
  {
    id: "sarasaTerm",
    stack: "Sarasa Term SC, Sarasa Mono SC, monospace",
  },
  {
    id: "jetbrainsMono",
    stack: "JetBrains Mono, 微软雅黑, Microsoft YaHei, monospace",
  },
  {
    id: "firaCode",
    stack: "Fira Code, 微软雅黑, Microsoft YaHei, monospace",
  },
  {
    id: "cascadiaCode",
    stack: "Cascadia Code, Consolas, 微软雅黑, Microsoft YaHei, monospace",
  },
  {
    id: "sourceHanSans",
    stack:
      "Source Han Sans SC, Noto Sans CJK SC, 思源黑体, 微软雅黑, Microsoft YaHei, sans-serif",
  },
  {
    id: "editorSongti",
    stack: "宋体, SimSun, Songti SC, STSong, serif",
  },
]

/** Field-name suffixes that hold a font stack, mapped to their preset list. */
const PRESETS_BY_FIELD: Record<string, FontPreset[]> = {
  latinFamily: LATIN_FONT_PRESETS,
  cjkFamily: CJK_FONT_PRESETS,
  cnQuoteFamily: CJK_FONT_PRESETS,
  cnBookTitleFamily: CJK_FONT_PRESETS,
}

/** Presets for a path's last segment, or null when the field is not a font stack. */
export function presetsForPath(path: string): FontPreset[] | null {
  const lastSegment = path.split(".").pop() ?? ""
  return PRESETS_BY_FIELD[lastSegment] ?? null
}

/** Normalize for comparison: collapse whitespace after commas, trim, lowercase. */
function normalizeStack(stack: string): string {
  return stack
    .split(",")
    .map((part) => part.trim().toLowerCase())
    .filter((part) => part.length > 0)
    .join(",")
}

/** The preset whose stack equals `value`, or null when the value is custom. */
export function matchPreset(
  presets: FontPreset[],
  value: string
): FontPreset | null {
  const normalized = normalizeStack(value)
  return presets.find((p) => normalizeStack(p.stack) === normalized) ?? null
}
