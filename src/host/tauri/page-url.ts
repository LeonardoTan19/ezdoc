import { convertFileSrc } from "@tauri-apps/api/core"

/**
 * Builds the <img src> for an ezdoc-page:// preview SVG page.
 *
 * Generate it through the official `convertFileSrc`: Windows/Android WebView2
 * cannot register a real custom scheme, so Tauri rewrites the protocol to
 * `http://<scheme>.localhost/<path>`, while macOS/Linux (WebKit) gets
 * `ezdoc-page://localhost/<path>`. Hand-building `ezdoc-page://<page>` only works
 * on WebKit and renders a blank preview on Windows.
 *
 * The page number goes in the path with a fixed localhost host so both forms
 * (host non-numeric → path fallback) parse in protocol.rs. `?v=<hash>` is the
 * webview cache key, so trailing changes leave the first N−1 URLs untouched.
 */
export function pageUrl(page: number, hash: string): string {
  const base = convertFileSrc(`${page}`, "ezdoc-page")
  return `${base}?v=${hash}`
}
