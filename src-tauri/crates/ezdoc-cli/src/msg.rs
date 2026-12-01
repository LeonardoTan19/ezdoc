//! 面向用户的全部文案（中文）。
//!
//! i18n 预留：程序输出只经这里取文案，调用方不拼任何面向用户的字符串。以后加
//! 语言时把这些函数换成按 locale 查表（参数化方式不变），调用方不用改。
//! 例外：clap 的帮助文案写在 `cli.rs` 的 derive 属性里（编译期常量），加语言
//! 时需要改为 builder API 动态设置；clap 自身的用法报错目前是英文。

use std::io;
use std::path::Path;

use ezdoc_typeset::{ValidationErrorCode, ValidationIssue};

// ─── 通用前缀 ────────────────────────────────────────────────────────────────

pub fn error_prefix() -> &'static str {
    "错误："
}

pub fn warning_prefix() -> &'static str {
    "警告："
}

pub fn stdin_label() -> &'static str {
    "<标准输入>"
}

pub fn stdout_label() -> &'static str {
    "<标准输出>"
}

/// 常见 I/O 错误转中文；其余保留系统原文。
pub fn io_error(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => "文件或目录不存在".to_owned(),
        io::ErrorKind::PermissionDenied => "没有权限".to_owned(),
        io::ErrorKind::IsADirectory => "这是一个目录，不是文件".to_owned(),
        io::ErrorKind::NotADirectory => "路径中有一段不是目录".to_owned(),
        io::ErrorKind::StorageFull => "磁盘空间不足".to_owned(),
        io::ErrorKind::InvalidData => "内容不是有效的 UTF-8 文本".to_owned(),
        _ => e.to_string(),
    }
}

// ─── 文件读写 ────────────────────────────────────────────────────────────────

pub fn read_failed(path: &Path) -> String {
    format!("无法读取 {}", path.display())
}

pub fn write_failed(path: &Path) -> String {
    format!("无法写入 {}", path.display())
}

pub fn create_dir_failed(path: &Path) -> String {
    format!("无法创建目录 {}", path.display())
}

// ─── 参数 ────────────────────────────────────────────────────────────────────

pub fn stdin_needs_output() -> String {
    "从标准输入读取时，需要用 -o 指定输出文件（或 -o - 写到标准输出）".to_owned()
}

pub fn stdin_only_alone() -> String {
    "标准输入（-）只能作为唯一的输入".to_owned()
}

pub fn refuse_tty_output() -> String {
    "不会把 PDF 写到终端：请用 -o 指定文件，或把输出重定向到文件/管道".to_owned()
}

pub fn stdout_only_single() -> String {
    "有多个输入时不能输出到标准输出（-o -）".to_owned()
}

pub fn output_is_file_for_many(path: &Path) -> String {
    format!("有多个输入时 -o 应为目录，但 {} 是一个文件", path.display())
}

pub fn output_collision(output: &Path, a: &Path, b: &Path) -> String {
    format!(
        "{} 和 {} 都会输出到 {}",
        a.display(),
        b.display(),
        output.display()
    )
}

// ─── 规则 ────────────────────────────────────────────────────────────────────

pub fn rule_not_found(arg: &str) -> String {
    format!("找不到规则 {arg}：它既不是文件，也不是内置规则 id")
}

pub fn available_builtin_ids(ids: &[&str]) -> String {
    format!(
        "可用的内置规则：{}（ezdoc-cli rules list 查看详情）",
        ids.join("、")
    )
}

pub fn rule_parse_failed(label: &str) -> String {
    format!("规则 {label} 的格式不对")
}

pub fn rule_invalid(label: &str, count: usize) -> String {
    format!("规则 {label} 有 {count} 处不符合要求")
}

pub fn rule_valid(label: &str, name: &str) -> String {
    format!("规则 {label} 有效（{name}）")
}

pub fn rule_serialize_failed(label: &str) -> String {
    format!("无法把规则 {label} 转成 YAML")
}

pub fn schema_serialize_failed() -> String {
    "无法把规则字段树转成 JSON".to_owned()
}

pub fn default_marker() -> &'static str {
    "（默认）"
}

