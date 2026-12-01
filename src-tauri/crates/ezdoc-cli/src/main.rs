//! Command-line entry point that typesets Markdown into PDF following a rule.
//!
//! Results (PDF, YAML, lists) go to stdout and progress, warnings and errors to stderr.
//! Exit codes follow [`error::ExitKind`], and all user-facing text comes from [`msg`].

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
