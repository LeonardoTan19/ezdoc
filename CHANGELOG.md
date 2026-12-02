# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

## [0.3.0] - 2026-12-02

### Added

- **ui:** restyle the markdown editor as a reading surface (2b8c08f)
- **cli:** rewrite the command line as a standalone crate (61c615d)
- **engine:** port rule value validation to Rust as single source (d1ccbde)

### Changed

- **engine:** reuse cached page SVG when a page is unchanged (6ef30b2)
- **ui:** rewrite comments and test titles in English (a1aa25f)
- **engine:** rewrite Rust comments in English (947d52c)
- **engine:** move the rule schema into Rust (cc7f57d)
- **engine:** move rules into Rust and route hosts through ezdoc-api (133253d)
- trim README and CLAUDE.md (e4e3eba)
- **engine:** make Rust the single rule validator (793bd46)
- **engine:** remove legacy v0.1 TS engine pipeline (5e12f37)
- **engine:** split cargo workspace into ezdoc-rules and ezdoc-typeset (83c09b1)

### Commits

- 0ceb5ae chore(deps): upgrade the frontend libraries and toolchain
- 829d832 chore(engine): move the workspace to Rust edition 2024
- 2b8c08f feat(ui): restyle the markdown editor as a reading surface
- 6ef30b2 perf(engine): reuse cached page SVG when a page is unchanged
- a1aa25f docs(ui): rewrite comments and test titles in English
- 947d52c docs(engine): rewrite Rust comments in English
- cc7f57d refactor(engine): move the rule schema into Rust
- 61c615d feat(cli): rewrite the command line as a standalone crate
- 133253d refactor(engine): move rules into Rust and route hosts through ezdoc-api
- e4e3eba docs: trim README and CLAUDE.md
- ca34713 chore(tooling): switch lint and format to Bun
- 793bd46 refactor(engine): make Rust the single rule validator
- 431b3e2 test(engine): share font store and dedupe geometry test harness
- 7203009 chore(deps): bump tauri to 2.13.0
- 5e12f37 refactor(engine): remove legacy v0.1 TS engine pipeline
- 345d659 test(engine): add migration equivalence lock on build_source output
- 83c09b1 refactor(engine): split cargo workspace into ezdoc-rules and ezdoc-typeset
- d1ccbde feat(engine): port rule value validation to Rust as single source

## [0.2.3] - 2026-08-23

### Added

- **engine:** markdown pipeline v2 stage 1 — pulldown event stream + rewrite layer + sugar registry (ea5ae42)
- **typesetting:** add disk font cache and YAML CLI (3fcac84)
- **typesetting:** cache preamble by epoch and trim Rust comments (e6786b7)

### Changed

- use engine scope for commits (bb215e1)
- **engine:** switch compiler to pulldown pipeline, drop comrak path (c34c0ce)
- **engine:** structured diagnostics, preview cache eviction, symlink guard (3f6987d)
- **typesetting:** split engine into compile, export, and session layers (16b3362)
- update architecture for pure Rust core, CLI, and Typst PDF (f8f63e4)
- **typesetting:** make engine concurrent with shared Arc<FontStore> (62f046e)
- **typesetting:** decouple core from Tauri and add CLI entry (a46d132)
- **typesetting:** replace preamble epoch with config fingerprint cache (4e4ff24)
- **typesetting:** unify command errors as structured code/message (4b54c3b)
- **typesetting:** extract shared markdown-to-source pipeline (4f687f3)

### Fixed

- **tauri:** set default-run to tauri-native so tauri dev picks desktop binary (6061c06)
- **typesetting:** wait for font scan instead of duplicate rescan on race (c1fc41a)

### Commits

- 00a4b1e chore: rename tauri-native crate to ezdoc
- bb215e1 docs: use engine scope for commits
- c34c0ce refactor(engine): switch compiler to pulldown pipeline, drop comrak path
- ea5ae42 feat(engine): markdown pipeline v2 stage 1 — pulldown event stream + rewrite layer + sugar registry
- 3f6987d refactor(engine): structured diagnostics, preview cache eviction, symlink guard
- 16b3362 refactor(typesetting): split engine into compile, export, and session layers
- 3fcac84 feat(typesetting): add disk font cache and YAML CLI
- 6061c06 fix(tauri): set default-run to tauri-native so tauri dev picks desktop binary
- c1fc41a fix(typesetting): wait for font scan instead of duplicate rescan on race
- f8f63e4 docs: update architecture for pure Rust core, CLI, and Typst PDF
- 59b45b8 chore(typesetting): remove stale dead-code allowances and comments
- 62f046e refactor(typesetting): make engine concurrent with shared Arc<FontStore>
- a46d132 refactor(typesetting): decouple core from Tauri and add CLI entry
- 4e4ff24 refactor(typesetting): replace preamble epoch with config fingerprint cache
- 4b54c3b refactor(typesetting): unify command errors as structured code/message
- 4f687f3 refactor(typesetting): extract shared markdown-to-source pipeline
- e6786b7 feat(typesetting): cache preamble by epoch and trim Rust comments

