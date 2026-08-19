use std::sync::Arc;
use tauri::webview::PageLoadEvent;
use tauri_plugin_log::{Target, TargetKind};
use tauri_plugin_opener::OpenerExt;

mod commands;
mod protocol;
pub mod typesetting;

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

fn external_navigation_plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::<R>::new("external-navigation")
        .on_navigation(|webview, url| {
            let is_internal_host = matches!(
                url.host_str(),
                Some("localhost") | Some("127.0.0.1") | Some("tauri.localhost") | Some("::1")
            );

            let is_internal = url.scheme() == "tauri" || is_internal_host;

            if is_internal {
                return true;
            }

            let is_external_link = matches!(url.scheme(), "http" | "https" | "mailto" | "tel");

            if is_external_link {
                log::info!("opening external link in system browser: {}", url);
                let _ = webview.opener().open_url(url.as_str(), None::<&str>);
                return false;
            }

            true
        })
        .build()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .targets([
                    Target::new(TargetKind::Stdout),
                    Target::new(TargetKind::LogDir { file_name: None }),
                    Target::new(TargetKind::Webview),
                ])
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(external_navigation_plugin())
        .invoke_handler(tauri::generate_handler![
            greet,
            commands::list_fonts,
            commands::preview_compile,
            commands::export_pdf
        ]);

    protocol::register_protocol(builder)
        // TypstEngine 使用 `Arc<FontStore>` + per-request world，compile 是
        // `&self`，因此直接 manage `Arc<TypstEngine>` 即可并发调用，不再用
        // Mutex 串行化。font_dirs 暂无配置入口 → 空（系统字体兜底）；
        // document_dir 暂取进程目录作占位。`new_with_font_cache` 立即返回：
        // 系统字体扫描（~18-27s debug）在后台线程跑，同步扫描会堵住窗口创建；
        // 扫描结果落磁盘缓存（`fonts::default_font_cache_path`），之后的启动
        // 直接读缓存还原，毫秒级可用。
        .manage(Arc::new(typesetting::engine::TypstEngine::new_with_font_cache(
            &[],
            std::env::current_dir().unwrap_or_default(),
            typesetting::fonts::default_font_cache_path(),
        )))
        .on_page_load(|webview, payload| {
            if webview.label() == "main" && matches!(payload.event(), PageLoadEvent::Finished) {
                log::info!("main webview finished loading");
                let _ = webview.window().show();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
