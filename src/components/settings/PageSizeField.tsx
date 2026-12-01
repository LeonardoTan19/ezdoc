import { useTranslation } from "react-i18next"
import {
  PAGE_SIZE_NAMES,
  matchNamedPageSize,
  resolveNamedPageSize,
} from "./page-size-options"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { useSchemaForm } from "./schema-form-context"

const CUSTOM_VALUE = "__custom__"

interface PageSizeFieldProps {
  path: string
}

function asDimensions(value: unknown):
  | {
      width: string
      height: string
    }
  | undefined {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return undefined
  }
  const record = value as Record<string, unknown>
  if (typeof record.width !== "string" || typeof record.height !== "string") {
    return undefined
  }
  return { width: record.width, height: record.height }
}

export function PageSizeField({ path }: PageSizeFieldProps) {
  const { t } = useTranslation()
  const { getValue, setValue } = useSchemaForm()

  const dimensions = asDimensions(getValue(path))
  const matchedName = matchNamedPageSize(dimensions)

  return (
    <Select
      value={matchedName ?? CUSTOM_VALUE}
      onValueChange={(next) => {
        if (next === CUSTOM_VALUE) {
          // "Custom" is display-only: selecting it must not overwrite the current dimensions.
          return
        }
        setValue(path, resolveNamedPageSize(next))
      }}
    >
      <SelectTrigger className="w-full">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {PAGE_SIZE_NAMES.map((name) => (
          <SelectItem key={name} value={name}>
            {name}
          </SelectItem>
        ))}
        <SelectItem value={CUSTOM_VALUE}>{t("pageSize.custom")}</SelectItem>
      </SelectContent>
    </Select>
  )
}

export default PageSizeField
