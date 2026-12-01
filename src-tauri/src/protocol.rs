//! The `ezdoc-page://` custom protocol serves SVG bytes from the `Api` preview cache.
//!
//! URLs look like `ezdoc-page://<page>?v=<hash>`, and the webview caches by URL.
//! When only the last page changes, the earlier URLs stay stable and refetch zero bytes.

use std::sync::Arc;

use tauri::Manager;

use ezdoc_api::Api;

/// Registers the `ezdoc-page://` protocol.
/// The handler reads the preview cache directly and never serializes against compilation.
pub fn register_protocol<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.register_uri_scheme_protocol("ezdoc-page", |ctx, request| {
        // The page number lives in the URI authority, not the path.
        // `http::Uri` parses `ezdoc-page://1?v=abc` as host "1" and path "/".
        let uri = request.uri();
        let page = uri
            .host()
            .and_then(|h| h.parse::<usize>().ok())
            .or_else(|| uri.path().trim_start_matches('/').parse::<usize>().ok())
            .unwrap_or(0);
        // `http::Uri` has no `query_pairs()`, so `query()` returns the raw `v=abc123` string.
        // The hash is hexadecimal, so no URL decoding is needed.
        let hash = uri
            .query()
            .unwrap_or_default()
            .split('&')
            .filter_map(|kv| kv.split_once('='))
            .find(|(k, _)| *k == "v")
            .map(|(_, v)| v.to_owned())
            .unwrap_or_default();

        let api = ctx.app_handle().state::<Arc<Api>>();
        match api.page_svg(page, &hash) {
            // The cache returns a shared Arc but the body needs an owned Vec, so copy once here.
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
    /// The frontend URL `ezdoc-page://1?v=abc` puts the page number in the authority.
    /// `http::Uri` reports "/" as the path, which cannot normalize to a number.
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
        // A non-numeric host such as `ezdoc-page://host/5?v=...` falls back to parsing the path.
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
        // WebView2 lacks custom schemes, so convertFileSrc rewrites the URL.
        // The result is `http://ezdoc-page.localhost/<page>`.
        // Its host is non-numeric, so page parsing falls back to the path.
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
