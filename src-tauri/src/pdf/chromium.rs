// src-tauri/src/pdf/chromium.rs
use std::path::PathBuf;

/// 探测可用的 Chromium 二进制路径。preferred 为用户指定路径(最高优先级)。
pub fn detect(preferred: Option<&str>) -> Option<String> {
    let _ = preferred;
    let _ = PathBuf::new();
    None
}
