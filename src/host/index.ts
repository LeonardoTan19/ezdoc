/**
 * Entry point for the current host. The UI gets `engine` / `platform` only from
 * here and never imports `./tauri/*` or `@tauri-apps/*` directly (enforced by
 * test/boundary.test.ts).
 *
 * Tauri is the only host today; adding a Web host means choosing at build time
 * (Vite alias) so the Web bundle never pulls in `@tauri-apps`.
 */
import { tauriEngine } from "./tauri/engine"
import { tauriPlatform } from "./tauri/platform"

export type * from "./types"

export const engine = tauriEngine
export const platform = tauriPlatform
