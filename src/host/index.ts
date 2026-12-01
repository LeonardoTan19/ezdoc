/**
 * 当前宿主的实现入口。UI 只从这里拿 `engine` / `platform`，不直接 import
 * `./tauri/*` 或 `@tauri-apps/*`（由 test/boundary.test.ts 守住）。
 *
 * 目前只有 Tauri 一个宿主；加 Web 宿主时改成构建期选择（Vite alias），让 Web
 * 产物里不打进 `@tauri-apps`。
 */
import { tauriEngine } from "./tauri/engine"
import { tauriPlatform } from "./tauri/platform"

export type * from "./types"

export const engine = tauriEngine
export const platform = tauriPlatform
