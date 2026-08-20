# CLAUDE.md

## Commands

Bun package manager; Vite + React 19 frontend, Tauri 2 desktop shell.

```bash
bun install
bun run dev                # Vite on port 1420 (strict)
bun run tauri dev          # full desktop app
bun run build              # tsc -b && vite build
bun run typecheck          # tsc --noEmit only; less strict than build
bun run lint               # eslint .
bun run format             # prettier --write "**/*.{ts,tsx}"
bun run tauri build

bunx vitest run
bunx vitest run <path>     # single test file
bunx vitest run -t "name"  # test name filter

# Rust tests (from src-tauri/; geometry_test.rs compiles real Typst docs, ~40s)
cargo test -p tauri-native
cargo test -p tauri-native <name>          # add -- --nocapture to print

cargo check --manifest-path src-tauri/Cargo.toml
cargo fmt --check                          # bare rustfmt not authoritative (edition mismatch); avoid NEW drift

# CLI
cargo run --manifest-path src-tauri/Cargo.toml -p tauri-native --bin ezdoc-cli -- <input.md> <rule-config.json> <output.pdf>

bun bench/engine-bench.ts [--group parser|compiler|utils|end-to-end] [--no-log]
bun run release <major|minor|patch|x.y.z>  # bump versions + scaffold changelog
bun run release commit                     # build + tests, commit, tag
```

## Architecture

Preview rendering is **Typst inside Rust**: TS owns the editor and rule config; everything after raw Markdown is Rust.

```
markdown → preview_compile IPC ({ markdown, config })
         → Rust: Engine::compile (preamble + markdown emit → typst → CompiledDocument)
                 → export::svg::to_svg_pages → PreviewSession per-page SVG cache
         → PageManifest → A4 preview <img src="ezdoc-page://N?v=hash"> (protocol reads cache)
```

### Rules layer (`src/engine/`)

Pure TS, no UI deps; `src/engine/index.ts` is the sole public API. Single source of truth for `RuleConfig` (Zod + validation + built-in YAML). `compileRule` (CSS) and `MarkdownParser` are v0.1 legacy, pending removal.

- Zod defines `RuleConfig`; built-ins YAML via `schema/yaml-mapper.ts`; `validateRule()` is hand-written (compose `patternValidator`, `setValidator`, `typeValidator`).
- `rule.rs` is a hand-written serde mirror (no codegen); parity test keeps fixture `src/engine/schema/test/rule-config-full.json` and the Rust structs in sync — change both sides together.
- Engine errors are i18n-free `ValidationErrorCode`/`ParseErrorCode`; app translates via `ERROR_CODE_TO_I18N_KEY`.

### Typesetting engine (`src-tauri/src/engine/`)

Pure Rust, no Tauri deps; `mod.rs` is the entire public surface, layered by abstraction level: capability (`Engine`), export (`export::*` pure functions), session (`PreviewSession`). Internal packages are private — `ezdoc-cli` consumes the crate as an external library, which enforces the layering at compile time. The engine only produces bytes/strings; file I/O (writing PDFs, protocol responses) belongs to the adapter layer.

- `preamble/` — `RuleConfig` → Typst preamble (`content.rs` text/par/heading rules; `page.rs` page/pagination; `numbering.rs` shared heading+page numbering; `value.rs` CSS → Typst values).
- `markdown/` — `prescan.rs` cuts `:::` containers + `disabledSyntax`; `emit.rs` comrak AST → Typst source with escaping.
- `compiler/` — `Compiler` (`build_source`, `compile` → opaque `CompiledDocument`; preamble cache keyed by config fingerprint) + `world.rs` (shared `Arc<FontStore>` + per-compile `World`, `&self` concurrency).
- `export/` — stateless pure functions per format, consuming `CompiledDocument`: `pdf::to_pdf` → bytes, `svg::to_svg_pages` → per-page strings + dimensions. No I/O; new formats add a submodule without touching the compiler.
- `preview/` — `PreviewSession` holds `Arc<Engine>` + per-page SVG cache (RwLock) + monotonic revision; session state, not an engine capability (CLI skips it, future server creates one per client).
- `fonts/` — `FontManager`: background scan thread + disk cache; `Engine::lookup_fonts` resolves rule font names.
- `geometry_test.rs` — render-level regression: compile real docs, walk `Frame` items, assert ink geometry; extend for typesetting changes rather than only string-asserting the preamble.

Tauri adapters live outside `engine/`:
- `src-tauri/src/commands.rs` — `preview_compile` (via `PreviewSession`), `list_fonts`, `export_pdf` (compile + `export::pdf::to_pdf` + `fs::write` here).
- `src-tauri/src/protocol.rs` — `ezdoc-page://N?v=hash` serves SVG bytes from the `PreviewSession` cache (no IPC); page number is the URI host.
- `src-tauri/src/lib.rs` — manages `Arc<Engine>` and `Arc<PreviewSession>` as separate Tauri state.

### App layer & Tauri

- `A4Paper.tsx` renders `<img src="ezdoc-page://N?v=hash">`; `use-preview-pipeline.ts` is the single preview loop (coalescing + adaptive trailing window, `revision` guard drops stale). `use-markdown.ts` / `use-paginator.ts` are legacy leftovers.
- `src/stores/` Zustand; `src/lib/` app utilities + export HTML; PDF export calls Tauri `export_pdf` (Typst pipeline).
- Cargo package `tauri-native`, lib `tauri_native_lib`; `src-tauri/src/bin/ezdoc-cli.rs` is a standalone CLI; navigation plugin opens external `http(s)/mailto/tel` in the system browser; window hidden until `PageLoadEvent::Finished`.

## Conventions

- Prettier: no semicolons, double quotes, 2 spaces, 80 columns, ES5 trailing commas.
- TypeScript strict with `noUnusedLocals`, `noUnusedParameters`, `erasableSyntaxOnly`; use `import type`.
- `@/` aliases `src/`. Use hugeicons; shadcn/ui lives in `src/components/ui/`.
- Rust typesetting comments are Chinese; commits use a `typesetting` scope (`fix(typesetting): …`, `feat(typesetting): …`).
- `cargo fmt --check` has widespread pre-existing drift — only avoid adding NEW drift.
- Pushing a `v*` tag triggers `.github/workflows/release.yml`; no separate CI workflow.
- After release step 1, simplify `CHANGELOG.md`; preserve the raw `### Commits` list.
