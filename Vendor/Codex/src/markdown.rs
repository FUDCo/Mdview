// Adapted for mdview from OpenAI Codex 0.178.0. See Vendor/NOTICE.
use pulldown_cmark::CodeBlockKind;
use pulldown_cmark::Event;
use pulldown_cmark::Tag;
use pulldown_cmark::TagEnd;
use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;

use crate::table_detect;
use crate::table_detect::Fence;
use crate::table_detect::FenceKind;
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CopyTarget {
    Code {
        language: Option<String>,
        content: Arc<str>,
    },
    Quote(Arc<str>),
}

pub(crate) fn extract_copy_targets(markdown_source: &str) -> Vec<CopyTarget> {
    let mut targets = Vec::new();
    let mut quote: Option<(Range<usize>, usize, bool)> = None;
    let mut quote_depth = 0usize;
    let mut in_code_block = false;
    let mut code = None;

    for (event, range) in pulldown_cmark::Parser::new(markdown_source).into_offset_iter() {
        match event {
            Event::Start(Tag::BlockQuote) => {
                if quote_depth == 0 {
                    quote = Some((range, targets.len(), false));
                }
                quote_depth += 1;
            }
            Event::End(TagEnd::BlockQuote) => {
                quote_depth = quote_depth.saturating_sub(1);
                if quote_depth == 0 {
                    quote = None;
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                in_code_block = true;
                if let CodeBlockKind::Fenced(info) = kind {
                    let language = info
                        .split([',', ' ', '\t'])
                        .next()
                        .filter(|language| !language.is_empty())
                        .map(str::to_owned);
                    code = Some((language, String::new()));
                }
            }
            Event::Text(text) | Event::Code(text) => {
                if in_code_block {
                    if let Some((_, content)) = &mut code {
                        if text.starts_with('\n')
                            && range.start > 0
                            && markdown_source.as_bytes()[range.start - 1] == b'\r'
                        {
                            content.push('\r');
                        }
                        content.push_str(&text);
                    }
                } else if let Some((span, position, emitted)) = &mut quote
                    && !*emitted
                    && !text.trim().is_empty()
                {
                    let content = markdown_source[span.clone()]
                        .split_inclusive('\n')
                        .map(|line| {
                            line.trim_start_matches(' ')
                                .strip_prefix('>')
                                .map_or(line, |line| line.strip_prefix(' ').unwrap_or(line))
                        })
                        .collect::<String>();
                    targets.insert(*position, CopyTarget::Quote(content.into()));
                    *emitted = true;
                }
            }
            Event::End(TagEnd::CodeBlock) => {
                in_code_block = false;
                if let Some((language, content)) = code.take() {
                    targets.push(CopyTarget::Code {
                        language,
                        content: content.into(),
                    });
                }
            }
            _ => {}
        }
    }

    targets
}

/// Apply table-fence normalization only when terminal table layouts are enabled.
pub(crate) fn normalize_markdown_for_rendering(markdown_source: &str) -> Cow<'_, str> {
    if crate::markdown_render::preferences::current().tables {
        unwrap_markdown_fences(markdown_source)
    } else {
        Cow::Borrowed(markdown_source)
    }
}

/// Strip `` ```md ``/`` ```markdown `` fences that contain tables, emitting their content as bare
/// markdown so `pulldown-cmark` parses the tables natively.
///
/// Fences whose info string is not `md` or `markdown` are passed through unchanged.  Markdown
/// fences that do *not* contain a table (detected by checking for a header row + delimiter row)
/// are also passed through so that non-table markdown inside a fence still renders as a code
/// block.
///
/// The fence unwrapping is intentionally conservative: it buffers the entire fence body before
/// deciding, and an unclosed fence at end-of-input is re-emitted with its opening line so partial
/// streams degrade to code display.
pub(crate) fn unwrap_markdown_fences(markdown_source: &str) -> Cow<'_, str> {
    unwrap_markdown_fences_with_sources(markdown_source, &mut Vec::new())
}

