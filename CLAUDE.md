# CLAUDE.md

## Commands

Bun package manager; Vite + React 19 frontend, Tauri 2 desktop shell.

```bash
bun install
bun run dev                # Vite on port 1420 (strict)
bun run tauri dev          # full desktop app
bun run build              # tsc -b && vite build
bun run typecheck          # tsc --noEmit only; less strict than build
bun lint              # Bun linter
bun fmt               # Bun formatter
bun run tauri build

bunx vitest run

# Rust tests (from src-tauri/; geometry_test.rs compiles real Typst docs, ~5s)
cargo test -p ezdoc-typeset -p ezdoc-rules

cargo check --manifest-path src-tauri/Cargo.toml
cargo fmt --check                          # bare rustfmt not authoritative (edition mismatch); avoid NEW drift

# CLI (ezdoc-cli --help for the rest: rules list|show|check, fonts check, schema)
cargo run --manifest-path src-tauri/Cargo.toml -p ezdoc-cli -- build <input.md> [-r <rule id|rule.yaml>] [-o <out>]

bun run release <major|minor|patch|x.y.z>  # bump versions + scaffold changelog
bun run release commit                     # build + tests, commit, tag
```

## Architecture

Preview rendering is **Typst inside Rust**: TS owns the editor and UI state; rule parsing/serialization, builtin rules, validation and everything after raw Markdown is Rust. The engine is host-agnostic so the same UI can run on Tauri (IPC) or the web (WASM, planned).

`markdown → engine.preview → {method:"preview"} via host transport → Api::call → PreviewSession::compile → Engine::compile → export::svg::to_svg_pages → PreviewSession cache → PageManifest → A4 <img src="ezdoc-page://N?v=hash">`（协议读缓存）。

### Typesetting engine (`src-tauri/crates/ezdoc-typeset/src/`)

Pure Rust, no Tauri deps; `lib.rs` is the entire public surface, layered by abstraction level: capability (`Engine`), export (`export::*` pure functions), session (`PreviewSession`). Internal packages are private — `ezdoc-cli` consumes the crate as an external library, which enforces the layering at compile time. The engine only produces bytes/strings; file I/O (writing PDFs, protocol responses) belongs to the adapter layer.

- `preamble/` — `RuleConfig` → Typst preamble (`content.rs` text/par/heading rules; `page.rs` page/pagination; `numbering.rs` shared heading+page numbering; `value.rs` CSS → Typst values).
- `markdown/` — `prescan.rs` cuts `:::` containers + `disabledSyntax`; `emit.rs` comrak AST → Typst source with escaping.
- `compiler/` — `Compiler` (`build_source`, `compile` → opaque `CompiledDocument`; preamble cache keyed by config fingerprint) + `world.rs` (shared `Arc<FontStore>` + per-compile `World`, `&self` concurrency).
- `export/` — stateless pure functions per format, consuming `CompiledDocument`: `pdf::to_pdf` → bytes, `svg::to_svg_pages` → per-page strings + dimensions. No I/O; new formats add a submodule without touching the compiler.
- `preview/` — `PreviewSession` holds `Arc<Engine>` + per-page SVG cache (RwLock) + monotonic revision; session state, not an engine capability (CLI skips it, future server creates one per client).
- `fonts/` — `FontManager`: background scan thread + disk cache; `Engine::lookup_fonts` resolves rule font names.

Rules (`src-tauri/crates/ezdoc-rules/`): `RuleConfig` serde model, `yaml` (YAML ⇄ RuleConfig), `builtin` (YAML in `builtin/` embedded at compile time, ids like `gb-t-9704`), `validate`, `schema` (hand-written field tree for the settings form, locked to the model by `rule-config-paths.json`). No typst deps.

CLI (`src-tauri/crates/ezdoc-cli/`): depends only on `ezdoc-typeset` (no Tauri/webkit). User-facing text lives in `msg.rs` (Chinese; the i18n seam — callers never build strings), clap help in `cli.rs`. Results → stdout, progress/warnings/errors → stderr; exit codes 1 failure / 2 usage / 3 I/O. `schema` prints the rule field tree — that output *is* the frontend test fixture (`src/engine/schema/test/rule-schema.json`).

Host protocol (`src-tauri/crates/ezdoc-api/`): `Request` enum (`{method, params}`, camelCase) + `Api::call_json` single dispatch + `ApiError {code, message, diagnostics?}`. New engine capability = add a variant + match arm here, then the TS mirror in `src/host/engine-client.ts`; host shells don't change. Binary/transport-specific capabilities are typed methods instead (`export_pdf` → bytes, `page_svg`).

Tauri shell (`src-tauri/src/`) is transport only:
- `commands.rs` — `engine` (forwards to `Api::call_json`) and `export_pdf` (Api bytes + `fs::write` to the dialog path).
- `protocol.rs` — `ezdoc-page://N?v=hash` serves `Api::page_svg` (no IPC).
- `lib.rs` — builds `Engine`, manages one `Arc<Api>`.

### App layer & Tauri

- `src/host/` is the only host boundary: UI imports `engine` / `platform` from `@/host`. `engine-client.ts` maps `EngineClient` methods to the wire protocol once; each host supplies a transport (`host/tauri/`). `@tauri-apps/*` imports outside `src/host/tauri/` fail `host/test/boundary.test.ts`.
- `A4Paper.tsx` renders `<img src={engine.pageSrc(n, hash)}>`; `use-preview-pipeline.ts` is the single preview loop (coalescing + adaptive trailing window, `revision` guard drops stale).
- `src/stores/` Zustand (`rule-store` fetches builtins *and* the rule schema from the engine, async); `src/lib/` app utilities.
- `src/engine/schema/` is types only (`RuleConfig` mirror + `SchemaFieldDescriptor`); no Zod, no second schema — the form is driven by `engine.schema()`.
- Cargo package `ezdoc`, lib `ezdoc_lib`. All crates inherit `[workspace.package] version`.

## Conventions

- `@/` aliases `src/`. Use hugeicons; shadcn/ui lives in `src/components/ui/`.
- Comments and test titles are English, one sentence, ≤100 columns; details go in tests. Rust `///` gets `# Errors` / `# Panics` where relevant. References: `preamble/content.rs`, `src/stores/rule-store.ts`. Chinese user-facing text (`ezdoc-cli`, `src/locales`) stays Chinese.
- Commits use an `engine` scope (`fix(engine): …`, `feat(engine): …`).
- `cargo fmt --check` has widespread pre-existing drift — only avoid adding NEW drift.
