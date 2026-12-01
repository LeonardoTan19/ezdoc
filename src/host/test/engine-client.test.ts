import { describe, expect, it, vi } from "vitest"
import type { RuleConfig } from "@/engine"
import { createEngineClient, type EngineRequest } from "../engine-client"
import type { SaveTarget } from "../types"

// Wire format mirrors Rust `ezdoc-api::Request` (serde tag="method",
// content="params", camelCase); these tests lock the shape the TS side sends.

const rule = { name: "r" } as unknown as RuleConfig

function setup() {
  const call = vi.fn(async (_req: EngineRequest): Promise<unknown> => "ok")
  const pageSrc = vi.fn((page: number, hash: string) => `p${page}-${hash}`)
  const exportPdf = vi.fn(async () => ({ location: "x", bytesWritten: 1 }))
  const client = createEngineClient({ call, pageSrc, exportPdf })
  return { client, call, pageSrc, exportPdf }
}

describe("createEngineClient", () => {
  it.each([
    ["builtinRules", (c) => c.builtinRules(), { method: "builtinRules" }],
    [
      "parseRuleYaml",
      (c) => c.parseRuleYaml("a: 1"),
      { method: "parseRuleYaml", params: { text: "a: 1" } },
    ],
    [
      "ruleToYaml",
      (c) => c.ruleToYaml(rule),
      { method: "ruleToYaml", params: { config: rule } },
    ],
    [
      "validateRule",
      (c) => c.validateRule(rule),
      { method: "validateRule", params: { config: rule } },
    ],
    [
      "preview",
      (c) => c.preview("# hi", rule),
      { method: "preview", params: { markdown: "# hi", config: rule } },
    ],
  ] satisfies Array<
    [
      string,
      (c: ReturnType<typeof createEngineClient>) => Promise<unknown>,
      EngineRequest,
    ]
  >)("%s → %o", async (_name, invoke, expected) => {
    const { client, call } = setup()
    await expect(invoke(client)).resolves.toBe("ok")
    expect(call).toHaveBeenCalledExactlyOnceWith(expected)
  })

  it("passes pageSrc and exportPdf to the host without dispatch", async () => {
    const { client, call, pageSrc, exportPdf } = setup()
    const target = "/tmp/a.pdf" as unknown as SaveTarget

    expect(client.pageSrc(2, "ab")).toBe("p2-ab")
    await client.exportPdf("md", rule, target)

    expect(pageSrc).toHaveBeenCalledWith(2, "ab")
    expect(exportPdf).toHaveBeenCalledWith("md", rule, target)
    expect(call).not.toHaveBeenCalled()
  })

  it("rethrows host errors unchanged", async () => {
    const { client, call } = setup()
    const error = { code: "RULE_PARSE_FAILED", message: "bad" }
    call.mockRejectedValueOnce(error)

    await expect(client.parseRuleYaml("x")).rejects.toBe(error)
  })
})
