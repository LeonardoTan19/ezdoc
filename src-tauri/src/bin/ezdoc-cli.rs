//! 极简 CLI：把 Markdown + 规则 JSON 直接编译成 PDF。
//!
//! 用法：
//!   ezdoc-cli <input.md> <rule-config.json> <output.pdf>
//!
//! 这是 typesetting 核心脱离 Tauri 后的第一个独立入口；后续 server / 批量
//! 转换都可以基于 `typesetting::service` 继续扩展。

use std::path::Path;
use std::process::ExitCode;

use tauri_native_lib::typesetting::engine::TypstEngine;
use tauri_native_lib::typesetting::rule::RuleConfig;
use tauri_native_lib::typesetting::service;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        eprintln!("usage: ezdoc-cli <input.md> <rule-config.json> <output.pdf>");
        return ExitCode::from(2);
    }

    let markdown = match std::fs::read_to_string(&args[1]) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("failed to read markdown: {e}");
            return ExitCode::FAILURE;
        }
    };
    let config = match std::fs::read_to_string(&args[2])
        .map_err(|e| format!("failed to read config: {e}"))
        .and_then(|s| serde_json::from_str::<RuleConfig>(&s).map_err(|e| e.to_string()))
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };

    let mut engine = TypstEngine::new(&[], std::env::current_dir().unwrap_or_default());
    match service::export_pdf(&mut engine, &markdown, &config, Path::new(&args[3])) {
        Ok(bytes) => {
            println!("wrote {bytes} bytes to {}", args[3]);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("export failed: {e}");
            ExitCode::FAILURE
        }
    }
}
