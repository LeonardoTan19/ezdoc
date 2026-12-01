use std::sync::Arc;
use tauri::webview::PageLoadEvent;
use tauri_plugin_log::{Target, TargetKind};
use tauri_plugin_opener::OpenerExt;

mod commands;
mod protocol;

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
            commands::engine,
            commands::export_pdf
        ]);

    // Engine 内部是 `&self` 并发模型（Arc<FontStore> + per-request world），
    // 放进 `Arc<Api>` 即可并发调用。构造立即返回：系统字体扫描
    // （~18-27s debug）在后台线程跑并落磁盘缓存，之后的启动毫秒级可用。
    // font_dirs 暂无配置入口 → 空（系统字体兜底）；document_dir 暂取进程目录作占位。
    let engine = Arc::new(ezdoc_typeset::Engine::new(
        &[],
        std::env::current_dir().unwrap_or_default(),
    ));
    // Api 持引擎 + 本窗口的预览会话：engine 命令与 ezdoc-page 协议共用它。
    let api = Arc::new(ezdoc_api::Api::new(engine));

    protocol::register_protocol(builder)
        .manage(api)
        .on_page_load(|webview, payload| {
            if webview.label() == "main" && matches!(payload.event(), PageLoadEvent::Finished) {
                log::info!("main webview finished loading");
                let _ = webview.window().show();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
