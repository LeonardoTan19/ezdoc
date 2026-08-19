//! TypstEngine：共享字体库 + 编译 + 逐页 SVG 缓存 + revision（spec §4）。
//! 编译是 `&self`，可被 Tauri command / CLI / server 并发调用。
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;
use typst::diag::{SourceDiagnostic, Warned};
use typst::syntax::DiagSpanKind;
use typst_kit::fonts::FontStore;
use typst_layout::PagedDocument;

use super::fonts;
use super::preamble::generate_preamble;
use super::preamble::page::PreambleError;
use super::world::EzdocWorld;

#[derive(Debug, serde::Serialize, Clone)]
pub struct Diagnostic {
    pub severity: String,
    pub message: String,
    pub start: Option<usize>,
    pub end: Option<usize>,
}

#[derive(Debug, serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PageManifest {
    pub revision: u64,
    pub page_count: usize,
    pub page_width_pt: f64,
    pub page_height_pt: f64,
    pub page_hashes: Vec<String>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug)]
pub enum EngineError {
    Compile(String),
    Preamble(super::preamble::page::PreambleError),
    Emit(super::markdown::emit::EmitError),
    /// 后台字体扫描线程 panic 了。
    FontScan,
}

impl From<PreambleError> for EngineError {
    fn from(e: PreambleError) -> Self {
        Self::Preamble(e)
    }
}

impl From<super::markdown::emit::EmitError> for EngineError {
    fn from(e: super::markdown::emit::EmitError) -> Self {
        Self::Emit(e)
    }
}

enum FontState {
    Pending(Option<JoinHandle<Arc<FontStore>>>),
    Ready(Arc<FontStore>),
    Failed,
}

pub struct TypstEngine {
    /// 字体库状态。首次编译前持有扫描句柄；扫描完成后变成 `Ready`。
    font_state: Mutex<FontState>,
    font_dirs: Vec<PathBuf>,
    document_dir: PathBuf,
    /// 单调递增 revision，供前端丢弃过期 manifest。
    revision: AtomicU64,
    /// 逐页 SVG 缓存：只读请求走 RwLock，编译线程并发写入时用 extend 合入。
    svg_cache: RwLock<HashMap<(usize, String), Vec<u8>>>,
    /// 规则 → 序言缓存（键 = 配置指纹）：指纹相同就跳过生成，后端自行判断
    /// 配置是否变化，不信任调用方递增的 epoch。
    preamble_cache: Mutex<Option<(String, String)>>,
}

impl TypstEngine {
    /// 不带磁盘缓存的构造（测试 / 单次 CLI；桌面应用应走 `new_with_font_cache`）。
    pub fn new(font_dirs: &[PathBuf], document_dir: PathBuf) -> Self {
        Self::new_with_font_cache(font_dirs, document_dir, None)
    }

    /// 立即返回：字体扫描交给后台线程，同步扫描会堵在 Builder 链、窗口根本
    /// 不创建。`font_cache_path` 为 Some 时启用磁盘缓存（`fonts::load_font_store_with_cache`），
    /// 首次全量扫描并写缓存，之后读缓存还原（~18-27s → 毫秒级），字体文件变化自动失效重扫。
    pub fn new_with_font_cache(
        font_dirs: &[PathBuf],
        document_dir: PathBuf,
        font_cache_path: Option<PathBuf>,
    ) -> Self {
        let dirs = font_dirs.to_vec();
        let scan_dirs = dirs.clone();
        let pending_fonts = Some(std::thread::spawn(move || {
            Arc::new(fonts::load_font_store_with_cache(&scan_dirs, font_cache_path.as_deref()))
        }));
        Self {
            font_state: Mutex::new(FontState::Pending(pending_fonts)),
            font_dirs: dirs,
            document_dir,
            revision: AtomicU64::new(0),
            svg_cache: RwLock::new(HashMap::new()),
            preamble_cache: Mutex::new(None),
        }
    }

    /// 确保字体库就绪，返回共享 `Arc<FontStore>`。并发调用安全：首次扫描期间
    /// 持有 `font_state` 锁，其他线程等待，不会重复全量扫描。
    fn ensure_fonts(&self) -> Result<Arc<FontStore>, EngineError> {
        let mut state = self.font_state.lock().map_err(|_| EngineError::FontScan)?;
        match &mut *state {
            FontState::Ready(store) => Ok(store.clone()),
            FontState::Failed => Err(EngineError::FontScan),
            FontState::Pending(handle) => {
                let store = match handle.take() {
                    Some(handle) => handle.join().map_err(|_| {
                        *state = FontState::Failed;
                        EngineError::FontScan
                    })?,
                    // 句柄已取走却没进入 Ready：上一次 join panic 过，就地重扫。
                    None => Arc::new(fonts::load_font_store(&self.font_dirs)),
                };
                *state = FontState::Ready(store.clone());
                Ok(store)
            }
        }
    }

