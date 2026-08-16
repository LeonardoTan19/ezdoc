import { describe, expect, it } from "vitest"
import { buildFixture } from "../number-fixture-builder"
import fixture from "./number-fixture.json"

describe("number fixture", () => {
  it("matches the current TS implementation", () => {
    // fixture 是 Rust 侧的对照基准。改了 number-format-utils 而忘记
    // 重跑脚本，这条测试会失败并提示重新生成。
    expect(buildFixture()).toEqual(fixture)
  })

  it("keeps the documented leading-一十 stripping", () => {
    expect(fixture.zhHans[10]).toBe("十")
    expect(fixture.zhHans[11]).toBe("十一")
    expect(fixture.zhHans[20]).toBe("二十")
    expect(fixture.zhHant[10]).toBe("拾")
  })
})
