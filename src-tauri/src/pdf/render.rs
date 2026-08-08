// src-tauri/src/pdf/render.rs
use std::io::Write;
use std::time::Duration;

use chromiumoxide::browser::{Browser, BrowserConfig};
use chromiumoxide::cdp::browser_protocol::page::PrintToPdfParams;
use futures::StreamExt;
use tokio::time::timeout;

use super::chromium;
use super::{ExportPdfArgs, ExportPdfResult, PdfError};

const RENDER_TIMEOUT: Duration = Duration::from_secs(30);
const MM_PER_INCH: f64 = 25.4;

struct PrintLayout {
    print_background: bool,
    /// 纸张宽高（英寸），已含横向交换。None 时退回 CSS `@page`。
    paper_inches: Option<(f64, f64)>,
    /// 仅在无显式尺寸时有意义：交由 CDP 自行旋转 CSS 尺寸。
    landscape: bool,
}

impl PrintLayout {
    fn from_args(args: &ExportPdfArgs) -> Self {
        // 宽高必须成对且为正，否则视为不可用 —— 只给一边会让 Chromium
        // 把另一边当 0，产出空白页。
        let paper_inches = match (args.paper_width_mm, args.paper_height_mm) {
            (Some(w), Some(h)) if w > 0.0 && h > 0.0 => {
                Some((w / MM_PER_INCH, h / MM_PER_INCH))
            }
            _ => None,
        };

        Self {
            print_background: args.print_background,
            paper_inches,
            landscape: paper_inches.is_none() && args.orientation == "landscape",
        }
    }

    fn to_params(&self) -> PrintToPdfParams {
        let (paper_width, paper_height) = match self.paper_inches {
            Some((w, h)) => (Some(w), Some(h)),
            None => (None, None),
        };

        PrintToPdfParams {
            landscape: Some(self.landscape),
            print_background: Some(self.print_background),
            prefer_css_page_size: Some(self.paper_inches.is_none()),
            paper_width,
            paper_height,
            margin_top: Some(0.0),
            margin_bottom: Some(0.0),
            margin_left: Some(0.0),
            margin_right: Some(0.0),
            ..Default::default()
        }
    }
}

pub async fn export(args: ExportPdfArgs) -> Result<ExportPdfResult, PdfError> {
    let chrome =
        chromium::detect(args.chromium_path.as_deref()).ok_or(PdfError::ChromiumNotFound)?;

    // 1. HTML 写入临时文件,file:// 加载。NamedTempFile 出作用域自动删。
    let mut tmp = tempfile::Builder::new()
        .suffix(".html")
        .tempfile()
        .map_err(|_| PdfError::WriteFailed)?;
    tmp.write_all(args.html.as_bytes())
        .map_err(|_| PdfError::WriteFailed)?;
    tmp.flush().map_err(|_| PdfError::WriteFailed)?;
    let file_url = url::Url::from_file_path(tmp.path())
        .map_err(|_| PdfError::WriteFailed)?
        .to_string();

    // 2. 整个渲染包在超时里。
    let output_path = args.output_path.clone();
    let layout = PrintLayout::from_args(&args);

    let bytes = timeout(
        RENDER_TIMEOUT,
        run_headless(&chrome, &file_url, &output_path, &layout),
    )
    .await
    .map_err(|_| PdfError::RenderTimeout)??;

    if bytes == 0 {
        return Err(PdfError::EmptyPdf);
    }
    Ok(ExportPdfResult {
        output_path: args.output_path,
        bytes_written: bytes,
    })
}