    /// 规则声明的字体名在本机找不找得到；复用常驻 FontStore，不重扫。
    pub fn lookup_fonts(&self, names: &[String]) -> Result<Vec<fonts::FontLookup>, EngineError> {
        let store = self.ensure_fonts()?;
        Ok(fonts::lookup_in_book(store.book(), names))
    }

    /// 规则 → 序言，按配置指纹缓存（`serde_json::to_string(config)` 计算），
    /// 避免前端漏传/错传 epoch。
    pub fn preamble_for(
        &self,
        config: &crate::typesetting::rule::RuleConfig,
    ) -> Result<String, PreambleError> {
        let fingerprint = config_fingerprint(config);
        {
            let cache = self.preamble_cache.lock().expect("preamble cache poisoned");
            if let Some((cached_fingerprint, cached)) = &*cache {
                if *cached_fingerprint == fingerprint {
                    return Ok(cached.clone());
                }
            }
        }
        let preamble = generate_preamble(config)?;
        let mut cache = self.preamble_cache.lock().expect("preamble cache poisoned");
        *cache = Some((fingerprint, preamble.clone()));
        Ok(preamble)
    }

    /// Markdown + 规则配置 → 完整 Typst 源码（序言 + 正文）；预览与导出共用。
    pub fn build_source(
        &self,
        markdown: &str,
        config: &crate::typesetting::rule::RuleConfig,
    ) -> Result<String, EngineError> {
        let preamble = self.preamble_for(config)?;
        let body = super::markdown::emit::emit(markdown, &config.parser)?;
        Ok(format!("{preamble}\n{body}"))
    }

    #[cfg(test)]
    pub fn new_for_test(font_dirs: Vec<PathBuf>, document_dir: PathBuf) -> Self {
        Self::new(&font_dirs, document_dir)
    }

    /// 编译整份源码（序言 + 正文）→ PagedDocument + 警告。预览与导出共用，
    /// 导出直接走 typst_pdf，不进 SVG 缓存。
    pub fn compile_document(
        &self,
        source: &str,
    ) -> Result<(PagedDocument, Vec<SourceDiagnostic>), EngineError> {
        let store = self.ensure_fonts()?;
        let mut world = EzdocWorld::new("", store, self.document_dir.clone());
        world.set_source(source);
        let Warned { output, warnings } = typst::compile::<PagedDocument>(&world);
        let doc: PagedDocument = output.map_err(|e| EngineError::Compile(format!("{e:?}")))?;
        Ok((doc, warnings.to_vec()))
    }

    /// 编译整份源码（已含序言 + 正文）→ manifest；逐页 SVG 进缓存。
    pub fn compile(&self, source: &str) -> Result<PageManifest, EngineError> {
        let (doc, warnings) = self.compile_document(source)?;

        // findings §3.1：PagedDocument::pages() 是方法；Page 持有 pub `frame` 字段。
        let width_pt = doc.pages().first().map(|p| p.frame.width().to_pt()).unwrap_or(0.0);
        let height_pt = doc.pages().first().map(|p| p.frame.height().to_pt()).unwrap_or(0.0);

        let mut page_hashes = Vec::with_capacity(doc.pages().len());
        let mut svg_cache = HashMap::new();
        for (i, page) in doc.pages().iter().enumerate() {
            let svg = typst_svg::svg(page, &typst_svg::SvgOptions::default());
            let hash = hash_svg(&svg);
            svg_cache.insert((i, hash.clone()), svg.into_bytes());
            page_hashes.push(hash);
        }

        let revision = self.revision.fetch_add(1, Ordering::Relaxed) + 1;
        let diagnostics = warnings
            .iter()
            .map(|w| {
                // DiagSpan 不暴露 number()；Range 形态给字节区间，其余置 None。
                let (start, end) = match w.span.get() {
                    DiagSpanKind::Range { range, .. } => (Some(range.start), Some(range.end)),
                    _ => (None, None),
                };
                Diagnostic {
                    severity: "warning".into(),
                    message: w.message.to_string(),
                    start,
                    end,
                }
            })
            .collect();

        // 并发编译时只合入新页，不整表替换，避免旧编译覆盖新 manifest 的缓存。
        self.svg_cache
            .write()
            .expect("svg cache poisoned")
            .extend(svg_cache);
        Ok(PageManifest {
            revision,
            page_count: doc.pages().len(),
            page_width_pt: width_pt,
            page_height_pt: height_pt,
            page_hashes,
            diagnostics,
        })
    }

    /// protocol handler 从缓存取 SVG 字节。返回克隆以避开 RwLock 生命周期。
    pub fn svg_for(&self, page: usize, hash: &str) -> Option<Vec<u8>> {
        self.svg_cache
            .read()
            .ok()?
            .get(&(page, hash.to_owned()))
            .cloned()
    }
}

