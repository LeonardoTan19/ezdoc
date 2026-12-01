//! 启动引擎：字体在后台扫描，首次运行要十几秒，期间给出提示而不是像卡住了。

use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use ezdoc_typeset::Engine;

use crate::error::{CliError, CliResult};
use crate::msg;

/// 缓存命中时字体毫秒级就绪；超过这个时间还没好，基本是在全量扫描。
const NOTICE_AFTER: Duration = Duration::from_millis(800);

/// 建引擎并等字体就绪。文档根目录由调用方按输入文件另设
/// （`Engine::with_document_dir`）。
pub fn start(font_dirs: &[PathBuf], quiet: bool) -> CliResult<Engine> {
    let engine = Engine::new(font_dirs, PathBuf::from("."));

    let (done, waiting) = mpsc::channel::<()>();
    let notice = (!quiet).then(|| {
        thread::spawn(move || {
            if waiting.recv_timeout(NOTICE_AFTER) == Err(RecvTimeoutError::Timeout) {
                eprintln!("{}", msg::scanning_fonts());
            }
        })
    });
    let ready = engine.wait_for_fonts();
    drop(done); // 唤醒提示线程：已就绪就不再提示
    if let Some(handle) = notice {
        let _ = handle.join();
    }

    ready.map_err(|e| CliError::failure(msg::font_scan_failed()).with_details([e.to_string()]))?;
    Ok(engine)
}
