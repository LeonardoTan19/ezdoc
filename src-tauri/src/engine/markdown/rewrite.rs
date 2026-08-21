//! 通用改写层：pulldown-cmark 事件流 → `EzdocEvent`。
//!
//! 缓冲式两遍（预览文档体量小，不做流式适配器，换取回退语义的简单实现）：
//! 1. **块糖配对**：`:::` 标记段落（独立段落、单行、以 `:::` 开头）深度栈配对，
//!    配对成功替换为 `ContainerStart/End`；缺闭合/多余闭标记原样保留为普通段落。
//! 2. **映射 + 行内处理**：行内容器内相邻 Text 合并 → linkify pass →
//!    行内糖匹配（阶段 4）；其余事件映射为 `EzdocEvent`；`disabledSyntax` 事件级过滤。

use std::ops::Range;
use std::sync::OnceLock;

use pulldown_cmark::{CodeBlockKind, Event, Tag, TagEnd};
use regex::Regex;

use super::events::{EzdocEvent, EzdocTag};
use super::sugar::{RewriteError, SugarRegistry};
use crate::engine::rule::ParserConfig;

/// 中间表示：块糖配对后，未处理的 pulldown 事件与糖事件并存，供第二遍统一映射。
enum MidEvent<'a> {
    Pulldown {
        event: Event<'a>,
        range: Range<usize>,
    },
    ContainerStart {
        rules: Vec<(String, String)>,
    },
    ContainerEnd,
}

/// 主入口：原生事件 + 字节区间 → 自有 IR。
pub fn rewrite<'a>(
    events: Vec<(Event<'a>, Range<usize>)>,
    source: &'a str,
    registry: &SugarRegistry,
    parser: &ParserConfig,
) -> Result<Vec<EzdocEvent>, RewriteError> {
    let mid = pair_block_sugar(events, source, registry, parser)?;
    Ok(map_events(mid, registry, parser))
}

/// 段落是否为标记段：整段修剪后以 `:::` 开头且为单行。
/// 回源判定而非匹配 Text 事件内容，天然免疫 smart punctuation 弯引号、
/// `*`/`_` 被配对成强调等解析器咀嚼（docs §6）。
fn marker_descriptor(source: &str, range: &Range<usize>) -> Option<String> {
    let trimmed = source[range.clone()].trim();
    if trimmed.starts_with(":::") && !trimmed.contains('\n') {
        Some(trimmed[3..].trim().to_owned())
    } else {
        None
    }
}

/// 标记段落的识别与配对结果。
struct ParaMark {
    /// 段落 `Start(Paragraph)` 在 events 中的下标。
    start: usize,
    /// 段落 `End(Paragraph)` 在 events 中的下标（含）。
    end: usize,
    kind: ParaKind,
}

enum ParaKind {
    Plain,
    Open { rules: Vec<(String, String)> },
    Close,
}

