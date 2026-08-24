//! 迁移等价锁（rule-schema-v2 §8.2）：IR 类型化会改变 `RuleConfig` 形状，
//! 无法在配置对象层做深度相等；改在 `build_source` 产物层锁——两个内置规则
//! × 一份代表性文档生成的 Typst 源码快照，重构后必须逐字节相等
//! （meta name/description 文案修正除外）。这是整次重构的零回归门。
//!
//! 快照过期时（预期的行为变更）用
//! `EZDOC_BLESS=1 cargo test -p ezdoc-typeset migration_lock` 重新生成，
//! 并在 code review 里核对 diff。

#![cfg(test)]

use std::path::PathBuf;

use crate::compiler::Compiler;
use ezdoc_rules::RuleConfig;

/// 代表性文档：覆盖 emit/rewrite 全部语法路径——各级标题、软/硬换行、
/// 行内标记、链接/图片、表格、有序列表、被禁用语法的降级（无序列表/引用块/
/// 代码块/分隔线）、`:::` 局部样式容器（canonical 路径 + 别名 + 多规则）、
/// 特殊字符转义、长 ASCII 串的 U+200B 断点。
const MARKDOWN: &str = include_str!("../snapshots/migration_lock/representative.md");

const GB_9704_YAML: &str = include_str!("../../../../src/engine/builtin-rules/gb-t-9704.yaml");
const GB_33476_YAML: &str = include_str!("../../../../src/engine/builtin-rules/gb-t-33476.yaml");

fn locked_source(rule_yaml: &str) -> String {
    let config: RuleConfig = serde_yaml::from_str(rule_yaml).expect("builtin rule must parse");
    let compiler = Compiler::new_for_test(vec![], PathBuf::from("/tmp"));
    compiler
        .build_source(MARKDOWN, &config)
        .expect("build_source must succeed")
}

fn assert_locked(actual: &str, snapshot: &str, relative_path: &str) {
    if std::env::var_os("EZDOC_BLESS").is_some() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative_path);
        std::fs::write(&path, actual).expect("snapshot must be writable");
        return;
    }
    if actual != snapshot {
        let diff_at = actual
            .lines()
            .zip(snapshot.lines())
            .position(|(a, b)| a != b);
        panic!(
            "Typst source drifted from migration lock snapshot {relative_path}\n\
             first differing line: {:?}\n\
             regenerate intentionally with: EZDOC_BLESS=1 cargo test -p ezdoc-typeset migration_lock",
            diff_at.map(|i| (i + 1, actual.lines().nth(i).unwrap_or("")))
        );
    }
}

#[test]
fn gb_t_9704_build_source_is_locked() {
    assert_locked(
        &locked_source(GB_9704_YAML),
        include_str!("../snapshots/migration_lock/gb-t-9704.typ"),
        "snapshots/migration_lock/gb-t-9704.typ",
    );
}

#[test]
fn gb_t_33476_build_source_is_locked() {
    assert_locked(
        &locked_source(GB_33476_YAML),
        include_str!("../snapshots/migration_lock/gb-t-33476.typ"),
        "snapshots/migration_lock/gb-t-33476.typ",
    );
}
