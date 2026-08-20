//! 极简 CLI：把 Markdown + 规则 YAML 直接编译成 PDF。
//!
//! 用法：
//!   ezdoc-cli <input.md> <rule-config.yaml> <output.pdf>
//!
//! 这是排版引擎脱离 Tauri 后的第一个独立入口；后续 server / 批量转换都可以
//! 基于 `engine::Engine` + `engine::export` 继续扩展。本 bin 把
//! `tauri_native_lib` 当外部库用，只能触到 engine 的公共表面 —— 它能编译
//! 本身就是分层自洽的验证。引擎只产字节，落盘是本适配层的职责。
//!

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use tauri_native_lib::engine::{export, Engine, RuleConfig};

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

    // 桌面端与 CLI 共用同一磁盘字体缓存（Engine::new 内部决定路径）：
    // CLI 首次运行全量扫描并写缓存，之后每次运行毫秒级还原。
    let engine = Engine::new(&[], std::env::current_dir().unwrap_or_default());
    let doc = match engine.compile(&markdown, &config) {
        Ok(doc) => doc,
        Err(e) => {
            eprintln!("compile failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    let bytes = match export::pdf::to_pdf(&doc) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!("pdf export failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(e) = std::fs::write(&cli.output, &bytes) {
        eprintln!("failed to write {}: {e}", cli.output.display());
        return ExitCode::FAILURE;
    }
    println!("wrote {} bytes to {}", bytes.len(), cli.output.display());
    ExitCode::SUCCESS
}
