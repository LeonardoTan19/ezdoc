import { save } from "@tauri-apps/plugin-dialog"
import { openUrl } from "@tauri-apps/plugin-opener"
import type { Platform, SaveTarget } from "../types"

export const tauriPlatform: Platform = {
  async pickSaveTarget({ suggestedName, filters }) {
    const path = await save({ defaultPath: suggestedName, filters })
    // The path is the handle; unwrapped by pathFromTarget in ./engine.
    return path ? (path as unknown as SaveTarget) : null
  },

  openExternal: (url) => openUrl(url),
}
