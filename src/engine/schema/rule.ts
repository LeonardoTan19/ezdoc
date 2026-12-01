/**
 * TS mirror of `RuleConfig`.
 *
 * Hand-written rather than generated: these types are compile-time annotations
 * only, with no runtime validation (structure and value checks live in Rust via
 * `engine.validateRule` / `engine.parseRuleYaml`). Keep in sync with
 * `src-tauri/crates/ezdoc-rules/src/rule.rs`, the same convention as the
 * `Request` mirror in `host/engine-client.ts`.
 */

/** CSS length: `0` or a unit-bearing string (`16pt`, `2em`). */
export type CssLength = string | 0

/** Paragraph spacing: empty string (none), `0`, a CSS length, or a line count like `2lines`. */
export type CssParagraphSpacing = string | 0

/** Line height: a unitless numeric string or a CSS length. */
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
   * Heading numbering template, e.g. `{zhHansIndex}、`. An explicit `null` means
   * this level is unnumbered, unlike an omitted field, which inherits its parent.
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
  /** Characters per line (CJK grid); when set, spacing follows the text-block width. */
  charsPerLine?: number | null
}

export interface ContentItemConfig {
  fonts: TextFontConfig
  style: TextStyleConfig
  paragraph: ParagraphConfig
}

/** `body` + `h1`–`h4` required; other levels (`h5`, custom keys) use the index signature. */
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

/** Vertical and horizontal positions share a shape but differ in allowed values. */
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
  /** When present, overrides `content.hN.style.index` at the same level. */
  headingStyles?: Record<string, string>
}

export interface EditorSettings {
  fontSize: number
  /** Editor body font stack; when omitted, the user's saved setting is kept. */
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
