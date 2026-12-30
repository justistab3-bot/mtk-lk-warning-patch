# MTK LK 去警告工具

[English](README.md) | 中文

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Built with Rust + Tauri v2](https://img.shields.io/badge/Rust%20%2B%20Tauri%20v2-v2.2-52735B.svg)]()

一键去除 MTK（联发科）`lk.img` / `lk2.img` / `lk_a.img` / `lk_b.img` 镜像的 **Orange State / Red State / dm-verity 校验失败 5 秒自动关机** 警告与启动延时。

采用 **Rust + Tauri v2** 架构，零 Python/Node 构建依赖：界面简洁轻盈、柔和鼠尾草绿主题搭配破框角色状态引导，底层自动完成安全校验与原子备份；命令行模式保留完整反汇编与字节差异检视。

| 浅色模式 · 自动识别与双槽提醒 | 深色模式 · 一键完成与自动校验 | 英文界面 · 拖入引导 |
| :---: | :---: | :---: |
| ![浅色模式界面截图](docs/screenshot.png) | ![深色模式界面截图](docs/screenshot-dark.png) | ![英文空态界面截图](docs/screenshot-en.png) |

> 方法来源：[Hovatek 教程 thread-31664](https://www.hovatek.com/forum/thread-31664.html)

---

## 核心特性与安全机制

- **简洁柔和的单栏桌面界面（Tauri v2）**：去掉繁杂的底层日志与二进制面板，聚焦“拖入镜像 → 选择处理方式 → 移除开机 5 秒警告”一步流程；内置浅色/深色主题、中英双语切换、分区容量可视条与醒目的破框角色状态提醒。
- **Android 10+ dm-verity 5 秒自动关机移除**：自动通过警告字符串锚点、PC 相对寻址交叉引用与 `BL` 调用图反向追踪定位 dm-verity / 红色警告强制关机提示函数，兼容 **ARM32 Thumb**（改写入口为 `bx lr` / `70 47`）与 **ARM64**（改写入口为 `ret` / `C0 03 5F D6`），同时支持带 MTK 头部镜像与裸 LK 载荷，低版本无此函数时自动置灰跳过。
- **安全的警告文本清零（补丁 B）**：严格按每个 C 字符串的 `\0` 边界清零，绝不越界抹除相邻只读数据，并全局保护任意位置的 `androidboot.*` 内核启动参数。
- **精确识别已修补镜像**：精确匹配 12 字节补丁后分发器签名（`08B5002008BD1B681B68012B` / `08B5002008BD1B681B68022B`）与 dm-verity 函数入口状态，杜绝将不支持的镜像误判为已打补丁。
- **自动备份与原子写入**：修改前自动保存 `*_original_backup.*`（无论另存 `_patched` 或覆盖原文件均强制保留原始备份），通过临时文件刷盘后原子替换写入，并支持一键还原。
- **严密防呆与内置反汇编校验**：完整解析 32 字节 MTK 分区名及扩展头，每次修补后台自动校验完整头部（`0x200`）、内核参数与补丁字节；空占位槽与多重匹配镜像自动拦截；内置纯 Rust ARM Thumb-16/32 反汇编器，命令行模式无需 Capstone 即可直接查看反汇编结果。

---

## 打了什么补丁

**补丁 A（核心）**：按特征码定位警告分发函数（Android 10 以下 `7B441B681B68012B`，10 及以上 `7B441B681B68022B`，要求 2 字节 Thumb 对齐且前 4 字节为 `08B5????`），改写函数入口为直接 `return 0`：

```
08 B5 0A 4B 7B 44 1B 68 1B 68 01 2B     改前
08 B5 00 20 08 BD 1B 68 1B 68 01 2B     改后（push {r3, lr}; movs r0, #0; pop {r3, pc}）
```

**补丁 B（文本保险）**：严格按 `\0` 边界清零警告文本字符串，绝对不改动 `androidboot.verifiedbootstate`、`androidboot.veritymode`、`androidboot.atm` 等任何 `androidboot.*` 内核启动参数。

**dm-verity 5 秒关机补丁（仅 Android 10+ 高版本）**：在检测到 dm-verity 校验失败 / 红色警告“不按电源键 5 秒强制关机”的提示函数时，直接改写函数入口返回（ARM32 Thumb 改写前 2 字节为 `70 47` 即 `bx lr`；ARM64 改写前 4 字节为 `C0 03 5F D6` 即 `ret`），无需手动按键即可跳过强制关机直接启动。

---

## 使用方式

### 图形界面

1. 从 [Releases](../../releases) 下载 `LKTool.exe`（Windows 10/11 直接运行，无需安装 Python）。
2. 选择固件目录（如 GeekFlashTool readback 目录），或直接将目录 / `lk.img` 拖入窗口。
3. 列表自动识别可修补的槽位并拦截空占位槽或不匹配镜像；高版本镜像命中 dm-verity 关机函数时会自动亮起「去除 dm-verity 5 秒关机」并标注架构（ARM32 / ARM64），低版本自动置灰跳过。
4. 选择「另存 `_patched`」或「覆盖原文件（自动备份）」，点击 **「移除开机 5 秒警告」**，后台自动完成修补与校验；需要回滚时点击底部 **「还原原始备份」** 即可。

> ### 刷入提醒
> `lk` 与 `lk2`（或 `lk_a` 与 `lk_b`）是 A/B 双槽，**两个都要刷**。只刷一个的话设备可能从另一个槽启动，警告依旧存在。
>
> SP Flash Tool 请使用 **Download Only**（切勿使用 Format All + Download）。

### 命令行

`LKTool.exe`（或独立 CLI `lktool-cli`）支持完整命令行模式，支持单个文件、多个文件或整个目录：

```bash
LKTool --scan <lk.img|目录>                      # 仅扫描分析（含 dm-verity 架构与命中位点）
LKTool <lk.img> [lk2.img ...]                    # 完整打补丁（补丁 A + 补丁 B + 高版本 dm-verity，自动备份并校验）
LKTool --delay-only <lk.img>                     # 仅打补丁 A，不清空文本
LKTool --dm-verity-only <lk.img>                 # 仅去除 Android 10+ dm-verity 5 秒关机
LKTool --no-dm-verity <lk.img>                   # 跳过 dm-verity 5 秒关机补丁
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
