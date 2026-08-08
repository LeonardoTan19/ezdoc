/**
 * 具名纸张尺寸（纵向宽高），只服务于设置面板的页面尺寸下拉。
 *
 * 配置模型只有 page.dimensions；这里把具名尺寸列成候选项，选中即解析成显式
 * width/height 字符串写入配置。宽高与引擎 formatMmCssLength 的输出一致（如
 * Letter → 215.9mm），这样「下拉里选 A4」和「手填 210mm 297mm」落到配置里是
 * 同一份值。顺序即展示顺序。
 */
export const PAGE_SIZE_DIMENSIONS: Record<
  string,
  { width: string; height: string }
> = {
  // ISO A 系列
  A5: { width: "148mm", height: "210mm" },
  A4: { width: "210mm", height: "297mm" },
  A3: { width: "297mm", height: "420mm" },
  // ISO B 系列
  B5: { width: "176mm", height: "250mm" },
  B4: { width: "250mm", height: "353mm" },
  // JIS B 系列（与 ISO B 同名不同尺寸）
  "JIS-B5": { width: "182mm", height: "257mm" },
  "JIS-B4": { width: "257mm", height: "364mm" },
  // 北美
  Letter: { width: "215.9mm", height: "279.4mm" },
  Legal: { width: "215.9mm", height: "355.6mm" },
  Ledger: { width: "279.4mm", height: "431.8mm" },
}

export const PAGE_SIZE_NAMES: readonly string[] = Object.keys(
  PAGE_SIZE_DIMENSIONS
)

/** 下拉选中的具名尺寸 → 显式宽高。返回新对象，避免外部改到表里的同一份。 */
export function resolveNamedPageSize(name: string): {
  width: string
  height: string
} {
  const dimensions = PAGE_SIZE_DIMENSIONS[name]
  if (!dimensions) {
    throw new Error(`Unknown page size name: ${name}`)
  }
  return { width: dimensions.width, height: dimensions.height }
}

/**
 * 当前配置 dimensions 是否命中某个具名尺寸。精确字符串比对，单位不归一
 * （手填 `21cm` 不算 A4）——没命中就按「自定义」显示。
 */
export function matchNamedPageSize(
  dimensions: { width: string; height: string } | undefined
): string | null {
  if (!dimensions) {
    return null
  }

  return (
    PAGE_SIZE_NAMES.find(
      (name) =>
        PAGE_SIZE_DIMENSIONS[name].width === dimensions.width &&
        PAGE_SIZE_DIMENSIONS[name].height === dimensions.height
    ) ?? null
  )
}
