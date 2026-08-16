import { create } from "zustand"
import { createJSONStorage, persist } from "zustand/middleware"
import {
  attachFlushOnPageHide,
  createThrottledStorage,
} from "@/lib/throttled-storage"
import type { PageManifest } from "@/lib/types"

const DOC_STORAGE_KEY = "ezdoc-document"

/**
 * 文档写盘走节流层。
 *
 * persist 默认在每次 set 之后同步序列化并写 localStorage，而 content 是每按
 * 一个键就 set 的 —— 那次写入直接压在按键的关键路径上。节流层把窗口内的写入
 * 合并成一次，并排到空闲时段执行；页面隐藏、卸载时立即落盘。
 */
const throttledStorage = createThrottledStorage({
  // 惰性访问：测试环境可能在导入本模块之后才补 localStorage。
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
  html: string
  /** 最近一次被接受的 Typst 排版 manifest（null = 尚未编译成功）。 */
  manifest: PageManifest | null
  title: string
  isDirty: boolean
  lastSaved: string | null

  setContent: (content: string) => void
  updateHtml: (html: string) => void
  /** spec §3：只接受 revision 严格大于当前值的 manifest，过期 IPC 响应直接丢弃。 */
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
      html: "",
      manifest: null,
      title: "",
      isDirty: false,
      lastSaved: null,

      setContent(content) {
        set({ content, isDirty: true })
      },

      updateHtml(html) {
        set({ html })
      },

      updateManifest(manifest) {
        set((state) => {
          // spec §3：revision 单调递增。IPC 响应可能乱序（前一轮未回、后一轮已
          // 发），只有 revision 大于当前接受值的才算数，否则整份丢弃。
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
          html: "",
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
      // html 不落盘：它由 content 完全决定，重算一次即可，而持久化它等于把
      // 每次按键的序列化量翻倍。
      partialize: (state) => ({
        content: state.content,
        title: state.title,
        lastSaved: state.lastSaved,
      }),
    }
  )
)
