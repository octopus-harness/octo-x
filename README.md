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

## Keyboard Shortcuts & Workflow

`octox` is designed for zero-mouse execution:

1. **Summon** — Press `Ctrl+'` anywhere to open the floating launcher.
2. **Search** — Start typing to fuzzy-filter scripts by name, description, or category.
3. **Navigate** — Use `↑` / `↓` to move through results.
4. **Autocomplete & Pass Arguments** — Press `Tab` to fill in the selected script name (or type a pinned item's number followed by `Space` to auto-expand it), then type your arguments (e.g., `hello Alice`).
5. **Run** — Press `Enter` to execute the script in the background; `octox` hides immediately and sends a native notification when it finishes.
6. **Dismiss** — Press `Esc` to close the launcher without running anything.

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+'` | Toggle the launcher from anywhere |
| `↑` / `↓` | Move selection up / down |
| `Tab` | Autocomplete the selected script name |
| `<number>` + `Space` | Auto-expand a pinned script by its number |
| `Enter` | Run the selected script with arguments |
| `Esc` | Hide the launcher |

> **Tip:** Use the menu-bar tray icon to **Reload Scripts** after editing `~/.octox/*.md`, or open your scripts and config folders directly.

---

## Installation on macOS

### Quick Install (One-Liner)

Download the pre-built Apple Silicon (`arm64`) release binary (`v1.0.0`) directly into `~/.local/bin/octox`:

```bash
mkdir -p ~/.local/bin && \
curl -fsSL https://github.com/octopus-harness/octo-x/releases/download/v1.0.0/octox -o ~/.local/bin/octox && \
chmod +x ~/.local/bin/octox
```

#### PATH Setup

Ensure `~/.local/bin` is in your `$PATH` (for example, in `~/.zshrc`):

```bash
export PATH="$HOME/.local/bin:$PATH"
```

#### macOS Gatekeeper Note

If macOS blocks execution of the unnotarized binary, clear the quarantine attribute:

```bash
xattr -d com.apple.quarantine ~/.local/bin/octox
```

### Building from Source

#### Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (2021 edition)

#### Build & Run

```bash
git clone https://github.com/octopus-harness/octo-x.git
cd octo-x
cargo build --release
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


---

## Configuration

`octox` reads its configuration from `~/.config/octox/config.toml` (created automatically with defaults on first launch):

```toml
hotkey = "Ctrl+'"
scripts_dir = "~/.octox"
default_shell = "zsh"
cache_path = "~/.config/octox/cache.json"
pinned = []

[theme]
background = "#1a1b26"
border = "#414868"
selection_bg = "#283457"
text = "#c0caf5"
text_muted = "#a9b1d6"
text_dim = "#565f89"
slot = "#7aa2f7"
args = "#7dcfff"
category = "#bb9af7"
```

| Key | Default | Description |
| :--- | :--- | :--- |
| `hotkey` | `"Ctrl+'"` | Global shortcut to toggle the launcher |
| `scripts_dir` | `"~/.octox"` | Directory scanned for `.md` script files |
| `default_shell` | `"zsh"` | Shell used to execute scripts |
| `cache_path` | `"~/.config/octox/cache.json"` | Path to the script metadata cache |
| `pinned` | `[]` | Ordered list of pinned script names (assigned slots `1`, `2`, ...) |

### Theming

`octox` is themed to **Tokyo Midnight** by default. You can customize every color in the launcher UI using hex values under `[theme]`:

| Key | Default (Tokyo Midnight) | Controls |
| :--- | :--- | :--- |
| `background` | `#1a1b26` | Launcher window background |
| `border` | `#414868` | Window border |
| `selection_bg` | `#283457` | Highlighted row background |
| `text` | `#c0caf5` | Primary text and script names |
| `text_muted` | `#a9b1d6` | Script descriptions |
| `text_dim` | `#565f89` | Secondary/hint text |
| `slot` | `#7aa2f7` | Pinned slot numbers (`1`, `2`, ...) |
| `args` | `#7dcfff` | Script argument placeholders |
| `category` | `#bb9af7` | Category badges |
