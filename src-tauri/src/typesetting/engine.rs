//! TypstEngine：常驻 World + 编译 + 逐页 SVG 缓存 + revision（spec §4）。
//! Task 14 的 preview_compile command 消费之前，lib 侧尚无调用方，dead_code 属预期。

#![allow(dead_code)]

use std::collections::HashMap;
use std::path::PathBuf;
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

pub struct TypstEngine {
    /// 首次编译时才建。建它需要 FontStore，而全量字体扫描实测 ~27s（debug，
    /// 706 family / ~1160 face —— typst-kit 对每个 face 都 `with_face_data`
    /// 读全字节 + 解析，最后 `collect()`，没有任何懒惰）。所以扫描挪到后台线程。
    world: Option<EzdocWorld>,
    /// 后台扫描句柄，首次编译前 join。
    pending_fonts: Option<JoinHandle<FontStore>>,
    font_dirs: Vec<PathBuf>,
    document_dir: PathBuf,
    revision: u64,
    svg_cache: HashMap<(usize, String), Vec<u8>>,
    /// 规则 → 序言缓存（键 = 配置指纹）。规则在预览期间几乎不变，
    /// 而每次按键都会重跑 generate_preamble；指纹相同就跳过，后端自己
    /// 判断配置是否变化，不信任调用方递增的 epoch。
    preamble_cache: Option<(String, String)>,
}

impl TypstEngine {
    /// 立即返回：字体扫描交给后台线程。同步扫描会堵在 Builder 链（事件循环
    /// 之前），窗口在扫完前根本不创建。
    pub fn new(font_dirs: &[PathBuf], document_dir: PathBuf) -> Self {
        let dirs = font_dirs.to_vec();
        let scan_dirs = dirs.clone();
        let pending_fonts = Some(std::thread::spawn(move || fonts::load_font_store(&scan_dirs)));
        Self {
            world: None,
            pending_fonts,
            font_dirs: dirs,
            document_dir,
            revision: 0,
            svg_cache: HashMap::new(),
            preamble_cache: None,
        }
    }

    /// 取 world，必要时先 join 后台字体扫描。
    fn world_mut(&mut self) -> Result<&mut EzdocWorld, EngineError> {
        if self.world.is_none() {
            let store = match self.pending_fonts.take() {
                Some(handle) => handle.join().map_err(|_| EngineError::FontScan)?,
                // 句柄已取走却没建成 world：上一次 join panic 过，就地重扫。
                None => fonts::load_font_store(&self.font_dirs),
            };
            self.world = Some(EzdocWorld::new("", store, self.document_dir.clone()));
        }
        Ok(self.world.as_mut().expect("world initialised just above"))
    }

    /// 规则声明的字体名在本机找不找得到。复用常驻 FontStore —— 曾经每次调用都
    /// 全量重扫一遍（~27s/次）。
    pub fn lookup_fonts(&mut self, names: &[String]) -> Result<Vec<fonts::FontLookup>, EngineError> {
        let world = self.world_mut()?;
        Ok(fonts::lookup_in_book(&world.book, names))
    }

    /// 规则 → 序言，按配置指纹缓存。配置内容没变就复用，变了重新生成；
    /// 指纹由 `serde_json::to_string(config)` 计算，避免前端漏传/错传 epoch。
    pub fn preamble_for(
        &mut self,
        config: &crate::typesetting::rule::RuleConfig,
    ) -> Result<String, PreambleError> {
        let fingerprint = config_fingerprint(config);
        if let Some((cached_fingerprint, cached)) = &self.preamble_cache {
            if *cached_fingerprint == fingerprint {
                return Ok(cached.clone());
            }
        }
        let preamble = generate_preamble(config)?;
        self.preamble_cache = Some((fingerprint, preamble.clone()));
        Ok(preamble)
    }

    /// Markdown + 规则配置 → 完整 Typst 源码（序言 + 正文）。
    /// 预览与 PDF 导出共用同一入口，避免两处重复拼装。
    pub fn build_source(
        &mut self,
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

    /// 编译整份源码（序言 + 正文）→ PagedDocument + 警告。预览与 PDF 导出
    /// 共用此入口，导出直接走 typst_pdf，不进 SVG 缓存。
    pub fn compile_document(
        &mut self,
        source: &str,
    ) -> Result<(PagedDocument, Vec<SourceDiagnostic>), EngineError> {
        let world = self.world_mut()?;
        world.set_source(source);
        let Warned { output, warnings } = typst::compile::<PagedDocument>(world);
        let doc: PagedDocument = output.map_err(|e| EngineError::Compile(format!("{e:?}")))?;
        Ok((doc, warnings.to_vec()))
    }

    /// 编译整份源码（已含序言 + 正文）→ manifest；逐页 SVG 进缓存。
    pub fn compile(&mut self, source: &str) -> Result<PageManifest, EngineError> {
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

        self.revision += 1;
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

        self.svg_cache = svg_cache;
        Ok(PageManifest {
            revision: self.revision,
            page_count: doc.pages().len(),
            page_width_pt: width_pt,
            page_height_pt: height_pt,
            page_hashes,
            diagnostics,
        })
    }

    /// protocol handler 从缓存取 SVG 字节。
    pub fn svg_for(&self, page: usize, hash: &str) -> Option<&[u8]> {
        self.svg_cache.get(&(page, hash.to_owned())).map(|v| v.as_slice())
    }
}

/// 计算规则配置的缓存指纹。
/// 使用完整 JSON 串：结构字段有序、BTreeMap 有序，同一配置序列化结果稳定。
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
        let mut engine = TypstEngine::new_for_test(vec![], PathBuf::from("/tmp"));
        let manifest = engine.compile(&source).unwrap();
        assert!(manifest.page_count >= 1, "at least one page");
        assert_eq!(manifest.revision, 1);
        assert_eq!(manifest.page_hashes.len() as usize, manifest.page_count as usize);
    }

    #[test]
    fn new_does_not_block_on_font_scanning() {
        // 系统字体扫描实测 ~27s，此前跑在 Builder 链上会堵住窗口创建；
        // 构造必须立即返回，扫描挪到后台线程。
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
        // 回归：`show heading` 是惰性求值，正文不含标题时坏规则不触发。
        // compile_produces_pages 的正文没有标题，所以 `block(align:)`
        // 这类非法参数一直溜过测试 —— 每一级标题都必须真的编译一次。
        let config = gb_rule();
        let preamble = generate_preamble(&config).unwrap();
        let body = "# 一级\n\n## 二级\n\n### 三级\n\n#### 四级\n\n正文\n";
        let emitted = crate::typesetting::markdown::emit::emit(&body, &config.parser).unwrap();
        let source = format!("{preamble}\n{emitted}");
        let mut engine = TypstEngine::new_for_test(vec![], PathBuf::from("/tmp"));
        let manifest = engine
            .compile(&source)
            .unwrap_or_else(|e| panic!("headings must compile: {e:?}"));
        assert!(manifest.page_count >= 1);
    }

    #[test]
    fn svg_for_returns_cached_bytes() {
        let mut engine = TypstEngine::new_for_test(vec![], PathBuf::from("/tmp"));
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
        let mut engine = TypstEngine::new_for_test(vec![], PathBuf::from("/tmp"));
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
        let mut engine = TypstEngine::new_for_test(vec![], PathBuf::from("/tmp"));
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