/// 第一遍：块糖配对。
fn pair_block_sugar<'a>(
    events: Vec<(Event<'a>, Range<usize>)>,
    source: &'a str,
    registry: &SugarRegistry,
    parser: &ParserConfig,
) -> Result<Vec<MidEvent<'a>>, RewriteError> {
    let n = events.len();

    // 1. 扫描全部段落，识别标记段（开/闭/普通）。
    let mut marks: Vec<ParaMark> = Vec::new();
    let mut i = 0;
    while i < n {
        if let Event::Start(Tag::Paragraph) = &events[i].0 {
            let mut j = i + 1;
            while j < n && !matches!(&events[j].0, Event::End(TagEnd::Paragraph)) {
                j += 1;
            }
            let kind = if j >= n {
                // 异常：无配对 End（正常 parse 不会发生），按普通段落处理。
                ParaKind::Plain
            } else if let Some(desc) = marker_descriptor(source, &events[i].1) {
                if desc.is_empty() {
                    ParaKind::Close
                } else {
                    // 交 registry 分发；v1 只有 local_style 一个块糖，兜底全收。
                    let mut taken = None;
                    for block in registry.blocks() {
                        if let Some(ev) = block.parse_descriptor(&desc, parser)? {
                            taken = Some(ev);
                            break;
                        }
                    }
                    match taken {
                        Some(EzdocEvent::ContainerStart { rules }) => ParaKind::Open { rules },
                        _ => ParaKind::Plain,
                    }
                }
            } else {
                ParaKind::Plain
            };
            marks.push(ParaMark {
                start: i,
                end: j,
                kind,
            });
            i = j + 1;
        } else {
            i += 1;
        }
    }

    // 2. 深度栈配对。配对成功：开/闭替换为容器事件；配对失败（多余闭标记 /
    //    缺闭合的开标记）该段落原样保留为普通段落。
    let mut matched = vec![false; marks.len()];
    let mut stack: Vec<usize> = Vec::new();
    for (idx, mark) in marks.iter().enumerate() {
        match &mark.kind {
            ParaKind::Open { .. } => stack.push(idx),
            ParaKind::Close => {
                if let Some(open) = stack.pop() {
                    matched[open] = true;
                    matched[idx] = true;
                }
            }
            ParaKind::Plain => {}
        }
    }
    // 栈残留的 Open 保持 unmatched（缺闭合回退）。

    // 3. 生成 MidEvent 序列。
    let mut out: Vec<MidEvent<'a>> = Vec::new();
    let mut mark_idx = 0;
    i = 0;
    while i < n {
        if mark_idx < marks.len() && i == marks[mark_idx].start {
            let mark = &marks[mark_idx];
            if matched[mark_idx] {
                match &mark.kind {
                    ParaKind::Open { rules } => out.push(MidEvent::ContainerStart {
                        rules: rules.clone(),
                    }),
                    ParaKind::Close => out.push(MidEvent::ContainerEnd),
                    ParaKind::Plain => unreachable!("matched paragraph must be open/close"),
                }
            } else {
                for k in mark.start..=mark.end {
                    out.push(MidEvent::Pulldown {
                        event: events[k].0.clone(),
                        range: events[k].1.clone(),
                    });
                }
            }
            i = mark.end + 1;
            mark_idx += 1;
        } else {
            out.push(MidEvent::Pulldown {
                event: events[i].0.clone(),
                range: events[i].1.clone(),
            });
            i += 1;
        }
    }

    Ok(out)
}

/// disabledSyntax 判定。
struct Disabled {
    code_block: bool,
    block_quote: bool,
    unordered_list: bool,
}

impl Disabled {
    fn from(parser: &ParserConfig) -> Self {
        Self {
            code_block: parser.disabled_syntax.iter().any(|s| s == "codeBlock"),
            block_quote: parser.disabled_syntax.iter().any(|s| s == "blockquote"),
            unordered_list: parser.disabled_syntax.iter().any(|s| s == "unorderedList"),
        }
    }
}

/// 合并后的行内文本 → 事件序列（行内糖匹配预留 + linkify pass）。
fn emit_inline_text(
    text: &str,
    out: &mut Vec<EzdocEvent>,
    registry: &SugarRegistry,
    parser: &ParserConfig,
) {
    // 阶段 4：`registry.inlines()` 行内糖在合并后的纯文本上依注册序匹配，命中
    // 片段替换为糖事件（如 `Metadata`），未命中整体原样。届时此函数改为逐段
    // 匹配切分。当前无注册行内糖，循环为空。
    for _inline in registry.inlines() {
        // 预留：行内糖匹配入口。
    }
    if parser.linkify {
        linkify_text(text, out);
    } else {
        out.push(EzdocEvent::Text(text.to_owned()));
    }
}

