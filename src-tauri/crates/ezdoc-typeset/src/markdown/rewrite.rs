//! Rewrites the pulldown-cmark event stream into `EzdocEvent`.
//!
//! Runs two buffered passes over the small preview body instead of streaming.
//! The first pass pairs `:::` block-sugar markers and leaves unmatched ones as plain paragraphs.
//! The second maps events, merging inline text, linkifying and applying `disabledSyntax`.

use std::ops::Range;
use std::sync::OnceLock;

use pulldown_cmark::{CodeBlockKind, Event, Tag, TagEnd};
use regex::Regex;

use super::events::{EzdocEvent, EzdocTag};
use super::sugar::{RewriteError, SugarRegistry};
use ezdoc_rules::rule::ParserConfig;

/// Intermediate form where pulldown events and sugar events coexist for the second pass.
enum MidEvent<'a> {
    Pulldown { event: Event<'a> },
    ContainerStart { rules: Vec<(String, String)> },
    ContainerEnd,
}

/// Main entry point: converts native events and byte ranges into the internal IR.
pub fn rewrite<'a>(
    events: Vec<(Event<'a>, Range<usize>)>,
    source: &'a str,
    registry: &SugarRegistry,
    parser: &ParserConfig,
) -> Result<Vec<EzdocEvent>, RewriteError> {
    let mid = pair_block_sugar(events, source, registry, parser)?;
    Ok(map_events(mid, registry, parser))
}

/// Whether a paragraph is a single line starting with `:::` in the source text.
fn marker_descriptor(source: &str, range: &Range<usize>) -> Option<String> {
    let trimmed = source[range.clone()].trim();
    if trimmed.starts_with(":::") && !trimmed.contains('\n') {
        Some(trimmed[3..].trim().to_owned())
    } else {
        None
    }
}

/// The identification and pairing result for a marker paragraph.
struct ParaMark {
    /// Index of the paragraph's `Start` event.
    start: usize,
    /// Index of the paragraph's `End` event, inclusive.
    end: usize,
    kind: ParaKind,
}

enum ParaKind {
    Plain,
    Open { rules: Vec<(String, String)> },
    Close,
}

/// First pass: pair block-sugar markers.
fn pair_block_sugar<'a>(
    events: Vec<(Event<'a>, Range<usize>)>,
    source: &'a str,
    registry: &SugarRegistry,
    parser: &ParserConfig,
) -> Result<Vec<MidEvent<'a>>, RewriteError> {
    let n = events.len();

    // Scan every paragraph and classify it as open, close or plain.
    let mut marks: Vec<ParaMark> = Vec::new();
    let mut i = 0;
    while i < n {
        if let Event::Start(Tag::Paragraph) = &events[i].0 {
            let mut j = i + 1;
            while j < n && !matches!(&events[j].0, Event::End(TagEnd::Paragraph)) {
                j += 1;
            }
            let kind = if j >= n {
                // A missing `End` should not happen, so fall back to a plain paragraph.
                ParaKind::Plain
            } else if let Some(desc) = marker_descriptor(source, &events[i].1) {
                if desc.is_empty() {
                    ParaKind::Close
                } else {
                    // Ask the registry; local style is the only block sugar and accepts everything.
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

    // Pair opens and closes with a depth stack; unmatched markers stay plain paragraphs.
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
    // Opens left on the stack stay unmatched and fall back to plain paragraphs.

    // Build the `MidEvent` sequence.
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
                    });
                }
            }
            i = mark.end + 1;
            mark_idx += 1;
        } else {
            out.push(MidEvent::Pulldown {
                event: events[i].0.clone(),
            });
            i += 1;
        }
    }

    Ok(out)
}

/// Which syntaxes `disabledSyntax` turns off.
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

/// Emits events for merged inline text, running inline-sugar matching and linkification.
fn emit_inline_text(
    text: &str,
    out: &mut Vec<EzdocEvent>,
    registry: &SugarRegistry,
    parser: &ParserConfig,
) {
    // Inline sugar is matched over the merged text in registration order; none is registered yet.
    for _inline in registry.inlines() {
    }
    if parser.linkify {
        linkify_text(text, out);
    } else {
        out.push(EzdocEvent::Text(text.to_owned()));
    }
}