async fn run_headless(
    chrome: &str,
    file_url: &str,
    output_path: &str,
    layout: &PrintLayout,
) -> Result<u64, PdfError> {
    // 按 PID 独立 user-data-dir，避免 SingletonLock 残留导致 exit code 21
    let user_data_dir =
        std::env::temp_dir().join(format!("ezdoc-chromium-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user_data_dir);

    #[allow(unused_mut)]
    let mut builder = BrowserConfig::builder()
        .new_headless_mode()
        .chrome_executable(chrome)
        .user_data_dir(&user_data_dir)
        .arg("--no-default-browser-check");
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        builder = builder.arg("--no-sandbox");
    }
    #[cfg(target_os = "windows")]
    {
        builder = builder.arg("--disable-gpu");
    }
    let config = builder
        .build()
        .map_err(|_| PdfError::ChromiumLaunchFailed)?;

    let (mut browser, mut handler) = Browser::launch(config)
        .await
        .map_err(|_| PdfError::ChromiumLaunchFailed)?;

    let handle = tokio::spawn(async move {
        while let Some(event) = handler.next().await {
            if event.is_err() {
                break;
            }
        }
    });

    let result = render_page(&browser, file_url, output_path, layout).await;

    let _ = browser.close().await;
    let _ = handle.await;
    let _ = std::fs::remove_dir_all(&user_data_dir);
    result
}

async fn render_page(
    browser: &Browser,
    file_url: &str,
    output_path: &str,
    layout: &PrintLayout,
) -> Result<u64, PdfError> {
    let page = browser
        .new_page(file_url)
        .await
        .map_err(|_| PdfError::CdpConnectFailed)?;
    page.wait_for_navigation()
        .await
        .map_err(|_| PdfError::CdpConnectFailed)?;

    // 等 web 字体就绪(阶段一无 @font-face 时立即 resolve,属防御性等待)。
    let _ = page
        .evaluate(
            "document.fonts && document.fonts.ready ? document.fonts.ready.then(() => true) : true",
        )
        .await;

    let bytes = page
        .save_pdf(layout.to_params(), output_path)
        .await
        .map_err(|_| PdfError::WriteFailed)?;
    Ok(bytes.len() as u64)
}

#[cfg(test)]
mod integration {
    use super::*;
    use crate::pdf::ExportPdfArgs;

    // 真实端到端:需本机存在 Chromium。默认 ignore,显式运行:
    //   CHROME=<path> cargo test pdf::render -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn exports_real_pdf() {
        let out = std::env::temp_dir().join("ezdoc-e2e-export.pdf");
        let args = ExportPdfArgs {
            html: "<!doctype html><html><body><h1>ezdoc PDF e2e</h1>\
                   <p>headless chromium render test</p></body></html>"
                .into(),
            output_path: out.to_string_lossy().into_owned(),
            chromium_path: std::env::var("CHROME").ok(),
            orientation: "portrait".into(),
            print_background: true,
            paper_width_mm: Some(210.0),
            paper_height_mm: Some(297.0),
        };

        let res = export(args).await.expect("export should succeed");
        assert!(res.bytes_written > 0, "pdf should be non-empty");

        let disk = std::fs::read(&out).expect("pdf file should exist");
        assert_eq!(disk.len() as u64, res.bytes_written);
        assert!(disk.starts_with(b"%PDF-"), "output should be a PDF");
        eprintln!("wrote {} bytes to {}", res.bytes_written, out.display());
        let _ = std::fs::remove_file(&out);
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    use crate::pdf::ExportPdfArgs;

    fn args_with(
        orientation: &str,
        width_mm: Option<f64>,
        height_mm: Option<f64>,
    ) -> ExportPdfArgs {
        ExportPdfArgs {
            html: String::new(),
            output_path: String::new(),
            chromium_path: None,
            orientation: orientation.into(),
            print_background: true,
            paper_width_mm: width_mm,
            paper_height_mm: height_mm,
        }
    }

    #[test]
    fn explicit_paper_wins_over_css_page_size() {
        // 显式尺寸在时必须关掉 prefer_css_page_size,否则 CDP 会忽略宽高。
        let layout = PrintLayout::from_args(&args_with(
            "portrait",
            Some(210.0),
            Some(297.0),
        ));
        let params = layout.to_params();

        assert_eq!(params.prefer_css_page_size, Some(false));
        let width = params.paper_width.expect("paper width should be set");
        let height = params.paper_height.expect("paper height should be set");
        assert!((width - 210.0 / MM_PER_INCH).abs() < 1e-9);
        assert!((height - 297.0 / MM_PER_INCH).abs() < 1e-9);
    }

    #[test]
    fn landscape_stays_false_when_dimensions_are_explicit() {
        // 宽高已在前端交换过,再置 landscape 会二次旋转回纵向。
        let layout = PrintLayout::from_args(&args_with(
            "landscape",
            Some(420.0),
            Some(297.0),
        ));
        let params = layout.to_params();

        assert_eq!(params.landscape, Some(false));
        let width = params.paper_width.expect("paper width should be set");
        assert!((width - 420.0 / MM_PER_INCH).abs() < 1e-9);
    }

    #[test]
    fn falls_back_to_css_page_size_without_usable_dimensions() {
        // 只给一边、给 0 或全不给,都必须退回 CSS @page 而不是拿 0 当宽高。
        for (w, h) in [
            (None, None),
            (Some(210.0), None),
            (None, Some(297.0)),
            (Some(0.0), Some(297.0)),
            (Some(-210.0), Some(297.0)),
        ] {
            let layout = PrintLayout::from_args(&args_with("landscape", w, h));
            let params = layout.to_params();

            assert_eq!(params.prefer_css_page_size, Some(true));
            assert_eq!(params.paper_width, None);
            assert_eq!(params.paper_height, None);
            // 这条路径下纸张由 CSS 决定,旋转只能交给 CDP。
            assert_eq!(params.landscape, Some(true));
        }
    }
}
