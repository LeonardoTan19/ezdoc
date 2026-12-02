import {
  foldGutter,
  foldKeymap,
  foldService,
  syntaxTree,
} from "@codemirror/language"
import type { EditorState, Extension } from "@codemirror/state"
import { keymap } from "@codemirror/view"

/**
 * Heading folding driven by the syntax tree rather than by line numbers:
 * the section of a heading ends at the next heading of the same or a higher
 * level, and CodeMirror maps that range through edits, so typing above a
 * folded heading keeps it folded.
 */
const HEADING_NODE = /^(?:ATX|Setext)Heading([1-6])$/

function levelOf(nodeName: string): number {
  const match = HEADING_NODE.exec(nodeName)
  return match ? Number(match[1]) : 0
}

interface Heading {
  from: number
  to: number
  level: number
}

/** The heading node that starts exactly at `lineStart`, if the line is one. */
function headingAt(state: EditorState, lineStart: number): Heading | null {
  if (state.doc.length === 0) return null
  let heading: Heading | null = null
  syntaxTree(state).iterate({
    from: lineStart,
    to: Math.min(lineStart + 1, state.doc.length),
    enter(node) {
      const level = levelOf(node.name)
      if (level > 0 && node.from === lineStart) {
        heading = { from: node.from, to: node.to, level }
        return false
      }
      return undefined
    },
  })
  return heading
}

/** Offset of the newline that closes the last line before the next heading. */
function sectionEnd(state: EditorState, heading: Heading): number {
  const tree = syntaxTree(state)
  let end = state.doc.length
  tree.iterate({
    from: heading.to,
    to: state.doc.length,
    enter(node) {
      const level = levelOf(node.name)
      if (node.from > heading.to && level > 0 && level <= heading.level) {
        end = node.from - 1
        return false
      }
      return undefined
    },
  })
  return end
}

const headingFoldService = foldService.of((state, lineStart) => {
  const heading = headingAt(state, lineStart)
  if (!heading) return null
  const to = sectionEnd(state, heading)
  // A heading with nothing under it has no section to hide.
  return to > heading.to ? { from: heading.to, to } : null
})

export const headingFoldExtension: Extension = [
  headingFoldService,
  foldGutter({ openText: "▾", closedText: "▸" }),
  keymap.of(foldKeymap),
]
