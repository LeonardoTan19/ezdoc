//! 极简 CLI：把 Markdown + 规则 YAML 直接编译成 PDF。
//!
//! 用法：
//!   ezdoc-cli <input.md> <rule-config.yaml> <output.pdf>
//!
//! 这是 typesetting 核心脱离 Tauri 后的第一个独立入口；后续 server / 批量
//! 转换都可以基于 `typesetting::service` 继续扩展。
//!

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use tauri_native_lib::typesetting::engine::TypstEngine;
use tauri_native_lib::typesetting::rule::RuleConfig;
use tauri_native_lib::typesetting::service;

/// 把 Markdown + 规则 YAML 编译成 PDF。
#[derive(Parser, Debug)]
#[command(
    name = "ezdoc-cli",
    version,
    about = "把 Markdown + 规则 YAML 编译成 PDF"
)]
struct Cli {
    /// 输入的 Markdown 文件路径
    input: PathBuf,

    /// 规则配置文件路径（YAML；兼容 JSON）
    rule: PathBuf,

    /// 输出的 PDF 文件路径
    output: PathBuf,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let markdown = match std::fs::read_to_string(&cli.input) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("failed to read markdown {}: {e}", cli.input.display());
            return ExitCode::FAILURE;
        }
    };
    let config = match std::fs::read_to_string(&cli.rule)
        .map_err(|e| format!("failed to read rule {}: {e}", cli.rule.display()))
        .and_then(|s| serde_yaml::from_str::<RuleConfig>(&s).map_err(|e| e.to_string()))
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };

    // 桌面端与 CLI 共用同一磁盘缓存：CLI 首次运行全量扫描并写缓存，
    // 之后每次运行直接读缓存还原（毫秒级），省掉 ~18-27s 的系统字体扫描。
    let mut engine = TypstEngine::new_with_font_cache(
        &[],
        std::env::current_dir().unwrap_or_default(),
        tauri_native_lib::typesetting::fonts::default_font_cache_path(),
    );
    match service::export_pdf(&mut engine, &markdown, &config, Path::new(&cli.output)) {
        Ok(bytes) => {
            println!("wrote {bytes} bytes to {}", cli.output.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("export failed: {e}");
            ExitCode::FAILURE
        }
    }
}
