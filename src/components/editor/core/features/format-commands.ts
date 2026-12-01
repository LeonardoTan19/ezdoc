import { EditorView } from "@codemirror/view"

export type FormatAction =
  "bold" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "body" | "ul" | "ol"

type ChangeSpec = { from: number; to?: number; insert?: string }

/** Toggles bold: wrap or unwrap the selection, or insert `****` with the cursor inside. */
export function toggleBold(view: EditorView): boolean {
  const { state } = view
  const { from, to } = state.selection.main

  if (from === to) {
    view.dispatch({
      changes: { from, insert: "****" },
      selection: { anchor: from + 2 },
    })
    return true
  }

  const selected = state.sliceDoc(from, to)
  const isBold =
    selected.startsWith("**") && selected.endsWith("**") && selected.length >= 4

  if (isBold) {
    view.dispatch({
      changes: { from, to, insert: selected.slice(2, -2) },
    })
  } else {
    view.dispatch({
      changes: { from, to, insert: `**${selected}**` },
    })
  }
  return true
}

/** Toggles a heading level across every line the selection touches. */
export function toggleHeading(view: EditorView, level: number): boolean {
  const { state } = view
  const { from, to } = state.selection.main
  const prefix = "#".repeat(level) + " "
  const changes: ChangeSpec[] = []

  const startLine = state.doc.lineAt(from)
  const endLine = state.doc.lineAt(to)

  for (let no = startLine.number; no <= endLine.number; no++) {
    const line = state.doc.line(no)
    const m = line.text.match(/^(#{1,6})\s/)
    if (m && m[1].length === level) {
      changes.push({ from: line.from, to: line.from + m[0].length })
    } else if (m) {
      changes.push({
        from: line.from,
        to: line.from + m[0].length,
        insert: prefix,
      })
    } else {
      changes.push({ from: line.from, insert: prefix })
    }
  }

  if (changes.length === 0) return false
  view.dispatch({ changes })
  return true
}

/** Strips heading prefixes from the selected lines, turning them into body paragraphs. */
export function toggleParagraph(view: EditorView): boolean {
  const { state } = view
  const { from, to } = state.selection.main
  const changes: ChangeSpec[] = []

  const startLine = state.doc.lineAt(from)
  const endLine = state.doc.lineAt(to)

  for (let no = startLine.number; no <= endLine.number; no++) {
    const line = state.doc.line(no)
    const m = line.text.match(/^(#{1,6})\s/)
    if (m) {
      changes.push({ from: line.from, to: line.from + m[0].length })
    }
  }

  if (changes.length === 0) return false
  view.dispatch({ changes })
  return true
}

/** Toggles a `- ` bullet prefix across every line the selection touches. */
export function toggleUnorderedList(view: EditorView): boolean {
  const { state } = view
  const { from, to } = state.selection.main
  const changes: ChangeSpec[] = []

  const startLine = state.doc.lineAt(from)
  const endLine = state.doc.lineAt(to)

  for (let no = startLine.number; no <= endLine.number; no++) {
    const line = state.doc.line(no)
    const m = line.text.match(/^-\s/)
    if (m) {
      changes.push({ from: line.from, to: line.from + m[0].length })
    } else {
      changes.push({ from: line.from, insert: "- " })
    }
  }

  if (changes.length === 0) return false
  view.dispatch({ changes })
  return true
}

/** Toggles a numbered prefix across the selected lines, numbering them in order. */
export function toggleOrderedList(view: EditorView): boolean {
  const { state } = view
  const { from, to } = state.selection.main
  const changes: ChangeSpec[] = []

  const startLine = state.doc.lineAt(from)
  const endLine = state.doc.lineAt(to)

  let counter = 1
  for (let no = startLine.number; no <= endLine.number; no++) {
    const line = state.doc.line(no)
    const m = line.text.match(/^\d+\.\s/)
    if (m) {
      changes.push({ from: line.from, to: line.from + m[0].length })
    } else {
      changes.push({ from: line.from, insert: `${counter}. ` })
      counter++
    }
  }

  if (changes.length === 0) return false
  view.dispatch({ changes })
  return true
}

/** Dispatches a toolbar format action; callers reach this through CodeMirrorHandle. */
export function executeFormat(view: EditorView, action: FormatAction): boolean {
  switch (action) {
    case "bold":
      return toggleBold(view)
    case "h1":
      return toggleHeading(view, 1)
    case "h2":
      return toggleHeading(view, 2)
    case "h3":
      return toggleHeading(view, 3)
    case "h4":
      return toggleHeading(view, 4)
    case "h5":
      return toggleHeading(view, 5)
    case "h6":
      return toggleHeading(view, 6)
    case "body":
      return toggleParagraph(view)
    case "ul":
      return toggleUnorderedList(view)
    case "ol":
      return toggleOrderedList(view)
  }
}
