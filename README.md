# RustNote

Fast OneNote-style note-taking app written in **Rust** (`eframe`/`egui`) with a built-in **OneNote → RustNote transfer tool** and native **macOS Touch Bar** support.

## Features
- **OneNote-inspired 3-pane workspace**: Notebooks, color-coded Section tabs, searchable Pages (pinning & snippets), and freeform draggable blocks.
- **Rich block types**: Text, Headings (H1–H3), To-Do checklists, Bullet lists, Code blocks, Quotes, Tables, and Callouts.
- **Ink & Highlighter**: Freehand drawing directly over notes with undo/clear and color swatches.
- **Paper backgrounds**: Blank, Ruled, Grid, and Dots.
- **OneNote → RustNote Transfer Tool** (`⌘I` or `rustnote-transfer` CLI):
  - `.one` binary section recovery (MS-ONESTORE magic check + UTF-16LE/ASCII extraction)
  - `.html` / `.htm` / `.mht` / `.mhtml` (quoted-printable decoding)
  - `.docx` (`word/document.xml`)
  - `.md`, `.txt`, `.zip`, and nested folders
  - **Microsoft Graph API** live cloud import (Bearer token never saved to disk)
  - One-click **Quick Demo Import**
- **Native macOS Touch Bar** (`NSTouchBar`): `+ Page`, `+ Sec`, `Text`, `H1`, `Todo`, `Ink`, `Hilite`, Color popover, `Find`, `Import`, and `Save`, plus an in-app preview strip.

## Keyboard Shortcuts
- `⌘N` — New Page
- `⌘⇧N` — New Section
- `⌘F` — Search
- `⌘I` — Open OneNote Transfer Tool
- `⌘D` — Toggle Ink Mode
- `⌘S` — Save Now

## Build & Install (macOS)
```bash
cargo test
./package_app.sh
./installer/build_installer.sh
```
Produces:
- `build/RustNote.app`
- `build/installers/RustNote Installer.pkg`
- `build/installers/rustnote-setup` (supports `--install --silent --launch` and `--uninstall --silent`)

## CLI Transfer Tool
```bash
rustnote-transfer --from "/path/to/OneNote Export" --notebook "Imported Notes" --dry-run
```
