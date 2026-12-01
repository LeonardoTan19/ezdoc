//! The `fonts check` command: whether each font group in a rule resolves locally.

use ezdoc_typeset::FontStackCheck;

use crate::cli::FontsCheckArgs;
use crate::error::{CliError, CliResult};
use crate::{engine, msg, rule_ref};

/// Font stacks are often shared across headings, so group by stack in first-seen order.
pub(crate) struct StackGroup<'a> {
    pub check: &'a FontStackCheck,
    pub paths: Vec<&'a str>,
}

pub(crate) fn group(checks: &[FontStackCheck]) -> Vec<StackGroup<'_>> {
    let mut groups: Vec<StackGroup> = Vec::new();
    for check in checks {
        match groups.iter_mut().find(|g| g.check.stack == check.stack) {
            Some(g) => g.paths.push(&check.path),
            None => groups.push(StackGroup {
                check,
                paths: vec![&check.path],
            }),
        }
    }
    groups
}

/// Stacks with only generic families such as serif have no concrete font, so they are skipped.
pub(crate) fn has_named_fonts(check: &FontStackCheck) -> bool {
    !check.fonts.is_empty()
}

/// Font stacks whose entire group is missing, deduplicated and order-preserving.
pub(crate) fn unavailable_stacks(checks: &[FontStackCheck]) -> Vec<&str> {
    group(checks)
        .into_iter()
        .filter(|g| has_named_fonts(g.check) && g.check.resolved().is_none())
        .map(|g| g.check.stack.as_str())
        .collect()
}

pub fn check(args: FontsCheckArgs) -> CliResult {
    let loaded = rule_ref::load(args.rule.rule.as_deref())?;
    let engine = engine::start(&args.fonts.font_dirs, args.quiet)?;
    let checks = engine
        .check_rule_fonts(&loaded.rule)
        .map_err(|e| CliError::failure(msg::font_scan_failed()).with_details([e.to_string()]))?;

    let mut missing = 0;
    for g in group(&checks).iter().filter(|g| has_named_fonts(g.check)) {
        match g.check.resolved() {
            Some(name) => {
                if args.quiet {
                    continue;
                }
                println!("{}", msg::font_stack_ok(&g.check.stack));
                let preferred = &g.check.fonts[0].name;
                if name == preferred {
                    println!("{}", msg::font_resolved(name));
                } else {
                    println!("{}", msg::font_resolved_fallback(name, preferred));
                }
            }
            None => {
                missing += 1;
                println!("{}", msg::font_stack_missing(&g.check.stack));
                println!("{}", msg::font_all_missing());
            }
        }
        println!("{}", msg::font_used_by(&g.paths));
    }

    match missing {
        0 => Ok(()),
        n => Err(CliError::failure(msg::font_stacks_missing(n))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ezdoc_typeset::FontLookup;

    fn stack(path: &str, stack: &str) -> FontStackCheck {
        FontStackCheck {
            path: path.into(),
            stack: stack.into(),
            fonts: vec![FontLookup {
                name: stack.into(),
                found: true,
                path: None,
            }],
        }
    }

    #[test]
    fn groups_shared_stacks_in_first_seen_order() {
        let checks = [stack("a", "仿宋"), stack("b", "黑体"), stack("c", "仿宋")];
        let groups = group(&checks);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].check.stack, "仿宋");
        assert_eq!(groups[0].paths, ["a", "c"]);
        assert_eq!(groups[1].paths, ["b"]);
    }
}
