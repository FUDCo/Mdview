//! Noninteractive entry points for the Codex CLI Markdown renderer.
#![allow(dead_code)]

mod assistant_directives;
mod color;
mod line_truncation;
mod markdown;
mod markdown_copy;
mod markdown_render;
mod markdown_text_merge;
mod render {
    pub(crate) mod highlight;
    pub(crate) mod line_utils;
    pub(crate) mod model_themes;
}
mod style;
mod table_detect;
mod terminal_hyperlinks;
mod terminal_palette;
mod width;
mod wrapping;

mod terminal_capabilities {
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
    pub enum StdoutColorLevel {
        TrueColor,
        Ansi256,
        Ansi16,
        Unknown,
    }
    pub fn stdout_color_level() -> StdoutColorLevel {
        if std::env::var_os("COLORTERM").is_none()
            && std::env::var("TERM").is_ok_and(|v| v.ends_with("256color"))
        {
            StdoutColorLevel::Ansi256
        } else {
            StdoutColorLevel::TrueColor
        }
    }
}

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn render(input: &str, width: usize) -> ratatui::text::Text<'static> {
    let width = width.max(1);
    let input = markdown::normalize_markdown_for_rendering(input);
    let mut text = markdown_render::render_markdown_text_with_width(&input, Some(width));
    // Match Codex's viewport pass for overwide tokens such as long URLs.
    let mut rows = Vec::with_capacity(text.lines.len());
    for line in text.lines {
        if line.width() <= width {
            rows.push(line);
        } else {
            let wrapped = wrapping::word_wrap_line(&line, width);
            render::line_utils::push_owned_lines(&wrapped, &mut rows);
        }
    }
    text.lines = rows;
    text
}

pub fn set_theme(name: &str) -> Result<(), String> {
    let theme = render::highlight::resolve_theme_by_name(name, None)
        .ok_or_else(|| format!("unknown theme '{name}'"))?;
    render::highlight::set_syntax_theme(theme);
    Ok(())
}
