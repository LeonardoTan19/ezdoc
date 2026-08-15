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

cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml

bun bench/engine-bench.ts [--group parser|compiler|utils|end-to-end] [--no-log]
bun run release <major|minor|patch|x.y.z>  # bump versions + scaffold changelog
bun run release commit                     # build + tests, commit, tag
```

Tests live beside code in `test/` directories. Vitest uses jsdom and globals.

## Architecture

ezdoc compiles Markdown and typography rules into a paginated styled-document preview.

### Engine (`src/engine/`)

Pure TypeScript with no UI dependencies. Engine code may import only from `engine/` and npm packages—never `lib/`, `hooks/`, `stores/`, or `components/`. Inject selectors; keep CSS classes and i18n in the app layer.

`src/engine/index.ts` is the sole public API. Do not export internal compiler, serializer, scoping, or sanitization helpers.

- **Compiler:** `RuleConfig` → tokens → `StyleNode[]` builders → CSS serializer. Add CSS categories by registering a builder in `compiler.ts`. `HostSelectors` is required; use `DEFAULT_HOST` at callers. Treat `paperContent` as one compound selector.
- **Parser:** preprocess → markdown-it → token processing → render → HTML postprocess. Extend by registering a processor in `parser/processors/`, not by changing `MarkdownParser`.
- **Schema/validation:** Zod defines `RuleConfig`; built-ins are YAML mapped through `schema/yaml-mapper.ts`. `validateRule()` is hand-written—compose `patternValidator`, `setValidator`, and `typeValidator` before adding bespoke validation.
- Engine errors are i18n-free `ValidationErrorCode`/`ParseErrorCode`; the app translates them through `ERROR_CODE_TO_I18N_KEY`.

### App layer

- `src/components/` — editor/preview, settings, and shadcn/ui primitives.
- `src/stores/` — Zustand state; `src/hooks/` — React adapters.
- `src/lib/` — app utilities, pagination, and export HTML generation.
- PDF export calls Tauri `export_pdf` and requires configured Chromium.
- Keep types in `engine/index.ts`; use pure functions and React hooks, not a `RuleEngine`, adapter, or separate `types/` layer.

### Tauri (`src-tauri/`)

Rust entry is `src-tauri/src/lib.rs`; Cargo package is `tauri-native`, lib `tauri_native_lib`. The custom navigation plugin opens external `http(s)`, `mailto`, and `tel` links with the system browser while allowing internal hosts. The main window stays hidden until `PageLoadEvent::Finished`.

## Conventions

- Prettier: no semicolons, double quotes, 2 spaces, 80 columns, ES5 trailing commas.
- TypeScript is strict with `noUnusedLocals`, `noUnusedParameters`, and `erasableSyntaxOnly`; use `import type`.
- `@/` aliases `src/`. Use hugeicons; shadcn/ui lives in `src/components/ui/`.
- Pushing a `v*` tag triggers `.github/workflows/release.yml`; there is no separate CI workflow.
- After release step 1, simplify `CHANGELOG.md`: consolidate entries, drop trivial chores, and preserve the raw `### Commits` list as source of truth.
