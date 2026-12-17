// Adapted for mdview from OpenAI Codex 0.178.0. See Vendor/NOTICE.
//! Semantic copy annotations in rendered-byte coordinates, independent of terminal styling.
//!
//! Wrapping and selection snapshots share each logical line's annotations. Only copying
//! serializes Markdown; literal-only selections keep their original text and clipboard format.
//! Rich selections preserve selected words and semantic formatting with balanced markup,
//! rather than reproducing the complete response's source spelling (available through `/copy`).

use std::ops::Range;
use std::sync::Arc;

use pulldown_cmark::Event;
use pulldown_cmark::Tag;

pub(crate) mod block;
pub(crate) mod table;

/// A transformed fenced block and its coordinates in the renderer input.
#[derive(Clone)]
pub(crate) struct SourceBlock {
    pub(crate) range: Range<usize>,
    pub(crate) content: Arc<str>,
}

pub(crate) fn quote_content(source: &str) -> String {
    source
        .split_inclusive('\n')
        .map(|line| {
            line.trim_start_matches(' ')
                .strip_prefix('>')
                .map_or(line, |line| line.strip_prefix(' ').unwrap_or(line))
        })
        .collect()
}

// Bound retained inline stacks and container prefixes independently of parser nesting.
pub(crate) const MAX_COPY_DEPTH: usize = 64;

// A fixed, deduplicated style order gives each nested wrapper a distinct delimiter family.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Inline {
    // Keep one link around its formatted label instead of repeating its destination per style.
    Link(Arc<str>),
    Delimiter(&'static str),
    Code,
    /// Copy a generated file target literally without changing mixed-selection Markdown.
    Literal,
    /// Balance parser events for links whose visible text has no copied wrapper.
    Ignored,
}

impl Inline {
    pub(crate) fn from_event(
        event: &Event<'_>,
        is_hidden_destination: &dyn Fn(&str) -> bool,
    ) -> Option<Self> {
        match event {
            Event::Start(Tag::Emphasis) => Some(Self::Delimiter("_")),
            Event::Start(Tag::Strong) => Some(Self::Delimiter("**")),
            Event::Start(Tag::Strikethrough) => Some(Self::Delimiter("~~")),
            Event::Start(Tag::Link { dest_url, .. }) => Some(
                if (crate::terminal_hyperlinks::web_destination(dest_url).is_some()
                    && !dest_url.starts_with("https://codex.invalid/inline-visualization/"))
                    || (is_hidden_destination(dest_url)
                        && crate::markdown_render::sidebar_file_link(dest_url)
                            .and_then(|link| link.location)
                            .is_some_and(|location| location.end.is_some()))
                {
                    Self::Link(dest_url.as_ref().into())
                } else {
                    Self::Ignored
                },
            ),
            Event::Code(_) => Some(Self::Code),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CopyLine {
    pub(crate) images: Vec<MarkdownImage>,
    pub(crate) block: Option<Arc<block::Block>>,
    pub(crate) prefix: String,
    pub(crate) continuation: String,
    /// Restore the containing item when a multiline selection starts in its later paragraph.
    pub(crate) item_prefix: String,
    pub(crate) code: bool,
    pub(crate) fenced_code: bool,
    /// Language of the displayed code, absent when the renderer replaces its body.
    pub(crate) code_language: Option<Arc<str>>,
    /// Source shared by rows when rendering replaces code with a diagram or table.
    pub(crate) code_source: Option<Arc<str>>,
    /// Outer quote source, retained even when it contains only code.
    pub(crate) quote_source: Option<Arc<str>>,
    pub(crate) table: Option<table::TableLine>,
    table_cell: bool,
    pub(crate) rule: bool,
    pub(crate) heading: usize,
    pub(crate) hard_break: bool,
    /// A visual separator inserted between sibling list items, never source content.
    pub(crate) omit: bool,
    runs: Vec<(Range<usize>, Vec<Inline>)>,
    pub(crate) literal_ranges: Vec<Range<usize>>,
}

/// A local image and its rendered label in this line's byte coordinates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct MarkdownImage {
    pub(crate) path: Arc<std::path::Path>,
    pub(crate) label: Range<usize>,
}

impl CopyLine {
    pub(crate) fn byte_len(&self) -> usize {
        self.runs
            .last()
            .map_or(/*default*/ 0, |(range, _)| range.end)
    }

    pub(crate) fn has_list_marker(&self) -> bool {
        self.prefix != self.continuation
    }

    pub(crate) fn push(&mut self, length: usize, inline: &[Inline]) {
        if length == 0 {
            return;
        }
        let inline = &inline[..inline.len().min(MAX_COPY_DEPTH)];
        let literal = inline
            .iter()
            .any(|mark| matches!(mark, Inline::Code | Inline::Literal));
        let mut inline = inline
            .iter()
            .filter(|mark| !matches!(mark, Inline::Ignored | Inline::Literal))
            .cloned()
            .collect::<Vec<_>>();
        inline.sort();
        inline.dedup();
        let start = self.byte_len();
        // Keep literal spans separate so they never split context-sensitive prose escaping.
        if literal {
            if let Some(range) = self.literal_ranges.last_mut()
                && range.end == start
            {
                range.end += length;
            } else {
                self.literal_ranges.push(start..start + length);
            }
        }
        if let Some((range, previous)) = self.runs.last_mut()
            && previous == &inline
        {
            range.end += length;
        } else {
            self.runs.push((start..start + length, inline));
        }
    }
}
