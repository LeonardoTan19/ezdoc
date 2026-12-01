/**
 * 规则的字段树描述与类型。
 *
 * 结构本身由 Rust 提供（`ezdoc-rules/src/schema.rs`，经 `engine.schema()` 拿
 * 到），前端不再维护第二份 schema，也不再依赖 zod：这里只有类型。
 */

export type {
  AutoSaveConfig,
  ContentConfig,
  ContentItemConfig,
  CssColor,
  CssLength,
  CssLineHeight,
  CssParagraphSpacing,
  EditorSettings,
  EnterStyle,
  FontWeight,
  NumberStyle,
  PageConfig,
  PageDimensions,
  PageMargins,
  PageOrientation,
  PaginationAnchorConfig,
  PaginationConfig,
  PaginationHorizontalAnchor,
  PaginationPositionConfig,
  PaginationStyleColors,
  PaginationStyleConfig,
  PaginationVerticalAnchor,
  ParagraphConfig,
  ParagraphSpacingConfig,
  ParserConfig,
  PreviewSettings,
  RuleConfig,
  TextAlign,
  TextFontConfig,
  TextStyleColors,
  TextStyleConfig,
} from "./rule"

/**
 * 叶子字段的控件类型；`object` 之外的都直接渲染成输入控件。
 *
 * 与 Rust `SchemaFieldType` 的 serde 表示一一对应。
 */
export type SchemaFieldType =
  | "string"
  | "number"
  | "boolean"
  | "enum"
  | "cssLength"
  | "cssColor"
  | "fontWeight"
  | "object"
  | "array"
  | "record"
  | "unknown"

/** 一个字段（或一组字段）的描述；`path` 是点分的绝对模型路径。 */
export interface SchemaFieldDescriptor {
  path: string
  fieldType: SchemaFieldType
  /** 模型里可以省略即为 false（可选字段或带默认值）。 */
  required: boolean
  defaultValue?: unknown
  enumValues?: string[]
  children?: SchemaFieldDescriptor[]
  /** `content` 允许任意标题层级：未知键按 `catchallDescriptor` 解析。 */
  hasCatchall?: boolean
  catchallDescriptor?: SchemaFieldDescriptor
}
