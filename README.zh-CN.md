# MTK LK 去警告工具

[English](README.md) | 中文

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Built with Rust + Tauri v2](https://img.shields.io/badge/Rust%20%2B%20Tauri%20v2-v2.0-orange.svg)]()

一键去除 MTK（联发科）`lk.img` / `lk2.img` / `lk_a.img` / `lk_b.img` 镜像的 **Orange State / Red State / dm-verity** 开机警告和 5 秒启动延时。

**v2.0 全面重构**：采用 **Rust + Tauri v2** 架构，零 Python/Node 构建依赖，内置 ARM Thumb 反汇编校验、全量安全防呆、现代浅色/深色双语桌面界面与独立命令行工具。

| 浅色模式 · 实时识别与详细扫描 | 深色模式 · 一键打补丁与反汇编校验 |
| :---: | :---: |
| ![浅色模式界面截图](docs/screenshot.png) | ![深色模式界面截图](docs/screenshot-dark.png) |

<details>
<summary>英文界面预览 / English UI Preview</summary>

![英文界面截图](docs/screenshot-en.png)

</details>

> 方法来源：[Hovatek 教程 thread-31664](https://www.hovatek.com/forum/thread-31664.html)

---

## v2.0 核心改进与安全修复

- **现代桌面界面（Tauri v2）**：支持目录/镜像拖拽、实时适配状态徽章（绿色适配 / 蓝色已打补丁 / 红色拦截）、浅色/深色主题、中英双语切换、内置高对比度校验与反汇编视图。
- **修复补丁 B 越界清零漏洞**：旧版按相邻警告偏移连续清零，若两段警告之间存在其他只读数据或内核参数会被误清；新版严格按 C 字符串 `\0` 边界清零，并对所有位置的 `androidboot.*` 实施保护。
- **修复“已打补丁”误判**：旧版仅搜索通用 6 字节序列 `08B5002008BD`（任意返回 0 的 Thumb 函数均可能命中），容易将不兼容镜像误判为“已打过补丁”；新版改为精确匹配 12 字节补丁后签名（`08B5002008BD1B681B68012B` / `08B5002008BD1B681B68022B`）。
- **强制备份与原子写入**：勾选“覆盖原文件”时界面与后端双层强制锁定自动备份，写文件采用临时文件刷盘后原子替换，杜绝中途断电导致镜像损坏；不重复为已打补丁镜像生成假备份。
- **更严谨的镜像解析与校验**：完整解析 32 字节 MTK 分区名及 `ext_magic`/`hdr_size`/`dsize_extend`；校验覆盖完整头部（默认 `0x200` 字节）；多重特征码命中时自动安全拦截（fail-safe）；文件探测自动排除 `*_original_backup.*` 与 `*_patched.*`。
- **零外部反汇编依赖**：内置纯 Rust ARM Thumb-16/32 反汇编器，无需安装 Capstone 即可在扫描与校验中直接展示 `push {r3, lr}; movs r0, #0; pop {r3, pc}`。

---

## 打了什么补丁

**补丁 A（核心）**：按特征码定位警告分发函数（Android 10 以下 `7B441B681B68012B`，10 及以上 `7B441B681B68022B`，要求 2 字节 Thumb 对齐且前 4 字节为 `08B5????`），改写函数入口为直接 `return 0`：

```
08 B5 0A 4B 7B 44 1B 68 1B 68 01 2B     改前
08 B5 00 20 08 BD 1B 68 1B 68 01 2B     改后（push {r3, lr}; movs r0, #0; pop {r3, pc}）
```

**补丁 B（文本保险）**：严格按 `\0` 边界清零警告文本字符串，绝对不改动 `androidboot.verifiedbootstate`、`androidboot.veritymode`、`androidboot.atm` 等任何 `androidboot.*` 内核启动参数。

---

## 使用方式

### 图形界面

1. 从 [Releases](../../releases) 下载 `LKTool.exe`（Windows 10/11 直接运行，无需安装 Python）。
2. 选择固件目录（如 GeekFlashTool readback 目录），或直接将目录 / `lk.img` 拖入窗口。
3. 列表会实时显示每个镜像的适配状态并自动仅勾选可打补丁的槽位（空占位槽或不匹配镜像自动拦截）。
4. 点击 **「一键打补丁并校验」**，需要时可点击 **「校验对比」** 或 **「还原备份」**。

> ### 刷入提醒
> `lk` 与 `lk2`（或 `lk_a` 与 `lk_b`）是 A/B 双槽，**两个都要刷**。只刷一个的话设备可能从另一个槽启动，警告依旧存在。
>
> SP Flash Tool 请使用 **Download Only**（切勿使用 Format All + Download）。

### 命令行

`LKTool.exe`（或独立 CLI `lktool-cli`）支持完整命令行模式，支持单个文件、多个文件或整个目录：

```bash
LKTool --scan <lk.img|目录>                      # 仅扫描分析
LKTool <lk.img> [lk2.img ...]                    # 打补丁（自动备份并校验）
LKTool --delay-only <lk.img>                     # 仅打补丁 A，不清空文本
LKTool --inplace <lk.img>                        # 直接覆盖原文件（仍强制先备份）
LKTool --verify <lk.img|目录>                    # 对比原始备份与补丁结果
LKTool --restore <lk.img|目录>                   # 从备份一键还原
LKTool --en --help                               # 英文帮助
```

---

## 输出文件

| 文件 | 说明 |
|---|---|
| `lk_original_backup.img` | 原始镜像备份，改动前原子写入生成 |
| `lk_patched.img` | 补丁结果（默认，不修改原文件） |
| `lk.img` | 仅勾选「覆盖原文件」或传入 `--inplace` 时覆盖（仍强制保留原始备份） |

---

## 从源码构建

仅需安装 [Rust 工具链](https://rustup.rs/)（前端采用零打包纯 HTML/CSS/ES6，**无需 Node.js / npm**）：

```bash
# 运行全部核心单元与回归测试
cargo test --workspace

# Windows 一键构建单文件 dist\LKTool.exe
build_windows.bat

# 或手动构建
cargo build --release --bin LKTool
cargo build --release --bin lktool-cli
```

Linux 构建桌面版需先安装 WebKitGTK 开发包：`sudo apt-get install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev`。

### 项目结构

```text
Cargo.toml                  Cargo 工作区配置
crates/
  lk-core/                  核心扫描 / 打补丁 / 校验 / MD5 / ARM Thumb 反汇编引擎（无 GUI 依赖）
  lk-cli/                   命令行引擎与独立 CLI 可执行程序
src-tauri/                  Tauri v2 桌面端后端与 GUI/CLI 统一入口
ui/                         现代 Fluent 前端界面（零构建依赖，双语 + 浅/深主题）
build_windows.bat           Windows 一键构建脚本
```

---

## 致谢与许可

- 原始方法：[Hovatek — Remove orange / red state warning on MTK](https://www.hovatek.com/forum/thread-31664.html)
- 许可：MIT，见 [LICENSE](LICENSE)。

刷写修改过的 bootloader 风险自负，动手前请务必妥善保留原始备份并确认具备救砖手段。
