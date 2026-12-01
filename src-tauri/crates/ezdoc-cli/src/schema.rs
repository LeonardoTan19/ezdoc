//! `schema`：输出规则字段树（JSON）。
//!
//! 前端设置面板运行时经引擎协议拿这份结构，测试用的 golden 也由它生成：
//! `ezdoc-cli schema > src/engine/schema/test/rule-schema.json`。

use crate::error::{CliError, CliResult};
use crate::msg;

pub fn print() -> CliResult {
    let json = serde_json::to_string_pretty(&ezdoc_typeset::rule_schema()).map_err(|e| {
        CliError::failure(msg::schema_serialize_failed()).with_details([e.to_string()])
    })?;
    println!("{json}");
    Ok(())
}