/// 裸 URL / 邮箱自动成链（pulldown 不原生支持 GFM autolink，spike 已验证缺失）。
/// 用简化正则，不移植 linkify-it 完整正则（Rust regex 无 Unicode 属性类支持）。
fn linkify_text(text: &str, out: &mut Vec<EzdocEvent>) {
    static URL_RE: OnceLock<Regex> = OnceLock::new();
    static EMAIL_RE: OnceLock<Regex> = OnceLock::new();
    let url_re = URL_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:https?://|ftp://|www\.)[^\s<>()\[\]]+").expect("url regex")
    });
    let email_re = EMAIL_RE.get_or_init(|| {
        Regex::new(r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}").expect("email regex")
    });

    // 收集全部匹配并按位置排序。URL 与 email 互不重叠（前缀互斥）。
    let mut spans: Vec<(usize, usize, String)> = Vec::new();
    for cap in url_re.find_iter(text) {
        let mut end = cap.end();
        // 去掉尾随标点：`.`/`,`/`;`/`:`/`!`/`?` 常是句子标点而非 URL 的一部分。
        while end > cap.start()
            && matches!(
                text.as_bytes()[end - 1],
                b'.' | b',' | b';' | b':' | b'!' | b'?'
            )
        {
            end -= 1;
        }
        if end > cap.start() {
            spans.push((cap.start(), end, text[cap.start()..end].to_owned()));
        }
    }
    for cap in email_re.find_iter(text) {
        spans.push((
            cap.start(),
            cap.end(),
            text[cap.start()..cap.end()].to_owned(),
        ));
    }
    spans.sort_by_key(|(start, ..)| *start);

    let mut cursor = 0;
    for (start, end, url) in spans {
        if start < cursor {
            continue; // 重叠（防御）：保留先出现的匹配
        }
        if start > cursor {
            out.push(EzdocEvent::Text(text[cursor..start].to_owned()));
        }
        out.push(EzdocEvent::Start(EzdocTag::Link { url: url.clone() }));
        out.push(EzdocEvent::Text(url.clone()));
        out.push(EzdocEvent::End(EzdocTag::Link { url }));
        cursor = end;
    }
    if cursor < text.len() {
        out.push(EzdocEvent::Text(text[cursor..].to_owned()));
    }
}

/// 数表格列数：第一个 `TableRow` 内的 `TableCell` 数。
fn count_table_columns<'a>(events: &[MidEvent<'a>], table_start: usize) -> usize {
    // 从 table_start 之后找第一个 Start(TableRow)，数其中 Start(TableCell)。
    let mut in_first_row = false;
    let mut columns = 0usize;
    for mid in events.iter().skip(table_start + 1) {
        let MidEvent::Pulldown { event, .. } = mid else {
            continue;
        };
        match event {
            Event::Start(Tag::TableRow) if !in_first_row => in_first_row = true,
            Event::Start(Tag::TableCell) if in_first_row => columns += 1,
            Event::End(TagEnd::TableRow) if in_first_row => break,
            Event::End(TagEnd::Table) => break,
            _ => {}
        }
    }
    columns
}

