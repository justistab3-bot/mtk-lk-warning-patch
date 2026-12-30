# MTK LK Warning Patch

English | [中文](README.zh-CN.md)

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Built with Rust + Tauri v2](https://img.shields.io/badge/Rust%20%2B%20Tauri%20v2-v2.2-52735B.svg)]()

Remove the **Orange State / Red State / dm-verity 5-second auto power-off** boot warnings and delays from MediaTek (MTK) `lk.img` / `lk2.img` / `lk_a.img` / `lk_b.img` bootloader images.

Built with **Rust + Tauri v2** (zero Python/Node build requirements): a calm, focused single-column sage-green desktop UI with prominent pop-out character prompts, silent automatic verification, atomic backups, and a full-featured CLI with built-in ARM Thumb disassembly.

| Light Mode · Auto-Detect & A/B Reminder | Dark Mode · Patched & Verified | English · Drop Zone |
| :---: | :---: | :---: |
| ![Light mode screenshot](docs/screenshot.png) | ![Dark mode screenshot](docs/screenshot-dark.png) | ![English UI screenshot](docs/screenshot-en.png) |

> Based on the Hovatek guide: <https://www.hovatek.com/forum/thread-31664.html>

---

## Highlights & Safety Guarantees

- **Clean Single-Column Desktop UI (Tauri v2)**: no overwhelming hex dumps or noisy log panels — drop your folder, pick the patch mode, and click **Remove 5s Boot Warning**. Features Light/Dark sage themes, instant English/Chinese toggle, visual partition bars, and lively pop-out character prompts.
- **Android 10+ dm-verity 5s Auto Power-Off Removal**: automatically locates the dm-verity / Red State forced power-off prompt via string anchors, PC-relative xref analysis, and `BL` call-graph backtracking. Supports both **ARM32 Thumb** (`bx lr` / `70 47`) and **ARM64** (`ret` / `C0 03 5F D6`), handles both MTK-headered images and bare LK payloads, and gracefully dims/skips on older Android versions.
- **Safe NUL-Bounded Warning Clearing (Patch B)**: zeros strictly within each NUL-terminated ASCII C-string and protects every `androidboot.*` kernel parameter anywhere in the image.
- **Exact Already-Patched Detection**: matches only the exact 12-byte patched dispatcher signatures (`08B5002008BD1B681B68012B` / `08B5002008BD1B681B68022B`) and dm-verity prologue status, avoiding false positives on unsupported images.
- **Automatic Backups & Atomic Writes**: always preserves `*_original_backup.*` before modifying images, writes atomically via temp-file flush + rename, and offers one-click rollback.
- **Fail-Safe Inspection & Built-in Disassembler**: parses full 32-byte MTK partition names + extended headers, verifies the entire `0x200` header & kernel guards automatically after patching, blocks empty slots and ambiguous multi-matches, and includes a zero-dependency Rust ARM Thumb-16/32 disassembler for CLI inspection.

---

## What It Patches

**Patch A (Core)** locates the warning dispatcher (`7B441B681B68012B` on Android < 10, `7B441B681B68022B` on Android 10+, 2-byte aligned, preceded by `08B5????`) and rewrites its prologue to `return 0`:

```
08 B5 0A 4B 7B 44 1B 68 1B 68 01 2B     before
08 B5 00 20 08 BD 1B 68 1B 68 01 2B     after   (push {r3, lr}; movs r0, #0; pop {r3, pc})
```

**Patch B (String Clearing)** safely zeros warning strings up to their NUL terminator while leaving all `androidboot.*` kernel arguments (`verifiedbootstate`, `veritymode`, `atm`, etc.) untouched.

**dm-verity 5s Power-Off Patch (Android 10+ only)** detects the dm-verity corruption / Red State 5-second forced power-off prompt function and rewrites its entry to return immediately (`70 47` / `bx lr` on ARM32 Thumb, or `C0 03 5F D6` / `ret` on ARM64) so the device boots without waiting for a power-key press.

---

## Usage

### Desktop App

1. Download `LKTool.exe` from [Releases](../../releases) (runs directly on Windows 10/11).
2. Pick a firmware folder (e.g. GeekFlashTool readback directory) or drag & drop images directly onto the window.
3. Compatible slots are automatically checked while empty/incompatible slots are safely skipped. On Android 10+ images with dm-verity power-off logic, **Remove dm-verity 5s Power-Off** lights up with its detected architecture (`ARM32` / `ARM64`); older builds dim and skip it automatically.
4. Click **Remove 5s Boot Warning** — patching, backup, and verification run automatically; click **Restore Backups** whenever you need to roll back.

> ### Flashing Reminder
> `lk` and `lk2` (or `lk_a` and `lk_b`) are A/B slots — **flash both**. In SP Flash Tool use **Download Only** (never *Format All + Download*).

### Command Line

`LKTool` (and the standalone `lktool-cli` binary) supports single files, multiple files, and directories:

```bash
LKTool --scan <lk.img|folder>              # Inspect without modifying (includes dm-verity arch & offset)
LKTool <lk.img> [lk2.img ...]              # Full patch (A + B + Android 10+ dm-verity) with auto-backup & verify
LKTool --delay-only <lk.img>               # Patch A only
LKTool --dm-verity-only <lk.img>           # Android 10+ dm-verity 5s power-off patch only
LKTool --no-dm-verity <lk.img>             # Skip dm-verity 5s power-off patch
LKTool --inplace <lk.img>                  # Overwrite original (still forces backup)
LKTool --verify <lk.img|folder>            # Verify output against backup
LKTool --restore <lk.img|folder>           # Restore from backup
LKTool --en --help                         # English help
```

---

## Building from Source

Only the [Rust toolchain](https://rustup.rs/) is required — the UI uses zero-bundler vanilla HTML/CSS/ES6 (**no Node.js / npm needed**):

```bash
# Run all unit & regression tests
cargo test --workspace

# Build Windows release binary (outputs dist\LKTool.exe)
build_windows.bat

# Or build directly with Cargo
cargo build --release --bin LKTool
cargo build --release --bin lktool-cli
```

On Linux, install WebKitGTK dev libraries first: `sudo apt-get install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev`.

### Workspace Layout

```text
Cargo.toml                  Cargo workspace manifest
crates/
  lk-core/                  Core scanner, patcher, verifier, MD5 & ARM Thumb disassembler
  lk-cli/                   Shared CLI engine & standalone CLI binary
src-tauri/                  Tauri v2 desktop backend & unified GUI/CLI entry point
ui/                         Modern Fluent frontend (zero build step, Light/Dark, EN/ZH)
build_windows.bat           One-click Windows build script
```

---

## Credits & License

- Original method: [Hovatek — Remove orange / red state warning on MTK](https://www.hovatek.com/forum/thread-31664.html)
- License: MIT — see [LICENSE](LICENSE).

Flashing a modified bootloader is done at your own risk. Keep your backups safe and make sure you know how to recover your device before flashing.
