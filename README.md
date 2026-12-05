<h1 align="center">LiFetch</h1>

<p align="center">
  A customizable Windows-native system information fetch tool built in Rust.
</p>

<p align="center">
  <a href="https://github.com/liwidale/lifetch/releases/latest">
    <img src="https://shieldcn.dev/github/release/liwidale/lifetch.svg?color=a87855&labelTextColor=000000&valueColor=000000&logoColor=000000" alt="Latest release">
  </a>
  <img src="https://shieldcn.dev/github/ci/liwidale/lifetch.svg?color=0a0a0a&labelTextColor=8f8f8f&valueColor=ffffff&logoColor=a87855" alt="CI status">
  <img src="https://shieldcn.dev/badge/platform-Windows%2010%2F11-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff&logoColor=a87855" alt="Windows 10 and 11 platform">
  <img src="https://shieldcn.dev/badge/built%20with-Rust-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff&logoColor=a87855" alt="Built with Rust">
  <img src="https://shieldcn.dev/github/license/liwidale/lifetch.svg?color=0a0a0a&labelTextColor=8f8f8f&valueColor=ffffff&logoColor=a87855" alt="MIT license">
</p>

<p align="center">
  <img src=".github/assets/preview.png" width="800" alt="LiFetch running in Windows Terminal with a custom crimson Braille logo alongside system, hardware and media cards">
</p>
<p align="center"><sub>Custom crimson ASCII logo, header and labels configured in lifetch ui with live NVML GPU sensors, media playback and sharp bordered cards.</sub></p>

Most terminal fetch utilities treat Windows as an afterthought by shelling out to slow WMI scripts and shipping rigid two-column layouts. `lifetch` queries native Win32, Registry, DXGI, WLAN, DWM and WinRT APIs in parallel and lets you customize every section, template, border, icon pack, logo and color scheme from a TOML file or an interactive terminal studio.

## Contents

- [Installation](#installation)
- [What you get](#what-you-get)
- [Usage](#usage)
- [Configuration](#configuration)
- [Building from source](#building-from-source)
- [Contributing](#contributing)
- [License](#license)

## Installation

### One-line install (PowerShell)

Run this command in PowerShell on Windows 10 or Windows 11. It downloads the latest release, verifies the SHA-256 checksum, installs `lifetch.exe` into `%LOCALAPPDATA%\Programs\lifetch` and adds it to your user `PATH` with no administrator privileges required:

```powershell
irm https://raw.githubusercontent.com/liwidale/lifetch/main/install.ps1 | iex
```

To uninstall:

```powershell
irm https://raw.githubusercontent.com/liwidale/lifetch/main/uninstall.ps1 | iex
```

### Direct download

Download the latest `lifetch-v*-windows-x86_64.zip` archive from [GitHub Releases](https://github.com/liwidale/lifetch/releases/latest), extract it and double-click `install.cmd` — or run `lifetch.exe` directly as a portable binary.

## What you get

- **Native Windows telemetry.** Reads OS build, host, uptime, CPU cores, DXGI GPUs, RAM, swap, fixed disks, displays, parent shell, terminal, battery, local IP, installed packages, Windows theme, DWM accent color, wallpaper, keyboard layout, SMTC media playback, NVML GPU sensors, power plan, firmware, Wi-Fi, VPN, WSL distros, Docker, Git status and custom shell commands.
- **Parallel collection with TTL caching.** Active modules run concurrently with per-module timeouts and disk caching in `%LOCALAPPDATA%\lifetch\cache`, keeping default runs fast without blocking on slow probes.
- **Modular layouts and templates.** Arrange modules into titled cards, classic rows or minimal blocks with `rounded`, `sharp`, `double`, `thick`, `ascii` or `none` borders, inline progress bars, conditionals and TrueColor gradients.
- **Built-in art and terminal image rendering.** Pick from 10 built-in Windows logos, load `.txt` or `.ans` art files, or render PNG, JPEG and WebP images via Sixel with universal TrueColor half-block fallback.
- **Interactive TUI studio.** Run `lifetch ui` to switch themes, drag and drop images or ASCII art onto the window, pick files from Windows Explorer, toggle or reorder modules, enter custom hex colors for accent, header, logo, labels and borders, set a personal quote and preview changes live before saving `config.toml`.
- **Portable theme bundles and visual exports.** Share styling with `lifetch theme export` and `lifetch theme import`, emit structured JSON with `--json`, or export cards to standalone SVG and HTML.

## Usage

Run `lifetch` with your resolved configuration:

```powershell
lifetch
```

Common flags and subcommands:

```powershell
lifetch ui                                   # Open split-screen live configurator
lifetch init                                 # Create ~/.config/lifetch/config.toml
lifetch --theme catppuccin-mocha             # Preview a built-in or user theme
lifetch --logo builtin:terminal --logo-pos top
lifetch --logo image:avatar.png --icons nerd
lifetch --fresh                              # Bypass disk cache for this run
lifetch --no-clear                           # Keep existing terminal scrollback
lifetch --bench                              # Show per-module collection timings
lifetch --doctor                             # Check terminal, config and probe support
lifetch --json                               # Emit raw system snapshot as JSON
lifetch --export svg --out card.svg          # Export styled card to SVG or HTML
lifetch list modules                         # List all built-in modules, themes or logos
lifetch theme export my-setup.toml           # Export a shareable theme bundle
lifetch theme import my-setup.toml --apply   # Install and apply a theme bundle
```

## Configuration

`lifetch` resolves its configuration file in this order:

1. `--config <path>` CLI flag
2. `LIFETCH_CONFIG` environment variable
3. Portable `lifetch.toml` located next to `lifetch.exe`
4. `%USERPROFILE%\.config\lifetch\config.toml`

Run `lifetch init` to generate a starter `config.toml`. Set `accent = "windows"` under `[colors]` to inherit your live Windows DWM accent color automatically.

Template strings support field interpolation (`{name}`), conditional blocks (`{?freq_ghz} @ {freq_ghz} GHz{/}`), threshold-colored progress bars (`{bar}` or `{bar:12:smooth}`) and inline styling (`{c:accent}text{/c}`, `{b}bold{/b}`).

Define custom modules in `config.toml` under `[[custom_modules]]` using `source = "command"`, `source = "env"`, or `source = "file"`, with optional `json_path` and `regex` extractors.

## Building from source

Requirements: Windows 10 or Windows 11 and a current Rust toolchain (`rustc` and `cargo`).

```powershell
cargo test
cargo build --release
```

## Contributing

Issues and pull requests are welcome. Keep changes focused, format code with `cargo fmt`, ensure `cargo test` passes with zero warnings and avoid adding unsolicited network calls or non-Windows dependencies.

## License

[MIT](LICENSE) © 2026 Liwidale

<p align="center"><sub>ゝ made by <a href="https://github.com/liwidale">liwidale</a></sub></p>