## [0.2.2] - 2026-08-16

### Added

- **typesetting:** unify PDF export onto the Typst pipeline (a29273e)

### Commits

- a29273e feat(typesetting): unify PDF export onto the Typst pipeline

## [0.2.1] - 2026-08-16

### Fixed

- **typesetting:** serve page SVGs on Windows via official convertFileSrc (b3aa592)

### Commits

- b3aa592 fix(typesetting): serve page SVGs on Windows via official convertFileSrc

## [0.2.0] - 2026-08-16

### Added

- **typesetting:** 预览迁移到 Rust + Typst —— comrak 解析 Markdown → 按规则生成 Typst 序言 → typst 编译为 `PagedDocument`，逐页 SVG 经 `ezdoc-page://N?v=hash` 协议回传（含 RuleConfig serde 镜像、编号/页码/标题规则渲染、CSS 值映射）
- **editor/settings/page:** 标题按钮并入规则驱动的内容级菜单；编辑器字体可配置；页面尺寸统一为显式宽高

### Changed

- **typesetting:** 系统字体扫描移出启动路径（后台线程，首屏不再被 ~27s 扫描拖慢）
- **docs:** README 与 CLAUDE 更新为 Typst 渲染管线
- **locales:** 删除 201 个未使用的 i18n 键

### Fixed

- **typesetting:** 首行缩进覆盖每段（含标题后首段）；段落/标题衔接行距统一为行距；标题前段距在页面顶部保留；`ezdoc-page` 页码从 URI host 解析；标题分发、行高单位、长串换行、local-style 语法等
- **deps/ci:** Tauri 插件版本与 Rust crate 对齐；并行矩阵不再产生重复草稿发布

### Commits

- 70a8a04 docs: update README and CLAUDE for the Typst pipeline
- 33542d6 fix(typesetting): keep heading before-spacing at page tops
- 0e4d8ca fix(typesetting): make paragraph and heading boundaries flow at line pitch
- 871d6a1 fix(typesetting): apply first-line indent to every paragraph and heading
- 5c334ce fix(typesetting): parse page number from ezdoc-page URI host
- 3696467 fix(deps): align Tauri plugin versions with their Rust crates
- a4e0704 perf(typesetting): move system font scanning off the startup path
- f40bcfe fix(typesetting): correct heading dispatch, line-height units and long-run wrapping
- 02f569e feat(typesetting): render preview via ezdoc-page protocol with per-page cache
- 0d37598 feat(typesetting): compile documents with real typst World and per-page SVG cache
- 504bbf4 feat(typesetting): emit typst source from comrak AST with escaping
- cf9e8a6 fix(typesetting): skip unresolvable local-style rules
- ac5526b fix(typesetting): parse v0.1 local-style descriptor syntax
- 97bfb9e feat(typesetting): prescan fenced containers and disabled syntax
- b4cbb65 feat(typesetting): load fonts from configured dirs with system fallback
- 9c2c0a2 fix(typesetting): resolve content-add-str, orientation, align, and backtick escapes
- 098457e feat(typesetting): render numbering tables and reference formats per style
- 502c317 fix(typesetting): reject heading level 0 in extra iteration
- b0439ad feat(typesetting): render content and heading rules with heading-numbering
- 78854a1 test(typesetting): cover mismatched-unit dy fallback; rename fold_dy to fold_same_unit
- 8f79ee1 feat(typesetting): render page rule with whitelisted page-number expressions
- e3b3bc2 feat(typesetting): map CSS lengths, colors, font stacks, and line-spacing to Typst values
- 25307e7 feat(typesetting): add RuleConfig serde mirror with parity round-trip test
- 60f257b test(schema): assert zod paths and full fixture stay in sync
- eb5a527 test(schema): add rule-config parity fixtures and generator
- 44dccab chore: ignore spike/ probe scratch dir
- 370022a chore: ignore subagent-driven-development scratch dir
- 9d40d52 chore: refresh project agent configuration
- 691c48e feat(editor): merge heading buttons into rule-driven content-level menu
- df278af refactor(locales): drop 201 unused i18n keys
- 2413b73 chore: drop gov-draft branding from docs, locales, and export comment
- e3944c5 feat(page): unify page size config to explicit dimensions
- 43ec6e8 chore(deps): bump tauri api/cli to ^2.11
- e721728 feat(settings): make the editor font family configurable
- 6b4dbdf style: apply prettier config across the codebase
- 8f879b0 fix(ci): prevent duplicate draft releases from parallel matrix

