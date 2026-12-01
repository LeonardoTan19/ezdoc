/**
 * `RuleConfig` 的 TS 镜像。
 *
 * 手写而非生成：这些类型只在编辑期标注用，运行时不做校验（结构/值级校验只有
 * Rust 一份，经 `engine.validateRule` / `engine.parseRuleYaml`）。改
 * `src-tauri/crates/ezdoc-rules/src/rule.rs` 就要同步这里——与
 * `host/engine-client.ts` 里 `Request` 的镜像同一个约定。
 */

/** CSS 长度：`0` 或带单位的字符串（`16pt`、`2em`）。 */
export type CssLength = string | 0

/** 段间距：空串（无间距）、`0`、CSS 长度，或 `2lines` 这类行数。 */
export type CssParagraphSpacing = string | 0

/** 行高：无单位数字字符串或 CSS 长度。 */
export type CssLineHeight = string

export type CssColor = string

export type FontWeight = 100 | 200 | 300 | 400 | 500 | 600 | 700 | 800 | 900

export type TextAlign = "left" | "center" | "right" | "justify"

export type EnterStyle = "paragraph" | "lineBreak"

export type NumberStyle = "arabic" | "roman" | "zhHans" | "zhHant"

export type PageOrientation = "portrait" | "landscape"

export type PaginationVerticalAnchor = "top" | "bottom"

export type PaginationHorizontalAnchor =
  "left" | "center" | "right" | "outside" | "inside"

export interface TextFontConfig {
  latinFamily: string
  cjkFamily: string
  cnQuoteFamily?: string
  cnBookTitleFamily?: string
}

export interface TextStyleColors {
  text: CssColor
  background: CssColor
}

export interface TextStyleConfig {
  size: CssLength
  weight: FontWeight
  colors: TextStyleColors
  /**
   * 标题编号模板，如 `{zhHansIndex}、`。规则里显式写 `null` 表示「该级不编号」，
   * 与省略字段（未设置，沿用上级）不同。
   */
  index?: string | null
}

export interface ParagraphSpacingConfig {
  lineHeight: CssLineHeight
  before: CssParagraphSpacing
  after: CssParagraphSpacing
}

export interface ParagraphConfig {
  align: TextAlign
  indent: CssLength
  spacing: ParagraphSpacingConfig
  /** 每行字数（CJK 字格）。设置后按版心宽度算字距；省略则自然换行。 */
  charsPerLine?: number | null
}

export interface ContentItemConfig {
  fonts: TextFontConfig
  style: TextStyleConfig
  paragraph: ParagraphConfig
}

/** `body` + `h1`–`h4` 必需；其余标题层级（`h5`、自定义键）走索引签名。 */
export interface ContentConfig {
  body: ContentItemConfig
  h1: ContentItemConfig
  h2: ContentItemConfig
  h3: ContentItemConfig
  h4: ContentItemConfig
  [level: string]: ContentItemConfig
}

export interface PageDimensions {
  width: CssLength
  height: CssLength
}

export interface PageMargins {
  top: CssLength
  right: CssLength
  bottom: CssLength
  left: CssLength
}

export interface PageConfig {
  orientation: PageOrientation
  dimensions: PageDimensions
  margins: PageMargins
}

export interface PaginationStyleColors {
  text: CssColor
}

export interface PaginationStyleConfig {
  fonts: TextFontConfig
  size: CssLength
  weight: FontWeight
  colors: PaginationStyleColors
}

/** 垂直与水平位置形状相同、取值域不同（见对应锚点类型）。 */
export interface PaginationAnchorConfig {
  anchor: string
  offset: CssLength
}

export interface PaginationPositionConfig {
  vertical: PaginationAnchorConfig
  horizontal: PaginationAnchorConfig
}

export interface PaginationConfig {
  enabled: boolean
  format: string
  numberStyle?: NumberStyle
  style: PaginationStyleConfig
  position: PaginationPositionConfig
}

export interface ParserConfig {
  html: boolean
  enterStyle: EnterStyle
  linkify: boolean
  typographer: boolean
  headingNumbering: boolean
  disabledSyntax: string[]
  localStyleAliases: Record<string, string>
  /** 存在时覆盖同级 `content.hN.style.index`。 */
  headingStyles?: Record<string, string>
}

export interface EditorSettings {
  fontSize: number
  /** 编辑器正文字体栈；省略时沿用用户已存的设置。 */
  fontFamily?: string
  lineNumbers: boolean
  wordWrap: boolean
  tabSize: number
}

export interface PreviewSettings {
  zoom: number
}

export interface AutoSaveConfig {
  enabled: boolean
  interval: number
}

export interface RuleConfig {
  name: string
  version: string
  description?: string
  content: ContentConfig
  page: PageConfig
  pagination?: PaginationConfig
  parser: ParserConfig
  editor?: EditorSettings
  preview?: PreviewSettings
  autoSave?: AutoSaveConfig
}
