import { useMemo, useState } from "react"
import { useTranslation } from "react-i18next"
import { Dialog } from "radix-ui"
import { RuleConfigSchema, traverseSchema } from "@/engine/schema"
import type { RuleConfig } from "@/engine"
import { useRuleStore } from "@/stores/rule-store"
import { useSettingsStore } from "@/stores/settings-store"
import { Button } from "@/components/ui/button"
import { RuleSettingsForm } from "./RuleSettingsForm"
import { EditorSettingsForm } from "./EditorSettingsForm"
import type { EditorSettingsDraft } from "./EditorSettingsForm"
import { SettingsNav } from "./SettingsNav"
import { SectionHeader } from "./SectionHeader"
import {
  buildNavEntries,
  buildSearchIndex,
  searchFields,
  isGroup,
  lastSegment,
  EDITOR_SECTION_ID,
  type SettingsNavEntry,
  type SettingsSection,
} from "./nav-sections"
import { buildLevelTemplate } from "./level-template"

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T
}

interface SettingsDraft {
  rule: Record<string, unknown> | null
  /** Pristine builtin rule of the same name, for per-field reset. */
  baseline: Record<string, unknown> | null
  editor: EditorSettingsDraft
}

/**
 * Snapshot the current rule + settings from the shared (persisted) stores once,
 * synchronously, for lazy state initialization. `initializeRule()` is
 * idempotent, so running it here (rather than in an effect) is safe and avoids
 * a setState-in-effect cascade.
 */
function bootstrapDraft(): SettingsDraft {
  const ruleStore = useRuleStore.getState()
  ruleStore.initializeRule()
  const rule = useRuleStore.getState().currentRule
  const builtin = useRuleStore
    .getState()
    .availableRules.find((r) => r.name === rule?.name)
  const s = useSettingsStore.getState()

  return {
    rule: rule ? (clone(rule) as Record<string, unknown>) : null,
    baseline: builtin ? (clone(builtin) as Record<string, unknown>) : null,
    editor: {
      editorSettings: clone(s.editorSettings),
      previewSettings: clone(s.previewSettings),
      autoSave: s.autoSave,
      autoSaveInterval: s.autoSaveInterval,
    },
  }
}

/**
 * The settings form itself. Mounted only while the overlay is open (Radix
 * unmounts `Dialog.Content` when closed), so every open starts from a fresh
 * snapshot of the stores without an extra sync effect.
 */
