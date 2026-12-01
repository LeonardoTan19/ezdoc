/**
 * Rule field-tree descriptors and types.
 *
 * The structure itself comes from Rust (`ezdoc-rules/src/schema.rs` via
 * `engine.schema()`); the frontend keeps no second schema and does not depend on
 * zod, so this file is types only.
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
 * Control type for leaf fields; everything except `object` renders as an input.
 *
 * Mirrors the serde representation of Rust `SchemaFieldType`.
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

/** Description of one field (or group); `path` is the dot-separated absolute model path. */
export interface SchemaFieldDescriptor {
  path: string
  fieldType: SchemaFieldType
  /** False when the model may omit it (optional field or one with a default). */
  required: boolean
  defaultValue?: unknown
  enumValues?: string[]
  children?: SchemaFieldDescriptor[]
  /** `content` allows arbitrary heading levels: unknown keys resolve via `catchallDescriptor`. */
  hasCatchall?: boolean
  catchallDescriptor?: SchemaFieldDescriptor
}
