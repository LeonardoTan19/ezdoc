import { Compartment, EditorState, type Extension } from "@codemirror/state"
import { EditorView, lineNumbers } from "@codemirror/view"
import { indentUnit } from "@codemirror/language"
import type { EditorSettings } from "@/stores/settings-store"
import { lineWrapCompartment } from "./line-wrap"

/**
 * Live-reconfigurable editor settings, driven by the settings-store.
 *
 * Each user-tunable option lives in its own Compartment so the settings window
 * can reconfigure a running EditorView without rebuilding the whole state.
 * (Line wrapping keeps its dedicated compartment in `line-wrap.ts`.)
 */

export const fontSizeCompartment = new Compartment()
export const fontFamilyCompartment = new Compartment()
export const lineNumbersCompartment = new Compartment()
export const tabSizeCompartment = new Compartment()

/**
 * Default editor stack: a Chinese serif that mirrors the document the preview
 * renders, with the quote face first so `“ ”` stay upright instead of picking
 * up the Latin font's slanted glyphs.
 */
export const DEFAULT_EDITOR_FONT_STACK =
  '"EZDoc Quote", ui-serif, Georgia, Cambria, "Times New Roman", "Songti SC", "SimSun", "Noto Serif CJK SC", "Source Han Serif SC", serif'

/**
 * Structural theme: rhythm, gutters and selection. Colours come from the
 * design tokens so light and dark stay in step with the rest of the UI.
 */
export const editorBaseTheme: Extension = EditorView.theme({
  "&": {
    backgroundColor: "var(--background)",
    color: "var(--foreground)",
  },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": {
    fontFamily: DEFAULT_EDITOR_FONT_STACK,
    lineHeight: "1.8",
  },
  ".cm-content": {
    padding: "22px 0 48px",
    caretColor: "var(--primary)",
  },
  ".cm-line": { padding: "0 26px" },
  ".cm-cursor, .cm-dropCursor": {
    borderLeft: "2px solid var(--primary)",
  },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection":
    {
      backgroundColor: "color-mix(in oklab, var(--primary) 18%, transparent)",
    },
  ".cm-gutters": {
    backgroundColor: "transparent",
    borderRight: "none",
    color: "color-mix(in oklab, var(--muted-foreground) 70%, transparent)",
  },
  ".cm-lineNumbers": {
    fontFamily: "var(--font-mono)",
    fontSize: "0.7em",
  },
  ".cm-lineNumbers .cm-gutterElement": {
    padding: "0 10px 0 16px",
    minWidth: "0",
    fontVariantNumeric: "tabular-nums",
  },
  ".cm-activeLine": {
    backgroundColor: "color-mix(in oklab, var(--foreground) 3%, transparent)",
  },
  ".cm-activeLineGutter": {
    backgroundColor: "transparent",
    color: "var(--foreground)",
  },
  ".cm-matchingBracket, .cm-selectionMatch": {
    backgroundColor: "color-mix(in oklab, var(--primary) 14%, transparent)",
    outline: "none",
  },
})

/** A theme that only sets the editor font size (px). */
function fontSizeTheme(fontSize: number): Extension {
  return EditorView.theme({
    "&": { fontSize: `${fontSize}px` },
  })
}

export function fontSizeExtension(fontSize: number): Extension {
  return fontSizeCompartment.of(fontSizeTheme(fontSize))
}

/**
 * A theme that only sets the editor font family.
 *
 * The stack goes on `.cm-scroller` because CodeMirror's baseTheme pins
 * `font-family: monospace` there; a rule on the wrapper alone would be
 * shadowed. Content and gutters inherit from the scroller, so one rule covers
 * both. An empty stack yields no rule at all, leaving the baseTheme default.
 */
function fontFamilyTheme(fontFamily: string): Extension {
  const stack = fontFamily.trim()
  if (stack === "") return []
  return EditorView.theme({
    ".cm-scroller": { fontFamily: stack },
  })
}

export function fontFamilyExtension(fontFamily: string): Extension {
  return fontFamilyCompartment.of(fontFamilyTheme(fontFamily))
}

export function lineNumbersExtension(enabled: boolean): Extension {
  return lineNumbersCompartment.of(enabled ? lineNumbers() : [])
}

/**
 * A tab size of 0 makes CodeMirror's column arithmetic divide by zero
 * (`countColumn` computes `n % tabSize`), so clamp before it reaches either
 * `EditorState.tabSize` or the indent unit.
 */
function tabSizeConfig(tabSize: number): Extension[] {
  const size = Math.max(1, tabSize)
  return [EditorState.tabSize.of(size), indentUnit.of(" ".repeat(size))]
}

export function tabSizeExtension(tabSize: number): Extension {
  return tabSizeCompartment.of(tabSizeConfig(tabSize))
}

/**
 * Apply changed editor settings to a live view. Only reconfigures the
 * compartments whose value actually changed to avoid redundant dispatches.
 */
export function applyEditorSettings(
  view: EditorView,
  prev: EditorSettings | null,
  next: EditorSettings
): void {
  const effects = []

  if (!prev || prev.fontSize !== next.fontSize) {
    effects.push(fontSizeCompartment.reconfigure(fontSizeTheme(next.fontSize)))
  }
  if (!prev || prev.fontFamily !== next.fontFamily) {
    effects.push(
      fontFamilyCompartment.reconfigure(fontFamilyTheme(next.fontFamily))
    )
  }
  if (!prev || prev.lineNumbers !== next.lineNumbers) {
    effects.push(
      lineNumbersCompartment.reconfigure(next.lineNumbers ? lineNumbers() : [])
    )
  }
  if (!prev || prev.tabSize !== next.tabSize) {
    effects.push(tabSizeCompartment.reconfigure(tabSizeConfig(next.tabSize)))
  }
  if (!prev || prev.wordWrap !== next.wordWrap) {
    effects.push(
      lineWrapCompartment.reconfigure(
        next.wordWrap ? EditorView.lineWrapping : []
      )
    )
  }

  if (effects.length > 0) {
    view.dispatch({ effects })
  }
}
