# ezdoc

[![Version](https://img.shields.io/badge/version-v0.2.2-blue)](https://github.com/LeonardoTan19/ezdoc/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey)](https://github.com/LeonardoTan19/ezdoc/releases)
[![Bun](https://img.shields.io/badge/built%20with-Bun-fbf0df?logo=bun)](https://bun.sh)
[![Tauri](https://img.shields.io/badge/built%20with-Tauri%202-ffc131?logo=tauri)](https://v2.tauri.app/)
[![shadcn/ui](https://img.shields.io/badge/built%20with-shadcn%2Fui-000000?logo=shadcnui)](https://ui.shadcn.com/)
[![License](https://img.shields.io/badge/license-MIT-green)](LICENSE)

Markdown 排版预览编辑器 — 用 Markdown 写作，选择中文排版标准（如 GB/T 9704），实时预览 A4 纸面效果。

## 技术栈

| 层 | 技术 |
|---|------|
| 桌面框架 | [Tauri 2](https://v2.tauri.app/) (Rust) |
| 前端 | React 19 + TypeScript + Vite |
| UI | shadcn/ui + Tailwind CSS 4 |
| 编辑器 | CodeMirror 6 |
| 状态管理 | Zustand |
| 国际化 | i18next + react-i18next |
| 排版引擎 | Rust [typst](https://typst.app) 0.15（crate 内嵌）+ TypeScript 规则层 |

## 快速开始

项目使用 **Bun** 作为包管理器。

```bash
# 安装依赖
bun install

# 启动 Vite 开发服务器（端口 1420）
bun run dev

# 启动完整 Tauri 桌面应用（自动启动 Vite）
bun run tauri dev
```

## 命令速查

```bash
bun run dev           # Vite 开发服务器
bun run tauri dev     # Tauri 桌面应用（开发模式）
bun run build         # 类型检查 + 生产构建
bun run typecheck     # 仅类型检查（tsc --noEmit）
bun run tauri build   # 打包桌面应用
bun run lint          # ESLint 检查
bun run format        # Prettier 格式化
bun run release       # 发布脚本（tag 驱动）

# 测试（Vitest + jsdom）
bunx vitest run                           # 运行全部测试
bunx vitest                               # 监听模式
bunx vitest run src/engine/compiler/test  # 单个目录
bunx vitest run -t "test name"            # 按名称过滤

# Rust 测试（在 src-tauri/ 下执行）
cargo test -p tauri-native                # 含渲染几何回归（真编译 + 量墨迹位置）

# CLI（typesetting 核心独立入口）
cargo run --manifest-path src-tauri/Cargo.toml -p tauri-native --bin ezdoc-cli -- <input.md> <rule-config.yaml> <output.pdf>
```

## 架构概览

```
┌─────────────────────────────────────────────┐
│  Tauri Shell (src-tauri/)                    │
│  Rust · 窗口管理 · 外部链接拦截              │
│  commands.rs · protocol.rs · lib.rs          │
│  ┌─────────────────────────────────────────┐ │
│  │  Typesetting · Typst 核心（纯 Rust）    │ │
│  │  序言生成 · comrak 解析 · typst 编译    │ │
│  │  逐页 SVG 缓存 · service.rs             │ │
│  └─────────────────────────────────────────┘ │
├─────────────────────────────────────────────┤
│  React App (src/)                            │
│  Editor (CodeMirror) · A4 Preview · Settings │
│  use-preview-pipeline: → preview_compile IPC │
│  Hooks · Stores (Zustand) · i18n             │
├─────────────────────────────────────────────┤
│  Engine (src/engine/)  ·  纯 TS · 规则真相源 │
│  Zod Schema · Validation · 内置规则 YAML     │
│  CSS 编译（旧路径，移除中）                  │
└─────────────────────────────────────────────┘
```

预览渲染走 **Typst**：TS 把 markdown 原文与规则配置经 `preview_compile` IPC 交给 Rust，
编译出 `PageManifest`（revision / pageCount / pageHashes / diagnostics）；SVG 字节走
`ezdoc-page://N?v=hash` 自定义协议回传（不进 IPC），URL 带 hash，webview 按 URL 缓存，
改动只在末页时前 N−1 页零字节重取。

### 排版引擎

**规则层 (`src/engine/`)** — 纯 TypeScript，无 UI 依赖，公共 API 从 `src/engine/index.ts` 导出：

- **`validateRule(config)`** — 校验规则配置（Zod + 手写校验）
- **`getBuiltinRules()`** — 获取内置排版规则
- **`compileRule(config, host)`** — 编译为 CSS（v0.1 遗留，仅设置页实时样式与导出 HTML 使用）
- **`DEFAULT_HOST`** — 默认 DOM 选择器集合

它是 `RuleConfig` 的**真相源**：Rust 侧 `rule.rs` 是手写的 serde 镜像（不做 codegen），
parity 测试保证两侧一致。

**渲染层 (`src-tauri/src/typesetting/`)** — 纯 Rust 核心，不依赖 Tauri，CLI/server 可复用：

- **`preamble/`** — 规则 → Typst 序言（页面/页码、编号、text/par/heading 规则、CSS 值转换）
- **`markdown/`** — pulldown-cmark 事件流 → 改写层（`:::` 块糖容器配对、行内 linkify、disabledSyntax 过滤、糖注册表）→ `EzdocEvent` → Typst 源码（转义、长串软化）
- **`engine.rs` / `world.rs` / `fonts.rs`** — 共享 `Arc<FontStore>` + 每次编译独立 world；
  typst → PagedDocument → 逐页 SVG 缓存
- **`service.rs`** — 纯 Rust 服务入口（`compile_preview` / `export_pdf` / `lookup_fonts`）
- **`commands.rs` / `protocol.rs`**（在 `src-tauri/src/`）— Tauri command 与
  `ezdoc-page://N?v=hash` 协议适配层
- **`geometry_test.rs`** — 渲染级回归测试：真编译后量墨迹几何（行距、缩进、段距）

### 内置排版规则

| 规则 | 标准 |
|------|------|
| GB/T 9704-2012 | 党政机关公文格式 |
| GB/T 33476-2016 | 党政机关电子公文格式 |

规则以 YAML 文件存储在 `src/engine/builtin-rules/`，通过 `?raw` 导入并由 schema 层解析。

### Tauri 外壳 (`src-tauri/`)

- 外部链接（http/https/mailto/tel）通过 `tauri-plugin-opener` 在系统浏览器打开
- 主窗口在页面加载完成后显示
- Cargo 包名 `tauri-native`，lib 名 `tauri_native_lib`
- `preview_compile` / `list_fonts` / `export_pdf` 命令在 `src-tauri/src/commands.rs`
- `ezdoc-page://` 协议在 `src-tauri/src/protocol.rs`
- PDF 导出与预览共用 Typst 管线，不再依赖 headless Chromium

## 项目约定

- 路径别名 `@/` → `src/`
- shadcn/ui 组件放在 `src/components/ui/`，图标库为 **hugeicons**
- TypeScript strict 模式，类型导入必须使用 `import type`
- Prettier：无分号、双引号、2 空格缩进、80 列宽、ES5 尾逗号
- 测试文件与源码同目录，放在 `test/` 子目录下（Rust 用 `#[cfg(test)]`）
- 发布流程：推送 `v*` tag 触发 GitHub Actions 跨平台构建
- 引擎层禁止导入 `lib/`、`hooks/`、`stores/`、`components/`

## 项目背景

本项目是一个 Markdown 转版式文档的编辑器：编写 Markdown，选择排版规则（如
GB/T 9704），Rust 侧用 comrak 解析 Markdown、按规则生成 Typst 序言，交给内嵌的
typst crate 排版成逐页 SVG 实时预览。排版规则以 TS 侧 Zod schema 为真相源，
经 serde 镜像与 parity 测试进入 Rust。排版引擎（规则层 + 渲染层）与应用层
（编辑器、预览、状态管理）已基本完成。

## 许可证

[MIT](LICENSE)