/// 规则配置缓存指纹：完整 JSON 串（字段有序），同一配置序列化结果稳定。
fn config_fingerprint(config: &crate::typesetting::rule::RuleConfig) -> String {
    serde_json::to_string(config).unwrap_or_default()
}

fn hash_svg(svg: &str) -> String {
    // 页级内容 hash：用内置 DefaultHasher 足够（仅供 URL 缓存键，非加密）。
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    svg.hash(&mut h);
    format!("{:x}", h.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typesetting::preamble::generate_preamble;
    use crate::typesetting::rule::RuleConfig;

    fn gb_rule() -> RuleConfig {
        serde_json::from_str(
            include_str!("../../../src/engine/schema/test/rule-config-full.json"),
        )
        .expect("fixture must parse")
    }

    #[test]
    fn compile_produces_pages() {
        let config = gb_rule();
        let preamble = generate_preamble(&config).unwrap();
        let body = r#"正文段落测试"#;
        let source = format!("{preamble}\n{body}");
        let engine = TypstEngine::new_for_test(vec![], PathBuf::from("/tmp"));
        let manifest = engine.compile(&source).unwrap();
        assert!(manifest.page_count >= 1, "at least one page");
        assert_eq!(manifest.revision, 1);
        assert_eq!(manifest.page_hashes.len() as usize, manifest.page_count as usize);
    }

    #[test]
    fn new_does_not_block_on_font_scanning() {
        // 系统字体扫描实测 ~27s，此前跑在 Builder 链上会堵住窗口创建。
        let t0 = std::time::Instant::now();
        let _engine = TypstEngine::new_for_test(vec![], PathBuf::from("/tmp"));
        let elapsed = t0.elapsed();
        assert!(
            elapsed < std::time::Duration::from_millis(500),
            "构造必须立即返回，实测 {elapsed:?}"
        );
    }

    #[test]
    fn compile_succeeds_for_every_heading_level() {
        // 回归：`show heading` 是惰性求值，正文不含标题时坏规则不触发，
        // 因此每一级标题都必须真的编译一次。
        let config = gb_rule();
        let preamble = generate_preamble(&config).unwrap();
        let body = "# 一级\n\n## 二级\n\n### 三级\n\n#### 四级\n\n正文\n";
        let emitted = crate::typesetting::markdown::emit::emit(&body, &config.parser).unwrap();
        let source = format!("{preamble}\n{emitted}");
        let engine = TypstEngine::new_for_test(vec![], PathBuf::from("/tmp"));
        let manifest = engine
            .compile(&source)
            .unwrap_or_else(|e| panic!("headings must compile: {e:?}"));
        assert!(manifest.page_count >= 1);
    }

    #[test]
    fn svg_for_returns_cached_bytes() {
        let engine = TypstEngine::new_for_test(vec![], PathBuf::from("/tmp"));
        let source = "#set page(width: 100mm, height: 50mm)\n正文\n".to_owned();
        let manifest = engine.compile(&source).unwrap();
        let hash = manifest.page_hashes[0].clone();
        let svg = engine.svg_for(0, &hash);
        assert!(svg.is_some());
        assert!(svg.unwrap().starts_with(b"<svg"), "SVG content");
    }

    #[test]
    fn compile_document_exports_valid_pdf() {
        // PDF 导出回归：与预览同入口，typst_pdf 产出 %PDF- 头。
        let engine = TypstEngine::new_for_test(vec![], PathBuf::from("/tmp"));
        let source = "#set page(width: 100mm, height: 50mm)\n正文段落\n".to_owned();
        let (doc, _warnings) = engine.compile_document(&source).unwrap();
        let bytes = typst_pdf::pdf(&doc, &typst_pdf::PdfOptions::default())
            .expect("pdf export should succeed");
        assert!(bytes.starts_with(b"%PDF-"), "output should be a PDF");
        assert!(!bytes.is_empty());
    }

    #[test]
    fn preamble_for_is_keyed_by_config_fingerprint() {
        let config = gb_rule();
        let engine = TypstEngine::new_for_test(vec![], PathBuf::from("/tmp"));
        let first = engine.preamble_for(&config).unwrap();
        // 相同配置：直接命中缓存，不重复生成。
        assert_eq!(engine.preamble_for(&config).unwrap(), first);
        // 配置变化：即使没有外部 epoch，也必须重新生成。
        let mut different = config.clone();
        different.content.body.style.size = crate::typesetting::rule::CssLength("18pt".into());
        let second = engine.preamble_for(&different).unwrap();
        assert_ne!(first, second, "config change must regenerate preamble");
        assert!(second.contains("size: 18pt"), "{second}");
        // 新配置再次命中自己的缓存。
        assert_eq!(engine.preamble_for(&different).unwrap(), second);
    }
}
