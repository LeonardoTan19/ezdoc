import { useTranslation } from "react-i18next"
import { Button } from "@/components/ui/button"
import { HugeiconsIcon } from "@hugeicons/react"
import {
  TextBoldIcon,
  LeftToRightListBulletIcon,
  LeftToRightListNumberIcon,
} from "@hugeicons/core-free-icons"
import type { CodeMirrorHandle } from "../CodeMirrorReact"
import type { FormatAction } from "../core/features/format-commands"
import { ContentLevelMenu } from "./ContentLevelMenu"

interface FormatButtonsProps {
  editorRef: React.RefObject<CodeMirrorHandle | null>
}

interface FormatActionOption {
  action: FormatAction
  icon: typeof TextBoldIcon
  titleKey: string
  labelKey: string
}

/** List buttons still shown directly in the toolbar. */
const listActions: FormatActionOption[] = [
  {
    action: "ul",
    icon: LeftToRightListBulletIcon,
    titleKey: "toolbar.formatUlTitle",
    labelKey: "toolbar.formatUl",
  },
  {
    action: "ol",
    icon: LeftToRightListNumberIcon,
    titleKey: "toolbar.formatOlTitle",
    labelKey: "toolbar.formatOl",
  },
]

export function FormatButtons({ editorRef }: FormatButtonsProps) {
  const { t } = useTranslation()

  return (
    <>
      <Button
        variant="ghost"
        size="sm"
        title={t("toolbar.formatBoldTitle")}
        aria-label={t("toolbar.formatBold")}
        onClick={() => editorRef.current?.format("bold")}
      >
        <HugeiconsIcon icon={TextBoldIcon} />
      </Button>

      {/* Content levels (body/headings/custom) live in their own component */}
      <ContentLevelMenu editorRef={editorRef} />

      {listActions.map(({ action, icon, titleKey, labelKey }) => (
        <Button
          key={action}
          variant="ghost"
          size="sm"
          title={t(titleKey)}
          aria-label={t(labelKey)}
          onClick={() => editorRef.current?.format(action)}
        >
          <HugeiconsIcon icon={icon} />
        </Button>
      ))}
    </>
  )
}

export default FormatButtons
