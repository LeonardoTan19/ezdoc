import type { EditorState, Range } from "@codemirror/state"
import {
  Decoration,
  EditorView,
  ViewPlugin,
  type DecorationSet,
  type ViewUpdate,
} from "@codemirror/view"

/**
 * `::: <descriptor>` containers nest, and the source should show that nesting.
 * Each `:::` line opens a level and a bare `:::` closes it; every line inside
 * is indented by its depth so a nested container reads as a block.
 */
const OPEN = /^\s*:::\s+\S/
const CLOSE = /^\s*:::\s*$/
const INDENT_STEP_EM = 1.4
const MAX_DEPTH = 8
const DEPTH_COLORS = 5

/** The `:::` token takes a colour per nesting level, the descriptor stays grey. */
function sugarToken(depth: number): Decoration {
  return Decoration.mark({
    class: `cm-md-sugar-token cm-md-sugar-depth-${depth % DEPTH_COLORS}`,
  })
}

const sugarDescriptor = Decoration.mark({ class: "cm-md-sugar-desc" })

function lineIndent(depth: number): Decoration {
  return Decoration.line({
    class: "cm-md-sugar",
    attributes: {
      style: `--cm-sugar-indent: ${(Math.min(depth, MAX_DEPTH) * INDENT_STEP_EM).toFixed(2)}em`,
    },
  })
}

function buildDecorations(state: EditorState): DecorationSet {
  const decorations: Range<Decoration>[] = []
  let depth = 0

  for (let n = 1; n <= state.doc.lines; n += 1) {
    const line = state.doc.line(n)
    const isClose = CLOSE.test(line.text) && depth > 0
    if (isClose) depth -= 1

    if (depth > 0) {
      decorations.push(lineIndent(depth).range(line.from))
    }

    const isOpen = OPEN.test(line.text)
    if (isOpen || isClose) {
      const start = line.from + line.text.indexOf(":::")
      const end = Math.min(start + 3, line.to)
      decorations.push(sugarToken(depth).range(start, end))
      if (isOpen && end < line.to) {
        decorations.push(sugarDescriptor.range(end, line.to))
      }
    }

    if (isOpen) depth += 1
  }

  return Decoration.set(decorations, true)
}

class SugarIndentPlugin {
  decorations: DecorationSet

  constructor(view: EditorView) {
    this.decorations = buildDecorations(view.state)
  }

  update(update: ViewUpdate): void {
    if (update.docChanged) {
      this.decorations = buildDecorations(update.state)
    }
  }
}

export const sugarIndentExtension = ViewPlugin.fromClass(SugarIndentPlugin, {
  decorations: (plugin) => plugin.decorations,
})
