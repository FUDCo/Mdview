// Adapted for mdview from OpenAI Codex 0.178.0. See Vendor/NOTICE.
use ratatui::buffer::CellWidth;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::text::Span;

/// Paragraph paints each visible grapheme separately, even when the whole string
/// has a narrower Unicode width (for example, Arabic lam followed by alef).
pub(crate) fn span_width(span: &Span<'_>) -> usize {
    span.styled_graphemes(Style::default())
        .map(|g| usize::from(g.symbol.cell_width()))
        .sum()
}

pub(crate) fn line_width(line: &Line<'_>) -> usize {
    line.iter().map(span_width).sum()
}
