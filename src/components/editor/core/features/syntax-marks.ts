import { syntaxTree } from "@codemirror/language"
import type { EditorState, Range } from "@codemirror/state"
import {
  Decoration,
  EditorView,
  ViewPlugin,
  type DecorationSet,
  type ViewUpdate,
} from "@codemirror/view"

/**
 * Inline Markdown delimiters (`#`, `**`, `>`, `-`, backticks …) are syntax,
 * not prose. Dimming them keeps the text readable at a glance and stops a
 * bold run from turning its own asterisks bold.
 */
const MARK_NODES = new Set([
  "EmphasisMark",
  "StrikethroughMark",
  "StrongEmphasisMark",
  "HeaderMark",
  "QuoteMark",
  "ListMark",
  "LinkMark",
  "CodeMark",
])

const markDecoration = Decoration.mark({ class: "cm-md-mark" })
const blankLineDecoration = Decoration.line({ class: "cm-md-blank" })

function decorationsFor(
  state: EditorState,
  ranges: readonly { from: number; to: number }[]
): DecorationSet {
  const decorations: Range<Decoration>[] = []
  for (const { from, to } of ranges) {
    syntaxTree(state).iterate({
      from,
      to,
      enter: (node) => {
        if (MARK_NODES.has(node.name)) {
          decorations.push(markDecoration.range(node.from, node.to))
        }
      },
    })
    // Empty lines only separate blocks; shrinking them keeps the document
    // compact without touching the rhythm of written paragraphs.
    const lastLine = state.doc.lineAt(to).number
    for (let n = state.doc.lineAt(from).number; n <= lastLine; n++) {
      const line = state.doc.line(n)
      if (line.text.length === 0) {
        decorations.push(blankLineDecoration.range(line.from))
      }
    }
  }
  return Decoration.set(decorations, true)
}

class SyntaxMarkPlugin {
  decorations: DecorationSet

  constructor(view: EditorView) {
    this.decorations = decorationsFor(view.state, view.visibleRanges)
  }

  update(update: ViewUpdate): void {
    if (update.docChanged || update.viewportChanged) {
      this.decorations = decorationsFor(update.state, update.view.visibleRanges)
    }
  }
}

export const syntaxMarksExtension = ViewPlugin.fromClass(SyntaxMarkPlugin, {
  decorations: (plugin) => plugin.decorations,
})
