import { create } from "zustand"
import { createJSONStorage, persist } from "zustand/middleware"
import {
  attachFlushOnPageHide,
  createThrottledStorage,
} from "@/lib/throttled-storage"
import type { PageManifest } from "@/lib/types"

const DOC_STORAGE_KEY = "ezdoc-document"

/** Throttle persistence so each keystroke doesn't serialize the document to disk. */
const throttledStorage = createThrottledStorage({
  // Lazy lookup: tests may install localStorage after this module loads.
  getItem: (key) =>
    typeof localStorage === "undefined" ? null : localStorage.getItem(key),
  setItem: (key, value) => {
    if (typeof localStorage !== "undefined") localStorage.setItem(key, value)
  },
  removeItem: (key) => {
    if (typeof localStorage !== "undefined") localStorage.removeItem(key)
  },
})

attachFlushOnPageHide(throttledStorage)

interface DocState {
  content: string
  /** Latest accepted Typst manifest (null until the first compile succeeds). */
  manifest: PageManifest | null
  title: string
  isDirty: boolean
  lastSaved: string | null

  setContent: (content: string) => void
  /** Accept only a manifest with a strictly newer revision; drop stale responses. */
  updateManifest: (manifest: PageManifest) => void
  setTitle: (title: string) => void
  save: () => void
  load: () => void
  reset: () => void
}

export const useDocStore = create<DocState>()(
  persist(
    (set) => ({
      content: "",
      manifest: null,
      title: "",
      isDirty: false,
      lastSaved: null,

      setContent(content) {
        set({ content, isDirty: true })
      },

      updateManifest(manifest) {
        set((state) => {
          // Revisions increase monotonically; out-of-order IPC responses are dropped.
          if (manifest.revision <= (state.manifest?.revision ?? 0)) {
            return state
          }
          return { manifest }
        })
      },

      setTitle(title) {
        set({ title, isDirty: true })
      },

      save() {
        set({ isDirty: false, lastSaved: new Date().toISOString() })
        // persist handles localStorage; this just clears the dirty flag
      },

      load() {
        // State is auto-hydrated by zustand persist. No-op.
      },

      reset() {
        set({
          content: "",
          manifest: null,
          title: "",
          isDirty: false,
          lastSaved: null,
        })
      },
    }),
    {
      name: DOC_STORAGE_KEY,
      storage: createJSONStorage(() => throttledStorage),
      partialize: (state) => ({
        content: state.content,
        title: state.title,
        lastSaved: state.lastSaved,
      }),
    }
  )
)
