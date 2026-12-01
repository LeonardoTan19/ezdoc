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

# CLI
cargo run --manifest-path src-tauri/Cargo.toml -p ezdoc --bin ezdoc-cli -- <input.md> <rule-config.json> <output.pdf>

bun run release <major|minor|patch|x.y.z>  # bump versions + scaffold changelog
bun run release commit                     # build + tests, commit, tag
```

## Architecture

Preview rendering is **Typst inside Rust**: TS owns the editor and rule config; everything after raw Markdown is Rust.

`markdown → preview_compile IPC → Engine::compile → export::svg::to_svg_pages → PreviewSession cache → PageManifest → A4 <img src="ezdoc-page://N?v=hash">`（协议读缓存）。

### Typesetting engine (`src-tauri/crates/ezdoc-typeset/src/`)

Pure Rust, no Tauri deps; `lib.rs` is the entire public surface, layered by abstraction level: capability (`Engine`), export (`export::*` pure functions), session (`PreviewSession`). Internal packages are private — `ezdoc-cli` consumes the crate as an external library, which enforces the layering at compile time. The engine only produces bytes/strings; file I/O (writing PDFs, protocol responses) belongs to the adapter layer.

- `preamble/` — `RuleConfig` → Typst preamble (`content.rs` text/par/heading rules; `page.rs` page/pagination; `numbering.rs` shared heading+page numbering; `value.rs` CSS → Typst values).
- `markdown/` — `prescan.rs` cuts `:::` containers + `disabledSyntax`; `emit.rs` comrak AST → Typst source with escaping.
- `compiler/` — `Compiler` (`build_source`, `compile` → opaque `CompiledDocument`; preamble cache keyed by config fingerprint) + `world.rs` (shared `Arc<FontStore>` + per-compile `World`, `&self` concurrency).
- `export/` — stateless pure functions per format, consuming `CompiledDocument`: `pdf::to_pdf` → bytes, `svg::to_svg_pages` → per-page strings + dimensions. No I/O; new formats add a submodule without touching the compiler.
- `preview/` — `PreviewSession` holds `Arc<Engine>` + per-page SVG cache (RwLock) + monotonic revision; session state, not an engine capability (CLI skips it, future server creates one per client).
- `fonts/` — `FontManager`: background scan thread + disk cache; `Engine::lookup_fonts` resolves rule font names.

Tauri adapters live in `src-tauri/src/`:
- `src-tauri/src/commands.rs` — `preview_compile` (via `PreviewSession`), `list_fonts`, `export_pdf` (compile + `export::pdf::to_pdf` + `fs::write` here).
- `src-tauri/src/protocol.rs` — `ezdoc-page://N?v=hash` serves SVG bytes from the `PreviewSession` cache (no IPC); page number is the URI host.
- `src-tauri/src/lib.rs` — manages `Arc<Engine>` and `Arc<PreviewSession>` as separate Tauri state.

### App layer & Tauri

- `A4Paper.tsx` renders `<img src="ezdoc-page://N?v=hash">`; `use-preview-pipeline.ts` is the single preview loop (coalescing + adaptive trailing window, `revision` guard drops stale).
- `src/stores/` Zustand; `src/lib/` app utilities; PDF export calls Tauri `export_pdf` (Typst pipeline).
- Cargo package `ezdoc`, lib `ezdoc_lib`; `src-tauri/src/bin/ezdoc-cli.rs` is a standalone CLI.

## Conventions

- `@/` aliases `src/`. Use hugeicons; shadcn/ui lives in `src/components/ui/`.
- Rust typesetting comments are Chinese; commits use an `engine` scope (`fix(engine): …`, `feat(engine): …`).
- `cargo fmt --check` has widespread pre-existing drift — only avoid adding NEW drift.
