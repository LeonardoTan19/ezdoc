//! ezdoc 命令行：按排版规则把 Markdown 排成 PDF。
//!
//! 约定：结果（PDF、YAML、列表）写 stdout，进度/警告/错误写 stderr；退出码见
//! [`error::ExitKind`]。面向用户的文案集中在 [`msg`]。

mod build;
mod cli;
mod engine;
mod error;
mod fonts;
mod msg;
mod rule_ref;
mod rules;
mod schema;

use std::process::ExitCode;

use clap::Parser;

use cli::{Cli, Command, FontsCommand};

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Build(args) => build::run(args),
        Command::Rules { command } => rules::run(command),
        Command::Fonts {
            command: FontsCommand::Check(args),
        } => fonts::check(args),
        Command::Schema => schema::print(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            e.report();
            e.exit_code()
        }
    }
}