/// Links bare URLs and emails with simplified regexes, since pulldown-cmark lacks GFM autolink.
fn linkify_text(text: &str, out: &mut Vec<EzdocEvent>) {
    static URL_RE: OnceLock<Regex> = OnceLock::new();
    static EMAIL_RE: OnceLock<Regex> = OnceLock::new();
    let url_re = URL_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:https?://|ftp://|www\.)[^\s<>()\[\]]+").expect("url regex")
    });
    let email_re = EMAIL_RE.get_or_init(|| {
        Regex::new(r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}").expect("email regex")
    });

    // Collect all matches sorted by position; URL and email prefixes cannot overlap.
    let mut spans: Vec<(usize, usize, String)> = Vec::new();
    for cap in url_re.find_iter(text) {
        let mut end = cap.end();
        // Drop trailing punctuation, which usually ends the sentence rather than the URL.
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
            continue; // Keep the first match when spans overlap.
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

/// Counts table columns from the `TableCell` count in the first `TableRow`.
fn count_table_columns<'a>(events: &[MidEvent<'a>], table_start: usize) -> usize {
    // Find the first `TableRow` after the table start and count its cells.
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

/// Second pass: map events, merge inline text and apply `disabledSyntax`.
fn map_events(
    events: Vec<MidEvent<'_>>,
    registry: &SugarRegistry,
    parser: &ParserConfig,
) -> Vec<EzdocEvent> {
    let disabled = Disabled::from(parser);
    let n = events.len();
    let mut out: Vec<EzdocEvent> = Vec::new();
    // Buffer for merging adjacent `Text` events inside an inline container.
    let mut pending_text: Option<String> = None;
    // Stack of emitted `Start` tags, popped on `End` to recover fields.
    let mut tag_stack: Vec<EzdocTag> = Vec::new();
    // Depth of disabled containers.
    let mut dis_code = 0usize;
    let mut dis_quote = 0usize;
    let mut dis_list = 0usize;
    // Records tight items lifted to paragraphs in a disabled list, one entry per item.
    let mut item_para: Vec<()> = Vec::new();
    // Image depth; alt content such as text is not emitted.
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

        // Inside an image, drop all events except its own `End` so alt text never reaches the body.
        if image_depth > 0 && !matches!(event, Event::End(TagEnd::Image)) {
            i += 1;
            continue;
        }

        match event {
            Event::Text(t) if dis_code == 0 => {
                if tag_stack
                    .iter()
                    .any(|tag| matches!(tag, EzdocTag::CodeBlock { .. }))
                {
                    // Code block text stays raw: not merged or linkified, and not softened later.
                    flush_text!();
                    out.push(EzdocEvent::Text(t.to_string()));
                } else {
                    pending_text.get_or_insert_with(String::new).push_str(t);
                }
            }
            // With `codeBlock` disabled, its inner text degrades to an ordinary paragraph.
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
            // Drop HTML events here, matching the `parser.html == false` behaviour.
            Event::Html(_) | Event::InlineHtml(_) => {
                flush_text!();
            }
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
                // With `unorderedList` disabled, drop the wrapper and lift children to paragraphs.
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
                    // A tight item lacks a paragraph, so add one to keep adjacent item text apart.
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
                // Drop whole HTML blocks, matching the `parser.html == false` behaviour.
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
                // Treat header and body rows alike as `TableRow`; the emitter handles cells.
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
                    // Close the paragraph added for a tight item; loose items close their own.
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
            other => {
                flush_text!();
                out.push(EzdocEvent::Unknown(format!("{other:?}")));
            }
        }
        i += 1;
    }

    // Flush any remaining text.
    if let Some(text) = pending_text.take() {
        emit_inline_text(&text, &mut out, registry, parser);
    }
    out
}

/// Pops the paired tag, falling back to `fallback` when the stack is empty.
fn pop_tag(stack: &mut Vec<EzdocTag>, fallback: EzdocTag) -> EzdocTag {
    stack.pop().unwrap_or(fallback)
}
