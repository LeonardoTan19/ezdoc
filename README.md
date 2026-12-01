# ezdoc

[![Version](https://img.shields.io/badge/version-v0.2.3-blue)](https://github.com/LeonardoTan19/ezdoc/releases)
[![Bun](https://img.shields.io/badge/built%20with-Bun-fbf0df?logo=bun)](https://bun.sh)
[![Tauri](https://img.shields.io/badge/built%20with-Tauri%202-ffc131?logo=tauri)](https://v2.tauri.app/)
[![shadcn/ui](https://img.shields.io/badge/built%20with-shadcn%2Fui-000000?logo=shadcnui)](https://ui.shadcn.com/)
[![License](https://img.shields.io/badge/license-MIT-green)](LICENSE)

Markdown 排版预览编辑器。用 Markdown 写作，选择中文排版标准，实时预览 A4 纸面效果。

## 技术栈

| 层 | 技术 |
|---|------|
| 桌面框架 | [Tauri 2](https://v2.tauri.app/) (Rust) |
| 前端 | React 19 + TypeScript + Vite |
| UI | shadcn/ui + Tailwind CSS 4 |
| 编辑器 | CodeMirror 6 |
| 国际化 | i18next + react-i18next |
| 排版引擎 | Rust [typst](https://typst.app) |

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
bun lint              # Bun linter
bun fmt               # Bun formatter
bun run release       # 发布脚本（tag 驱动）

# 测试（Vitest + jsdom）
bunx vitest run                           # 运行全部测试
bunx vitest                               # 监听模式
bunx vitest run src/engine/validation/test  # 单个目录
bunx vitest run -t "test name"            # 按名称过滤

# Rust 测试（在 src-tauri/ 下执行）
cargo test -p ezdoc                       # 含渲染几何回归（真编译 + 量墨迹位置）

# CLI（typesetting 核心独立入口）
cargo run --manifest-path src-tauri/Cargo.toml -p ezdoc --bin ezdoc-cli -- <input.md> <rule-config.yaml> <output.pdf>
```

## 许可证

[MIT](LICENSE)
