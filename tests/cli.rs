use std::io::Write;
use std::process::{Command, Stdio};

fn command() -> Command {
    Command::new(env!("CARGO_BIN_EXE_mdview"))
}

fn render(args: &[&str], input: &str) -> String {
    render_with(command(), args, input)
}

fn render_with(mut cmd: Command, args: &[&str], input: &str) -> String {
    let mut child = cmd
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn adapts_to_terminal_background_and_honors_theme_override() {
    let input = "# Heading\n\n`code`\n\n```rs\nfn main() {}\n```";
    let sample = |palette: &str, args: &[&str]| {
        let mut cmd = command();
        cmd.env("COLORTERM", "truecolor").env("COLORFGBG", palette);
        render_with(cmd, args, input)
    };
    let light = sample("0;15", &["--color"]);
    let dark = sample("15;0", &["--color"]);
    assert!(light.contains("38;2;210;15;57mHeading"));
    assert!(dark.contains("38;2;243;139;168mHeading"));
    assert_eq!(
        light,
        sample("0;default;15", &["--color", "--theme", "catppuccin-latte"])
    );
    assert_eq!(dark, sample("invalid", &["--color"]));
    assert_ne!(light, sample("0;15", &["--color", "--theme", "dracula"]));
    assert_eq!(
        sample("0;15", &["--no-color"]),
        sample("15;0", &["--no-color"])
    );
}

#[test]
fn renders_file_and_stdin_identically() {
    let input = include_str!("../README.md");
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/README.md");
    let from_file = render(&["--", path], "");
    assert!(from_file.starts_with("# mdview\n"));
    assert_eq!(from_file, render(&["-"], input));
    assert_eq!(from_file, render(&[], input));
}

#[test]
fn renders_markdown_without_escape_codes_in_pipes() {
    let text = render(&[], "\u{feff}**Hello**\r\n\r\n- [x] $x^2$\r\n- [ ] 你好");
    assert_eq!(text, "Hello\n\n☑ x²\n☐ 你好\n");
}

#[test]
fn applies_ansi_styles_and_highlighting() {
    let input = "# Heading\n\n```rs\nfn main() {}\n```";
    let colored = render(&["--color"], input);
    assert!(colored.contains("\x1b[1;4;"));
    assert!(colored.lines().last().unwrap().contains("\x1b["));
    assert_ne!(colored, render(&["--theme", "github", "--color"], input));
    assert!(!render(&["--no-color"], input).contains('\x1b'));
}

#[test]
fn wraps_prose_and_long_urls() {
    assert_eq!(
        render(&["--width", "8"], "one two three four"),
        "one two\nthree\nfour\n"
    );
    let url = "https://example.org/a/really/long/path";
    let wrapped = render(&["-w", "9"], url);
    assert!(wrapped.lines().all(|line| line.len() <= 9));
    assert_eq!(wrapped.replace('\n', ""), url);
}

#[test]
fn tables_adapt_to_width() {
    let table = "| Language | Version | Notes |\n| --- | ---: | --- |\n| Rust | 1.99 | Multilingual text 你好 |";
    let grid = render(&["-w", "60"], table);
    assert!(grid.contains("━━━"));
    assert!(grid.contains("你好"));
    let records = render(&["-w", "20"], table);
    assert!(records.contains("Language\n  Rust"));
    assert!(records.contains("1.99"));
}

#[test]
fn filters_literal_and_decoded_terminal_controls() {
    let text = render(&[], "hi\x1b[2J&#27;[2J\u{009b}31m\x07");
    assert!(text.starts_with("hi"));
    assert!(!text.trim_end().chars().any(char::is_control));
}

#[test]
fn reports_bad_inputs_without_writing_stdout() {
    for args in [
        &["-w", "0"][..],
        &["--theme", "missing-theme"],
        &["--unknown"],
        &["no-such-markdown-file.md"],
    ] {
        let result = command().args(args).output().unwrap();
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
        assert!(result.stderr.starts_with(b"mdview: "));
    }
}
