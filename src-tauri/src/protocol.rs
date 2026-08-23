//! ezdoc-page:// 自定义协议（spec §4 / D4）：从 PreviewSession 缓存取 SVG 字节。
//!
//! URL 形如 `ezdoc-page://<page>?v=<hash>`。webview 按 URL 缓存（spec §3）：
//! 改动只在末页时，前 N−1 页 URL 不变 → 零字节重取。

use std::sync::Arc;

use tauri::Manager;

use ezdoc_typeset::PreviewSession;

/// 注册 `ezdoc-page://` 协议。handler 直接读共享预览会话的缓存，
/// 不与编译操作串行。
pub fn register_protocol<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.register_uri_scheme_protocol("ezdoc-page", |ctx, request| {
        // URL 形如 ezdoc-page://0?v=<hash>。页号在 authority（host），不在 path：
        // `http::Uri` 把 `ezdoc-page://1?v=abc` 解析成 host="1"、path="/"。
        // 旧代码从 path 解析，永远 `unwrap_or(0)` 落回第 0 页 → 第 2 页起 404。
        let uri = request.uri();
        let page = uri
            .host()
            .and_then(|h| h.parse::<usize>().ok())
            .or_else(|| uri.path().trim_start_matches('/').parse::<usize>().ok())
            .unwrap_or(0);
        // http::Uri 没有 query_pairs()；query() 给原始串（形如 "v=abc123"）。
        // hash 是十六进制，无需 URL 解码。
        let hash = uri
            .query()
            .unwrap_or_default()
            .split('&')
            .filter_map(|kv| kv.split_once('='))
            .find(|(k, _)| *k == "v")
            .map(|(_, v)| v.to_owned())
            .unwrap_or_default();

        let preview = ctx.app_handle().state::<Arc<PreviewSession>>();
        match preview.svg_for(page, &hash) {
            // 缓存返回共享 Arc；http Response 的 body 要独占 Vec，仅此处复制一次。
            Some(bytes) => tauri::http::Response::builder()
                .status(200)
                .header("Content-Type", "image/svg+xml")
                .body(bytes.to_vec())
                .unwrap_or_default(),
            None => tauri::http::Response::builder()
                .status(404)
                .body(Vec::new())
                .unwrap_or_default(),
        }
    })
}

#[cfg(test)]
mod tests {
    /// 前端 URL 形如 `ezdoc-page://1?v=abc`：页号在 authority（host），path 是
    /// `http::Uri` 给的 "/"（空串也归一化不成数字）。旧代码从 path 解析页号，
    /// 永远 `unwrap_or(0)` 落回第 0 页 → 第 2 页起全部 404。
    #[test]
    fn page_number_lives_in_uri_authority_not_path() {
        let uri: tauri::http::Uri = "ezdoc-page://1?v=abc".parse().unwrap();
        assert_eq!(uri.host(), Some("1"));
        assert_eq!(uri.path(), "/");
        assert_eq!(uri.query(), Some("v=abc"));
    }

    #[test]
    fn page_parses_from_host() {
        let uri: tauri::http::Uri = "ezdoc-page://2?v=xyz".parse().unwrap();
        let page = uri
            .host()
            .and_then(|h| h.parse::<usize>().ok())
            .or_else(|| uri.path().trim_start_matches('/').parse::<usize>().ok())
            .unwrap_or(0);
        assert_eq!(page, 2);
    }

    #[test]
    fn page_parses_from_path_as_fallback() {
        // host 非数字（如 ezdoc-page://host/5?v=…）时，回退到 path 解析页号。
        let uri: tauri::http::Uri = "ezdoc-page://host/5?v=xyz".parse().unwrap();
        assert_eq!(uri.host(), Some("host"));
        let page = uri
            .host()
            .and_then(|h| h.parse::<usize>().ok())
            .or_else(|| uri.path().trim_start_matches('/').parse::<usize>().ok())
            .unwrap_or(0);
        assert_eq!(page, 5);
    }

    #[test]
    fn page_parses_from_windows_rewritten_url() {
        // Windows/Android 的 WebView2 不支持自定义 scheme：convertFileSrc 把 URL
        // 重写为 http://ezdoc-page.localhost/<page>，host 非数字 → 回退 path 解析。
        let uri: tauri::http::Uri = "http://ezdoc-page.localhost/0?v=abc".parse().unwrap();
        assert_eq!(uri.host(), Some("ezdoc-page.localhost"));
        assert_eq!(uri.path(), "/0");
        assert_eq!(uri.query(), Some("v=abc"));
        let page = uri
            .host()
            .and_then(|h| h.parse::<usize>().ok())
            .or_else(|| uri.path().trim_start_matches('/').parse::<usize>().ok())
            .unwrap_or(0);
        assert_eq!(page, 0);
    }
}
