// Adapted for mdview from OpenAI Codex 0.178.0. See Vendor/NOTICE.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct TuiRendering {
    /// Render Mermaid code blocks as diagrams.
    pub mermaid: bool,
    /// Render math expressions using Unicode notation.
    pub math: bool,
    /// Render pipe tables, including tables inside Markdown fences.
    pub tables: bool,
    /// Render Markdown bullets and task-list markers as Unicode symbols.
    pub lists: bool,
}

impl Default for TuiRendering {
    fn default() -> Self {
        Self {
            mermaid: true,
            math: true,
            tables: true,
            lists: true,
        }
    }
}

pub(crate) fn current() -> TuiRendering {
    TuiRendering::default()
}
pub(crate) fn document_links_enabled() -> bool {
    false
}
