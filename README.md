# MTK LK Warning Patch

English | [中文](README.zh-CN.md)

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Built with Rust + Tauri v2](https://img.shields.io/badge/Rust%20%2B%20Tauri%20v2-v2.0-orange.svg)]()

Remove the **Orange State / Red State / dm-verity** boot warnings and the 5-second boot delay from MediaTek (MTK) `lk.img` / `lk2.img` / `lk_a.img` / `lk_b.img` bootloader images.

**Refactored in v2.0** with **Rust + Tauri v2**: memory-safe core engine, zero Python/Node build requirements, built-in ARM Thumb disassembler, atomic backups, and a clean modern bilingual Light/Dark desktop UI.

| English UI · Patch & Auto-Verify | Dark Mode · Disassembly Verification |
| :---: | :---: |
| ![English UI screenshot](docs/screenshot-en.png) | ![Dark mode screenshot](docs/screenshot-dark.png) |

<details>
<summary>Chinese Light UI Preview / 中文浅色界面预览</summary>

![Chinese Light UI screenshot](docs/screenshot.png)

</details>

> Based on the Hovatek guide: <https://www.hovatek.com/forum/thread-31664.html>

---

## What's New & Fixed in v2.0

- **Modern Desktop UI (Tauri v2)**: drag-and-drop folders or images, live per-file compatibility badges (Ready / Already Patched / Blocked), Light & Dark themes, instant English / Chinese switching, and syntax-colored verification & disassembly output.
- **Fixed Patch B over-zeroing bug**: v1 zeroed everything between adjacent warning matches (risking corruption of unrelated `.rodata` or kernel params if non-adjacent) and skipped warnings if `androidboot.verifiedbootstate` appeared before them. v2 strictly zeros within each NUL-terminated ASCII C-string and protects every `androidboot.*` parameter anywhere in the image.
- **Fixed false "already patched" detection**: v1 searched for the generic 6-byte `08B5002008BD` sequence (which matches any Thumb stub returning 0 in unsupported images). v2 matches only the exact 12-byte patched dispatcher signatures (`08B5002008BD1B681B68012B` / `08B5002008BD1B681B68022B`).
- **Enforced backup & atomic writes**: enabling "Overwrite Original" locks auto-backup ON in both the UI and Rust backend. All writes use temp-file flush + atomic rename so a crash never corrupts an image. Already-patched images are skipped cleanly without overwriting backups.
- **Stronger header & multi-match safety**: parses full 32-byte MTK partition names plus `ext_magic`/`hdr_size`/`dsize_extend`, verifies the full header (`0..hdr_size`), blocks ambiguous multi-match images (fail-safe), and excludes `*_original_backup.*` / `*_patched.*` during folder detection.
- **Zero external disassembler dependency**: built-in pure Rust ARM Thumb-16/32 disassembler verifies `push {r3, lr}; movs r0, #0; pop {r3, pc}` without bundling Capstone.

---

## What It Patches

**Patch A (Core)** locates the warning dispatcher (`7B441B681B68012B` on Android < 10, `7B441B681B68022B` on Android 10+, 2-byte aligned, preceded by `08B5????`) and rewrites its prologue to `return 0`:

```
08 B5 0A 4B 7B 44 1B 68 1B 68 01 2B     before
08 B5 00 20 08 BD 1B 68 1B 68 01 2B     after   (push {r3, lr}; movs r0, #0; pop {r3, pc})
```

**Patch B (String Clearing)** safely zeros warning strings up to their NUL terminator while leaving all `androidboot.*` kernel arguments (`verifiedbootstate`, `veritymode`, `atm`, etc.) untouched.

---

## Usage

### Desktop App

1. Download `LKTool.exe` from [Releases](../../releases) (runs directly on Windows 10/11).
2. Pick a firmware directory (e.g. GeekFlashTool readback folder) or drag & drop images directly onto the window.
3. Compatible slots are automatically checked while incompatible/placeholder slots are blocked.
4. Click **Patch & Verify**, and use **Verify** or **Restore Backup** whenever needed.

> ### Flashing Reminder
> `lk` and `lk2` (or `lk_a` and `lk_b`) are A/B slots — **flash both**. In SP Flash Tool use **Download Only** (never *Format All + Download*).

### Command Line

`LKTool` (and the standalone `lktool-cli` binary) supports single files, multiple files, and directories:

```bash
LKTool --scan <lk.img|folder>              # Inspect without modifying
LKTool <lk.img> [lk2.img ...]              # Patch with auto-backup & verify
LKTool --delay-only <lk.img>               # Patch A only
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
