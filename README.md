# mdview

Render a UTF-8 Markdown file directly in the terminal with the Codex CLI
renderer. The executable works offline without a Codex installation or account.

I created this (or, rather, told the bot to create this) because I was
constantly being distracted by the purely cosmetic differences between documents
output by Codex directly and renders of the same documents output by other
Markdown renderers available in Homebrew (in my case,
[glow](https://github.com/charmbracelet/glow) and
[rich-cli](https://github.com/textualize/rich-cli) -- nothing wrong with either
of those; it's just that the minor visual differences kept causing my brain to
momentarily glitch every time I tried to read documentation). I asked Codex to
produce a CLI tool that used its own renderer and it just did. This has made my
life ever so slightly better, so now I'm sharing it with you.

## Install with Homebrew

On macOS or Linux, use the [FUDCo tap](https://github.com/FUDCo/homebrew-tap).

```sh
brew install fudco/tap/mdview
mdview README.md
```

Homebrew builds mdview from source and installs Rust as a build dependency.
To update, run `brew update` followed by `brew upgrade fudco/tap/mdview`.

## Install from source

Install Rust with Cargo, a C compiler, and Make. On macOS, the Xcode Command
Line Tools provide the C compiler and Make. The build was tested with Rust
1.99.1 on Apple silicon.

```sh
git clone https://github.com/FUDCo/Mdview.git
cd Mdview
make test
make install
```

The default install puts the executable in `/usr/local/bin` and documentation
and licenses in `/usr/local/share/doc/mdview`. If the destination requires
administrator access, run `make build` followed by `sudo make install-only`.
For a different location, use `make install PREFIX="$HOME/.local"`.

## Usage

```sh
mdview README.md
mdview --width 60 README.md
mdview --theme catppuccin-latte README.md
mdview --color README.md | less -R
printf '**Hello** from stdin\n' | mdview
```

Output wraps to the terminal width or 80 columns when redirected. Use
`--width N` to override it. Pipes and files get plain text by default.
`NO_COLOR=1` and `--no-color` disable ANSI styles. Run `mdview --help`
for all options.

## Renderer

The bundled code comes from [Codex CLI 0.178.0](https://github.com/openai/codex/tree/rust-v0.178.0/codex-rs/tui/src).
It includes Codex's table layout, task lists, syntax highlighting, math,
and supported Mermaid diagrams. It keeps link destinations visible.

When the terminal supplies `COLORFGBG`, mdview uses those palette indices to
choose Codex's light or dark theme and adjust text contrast. Without a usable
background hint, it defaults to dark. Use `--theme catppuccin-latte` for a
light background or `--theme catppuccin-mocha` for a dark one.

Upgrading Codex leaves the bundled renderer unchanged.

## License

Original mdview code is available under the [MIT License](LICENSE).
The bundled Codex renderer and Mermaid code are covered by the
[Apache License 2.0](Vendor/LICENSE). See the [upstream notices](Vendor/NOTICE)
and [Ratatui MIT license](Vendor/LICENSE-ratatui) for attribution.
