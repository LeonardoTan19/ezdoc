//! `-r/--rule` 的解析：规则文件路径，或内置规则 id。

use std::path::Path;

use ezdoc_typeset::{
    builtin_rule, builtin_rules, parse_rule_yaml, validate_rule, IssueLevel, RuleConfig,
};

use crate::error::{CliError, CliResult};
use crate::msg;

pub struct LoadedRule {
    /// 给用户看的名字：文件路径或内置 id。
    pub label: String,
    pub rule: RuleConfig,
}

/// 解析顺序：存在的文件 → 内置 id → 报错。不传时用第一条内置规则（与桌面端
/// 新用户的默认一致）。只做结构解析，值级校验见 [`ensure_valid`]。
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

/// 值级校验；不通过时逐条列出错误级问题（警告不阻断）。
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
