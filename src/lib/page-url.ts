import { convertFileSrc } from "@tauri-apps/api/core"

/**
 * 生成 ezdoc-page:// 预览页 SVG 的 <img src>（spec §3/§4）。
 *
 * 必须经由官方 `convertFileSrc` 生成 —— Windows/Android 上 WebView2 不能注册
 * 真正的自定义 scheme，Tauri 把协议重写成 `http://<scheme>.localhost/<path>`；
 * macOS/Linux（WebKit）则是 `ezdoc-page://localhost/<path>`。手拼
 * `ezdoc-page://<page>`（页号在 host）只在 WebKit 成立，Windows 预览会白屏。
 *
 * 页号放 path，host 固定 localhost：两边（host 非数字 → path 回退）都能被
 * protocol.rs 解析。`?v=<hash>` 是 webview 缓存键：改动只在末页时前 N−1 页
 * URL 不变，零字节重取。
 */
export function pageUrl(page: number, hash: string): string {
  const base = convertFileSrc(`${page}`, "ezdoc-page")
  return `${base}?v=${hash}`
}
