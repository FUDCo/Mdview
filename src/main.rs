use std::env;
use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use nu_ansi_term::{Color as AnsiColor, Style as AnsiStyle};
use ratatui::style::{Color, Modifier, Style};
use terminal_size::terminal_size_of;

const HELP: &str = "\
Usage: mdview [OPTIONS] [FILE|-]

Render Markdown in the terminal. Read stdin with - or when piped.

  -w, --width N    Wrap at N columns (default: terminal width, then 80)
      --color      Force ANSI styles, including when piping to less -R
      --no-color   Print without ANSI styles
      --theme NAME Use a built-in Codex theme, e.g. catppuccin-latte or dracula
  -h, --help       Show help
  -V, --version    Show version";

fn ansi_color(color: Color) -> Option<AnsiColor> {
    Some(match color {
        Color::Reset => return None,
        Color::Rgb(r, g, b) => AnsiColor::Rgb(r, g, b),
        Color::Indexed(i) => AnsiColor::Fixed(i),
        Color::Black => AnsiColor::Black,
        Color::Red => AnsiColor::Red,
        Color::Green => AnsiColor::Green,
        Color::Yellow => AnsiColor::Yellow,
        Color::Blue => AnsiColor::Blue,
        Color::Magenta => AnsiColor::Magenta,
        Color::Cyan => AnsiColor::Cyan,
        Color::Gray => AnsiColor::Fixed(7),
        Color::DarkGray => AnsiColor::Fixed(8),
        Color::LightRed => AnsiColor::LightRed,
        Color::LightGreen => AnsiColor::LightGreen,
        Color::LightYellow => AnsiColor::LightYellow,
        Color::LightBlue => AnsiColor::LightBlue,
        Color::LightMagenta => AnsiColor::LightMagenta,
        Color::LightCyan => AnsiColor::LightCyan,
        Color::White => AnsiColor::Fixed(15),
    })
}

fn ansi(style: Style) -> AnsiStyle {
    let flags = style.add_modifier;
    AnsiStyle {
        foreground: style.fg.and_then(ansi_color),
        background: style.bg.and_then(ansi_color),
        is_bold: flags.contains(Modifier::BOLD),
        is_dimmed: flags.contains(Modifier::DIM),
        is_italic: flags.contains(Modifier::ITALIC),
        is_underline: flags.contains(Modifier::UNDERLINED),
        is_reverse: flags.contains(Modifier::REVERSED),
        is_strikethrough: flags.contains(Modifier::CROSSED_OUT),
        ..AnsiStyle::default()
    }
}

fn print_markdown(input: &str, width: usize, color: bool) -> io::Result<()> {
    let text = codex_renderer::render(input.trim_start_matches('\u{feff}'), width);
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in text.lines {
        let base = text.style.patch(line.style);
        for span in line.spans {
            // Filter after rendering because Markdown entities can decode to controls.
            let mut content = span.content;
            if content.chars().any(char::is_control) {
                content.to_mut().retain(|c| c == '\t' || !c.is_control());
            }
            if color {
                write!(
                    out,
                    "{}",
                    ansi(base.patch(span.style)).paint(content.as_ref())
                )?;
            } else {
                out.write_all(content.as_bytes())?;
            }
        }
        writeln!(out)?;
    }
    out.flush()
}

fn run() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let mut file = None;
    let mut width = None;
    let mut color = io::stdout().is_terminal()
        && env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
        && env::var("TERM").as_deref() != Ok("dumb");
    let mut options = true;

    while let Some(arg) = args.next() {
        match arg.to_str().filter(|_| options) {
            Some("-h" | "--help") => return writeln!(io::stdout(), "{HELP}"),
            Some("-V" | "--version") => {
                return writeln!(
                    io::stdout(),
                    "mdview {} (Codex {})",
                    env!("CARGO_PKG_VERSION"),
                    codex_renderer::VERSION
                );
            }
            Some("--") => options = false,
            Some("--color") => color = true,
            Some("--no-color") => color = false,
            Some("-w" | "--width") => {
                let n = args
                    .next()
                    .and_then(|v| v.to_str()?.parse::<u16>().ok())
                    .filter(|n| *n > 0)
                    .ok_or_else(|| io::Error::other("width must be between 1 and 65535"))?;
                width = Some(n);
            }
            Some("--theme") => {
                let name = args
                    .next()
                    .and_then(|s| s.into_string().ok())
                    .ok_or_else(|| io::Error::other("--theme requires a name"))?;
                codex_renderer::set_theme(&name).map_err(io::Error::other)?;
            }
            Some(s) if s.starts_with('-') && s != "-" => {
                return Err(io::Error::other(format!(
                    "unknown option {s:?}. Try --help"
                )));
            }
            _ if file.is_none() => file = Some(PathBuf::from(arg)),
            _ => return Err(io::Error::other("expected one input file. Try --help")),
        }
    }

    let input = match file {
        Some(path) if path.as_os_str() != "-" => {
            fs::read_to_string(&path).map_err(|err| io::Error::other(format!("{path:?}: {err}")))?
        }
        None if io::stdin().is_terminal() => return writeln!(io::stdout(), "{HELP}"),
        _ => {
            let mut input = String::new();
            io::stdin().read_to_string(&mut input)?;
            input
        }
    };
    let width = width
        .or_else(|| terminal_size_of(io::stdout()).map(|(width, _)| width.0))
        .unwrap_or(80);
    print_markdown(&input, width.into(), color)
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("mdview: {e}");
            ExitCode::FAILURE
        }
    }
}