/// 一条校验问题：`字段路径：说明`。
pub fn validation_issue(issue: &ValidationIssue) -> String {
    let param = |key: &str| {
        issue
            .params
            .as_ref()
            .and_then(|p| p.get(key))
            .map(String::as_str)
            .unwrap_or("?")
    };
    use ValidationErrorCode as C;
    let text = match issue.code {
        C::RuleConfigEmpty => "规则为空".to_owned(),
        C::RuleConfigObject | C::Object => "应为对象".to_owned(),
        C::NonEmptyString => "不能为空".to_owned(),
        C::CssLength => "不是有效的长度（如 16pt、2em、10mm）".to_owned(),
        C::CssLineHeight => "不是有效的行高（如 1.5、28pt）".to_owned(),
        C::CssParagraphSpacing => "不是有效的段落间距（如 0、6pt、0.5lines）".to_owned(),
        C::CssColor => "不是有效的颜色（如 #000000、rgb(0, 0, 0)）".to_owned(),
        C::FontWeight => "字重应为 100–900 之间的整百数".to_owned(),
        C::TextAlign => "应为 left、center、right、justify 之一".to_owned(),
        C::Boolean => "应为 true 或 false".to_owned(),
        C::EnterStyle => "应为 paragraph 或 lineBreak".to_owned(),
        C::PageOrientation => "应为 portrait 或 landscape".to_owned(),
        C::PageDimensionsRequired => "缺少页面尺寸".to_owned(),
        C::VerticalAnchor => "应为 top 或 bottom".to_owned(),
        C::HorizontalAnchor => "应为 left、center、right、outside、inside 之一".to_owned(),
        C::PaginationNumberStyle => "应为 arabic、roman、zhHans、zhHant 之一".to_owned(),
        C::MissingOrInvalidField => "缺失或无效".to_owned(),
        C::InvalidExpression => format!("表达式 {} 无效", param("expression")),
        C::Array => "应为数组".to_owned(),
        C::InvalidSyntaxItem => "语法项不能为空".to_owned(),
        C::String => "应为字符串".to_owned(),
        C::CharsPerLine => "每行字数应为正整数".to_owned(),
        C::ConvertibleCssLength => {
            "应为绝对长度（mm、cm、in、pt、px），不能用 em、rem、%".to_owned()
        }
        C::AliasKeyEmpty => "别名不能为空".to_owned(),
        C::AliasTargetString => "别名目标应为字符串".to_owned(),
        C::AliasTargetFormat => "别名目标应为样式路径（如 content.h1）".to_owned(),
        C::AliasTargetScope => "别名目标只能指向 content 下的样式".to_owned(),
        C::AliasTargetUnsafe => "别名目标含有不允许的路径段".to_owned(),
    };
    format!("{}：{text}", issue.path)
}

// ─── 排版 ────────────────────────────────────────────────────────────────────

pub fn scanning_fonts() -> String {
    "正在扫描系统字体（首次运行约需 20 秒，之后会使用缓存）…".to_owned()
}

pub fn font_scan_failed() -> String {
    "字体扫描失败".to_owned()
}

pub fn compile_failed(input: &str) -> String {
    format!("排版 {input} 失败")
}

pub fn pdf_failed(input: &str) -> String {
    format!("生成 {input} 的 PDF 失败")
}

pub fn compile_warning(input: &str, message: &str) -> String {
    format!("{input}：{message}")
}

pub fn built(output: &str, pages: usize, bytes: usize) -> String {
    format!("已生成 {output}（{pages} 页，{}）", size(bytes))
}

pub fn batch_failed(failed: usize, total: usize) -> String {
    format!("{total} 个文件中有 {failed} 个失败")
}

fn size(bytes: usize) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b < KB {
        format!("{bytes} 字节")
    } else if b < KB * KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{:.1} MB", b / KB / KB)
    }
}

// ─── 字体检查 ────────────────────────────────────────────────────────────────

pub fn font_stack_ok(stack: &str) -> String {
    format!("✓ {stack}")
}

pub fn font_stack_missing(stack: &str) -> String {
    format!("✗ {stack}")
}

pub fn font_resolved(name: &str) -> String {
    format!("    使用：{name}")
}

pub fn font_resolved_fallback(name: &str, preferred: &str) -> String {
    format!("    使用：{name}（首选的 {preferred} 本机没有）")
}

pub fn font_all_missing() -> String {
    "    本机没有其中任何字体，排版会回退到默认字体".to_owned()
}

pub fn font_used_by(paths: &[&str]) -> String {
    format!("    用于：{}", paths.join("、"))
}

pub fn font_stack_unavailable(stack: &str) -> String {
    format!("本机没有字体 {stack} 中的任何一个，将使用默认字体（ezdoc-cli fonts check 查看详情）")
}

pub fn font_stacks_missing(count: usize) -> String {
    format!("有 {count} 组字体在本机找不到任何可用字体")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_human_readable() {
        assert_eq!(size(512), "512 字节");
        assert_eq!(size(2048), "2.0 KB");
        assert_eq!(size(3 * 1024 * 1024), "3.0 MB");
    }

    #[test]
    fn validation_issue_uses_params() {
        let issue = ValidationIssue {
            level: ezdoc_typeset::IssueLevel::Error,
            path: "pagination.format".into(),
            code: ValidationErrorCode::InvalidExpression,
            message: String::new(),
            params: Some([("expression".to_owned(), "{x++}".to_owned())].into()),
        };
        assert_eq!(
            validation_issue(&issue),
            "pagination.format：表达式 {x++} 无效"
        );
    }
}
