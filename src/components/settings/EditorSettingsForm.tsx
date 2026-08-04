import { useEffect, useRef } from "react"
import { useTranslation } from "react-i18next"
import { HugeiconsIcon } from "@hugeicons/react"
import { FolderOpenIcon } from "@hugeicons/core-free-icons"
import { open } from "@tauri-apps/plugin-dialog"
import { isTauri, trackedInvoke } from "@/lib/tauri"
import { Input } from "@/components/ui/input"
import { Checkbox } from "@/components/ui/checkbox"
import { Label } from "@/components/ui/label"
import { Button } from "@/components/ui/button"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { EDITOR_FONT_PRESETS, matchPreset } from "./font-presets"
import type { EditorSettings, PreviewSettings } from "@/stores/settings-store"

/** Sentinel select values: empty stack, and "whatever is in the text field". */
const DEFAULT_FONT_VALUE = "__default__"
const CUSTOM_FONT_VALUE = "__custom__"

export interface EditorSettingsDraft {
  editorSettings: EditorSettings
  previewSettings: PreviewSettings
  autoSave: boolean
  autoSaveInterval: number
  chromiumPath: string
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

  // draft/onChange 每次渲染都变，但探测只应在挂载时跑一次（否则每改一个
  // 设置字段都会重新 invoke）。用 ref 持有最新值，把它们从依赖里摘出去。
  // 这个 effect 声明在探测 effect 之前，挂载时先执行，因此探测读到的不是初值。
  const latest = useRef({ draft, onChange })
  useEffect(() => {
    latest.current = { draft, onChange }
  })

  // 自动检测系统 Chromium 路径，未手动设置时自动填入
  useEffect(() => {
    if (!isTauri()) return
    // 用户已手动设置过路径 → 不覆盖
    if (latest.current.draft.chromiumPath.trim().length > 0) return

    let cancelled = false
    trackedInvoke<string | null>("detect_chromium")
      .then((result) => {
        if (cancelled || !result) return
        const { draft: current, onChange: notify } = latest.current
        notify({ ...current, chromiumPath: result })
      })
      .catch(() => {
        // 检测失败，忽略
      })

    return () => {
      cancelled = true
    }
  }, [])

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

  // An empty stack resolves to "default" rather than "custom": it is the
  // fresh-install value, and there is nothing custom about it.
  const fontFamily = draft.editorSettings.fontFamily
  const matchedFont = matchPreset(EDITOR_FONT_PRESETS, fontFamily)
  const fontSelectValue =
    fontFamily.trim() === ""
      ? DEFAULT_FONT_VALUE
      : (matchedFont?.id ?? CUSTOM_FONT_VALUE)

  return (
    <div className="grid gap-3">
      <section className="grid gap-2">
        <span className="text-xs font-semibold text-muted-foreground">
          {t("settings.editorGroup")}
        </span>
        <div className="grid gap-1 text-xs text-muted-foreground">
          <span>{t("settings.editorFontFamily")}</span>
          <Select
            value={fontSelectValue}
            onValueChange={(id) => {
              if (id === CUSTOM_FONT_VALUE) return
              if (id === DEFAULT_FONT_VALUE) {
                setEditor({ fontFamily: "" })
                return
              }
              const preset = EDITOR_FONT_PRESETS.find((p) => p.id === id)
              if (preset) setEditor({ fontFamily: preset.stack })
            }}
          >
            <SelectTrigger className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value={DEFAULT_FONT_VALUE}>
                {t("settings.editorFontFamilyDefault")}
              </SelectItem>
              {EDITOR_FONT_PRESETS.map((preset) => (
                <SelectItem key={preset.id} value={preset.id}>
                  {t(`fontPreset.${preset.id}`)}
                </SelectItem>
              ))}
              <SelectItem value={CUSTOM_FONT_VALUE}>
                {t("fontPreset.custom")}
              </SelectItem>
            </SelectContent>
          </Select>
          <Input
            type="text"
            className="font-mono text-xs"
            placeholder={t("settings.editorFontFamilyPlaceholder")}
            value={fontFamily}
            onChange={(e) => setEditor({ fontFamily: e.target.value })}
          />
        </div>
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

      <section className="grid gap-2">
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

      <section className="grid gap-2">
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

      {isTauri() && (
        <section className="grid gap-2">
          <span className="text-xs font-semibold text-muted-foreground">
            {t("settings.pdfGroup")}
          </span>
          <label className="grid gap-1 text-xs text-muted-foreground">
            <span>{t("settings.chromiumPath")}</span>
            <div className="flex gap-1">
              <Input
                type="text"
                className="flex-1"
                placeholder={t("settings.chromiumPathPlaceholder")}
                value={draft.chromiumPath}
                onChange={(e) =>
                  onChange({ ...draft, chromiumPath: e.target.value })
                }
              />
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="shrink-0"
                onClick={async () => {
                  const path = await open({
                    title: t("settings.chromiumPath"),
                  })
                  if (path) {
                    onChange({ ...draft, chromiumPath: path })
                  }
                }}
              >
                <HugeiconsIcon icon={FolderOpenIcon} className="size-3.5" />
              </Button>
            </div>
          </label>
        </section>
      )}
    </div>
  )
}

export default EditorSettingsForm
