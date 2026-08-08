import { describe, it, expect } from "vitest"
import type { RuleConfig } from "@/engine"
import { buildExportHtml } from "../build-export-html"

// 页边距不参与 @page size 的解析,但 schema 上是必填,这里只作占位。
const ZERO_MARGINS: RuleConfig["page"]["margins"] = {
  top: "0mm",
  right: "0mm",
  bottom: "0mm",
  left: "0mm",
}

describe("buildExportHtml", () => {
  it("每页包裹 .paper-sheet 并在页间插入分页符", () => {
    const html = buildExportHtml({
      pages: ["<p>page one</p>", "<p>page two</p>"],
      ruleCssText: ".body { color: red }",
    })
    const sheets = html.match(/class="paper-sheet[ "]/g) ?? []
    expect(sheets).toHaveLength(2)
    expect(html).toContain("page one")
    expect(html).toContain("page two")
    expect(html).toContain("break-after: page")
    expect(html).toContain("box-sizing: border-box")
  })

  it("注入 .paper-sheet 相对定位与 .paper-pagination 绝对定位,供页码正确显示", () => {
    const html = buildExportHtml({
      pages: ["<p>x</p>"],
      ruleCssText: "",
    })
    expect(html).toContain(".paper-pagination { position: absolute")
    expect(html).toContain("position: relative")
  })

  it("注入规则 CSS 与 @page(page 缺省时按 A4 纵向,margin 0)", () => {
    const html = buildExportHtml({
      pages: ["<p>x</p>"],
      ruleCssText: ".body { color: red }",
    })
    expect(html).toContain(".body { color: red }")
    expect(html).toContain("@page")
    expect(html).toContain("size: 210mm 297mm")
    expect(html).toContain("margin: 0")
  })

  it("按显式 dimensions 解析 @page(A3)", () => {
    const html = buildExportHtml({
      pages: ["<p>x</p>"],
      ruleCssText: "",
      page: {
        dimensions: { width: "297mm", height: "420mm" },
        orientation: "portrait",
        margins: ZERO_MARGINS,
      },
      lang: "en",
    })
    expect(html).toContain("size: 297mm 420mm")
    expect(html).toContain('<html lang="en">')
  })

  it("横向时交换 @page 宽高,且不附加 landscape 关键字", () => {
    // 关键字叠加在已交换的宽高上会让浏览器二次旋转,又转回纵向。
    const html = buildExportHtml({
      pages: ["<p>x</p>"],
      ruleCssText: "",
      page: {
        dimensions: { width: "297mm", height: "420mm" },
        orientation: "landscape",
        margins: ZERO_MARGINS,
      },
    })
    expect(html).toContain("size: 420mm 297mm")
    expect(html).not.toContain("landscape")
  })

  it("发自定义 dimensions 而非静默退回 A4", () => {
    const html = buildExportHtml({
      pages: ["<p>x</p>"],
      ruleCssText: "",
      page: {
        dimensions: { width: "120mm", height: "180mm" },
        orientation: "portrait",
        margins: ZERO_MARGINS,
      },
    })
    expect(html).toContain("size: 120mm 180mm")
    expect(html).not.toContain("210mm 297mm")
  })

  it("最后一页不产生多余空白页(break-after: auto)", () => {
    const html = buildExportHtml({
      pages: ["<p>a</p>", "<p>b</p>"],
      ruleCssText: "",
    })
    expect(html).toContain(".paper-sheet:last-child")
    expect(html).toContain("break-after: auto")
  })

  it("空 pages 返回带空 body 的合法文档", () => {
    const html = buildExportHtml({ pages: [], ruleCssText: "" })
    expect(html).toContain("<!DOCTYPE html>")
    expect(html).not.toContain('class="paper-sheet"')
  })
})