## [0.1.5] - 2026-08-04

### Changed

- **build:** split vendor chunks and lazy-load settings overlay, cutting the initial bundle from ~1.3 MB to ~126 KB (086f6ed)
- Batch heavy ops off the hot path and collapse render cycles to cut idle latency (3b9483e)

### Fixed

- **deps:** bump tailwindcss to 4.3.3 to silence module.register deprecation (b7ecfc2)
- **pagination:** align split search with line-box geometry (674d7f8)
- **lint:** resolve all outstanding eslint errors (8ad7dfd)
- **pdf:** Edge/Chromium headless PDF export compatibility (3378d1c)
- **ci:** set rust-cache workspaces to src-tauri (3bee461)

### Commits

- 086f6ed perf(build): split vendor chunks and lazy-load settings overlay
- b7ecfc2 fix(deps): bump tailwindcss to 4.3.3 to silence module.register deprecation
- 674d7f8 fix(pagination): align split search with line-box geometry
- 3b9483e perf: Batch heavy ops off hot path; collapse render cycles and cut idle latency
- 8ad7dfd fix(lint): resolve all outstanding eslint errors
- 3378d1c fix(pdf): Edge/Chromium headless PDF export compatibility
- 3bee461 fix(ci): set rust-cache workspaces to src-tauri

## [0.1.4] - 2026-07-25

### Added

- **pdf:** browser export support and chromium availability detection (2ef76f5)

### Commits

- 2ef76f5 feat(pdf): browser export support and chromium availability detection

## [0.1.3] - 2026-07-25

### Added

- **Settings**: redesigned in-window overlay with schema-driven nav, collapsible content groups, search, and YAML import/export with embedded editor/preview/autoSave config.
- **PDF export**: headless Chromium rendering via CDP, file dialog integration, page number support, and error-code to i18n mapping.

### Fixed

- PDF: box-sizing reset in export CSS to prevent layout drift; correct page number inclusion; Windows-compatible `file://` URL construction.

### Commits

- 655ecbc feat(settings): polish nav UI, add collapsible groups, and YAML import/export
- da5fe7b feat(settings): move settings in-window and redesign the rule editor
- 95cefdd fix(pdf): include page numbers in exported PDF
- 71ff331 fix(pdf): add box-sizing reset to export CSS and drop dead page_size arg
- 12586fd feat(pdf): wire Export PDF into the file menu
- 19f44c0 test(pdf): cover .paper-stack scoping excludes hidden measure sheet
- dee7cef feat(pdf): add use-pdf-export hook and page collection
- 50619e4 feat(pdf): add dialog plugin and save capability
- a23fc12 fix(pdf): build file:// URL with Url::from_file_path for Windows correctness
- b273f2d feat(pdf): implement headless Chromium rendering via CDP save_pdf
- 7ed22a7 feat(pdf): implement Chromium path detection with tests
- e55270a feat(pdf): scaffold Rust pdf module, deps, and command registration
- 0b08969 feat(export): add PDF error-code to i18n mapping and messages
- ab39556 style(export): format buildExportHtml files with prettier
- cf24782 feat(export): add buildExportHtml pure function for PDF assembly

## [0.1.2] - 2026-06-21

### Added

- Rich editing in the CodeMirror pane: syntax highlighting, in-editor search, auto-pairing of brackets/quotes, active-line highlight, and a formatting toolbar (bold, headings, lists).
- A bottom status bar showing live word and character counts.

### Changed

- The toolbar is now responsive — it wraps instead of clipping when space is tight — and import/export are grouped under a single File dropdown menu. Word/character counts moved out of the toolbar into the new status bar.
- Restructured the editor's `codemirror/` directory into a `core/` layout and added `@codemirror/search`.
- The Tauri window now enforces a minimum size (1100×700) so the toolbar always renders fully.

### Fixed

- CodeMirror vertical scrolling now works with a visible scrollbar.
- Components comply with the `index.css` design tokens.

### Commits

- 3315369 feat(editor): responsive toolbar, file dropdown menu, and status bar
- dd743e7 feat(editor): add syntax highlight, search, auto-pair, active-line, format toolbar
- 5c8e463 refactor(editor): restructure codemirror/ into core/ and add @codemirror/search
- f27383b fix(editor): add visible scrollbar and fix CodeMirror vertical scrolling
- 435617f fix(theme): enforce index.css design token compliance across components

## [0.1.1] - 2026-06-19

### Performance

- Faster incremental editing: the parser now caches block-level tokens and reuses them across edits, and skips the linkify scan entirely on documents with no links.

### Fixed

