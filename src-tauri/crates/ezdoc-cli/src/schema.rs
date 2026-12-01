//! The `schema` command prints the rule field tree as JSON.
//!
//! The settings panel fetches this structure through the engine protocol at runtime.
//! The same output generates the frontend test golden:
//! `ezdoc-cli schema > src/engine/schema/test/rule-schema.json`

use crate::error::{CliError, CliResult};
use crate::msg;

pub fn print() -> CliResult {
    let json = serde_json::to_string_pretty(&ezdoc_typeset::rule_schema()).map_err(|e| {
        CliError::failure(msg::schema_serialize_failed()).with_details([e.to_string()])
    })?;
    println!("{json}");
    Ok(())
}
