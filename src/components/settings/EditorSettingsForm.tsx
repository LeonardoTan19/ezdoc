import { useTranslation } from "react-i18next"
import { Input } from "@/components/ui/input"
import { Checkbox } from "@/components/ui/checkbox"
import { Label } from "@/components/ui/label"
import type { EditorSettings, PreviewSettings } from "@/stores/settings-store"

export interface EditorSettingsDraft {
  editorSettings: EditorSettings
  previewSettings: PreviewSettings
  autoSave: boolean
  autoSaveInterval: number
}

interface EditorSettingsFormProps {
  draft: EditorSettingsDraft
  onChange: (next: EditorSettingsDraft) => void
}

/**
 * Parse a number input, returning null for an empty or partial value.
 *
 * `Number("")` is 0, so passing the raw value straight through would persist a
 * zero font size or zoom the moment the field is cleared mid-edit. Callers skip
 * the update on null and leave the previous value in place.
 */
function parseNumber(raw: string): number | null {
  if (raw.trim() === "") return null
  const parsed = Number(raw)
  return Number.isFinite(parsed) ? parsed : null
}

export function EditorSettingsForm({
  draft,
  onChange,
}: EditorSettingsFormProps) {
  const { t } = useTranslation()

  const setEditor = (patch: Partial<EditorSettings>) =>
    onChange({
      ...draft,
      editorSettings: { ...draft.editorSettings, ...patch },
    })
  const setPreview = (patch: Partial<PreviewSettings>) =>
    onChange({
      ...draft,
      previewSettings: { ...draft.previewSettings, ...patch },
    })

  return (
    <div className="grid gap-3">
      <section className="grid gap-2 rounded-lg border p-3">
        <span className="text-xs font-semibold text-muted-foreground">
          {t("settings.editorGroup")}
        </span>
        <div className="grid grid-cols-2 gap-2">
          <label className="grid gap-1 text-xs text-muted-foreground">
            <span>{t("settings.editorFontSize")}</span>
            <Input
              type="number"
              min={8}
              max={48}
              step={1}
              value={draft.editorSettings.fontSize}
              onChange={(e) => {
                const fontSize = parseNumber(e.target.value)
                if (fontSize !== null) setEditor({ fontSize })
              }}
            />
          </label>
          <label className="grid gap-1 text-xs text-muted-foreground">
            <span>{t("settings.editorTabSize")}</span>
            <Input
              type="number"
              min={1}
              max={8}
              step={1}
              value={draft.editorSettings.tabSize}
              onChange={(e) => {
                const tabSize = parseNumber(e.target.value)
                if (tabSize !== null) setEditor({ tabSize })
              }}
            />
          </label>
        </div>
        <Label className="flex items-center gap-2 text-xs text-muted-foreground">
          <Checkbox
            checked={draft.editorSettings.lineNumbers}
            onCheckedChange={(v) => setEditor({ lineNumbers: v === true })}
          />
          <span>{t("settings.editorLineNumbers")}</span>
        </Label>
        <Label className="flex items-center gap-2 text-xs text-muted-foreground">
          <Checkbox
            checked={draft.editorSettings.wordWrap}
            onCheckedChange={(v) => setEditor({ wordWrap: v === true })}
          />
          <span>{t("settings.editorWordWrap")}</span>
        </Label>
      </section>

      <section className="grid gap-2 rounded-lg border p-3">
        <span className="text-xs font-semibold text-muted-foreground">
          {t("settings.previewGroup")}
        </span>
        <label className="grid gap-1 text-xs text-muted-foreground">
          <span>{t("settings.previewZoom")}</span>
          <Input
            type="number"
            min={30}
            max={200}
            step={5}
            value={draft.previewSettings.zoom}
            onChange={(e) => {
              const zoom = parseNumber(e.target.value)
              if (zoom !== null) setPreview({ zoom })
            }}
          />
        </label>
      </section>

      <section className="grid gap-2 rounded-lg border p-3">
        <span className="text-xs font-semibold text-muted-foreground">
          {t("settings.autoSaveGroup")}
        </span>
        <Label className="flex items-center gap-2 text-xs text-muted-foreground">
          <Checkbox
            checked={draft.autoSave}
            onCheckedChange={(v) =>
              onChange({ ...draft, autoSave: v === true })
            }
          />
          <span>{t("settings.autoSaveEnabled")}</span>
        </Label>
        <label className="grid gap-1 text-xs text-muted-foreground">
          <span>{t("settings.autoSaveInterval")}</span>
          <Input
            type="number"
            min={1}
            max={600}
            step={1}
            value={Math.round(draft.autoSaveInterval / 1000)}
            onChange={(e) => {
              const seconds = parseNumber(e.target.value)
              if (seconds === null) return
              onChange({
                ...draft,
                autoSaveInterval: Math.min(600, Math.max(1, seconds)) * 1000,
              })
            }}
          />
        </label>
      </section>
    </div>
  )
}

export default EditorSettingsForm
