# octox

![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)
![GUI](https://img.shields.io/badge/UI-egui%20%2F%20eframe-blue)
![Tray](https://img.shields.io/badge/Tray-tray--icon-lightgrey)

**A zero-bloat, native Rust menu-bar script launcher powered by Markdown.**

Stop digging through `.zshrc` aliases or waiting on heavy Electron launchers. `octox` lives in your system tray and summons a fast, borderless `egui` launcher on a global hotkey—letting you search, parameterize, and run local shell scripts without leaving your keyboard.

![octox](docs/screenshot.png)

---

## Why `octox`?

- **Native & Instant** — Built in Rust with `egui`, `octox` starts in milliseconds and uses minimal memory—no Electron runtime, no background bloat.
- **Markdown-as-UI** — Turn plain `.md` files into searchable, parameterized commands. No proprietary plugin SDKs or JSON schemas to learn.
- **Keep Your Flow** — Summon from anywhere with `Ctrl+'`, fill in arguments, and get native desktop notifications when long-running scripts finish.

| | `octox` | Shell Aliases | Heavy Launchers (Raycast / Alfred) |
| :--- | :--- | :--- | :--- |
| **Runtime** | Native Rust (`egui`) | Terminal only | Electron / proprietary |
| **Script Format** | Plain `.md` files | `.zshrc` / `.bashrc` | Custom plugins / extensions |
| **Discoverability** | Instant fuzzy search + categories | `grep` or memory | Built-in search |
| **Parameterization** | Prompted UI inputs | Manual CLI flags | Varies by extension |

---

## Features

- **Global Hotkey Launcher** — Press `Ctrl+'` anywhere to toggle the floating `egui` launcher.
- **Markdown-Defined Scripts** — Write scripts as plain `.md` files with a simple metadata header (`usage`, `args`, `description`, `category`) and a fenced code block.
- **Menu-Bar Integration** — Quick tray actions to open the launcher, reload scripts, or jump straight to your scripts and config folders.
- **Pinned Scripts & Caching** — Pin frequently used scripts and persist state in `~/.config/octox/cache.json`.
- **Desktop Notifications** — Get native notifications when scripts finish running.

---

## Quick Start

### Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (2021 edition)

### Build & Run

```bash
git clone https://github.com/<your-username>/octo-x.git
cd octo-x
cargo run --release
```

Or install the `octox` binary locally:

```bash
cargo install --path .
octox
```

On first launch, `octox` creates `~/.config/octox/config.toml` and seeds `~/.octox` with a sample script if empty.

---

## Script Format

Drop `.md` files into `~/.octox` using the `octo-run` header format followed by a fenced code block:

```markdown
usage: $$hello <name>
args: name
description: Greet someone from octox
category: Utilities

```zsh
echo "Hello, $1!"
```
```

---

## Configuration

`octox` reads its configuration from `~/.config/octox/config.toml`:

```toml
hotkey = "Ctrl+'"
scripts_dir = "~/.octox"
default_shell = "zsh"
cache_path = "~/.config/octox/cache.json"
pinned = []
```
