import { HighlightStyle, syntaxHighlighting } from "@codemirror/language"
import { tags } from "@lezer/highlight"
import type { Extension } from "@codemirror/state"

/**
 * Reading-first palette: body text keeps the editor colour, while headings,
 * emphasis and code carry the weight. Syntax delimiters are dimmed by
 * `syntax-marks.ts`, never by this style sheet, so a whole paragraph is never
 * repainted because of one marker.
 */
const markdownHighlightStyle = HighlightStyle.define([
  { tag: tags.heading5, color: "var(--muted-foreground)" },
  { tag: tags.heading6, color: "var(--muted-foreground)" },
  { tag: tags.strong, fontWeight: "600" },
  { tag: tags.emphasis, fontStyle: "italic" },
  {
    tag: tags.strikethrough,
    textDecoration: "line-through",
    color: "var(--muted-foreground)",
  },
  {
    tag: tags.monospace,
    color: "var(--foreground)",
    backgroundColor: "color-mix(in oklab, var(--muted) 80%, transparent)",
    borderRadius: "3px",
    padding: "0.05em 0.28em",
  },
  { tag: tags.url, color: "var(--primary)" },
  { tag: tags.link, color: "var(--primary)" },
  { tag: tags.labelName, color: "var(--muted-foreground)" },
  { tag: tags.string, color: "var(--muted-foreground)" },
  { tag: tags.escape, color: "var(--muted-foreground)" },
  { tag: tags.contentSeparator, color: "var(--border)" },
  { tag: tags.quote, color: "var(--muted-foreground)" },
  { tag: tags.processingInstruction, color: "var(--muted-foreground)" },
])

export const syntaxHighlightingExtension: Extension = syntaxHighlighting(
  markdownHighlightStyle
)