/// 第二遍：映射 + 行内合并 + disabledSyntax。
fn map_events(
    events: Vec<MidEvent<'_>>,
    registry: &SugarRegistry,
    parser: &ParserConfig,
) -> Vec<EzdocEvent> {
    let disabled = Disabled::from(parser);
    let n = events.len();
    let mut out: Vec<EzdocEvent> = Vec::new();
    // 行内容器内相邻 Text 合并缓冲。
    let mut pending_text: Option<String> = None;
    // 已输出 Start 的栈（End 配对取字段）。
    let mut tag_stack: Vec<EzdocTag> = Vec::new();
    // 被禁用的容器深度。
    let mut dis_code = 0usize;
    let mut dis_quote = 0usize;
    let mut dis_list = 0usize;
    // disabled 列表内被上提为段落的 tight item 记录（每 item 一档；嵌套列表项各自独立）。
    let mut item_para: Vec<()> = Vec::new();
    // 当前 Image 深度：alt 内容（Text 等）不发射，对位现 emit.rs Image 不输出 children。
    let mut image_depth = 0usize;

    macro_rules! flush_text {
        () => {
            if let Some(text) = pending_text.take() {
                emit_inline_text(&text, &mut out, registry, parser);
            }
        };
    }

    let mut i = 0;
    while i < n {
        let MidEvent::Pulldown { event, .. } = &events[i] else {
            flush_text!();
            match &events[i] {
                MidEvent::ContainerStart { rules } => out.push(EzdocEvent::ContainerStart {
                    rules: rules.clone(),
                }),
                MidEvent::ContainerEnd => out.push(EzdocEvent::ContainerEnd),
                MidEvent::Pulldown { .. } => unreachable!(),
            }
            i += 1;
            continue;
        };

        // Image 内（alt）事件丢弃：Start(Image) 在此检查前已正常发射并置 depth，
        // End(Image) 在下方分支复位；期间的 Text/Strong/SoftBreak 等一律不发射。
        if image_depth > 0 && !matches!(event, Event::End(TagEnd::Image)) {
            i += 1;
            continue;
        }

        match event {
            // ── 行内文本合并 ─────────────────────────────────────────
            Event::Text(t) if dis_code == 0 => {
                if tag_stack
                    .iter()
                    .any(|tag| matches!(tag, EzdocTag::CodeBlock { .. }))
                {
                    // 代码块内文本：不合并、不 linkify（docs §8 不变量 + §6.2 行内
                    // 处理只在行内容器上做），原样作为 Text 输出；emitter 侧同样
                    // 跳过 soften（code_depth）。
                    flush_text!();
                    out.push(EzdocEvent::Text(t.to_string()));
                } else {
                    pending_text.get_or_insert_with(String::new).push_str(t);
                }
            }
            // codeBlock disabled 时 CodeBlock 内部文本降级为普通段落。
            Event::Text(t) if dis_code > 0 => {
                flush_text!();
                out.push(EzdocEvent::Start(EzdocTag::Paragraph));
                out.push(EzdocEvent::Text(t.to_string()));
                out.push(EzdocEvent::End(EzdocTag::Paragraph));
            }
            Event::Code(c) => {
                flush_text!();
                out.push(EzdocEvent::Code(c.to_string()));
            }
            Event::SoftBreak => {
                flush_text!();
                out.push(EzdocEvent::SoftBreak);
            }
            Event::HardBreak => {
                flush_text!();
                out.push(EzdocEvent::HardBreak);
            }
            Event::Rule => {
                flush_text!();
                out.push(EzdocEvent::Rule);
            }
            // HTML 事件在 rewrite 层直接丢弃（对位现 parser.html == false 行为）。
            Event::Html(_) | Event::InlineHtml(_) => {
                flush_text!();
            }
            // ── Start 事件 ──────────────────────────────────────────
            Event::Start(Tag::Paragraph) => {
                flush_text!();
                out.push(EzdocEvent::Start(EzdocTag::Paragraph));
                tag_stack.push(EzdocTag::Paragraph);
            }
            Event::Start(Tag::Heading { level, .. }) => {
                flush_text!();
                let tag = EzdocTag::Heading(*level as u8);
                out.push(EzdocEvent::Start(tag.clone()));
                tag_stack.push(tag);
            }
            Event::Start(Tag::Strong) => {
                flush_text!();
                out.push(EzdocEvent::Start(EzdocTag::Strong));
                tag_stack.push(EzdocTag::Strong);
            }
            Event::Start(Tag::Emphasis) => {
                flush_text!();
                out.push(EzdocEvent::Start(EzdocTag::Emphasis));
                tag_stack.push(EzdocTag::Emphasis);
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                flush_text!();
                let tag = EzdocTag::Link {
                    url: dest_url.to_string(),
                };
                out.push(EzdocEvent::Start(tag.clone()));
                tag_stack.push(tag);
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                flush_text!();
                image_depth += 1;
                let tag = EzdocTag::Image {
                    url: dest_url.to_string(),
                };
                out.push(EzdocEvent::Start(tag.clone()));
                tag_stack.push(tag);
            }
            Event::Start(Tag::List(start)) => {
                flush_text!();
                // unorderedList disabled：无序列表包装丢弃，children 上提为段落。
                let unordered = start.is_none();
                if unordered && disabled.unordered_list {
                    dis_list += 1;
                } else {
                    let tag = EzdocTag::List {
                        ordered: !unordered,
                    };
                    out.push(EzdocEvent::Start(tag.clone()));
                    tag_stack.push(tag);
                }
            }
            Event::Start(Tag::Item) => {
                flush_text!();
                if dis_list > 0 {
                    // disabled 无序列表：Item 包装丢弃，children 上提为段落（docs §6）。
                    // loose item 自带 Start(Paragraph)；tight item 无段落包装，需补包
                    // 一层段落，否则相邻项文本直接粘连（`- aaa\n- bbb` → "aaabbb"）。
                    let loose = matches!(
                        &events[i + 1],
                        MidEvent::Pulldown {
                            event: Event::Start(Tag::Paragraph),
                            ..
                        }
                    );
                    if !loose {
                        item_para.push(());
                        out.push(EzdocEvent::Start(EzdocTag::Paragraph));
                        tag_stack.push(EzdocTag::Paragraph);
                    }
                } else {
                    out.push(EzdocEvent::Start(EzdocTag::Item));
                    tag_stack.push(EzdocTag::Item);
                }
            }
            Event::Start(Tag::BlockQuote(_)) => {
                flush_text!();
                if disabled.block_quote {
                    dis_quote += 1;
                } else {
                    out.push(EzdocEvent::Start(EzdocTag::BlockQuote));
                    tag_stack.push(EzdocTag::BlockQuote);
                }
            }
            Event::Start(Tag::HtmlBlock) => {
                // HTML 块整体丢弃（对位现 parser.html == false 行为）。
                flush_text!();
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                flush_text!();
                if disabled.code_block {
                    dis_code += 1;
                } else {
                    let lang = match kind {
                        CodeBlockKind::Fenced(lang) if !lang.trim().is_empty() => {
                            Some(lang.to_string())
                        }
                        _ => None,
                    };
                    let tag = EzdocTag::CodeBlock { lang };
                    out.push(EzdocEvent::Start(tag.clone()));
                    tag_stack.push(tag);
                }
            }
            Event::Start(Tag::Table(_)) => {
                flush_text!();
                let columns = count_table_columns(&events, i);
                let tag = EzdocTag::Table { columns };
                out.push(EzdocEvent::Start(tag.clone()));
                tag_stack.push(tag);
            }
            Event::Start(Tag::TableHead) => {
                flush_text!();
                // 头行与体行统一为 TableRow（emitter 逐单元格发射参数）。
                out.push(EzdocEvent::Start(EzdocTag::TableRow));
                tag_stack.push(EzdocTag::TableRow);
            }
            Event::Start(Tag::TableRow) => {
                flush_text!();
                out.push(EzdocEvent::Start(EzdocTag::TableRow));
                tag_stack.push(EzdocTag::TableRow);
            }
            Event::Start(Tag::TableCell) => {
                flush_text!();
                out.push(EzdocEvent::Start(EzdocTag::TableCell));
                tag_stack.push(EzdocTag::TableCell);
            }
            // ── End 事件 ────────────────────────────────────────────
            Event::End(TagEnd::Paragraph) => {
                flush_text!();
                out.push(EzdocEvent::End(pop_tag(
                    &mut tag_stack,
                    EzdocTag::Paragraph,
                )));
            }
            Event::End(TagEnd::Heading(_)) => {
                flush_text!();
                out.push(EzdocEvent::End(pop_tag(
                    &mut tag_stack,
                    EzdocTag::Heading(0),
                )));
            }
            Event::End(TagEnd::Strong) => {
                flush_text!();
                out.push(EzdocEvent::End(pop_tag(&mut tag_stack, EzdocTag::Strong)));
            }
            Event::End(TagEnd::Emphasis) => {
                flush_text!();
                out.push(EzdocEvent::End(pop_tag(&mut tag_stack, EzdocTag::Emphasis)));
            }
            Event::End(TagEnd::Link) => {
                flush_text!();
                out.push(EzdocEvent::End(pop_tag(
                    &mut tag_stack,
                    EzdocTag::Link { url: String::new() },
                )));
            }
            Event::End(TagEnd::Image) => {
                flush_text!();
                image_depth = image_depth.saturating_sub(1);
                out.push(EzdocEvent::End(pop_tag(
                    &mut tag_stack,
                    EzdocTag::Image { url: String::new() },
                )));
            }
            Event::End(TagEnd::List(_)) => {
                flush_text!();
                if dis_list > 0 {
                    dis_list -= 1;
                } else {
                    out.push(EzdocEvent::End(pop_tag(
                        &mut tag_stack,
                        EzdocTag::List { ordered: false },
                    )));
                }
            }
            Event::End(TagEnd::Item) => {
                flush_text!();
                if dis_list > 0 {
                    // 本 item 若在上方被补包了段落（tight），这里闭合；loose item 的
                    // 自段落已在 End(Paragraph) 闭合，不重复处理。
                    if item_para.pop().is_some() {
                        out.push(EzdocEvent::End(pop_tag(
                            &mut tag_stack,
                            EzdocTag::Paragraph,
                        )));
                    }
                } else {
                    out.push(EzdocEvent::End(pop_tag(&mut tag_stack, EzdocTag::Item)));
                }
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                flush_text!();
                if dis_quote > 0 {
                    dis_quote -= 1;
                } else {
                    out.push(EzdocEvent::End(pop_tag(
                        &mut tag_stack,
                        EzdocTag::BlockQuote,
                    )));
                }
            }
            Event::End(TagEnd::HtmlBlock) => {
                // HTML 块整体丢弃。
                flush_text!();
            }
            Event::End(TagEnd::CodeBlock) => {
                flush_text!();
                if dis_code > 0 {
                    dis_code -= 1;
                } else {
                    out.push(EzdocEvent::End(pop_tag(
                        &mut tag_stack,
                        EzdocTag::CodeBlock { lang: None },
                    )));
                }
            }
            Event::End(TagEnd::Table) => {
                flush_text!();
                out.push(EzdocEvent::End(pop_tag(
                    &mut tag_stack,
                    EzdocTag::Table { columns: 0 },
                )));
            }
            Event::End(TagEnd::TableHead) => {
                flush_text!();
                out.push(EzdocEvent::End(pop_tag(&mut tag_stack, EzdocTag::TableRow)));
            }
            Event::End(TagEnd::TableRow) => {
                flush_text!();
                out.push(EzdocEvent::End(pop_tag(&mut tag_stack, EzdocTag::TableRow)));
            }
            Event::End(TagEnd::TableCell) => {
                flush_text!();
                out.push(EzdocEvent::End(pop_tag(
                    &mut tag_stack,
                    EzdocTag::TableCell,
                )));
            }
            // ── 防御性兜底：未启用扩展不会出现 ──────────────────────
            other => {
                flush_text!();
                out.push(EzdocEvent::Unknown(format!("{other:?}")));
            }
        }
        i += 1;
    }

    // 收尾冲刷
    if let Some(text) = pending_text.take() {
        emit_inline_text(&text, &mut out, registry, parser);
    }
    out
}

/// 弹栈取配对 tag；栈空（防御）用 fallback。
fn pop_tag(stack: &mut Vec<EzdocTag>, fallback: EzdocTag) -> EzdocTag {
    stack.pop().unwrap_or(fallback)
}
