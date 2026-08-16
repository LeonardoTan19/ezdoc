//! ezdoc-page:// 自定义协议（spec §4 / D4）：从 TypstEngine 缓存取 SVG 字节。
//!
//! URL 形如 `ezdoc-page://<page>?v=<hash>`。webview 按 URL 缓存（spec §3）：
//! 改动只在末页时，前 N−1 页 URL 不变 → 零字节重取。

use tauri::Manager;

/// 注册 `ezdoc-page://` 协议。handler 与 preview_compile 共用同一把锁：
/// `Mutex<TypstEngine>`（见 typesetting/mod.rs 的 preview_compile command 说明）。
pub fn register_protocol<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.register_uri_scheme_protocol("ezdoc-page", |ctx, request| {
        // URL 形如 ezdoc-page://0?v=<hash>；path 是页号。
        let path = request.uri().path();
        let page: usize = path.trim_start_matches('/').parse().unwrap_or(0);
        // http::Uri 没有 query_pairs()；query() 给原始串（形如 "v=abc123"）。
        // hash 是十六进制，无需 URL 解码。
        let hash = request
            .uri()
            .query()
            .unwrap_or_default()
            .split('&')
            .filter_map(|kv| kv.split_once('='))
            .find(|(k, _)| *k == "v")
            .map(|(_, v)| v.to_owned())
            .unwrap_or_default();

        // 与 preview_compile 同锁：Mutex<TypstEngine>（见 command 的 Mutex 说明）。
        let engine = ctx.app_handle().state::<std::sync::Mutex<super::engine::TypstEngine>>();
        let engine = match engine.lock() {
            Ok(guard) => guard,
            Err(_) => {
                return tauri::http::Response::builder()
                    .status(503)
                    .body(Vec::new())
                    .unwrap_or_default()
            }
        };
        match engine.svg_for(page, &hash) {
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
