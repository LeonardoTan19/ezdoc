import { useRef, useCallback } from "react"
import { MarkdownParser } from "@/engine"
import type { ParserConfig } from "@/engine/schema"
import { useRuleStore } from "@/stores/rule-store"

function buildHeadingStyles(
  content:
    | {
        h1?: { style?: { index?: string | null } }
        h2?: { style?: { index?: string | null } }
        h3?: { style?: { index?: string | null } }
        h4?: { style?: { index?: string | null } }
      }
    | undefined
): Record<string, string> | undefined {
  if (!content) return undefined
  return {
    h1: content.h1?.style?.index ?? "0lines",
    h2: content.h2?.style?.index ?? "0lines",
    h3: content.h3?.style?.index ?? "0lines",
    h4: content.h4?.style?.index ?? "0lines",
  }
}

/**
 * 提供一个稳定的 markdown → HTML 解析函数。
 *
 * 这里**不**订阅文档内容、也不自己调度。此前 hook 内有一个 leading + trailing
 * 节流 effect：leading 边缘会在 effect 里同步 parse，而 React 对离散输入事件会在
 * paint 前同步 flush passive effect —— parse 耗时于是直接计入按键延迟，连打时大约
 * 每隔一次按键就撞上一回。
 *
 * 调度改由 use-preview-pipeline 统一负责（纯 trailing，且与分页同属一轮）。
 */
export function useMarkdown() {
  const parserRef = useRef<MarkdownParser | null>(null)
  if (parserRef.current === null) parserRef.current = new MarkdownParser()
  // 精确订阅：整体订阅 store 会让任何字段变化都重渲染宿主组件。
  const parserConfig = useRuleStore((state) => state.currentRule?.parser)
  const ruleContent = useRuleStore((state) => state.currentRule?.content)

  const parse = useCallback(
    (markdown: string): string => {
      if (parserConfig) {
        const headingStyles = buildHeadingStyles(ruleContent)
        parserRef.current!.setOptions({ ...parserConfig, headingStyles })
      }
      const result = parserRef.current!.parse(markdown)
      return result.html
    },
    [parserConfig, ruleContent]
  )

  const setOptions = useCallback((options: Partial<ParserConfig>) => {
    parserRef.current!.setOptions(options)
  }, [])

  return { parse, setOptions }
}
