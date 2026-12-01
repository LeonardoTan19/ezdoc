//! Starts the engine and prints a hint during the slow first font scan instead of appearing hung.

use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use ezdoc_typeset::Engine;

use crate::error::{CliError, CliResult};
use crate::msg;

/// Fonts are ready in milliseconds on a cache hit, so a longer wait means a full scan.
const NOTICE_AFTER: Duration = Duration::from_millis(800);

/// Builds the engine and waits for fonts to be ready.
/// The document root is set per input by the caller through `Engine::with_document_dir`.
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
    drop(done); // Wake the notice thread: ready means no hint.
    if let Some(handle) = notice {
        let _ = handle.join();
    }

    ready.map_err(|e| CliError::failure(msg::font_scan_failed()).with_details([e.to_string()]))?;
    Ok(engine)
}