fn unwrap_markdown_fences_with_sources<'a>(
    markdown_source: &'a str,
    sources: &mut Vec<crate::markdown_copy::SourceBlock>,
) -> Cow<'a, str> {
    // Zero-copy fast path: most messages contain no fences at all.
    if !markdown_source.contains("```") && !markdown_source.contains("~~~") {
        return Cow::Borrowed(markdown_source);
    }

    fn markdown_fence_contains_table(content: &str, is_blockquoted_fence: bool) -> bool {
        let mut previous_line: Option<&str> = None;
        for line in content.lines() {
            let text = if is_blockquoted_fence {
                table_detect::strip_blockquote_prefix(line)
            } else {
                line
            };
            let trimmed = text.trim();
            if trimmed.is_empty() {
                previous_line = None;
                continue;
            }

            if let Some(previous) = previous_line
                && table_detect::is_table_header_line(previous)
                && !table_detect::is_table_delimiter_line(previous)
                && table_detect::is_table_delimiter_line(trimmed)
            {
                return true;
            }

            previous_line = Some(trimmed);
        }
        false
    }

    fn content_from_ranges(source: &str, ranges: &[Range<usize>]) -> String {
        let total_len: usize = ranges.iter().map(ExactSizeIterator::len).sum();
        let mut content = String::with_capacity(total_len);
        for range in ranges {
            content.push_str(&source[range.start..range.end]);
        }
        content
    }

    struct MarkdownCandidateData {
        fence: Fence,
        opening_range: Range<usize>,
        content_ranges: Vec<Range<usize>>,
    }

    // Box the large variant to keep ActiveFence small (~pointer-sized).
    enum ActiveFence {
        Passthrough(Fence),
        MarkdownCandidate(Box<MarkdownCandidateData>),
    }

    let mut out = String::with_capacity(markdown_source.len());
    let mut active_fence: Option<ActiveFence> = None;
    let mut source_offset = 0usize;

    let push_source_range = |out: &mut String, range: Range<usize>| {
        if !range.is_empty() {
            out.push_str(&markdown_source[range]);
        }
    };

    for line in markdown_source.split_inclusive('\n') {
        let line_start = source_offset;
        source_offset += line.len();
        let line_range = line_start..source_offset;

        if let Some(active) = active_fence.take() {
            match active {
                ActiveFence::Passthrough(fence) => {
                    push_source_range(&mut out, line_range);
                    if !fence.closes(line) {
                        active_fence = Some(ActiveFence::Passthrough(fence));
                    }
                }
                ActiveFence::MarkdownCandidate(mut data) => {
                    if data.fence.closes(line) {
                        if markdown_fence_contains_table(
                            &content_from_ranges(markdown_source, &data.content_ranges),
                            data.fence.is_blockquoted,
                        ) {
                            let start = out.len();
                            for range in data.content_ranges {
                                push_source_range(&mut out, range);
                            }
                            let fenced = &markdown_source[data.opening_range.start..line_range.end];
                            if let Some(CopyTarget::Code { content, .. }) =
                                extract_copy_targets(fenced)
                                    .into_iter()
                                    .find(|target| matches!(target, CopyTarget::Code { .. }))
                            {
                                sources.push(crate::markdown_copy::SourceBlock {
                                    range: start..out.len(),
                                    content,
                                });
                            }
                        } else {
                            push_source_range(&mut out, data.opening_range);
                            for range in data.content_ranges {
                                push_source_range(&mut out, range);
                            }
                            push_source_range(&mut out, line_range);
                        }
                    } else {
                        data.content_ranges.push(line_range);
                        active_fence = Some(ActiveFence::MarkdownCandidate(data));
                    }
                }
            }
            continue;
        }

        if let Some(fence) = Fence::open(line) {
            if fence.kind == FenceKind::Markdown {
                active_fence = Some(ActiveFence::MarkdownCandidate(Box::new(
                    MarkdownCandidateData {
                        fence,
                        opening_range: line_range,
                        content_ranges: Vec::new(),
                    },
                )));
            } else {
                push_source_range(&mut out, line_range);
                active_fence = Some(ActiveFence::Passthrough(fence));
            }
            continue;
        }

        push_source_range(&mut out, line_range);
    }

    if let Some(active) = active_fence {
        match active {
            ActiveFence::Passthrough(_) => {}
            ActiveFence::MarkdownCandidate(data) => {
                push_source_range(&mut out, data.opening_range);
                for range in data.content_ranges {
                    push_source_range(&mut out, range);
                }
            }
        }
    }

    Cow::Owned(out)
}
