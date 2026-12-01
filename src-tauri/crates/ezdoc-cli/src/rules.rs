//! The `rules` command lists, exports and validates rules, writing results to stdout.

use ezdoc_typeset::{builtin_rules, rule_to_yaml};

use crate::cli::RulesCommand;
use crate::error::{CliError, CliResult};
use crate::{msg, rule_ref};

pub fn run(command: RulesCommand) -> CliResult {
    match command {
        RulesCommand::List => {
            list();
            Ok(())
        }
        RulesCommand::Show { rule } => show(&rule),
        RulesCommand::Check { rule } => check(&rule),
    }
}

fn list() {
    let rules = builtin_rules();
    let width = rules.iter().map(|b| b.id.len()).max().unwrap_or(0);
    for (i, builtin) in rules.iter().enumerate() {
        let marker = if i == 0 { msg::default_marker() } else { "" };
        println!("{:<width$}  {}{marker}", builtin.id, builtin.rule.name);
    }
}

fn show(arg: &str) -> CliResult {
    let loaded = rule_ref::load(Some(arg))?;
    let yaml = rule_to_yaml(&loaded.rule).map_err(|e| {
        CliError::failure(msg::rule_serialize_failed(&loaded.label)).with_details([e.message])
    })?;
    print!("{yaml}");
    Ok(())
}

fn check(arg: &str) -> CliResult {
    let loaded = rule_ref::load(Some(arg))?;
    rule_ref::ensure_valid(&loaded)?;
    println!("{}", msg::rule_valid(&loaded.label, &loaded.rule.name));
    Ok(())
}
