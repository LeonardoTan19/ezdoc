//! Command-line definitions.
//!
//! Help text is Chinese: clap's English help and version flags are disabled and declared here.
//! `override_usage` and `help_template` replace the usage line and group headings.
//! As compile-time derive constants they need the builder API in `main` to support another locale.

use std::path::PathBuf;

use clap::{ArgAction, Args, Parser, Subcommand};

// clap's generated group headings use ASCII colons, so write one template per command shape.
/// Commands that have subcommands.
const GROUP: &str = "\
{about-with-newline}
用法：{usage}

命令：
{subcommands}

选项：
{options}{after-help}";

/// Leaf commands with positional arguments.
const LEAF_ARGS: &str = "\
{about-with-newline}
用法：{usage}

参数：
{positionals}

选项：
{options}{after-help}";

/// Leaf commands with only options.
const LEAF: &str = "\
{about-with-newline}
用法：{usage}

选项：
{options}{after-help}";

#[derive(Debug, Parser)]
#[command(
    name = "ezdoc-cli",
    version,
    about = "按排版规则把 Markdown 排成 PDF",
    help_template = GROUP,
    disable_help_flag = true,
    disable_version_flag = true,
    disable_help_subcommand = true,
    subcommand_value_name = "命令",
    override_usage = "ezdoc-cli <命令> [选项]",
    after_help = "\
示例：
  ezdoc-cli build 报告.md                     用默认规则生成 报告.pdf
  ezdoc-cli build 报告.md -r gb-t-9704 -o 公文.pdf
  ezdoc-cli build docs/*.md -o out/           批量生成到 out/ 目录
  cat 报告.md | ezdoc-cli build - -o - > 报告.pdf
  ezdoc-cli rules list                        查看内置规则
  ezdoc-cli fonts check -r 我的规则.yaml       检查规则用到的字体本机是否都有"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,

    #[arg(short = 'h', long = "help", action = ArgAction::Help, global = true,
          help = "显示帮助", display_order = 1000)]
    help: Option<bool>,

    #[arg(short = 'V', long = "version", action = ArgAction::Version,
          help = "显示版本")]
    version: Option<bool>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// 把 Markdown 排成 PDF
    #[command(
        help_template = LEAF_ARGS,
        disable_help_flag = true,
        override_usage = "ezdoc-cli build [选项] <输入>...",
        after_help = "\
输出位置：
  单个输入     默认写到输入旁边的同名 .pdf；-o 可指定文件、已有目录，或 - 表示标准输出
  多个输入     -o 视为输出目录（不存在会创建），缺省时各自写到输入旁边
  标准输入     输入写 -，此时必须用 -o 指定输出

退出码：0 成功，1 规则无效或排版失败，2 参数错误，3 读写文件失败"
    )]
    Build(BuildArgs),

    /// 查看、导出、校验排版规则
    #[command(
        help_template = GROUP,
        disable_help_flag = true,
        subcommand_value_name = "命令",
        override_usage = "ezdoc-cli rules <命令>"
    )]
    Rules {
        #[command(subcommand)]
        command: RulesCommand,
    },

    /// 检查规则用到的字体
    #[command(
        help_template = GROUP,
        disable_help_flag = true,
        subcommand_value_name = "命令",
        override_usage = "ezdoc-cli fonts <命令>"
    )]
    Fonts {
        #[command(subcommand)]
        command: FontsCommand,
    },

    /// 输出规则的字段树（JSON），设置面板据此渲染表单
    #[command(
        help_template = LEAF,
        disable_help_flag = true,
        override_usage = "ezdoc-cli schema",
        after_help = "前端测试用的 golden 由它生成：
  ezdoc-cli schema > src/engine/schema/test/rule-schema.json"
    )]
    Schema,
}

#[derive(Debug, Args)]
pub struct BuildArgs {
    /// Markdown 文件；- 表示从标准输入读取
    #[arg(value_name = "输入", required = true)]
    pub inputs: Vec<PathBuf>,

    #[command(flatten)]
    pub rule: RuleArg,

    /// 输出文件或目录；- 表示标准输出
    #[arg(short = 'o', long = "output", value_name = "路径")]
    pub output: Option<PathBuf>,

    #[command(flatten)]
    pub fonts: FontArgs,

    /// 只输出错误
    #[arg(short = 'q', long = "quiet")]
    pub quiet: bool,
}

#[derive(Debug, Args)]
pub struct RuleArg {
    /// 规则：YAML 文件路径或内置规则 id（缺省为第一条内置规则）
    #[arg(short = 'r', long = "rule", value_name = "规则")]
    pub rule: Option<String>,
}

#[derive(Debug, Args)]
pub struct FontArgs {
    /// 额外的字体目录，可重复指定
    #[arg(long = "font-dir", value_name = "目录")]
    pub font_dirs: Vec<PathBuf>,
}

#[derive(Debug, Subcommand)]
pub enum RulesCommand {
    /// 列出内置规则
    #[command(
        help_template = LEAF,
        disable_help_flag = true,
        override_usage = "ezdoc-cli rules list"
    )]
    List,

    /// 以 YAML 输出规则，可作为自定义规则的起点
    #[command(
        help_template = LEAF_ARGS,
        disable_help_flag = true,
        override_usage = "ezdoc-cli rules show <规则>",
        after_help = "示例：\n  ezdoc-cli rules show gb-t-9704 > 我的规则.yaml"
    )]
    Show {
        /// YAML 文件路径或内置规则 id
        #[arg(value_name = "规则")]
        rule: String,
    },

    /// 校验规则文件
    #[command(
        help_template = LEAF_ARGS,
        disable_help_flag = true,
        override_usage = "ezdoc-cli rules check <规则>"
    )]
    Check {
        /// YAML 文件路径或内置规则 id
        #[arg(value_name = "规则")]
        rule: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum FontsCommand {
    /// 检查规则里的每组字体在本机能否找到
    #[command(
        help_template = LEAF,
        disable_help_flag = true,
        override_usage = "ezdoc-cli fonts check [选项]"
    )]
    Check(FontsCheckArgs),
}

#[derive(Debug, Args)]
pub struct FontsCheckArgs {
    #[command(flatten)]
    pub rule: RuleArg,

    #[command(flatten)]
    pub fonts: FontArgs,

    /// 只列出缺失的字体
    #[arg(short = 'q', long = "quiet")]
    pub quiet: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn definition_is_consistent() {
        Cli::command().debug_assert();
    }
}