function SettingsPanel({ onClose }: { onClose: () => void }) {
  const { t, i18n } = useTranslation()

  const [draft, setDraft] = useState<SettingsDraft>(bootstrapDraft)
  const [selectedId, setSelectedId] = useState("basic")
  const [query, setQuery] = useState("")
  const [error, setError] = useState("")
  const [saving, setSaving] = useState(false)

  const descriptors = useMemo(() => traverseSchema(RuleConfigSchema), [])

  const setRuleModel = (rule: Record<string, unknown>) =>
    setDraft((d) => ({ ...d, rule }))
  const setEditorDraft = (editor: EditorSettingsDraft) =>
    setDraft((d) => ({ ...d, editor }))

  const entries = useMemo(
    () => buildNavEntries(descriptors, draft.rule ?? {}),
    [descriptors, draft.rule]
  )

  /** Nav labels: prefer an i18n key, fall back to the raw model key. */
  const labelFor = (entry: SettingsNavEntry): string => {
    if (i18n.exists(entry.labelKey)) return t(entry.labelKey)
    return isGroup(entry) ? entry.labelKey : (entry.labelFallback ?? entry.id)
  }

  const fieldLabelFor = (path: string): string => {
    const key = `ruleField.${lastSegment(path)}`
    return i18n.exists(key) ? t(key) : lastSegment(path)
  }

  const searchIndex = useMemo(
    () => buildSearchIndex(entries, fieldLabelFor, labelFor),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [entries, i18n.language]
  )
  const hits = useMemo(
    () => searchFields(searchIndex, query),
    [searchIndex, query]
  )

  const selected = entries.find(
    (e): e is SettingsSection => !isGroup(e) && e.id === selectedId
  )

  /** Add a custom content level, seeded from the body level so it is valid. */
  const handleAddLevel = () => {
    if (!draft.rule) return
    const content = draft.rule.content
    if (typeof content !== "object" || content === null) return

    const existing = content as Record<string, unknown>
    let index = 1
    while (`custom${index}` in existing) index += 1
    const key = `custom${index}`

    setRuleModel({
      ...draft.rule,
      content: { ...existing, [key]: buildLevelTemplate(existing) },
    })
    setSelectedId(`content.${key}`)
  }

  const handleRemoveLevel = (contentKey: string) => {
    if (!draft.rule) return
    const content = draft.rule.content
    if (typeof content !== "object" || content === null) return

    const next = { ...(content as Record<string, unknown>) }
    delete next[contentKey]
    setRuleModel({ ...draft.rule, content: next })
    setSelectedId("content.body")
  }

  const handleRenameLevel = (contentKey: string, nextKey: string) => {
    const trimmed = nextKey.trim()
    if (!draft.rule || trimmed === contentKey || trimmed.length === 0) return
    const content = draft.rule.content
    if (typeof content !== "object" || content === null) return

    const existing = content as Record<string, unknown>
    if (trimmed in existing) return

    // Rebuild in insertion order so the renamed level keeps its nav position.
    const next: Record<string, unknown> = {}
    for (const [k, v] of Object.entries(existing)) {
      next[k === contentKey ? trimmed : k] = v
    }
    setRuleModel({ ...draft.rule, content: next })
    setSelectedId(`content.${trimmed}`)
  }

  const handleSave = () => {
    if (!draft.rule) return
    setSaving(true)
    setError("")
    try {
      const parsed = RuleConfigSchema.safeParse(draft.rule)
      if (!parsed.success) {
        setError(
          parsed.error.issues
            .map((i) => `${i.path.join(".")}: ${i.message}`)
            .join("; ")
        )
        return
      }
      const nextRule: RuleConfig = parsed.data

      // Persist + compile the rule; the preview recompiles off the store.
      useRuleStore.getState().loadRule(nextRule)

      const settings = useSettingsStore.getState()
      settings.updateEditorSettings(draft.editor.editorSettings)
      settings.updatePreviewSettings(draft.editor.previewSettings)
      settings.setAutoSave(draft.editor.autoSave)
      settings.setAutoSaveInterval(draft.editor.autoSaveInterval)

      onClose()
    } catch {
      setError(t("settings.saveFailed"))
    } finally {
      setSaving(false)
    }
  }

  return (
    <>
      <header className="flex items-center justify-between gap-2 border-b px-4 py-3">
        <Dialog.Title className="text-base font-semibold">
          {t("settings.title")}
        </Dialog.Title>
        <div className="flex gap-2">
          <Button
            type="button"
            variant="secondary"
            size="sm"
            disabled={saving}
            onClick={onClose}
          >
            {t("settings.cancel")}
          </Button>
          <Button
            type="button"
            size="sm"
            disabled={saving || !draft.rule}
            onClick={handleSave}
          >
            {saving ? t("settings.saving") : t("settings.saveAndApply")}
          </Button>
        </div>
      </header>

      {draft.rule ? (
        <div className="flex min-h-0 flex-1">
          <SettingsNav
            entries={entries}
            selectedId={selectedId}
            onSelect={setSelectedId}
            query={query}
            onQueryChange={setQuery}
            hits={hits}
            onAddLevel={handleAddLevel}
            labelFor={labelFor}
          />

          <div className="min-h-0 flex-1 overflow-auto p-4">
            {selected ? (
              <div className="mx-auto grid max-w-2xl gap-3">
                <SectionHeader
                  section={selected}
                  label={labelFor(selected)}
                  onRename={handleRenameLevel}
                  onRemove={handleRemoveLevel}
                />
                {selected.id === EDITOR_SECTION_ID ? (
                  <EditorSettingsForm
                    draft={draft.editor}
                    onChange={setEditorDraft}
                  />
                ) : (
                  <RuleSettingsForm
                    section={selected}
                    model={draft.rule}
                    onChange={setRuleModel}
                    baseline={draft.baseline}
                  />
                )}
              </div>
            ) : (
              <p className="text-sm text-muted-foreground">
                {t("settings.selectSection")}
              </p>
            )}

            {error && <p className="mt-3 text-xs text-destructive">{error}</p>}
          </div>
        </div>
      ) : (
        <p className="p-4 text-sm text-muted-foreground">
          {t("settings.loading")}
        </p>
      )}
    </>
  )
}

interface SettingsOverlayProps {
  open: boolean
  onOpenChange: (open: boolean) => void
}

/**
 * Full-bleed settings layer over the main window.
 *
 * Built on the Dialog primitive directly rather than `ui/sheet` — the overlay
 * covers the whole window, so the sheet's side/width classes would all need
 * overriding. Radix still provides Esc-to-close, the focus trap and scroll lock.
 */
export function SettingsOverlay({ open, onOpenChange }: SettingsOverlayProps) {
  const { t } = useTranslation()

  return (
    <Dialog.Root open={open} onOpenChange={onOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-50 bg-overlay/80 duration-100 data-open:animate-in data-open:fade-in-0 data-closed:animate-out data-closed:fade-out-0" />
        <Dialog.Content
          aria-label={t("settings.dialogAria")}
          className="fixed inset-0 z-50 flex flex-col bg-background text-foreground duration-100 data-open:animate-in data-open:fade-in-0 data-closed:animate-out data-closed:fade-out-0"
        >
          <SettingsPanel onClose={() => onOpenChange(false)} />
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  )
}

export default SettingsOverlay
