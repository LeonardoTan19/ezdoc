//! 内置规则：编译期嵌入的 YAML，首次访问时解析一次。
//!
//! 所有宿主（桌面、Web、CLI）拿到的是同一份；新增内置规则只需把 YAML 放进
//! `builtin/` 并登记到 `SOURCES`。

use std::sync::OnceLock;

use crate::rule::RuleConfig;
use crate::yaml::parse_rule_yaml;

/// 内置规则源。`id` 是稳定的短名（CLI 的 `--rule gb-t-9704` 用它），顺序即
/// 展示顺序，第一条是新用户的默认规则。
const SOURCES: &[(&str, &str)] = &[
    ("gb-t-33476", include_str!("../builtin/gb-t-33476.yaml")),
    ("gb-t-9704", include_str!("../builtin/gb-t-9704.yaml")),
];

/// 一条内置规则。
#[derive(Debug, Clone, serde::Serialize)]
pub struct BuiltinRule {
    pub id: &'static str,
    pub rule: RuleConfig,
}

/// 全部内置规则，按展示顺序。内置 YAML 坏了属于构建缺陷（由本模块测试兜住），
/// 这里直接 panic 而不是让每个调用方处理不可能的错误。
pub fn builtin_rules() -> &'static [BuiltinRule] {
    static RULES: OnceLock<Vec<BuiltinRule>> = OnceLock::new();
    RULES.get_or_init(|| {
        SOURCES
            .iter()
            .map(|(id, text)| BuiltinRule {
                id,
                rule: parse_rule_yaml(text)
                    .unwrap_or_else(|e| panic!("builtin rule {id} is malformed: {e}")),
            })
            .collect()
    })
}

/// 按 id 查内置规则。
pub fn builtin_rule(id: &str) -> Option<&'static BuiltinRule> {
    builtin_rules().iter().find(|b| b.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate::validate_rule;

    #[test]
    fn every_builtin_parses_and_validates() {
        assert_eq!(builtin_rules().len(), SOURCES.len());
        for b in builtin_rules() {
            let result = validate_rule(&b.rule);
            assert!(result.valid, "{}: {:?}", b.id, result.errors);
        }
    }

    #[test]
    fn ids_and_names_are_unique() {
        let rules = builtin_rules();
        for (i, a) in rules.iter().enumerate() {
            for b in &rules[i + 1..] {
                assert_ne!(a.id, b.id);
                assert_ne!(a.rule.name, b.rule.name);
            }
        }
    }

    #[test]
    fn lookup_by_id() {
        assert!(builtin_rule("gb-t-9704").is_some());
        assert!(builtin_rule("nope").is_none());
    }
}
