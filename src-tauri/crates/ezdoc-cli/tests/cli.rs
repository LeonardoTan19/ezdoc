//! Black-box tests that run the built binary and assert on exit codes and output.

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ezdoc-cli"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("run ezdoc-cli")
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// Gives each test its own temporary directory without a tempfile dependency.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ezdoc-cli-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn help_is_chinese() {
    let out = cli(&["--help"]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.contains("用法："), "{text}");
    assert!(text.contains("命令："), "{text}");
    assert!(!text.contains("Options"), "{text}");

    let text = stdout(&cli(&["build", "-h"]));
    assert!(text.contains("参数："), "{text}");
    assert!(text.contains("--font-dir"), "{text}");
}

#[test]
fn rules_list_marks_default() {
    let out = cli(&["rules", "list"]);
    assert!(out.status.success());
    let text = stdout(&out);
    let first = text.lines().next().unwrap();
    assert!(first.contains("（默认）"), "{text}");
    assert!(text.contains("gb-t-9704"), "{text}");
}

#[test]
fn rules_show_round_trips_through_check() {
    let dir = scratch("roundtrip");
    let out = cli(&["rules", "show", "gb-t-9704"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let path = dir.join("rule.yaml");
    std::fs::write(&path, &out.stdout).unwrap();

    let out = cli(&["rules", "check", path.to_str().unwrap()]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stdout(&out).contains("有效"));
}

#[test]
fn rules_check_reports_invalid_values() {
    let dir = scratch("invalid");
    let yaml = String::from_utf8(cli(&["rules", "show", "gb-t-9704"]).stdout).unwrap();
    // Replace the body font size with an invalid length that still parses but fails validation.
    let line = yaml
        .lines()
        .find(|l| l.trim_start().starts_with("size:"))
        .unwrap();
    let indent = &line[..line.len() - line.trim_start().len()];
    let broken = yaml.replacen(line, &format!("{indent}size: 十六磅"), 1);
    let path = dir.join("bad.yaml");
    std::fs::write(&path, broken).unwrap();

    let out = cli(&["rules", "check", path.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    let text = stderr(&out);
    assert!(text.starts_with("错误：规则"), "{text}");
    assert!(text.contains("size：不是有效的长度"), "{text}");
}

#[test]
fn schema_prints_the_field_tree() {
    let out = cli(&["schema"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let value: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("schema must be JSON");
    let fields = value.as_array().expect("schema must be a list");
    // Root field: the settings panel relies on content's catchall to support custom heading levels.
    let content = fields.iter().find(|d| d["path"] == "content").unwrap();
    assert_eq!(content["fieldType"], "object");
    assert_eq!(content["hasCatchall"], true);
    // Same source as the frontend snapshot: this CLI output generates the golden.
    assert!(fields.iter().any(|d| d["path"] == "page"));
}

#[test]
fn unknown_rule_is_usage_error() {
    let out = cli(&["rules", "show", "no-such-rule"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("可用的内置规则"));
}

#[test]
fn stdin_without_output_is_usage_error() {
    let out = cli(&["build", "-"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("-o"));
}

#[test]
fn missing_input_is_io_error() {
    let out = cli(&["build", "/definitely/not/here.md"]);
    assert_eq!(out.status.code(), Some(3));
    let text = stderr(&out);
    assert!(text.contains("无法读取"), "{text}");
    assert!(text.contains("不存在"), "{text}");
}

#[test]
fn builds_pdf_next_to_input() {
    let dir = scratch("build");
    let input = dir.join("doc.md");
    std::fs::write(&input, "# 标题\n\n正文。\n").unwrap();

    let out = cli(&["build", input.to_str().unwrap()]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stderr(&out).contains("已生成"));
    let pdf = std::fs::read(dir.join("doc.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    // Atomic writes leave no temp files behind.
    let leftovers: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty());
}