- Page splitting now keeps partial trailing text that follows inline elements, so content no longer drops at page boundaries.
- Release workflow: the summary step is pinned to bash so it runs identically on all platforms (previously failed on Windows runners under PowerShell), and the linkify optimization now builds cleanly under `tsc -b`.

### Commits

- 680693c fix(parser): type fast-linkify access to markdown-it private __rules__
- 374549b fix(ci): run release summary step with bash on all platforms
- 800c8f7 perf(parser): add block-level token cache for incremental markdown parsing
- 01e0131 perf(parser): skip linkify scan on link-free documents
- bb49fe1 test: audit and improve test coverage across all modules
- 522e6fb fix(paginator): include partial trailing text after inline elements during page split

## [0.1.0] - 2026-06-10

First release of ezdoc — a Tauri + React Markdown-to-styled-document editor.

### Highlights

- **Typesetting engine**: Pure TypeScript engine migrated from gov-draft with a pipeline architecture (compiler: token generation → rule builders → CSS serialization; parser: preprocess → markdown-it → token process → render → postprocess). Rule config validated via Zod schemas. Built-in YAML rules include GB/T 9704 and other typographic standards.
- **Split-pane editor**: CodeMirror 6 editing area + A4 paper preview, with draggable split ratio and a toolbar for common Markdown operations (bold/italic/headings/lists).
- **Paginated preview**: Automatic page-splitting algorithm driven by rule config, with precise pagination based on charsPerLine and line height.
- **CJK character-grid layout**: Fixed-width character-grid typesetting for Chinese typography via charsPerLine configuration.
- **i18n**: react-i18next with built-in Chinese and English UI. Engine error codes are mapped to user-readable messages in the UI layer.
- **State management**: Zustand stores (document content, rule selection, editor settings) integrated with the engine via React hooks.

### Fixes

- Fix paginator page-splitting accuracy and pagination position calculation
- Fix heading style index not correctly derived from rule content.style.index
- Fix builtin-rules: missing charsPerLine, quote/book-title font configuration
- Fix TypeScript compilation errors under erasableSyntaxOnly strict mode

### Commits

- 56a5ebf fix: resolve TypeScript compilation errors under erasableSyntaxOnly
- 4e6a7cd chore: bootstrap project infrastructure
- 743d358 fix(paginator): improve page splitting accuracy and pagination position
- ef191e8 fix(parser): derive headingStyles from rule content.style.index
- 126c710 fix(builtin-rules): add charsPerLine, fix quote/book-title fonts, update pagination
- 7b89588 feat(engine): add CJK character-grid letter-spacing via charsPerLine
- 0a31834 feat(app): integrate editor and preview with split pane
- 2dcc120 fix(toolbar): optimize subscriptions, improve accessibility
- 9550b2f fix(editor): prevent stale onChange closure and remove no-op theme
- c411a57 feat(editor): add Toolbar component, fix locale interpolation to react-i18next double-brace syntax
- ff0e551 feat(preview): add A4Paper preview component with pagination
- a4970d3 feat(ui): generate shadcn input, label, checkbox, select, sheet components
- f41ec7c feat(editor): add CodeMirror React editor component
- 7685d0e fix(hooks): fix split-pane style leak, file-system dep churn, paginator clamp/cleanup, lazy parser init
- 96f6a14 feat(hooks): add engine + store integration hooks
- 3c9dde5 fix(stores): guard rule hydration and dedupe settings defaults
- 3624f10 feat(stores): add rule, doc, and settings Zustand stores
- 4f18527 refactor(locales): drop SSR guards, dedupe locale resolution
- 321d05d feat(app): set up react-i18next with ported gov-draft locales
- bc70973 feat(app): install i18n/zustand deps and copy error-messages mapping
- 7d8bccb fix(engine): resolve lint errors in parser pipeline
- f63a28e refactor(engine): pipeline architecture, validator factory, HostSelectors injection, parser pipeline, pure-function API
- 0da19ff feat(engine): migrate engine layer from gov-draft with green test baseline
- 6a6449c feat: initial commit

[Unreleased]: https://github.com/LeonardoTan19/ezdoc/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/LeonardoTan19/ezdoc/compare/v0.2.3...v0.3.0
[0.2.3]: https://github.com/LeonardoTan19/ezdoc/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/LeonardoTan19/ezdoc/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/LeonardoTan19/ezdoc/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/LeonardoTan19/ezdoc/compare/v0.1.5...v0.2.0
[0.1.5]: https://github.com/LeonardoTan19/ezdoc/compare/v0.1.4...v0.1.5
[0.1.4]: https://github.com/LeonardoTan19/ezdoc/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/LeonardoTan19/ezdoc/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/LeonardoTan19/ezdoc/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/LeonardoTan19/ezdoc/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/LeonardoTan19/ezdoc/releases/tag/v0.1.0
