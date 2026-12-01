//! Resolves `-r/--rule` as a rule file path or a builtin rule id.

use std::path::Path;

use ezdoc_typeset::{
    builtin_rule, builtin_rules, parse_rule_yaml, validate_rule, IssueLevel, RuleConfig,
};

use crate::error::{CliError, CliResult};
use crate::msg;

pub struct LoadedRule {
    /// Name shown to the user: the file path or builtin id.
    pub label: String,
    pub rule: RuleConfig,
}

/// Resolution order is an existing file, a builtin id, then an error.
/// With no argument it uses the first builtin rule, the desktop app's new-user default.
/// This only parses structure; value validation lives in [`ensure_valid`].
pub fn load(arg: Option<&str>) -> CliResult<LoadedRule> {
    let Some(arg) = arg else {
        let first = &builtin_rules()[0];
        return Ok(LoadedRule {
            label: first.id.to_owned(),
            rule: first.rule.clone(),
        });
    };

    let path = Path::new(arg);
    if path.is_file() {
        let text =
            std::fs::read_to_string(path).map_err(|e| CliError::io(msg::read_failed(path), &e))?;
        let rule = parse_rule_yaml(&text).map_err(|e| {
            CliError::failure(msg::rule_parse_failed(arg)).with_details([e.message])
        })?;
        return Ok(LoadedRule {
            label: arg.to_owned(),
            rule,
        });
    }

    if let Some(builtin) = builtin_rule(arg) {
        return Ok(LoadedRule {
            label: builtin.id.to_owned(),
            rule: builtin.rule.clone(),
        });
    }

    let ids: Vec<&str> = builtin_rules().iter().map(|b| b.id).collect();
    Err(CliError::usage(msg::rule_not_found(arg)).with_details([msg::available_builtin_ids(&ids)]))
}

/// Runs value validation and lists every error-level issue; warnings do not block.
pub fn ensure_valid(loaded: &LoadedRule) -> CliResult {
    let result = validate_rule(&loaded.rule);
    if result.valid {
        return Ok(());
    }
    let errors: Vec<_> = result
        .issues
        .iter()
        .filter(|i| i.level == IssueLevel::Error)
        .collect();
    Err(
        CliError::failure(msg::rule_invalid(&loaded.label, errors.len()))
            .with_details(errors.into_iter().map(msg::validation_issue)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ExitKind;

    #[test]
    fn default_is_first_builtin() {
        let loaded = load(None).unwrap();
        assert_eq!(loaded.label, builtin_rules()[0].id);
    }

    #[test]
    fn builtin_by_id() {
        assert_eq!(load(Some("gb-t-9704")).unwrap().label, "gb-t-9704");
    }

    #[test]
    fn unknown_lists_available_ids() {
        let err = load(Some("nope")).err().unwrap();
        assert_eq!(err.kind, ExitKind::Usage);
        assert!(err.details[0].contains("gb-t-9704"));
    }

    #[test]
    fn builtins_are_valid() {
        for b in builtin_rules() {
            ensure_valid(&load(Some(b.id)).unwrap()).unwrap();
        }
    }
}
