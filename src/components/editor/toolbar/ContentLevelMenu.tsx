import { useMemo } from "react"
import { useTranslation } from "react-i18next"
import { Button } from "@/components/ui/button"
import { useRuleStore } from "@/stores/rule-store"
import { HugeiconsIcon } from "@hugeicons/react"
import {
  HeadingIcon,
  Heading01Icon,
  Heading02Icon,
  Heading03Icon,
  Heading04Icon,
  Heading05Icon,
  Heading06Icon,
  ParagraphIcon,
} from "@hugeicons/core-free-icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import type { CodeMirrorHandle } from "../CodeMirrorReact"
import type { FormatAction } from "../core/features/format-commands"

interface ContentLevelMenuProps {
  editorRef: React.RefObject<CodeMirrorHandle | null>
}

interface HeadingOption {
  action: FormatAction
  icon: typeof Heading01Icon
  titleKey: string
  labelKey: string
}

/** 正文：把标题行变回普通段落。 */
const bodyOption: HeadingOption = {
  action: "body",
  icon: ParagraphIcon,
  titleKey: "toolbar.formatBodyTitle",
  labelKey: "toolbar.formatBody",
}

/** 规则标准标题等级（H1–H4），始终显示。 */
const standardHeadingOptions: HeadingOption[] = [
  {
    action: "h1",
    icon: Heading01Icon,
    titleKey: "toolbar.formatH1Title",
    labelKey: "toolbar.formatH1",
  },
  {
    action: "h2",
    icon: Heading02Icon,
    titleKey: "toolbar.formatH2Title",
    labelKey: "toolbar.formatH2",
  },
  {
    action: "h3",
    icon: Heading03Icon,
    titleKey: "toolbar.formatH3Title",
    labelKey: "toolbar.formatH3",
  },
  {
    action: "h4",
    icon: Heading04Icon,
    titleKey: "toolbar.formatH4Title",
    labelKey: "toolbar.formatH4",
  },
]

/** 自定义标题等级候选（H5/H6），是否显示取决于当前规则是否定义了对应 content 等级。 */
const customLevelOptions: {
  level: number
  icon: typeof Heading01Icon
  titleKey: string
  labelKey: string
}[] = [
  {
    level: 5,
    icon: Heading05Icon,
    titleKey: "toolbar.formatH5Title",
    labelKey: "toolbar.formatH5",
  },
  {
    level: 6,
    icon: Heading06Icon,
    titleKey: "toolbar.formatH6Title",
    labelKey: "toolbar.formatH6",
  },
]

export function ContentLevelMenu({ editorRef }: ContentLevelMenuProps) {
  const { t } = useTranslation()
  const ruleContent = useRuleStore((state) => state.currentRule?.content)

  /** 自定义等级选项：仅保留当前规则 content 中实际定义的 H5/H6。 */
  const customHeadingOptions: HeadingOption[] = useMemo(
    () =>
      customLevelOptions
        .filter(({ level }) => ruleContent && `h${level}` in ruleContent)
        .map(({ level, icon, titleKey, labelKey }) => ({
          action: `h${level}` as FormatAction,
          icon,
          titleKey,
          labelKey,
        })),
    [ruleContent]
  )

  const format = (action: FormatAction) => editorRef.current?.format(action)

  const renderHeadingItem = (option: HeadingOption) => (
    <DropdownMenuItem
      key={option.action}
      title={t(option.titleKey)}
      onSelect={() => format(option.action)}
    >
      <HugeiconsIcon icon={option.icon} />
      {t(option.labelKey)}
    </DropdownMenuItem>
  )

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          variant="ghost"
          size="sm"
          title={t("toolbar.formatHeadingTitle")}
          aria-label={t("toolbar.formatHeading")}
        >
          <HugeiconsIcon icon={HeadingIcon} />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        {renderHeadingItem(bodyOption)}
        <DropdownMenuSeparator />
        {standardHeadingOptions.map(renderHeadingItem)}
        {customHeadingOptions.length > 0 && (
          <DropdownMenuSub>
            <DropdownMenuSubTrigger
              title={t("toolbar.formatCustomHeadingTitle")}
            >
              {t("toolbar.formatCustomHeading")}
            </DropdownMenuSubTrigger>
            <DropdownMenuSubContent>
              {customHeadingOptions.map(renderHeadingItem)}
            </DropdownMenuSubContent>
          </DropdownMenuSub>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export default ContentLevelMenu
