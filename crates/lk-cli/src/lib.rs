//! Shared CLI runner usable both as standalone `lktool-cli` and from `LKTool.exe --cli`.

use lk_core::{
    apply, backup_path, detect_lk_files, format_size, patched_path, pick_verify_target,
    read_image_safe, scan, verify, write_file_atomic, ApplyOptions, FitStatus, APP_VERSION,
};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Patch,
    Scan,
    Verify,
    Restore,
}

fn print_usage(zh: bool) {
    if zh {
        println!(
            "MTK LK 去警告工具 v{APP_VERSION} (Rust 核心引擎)\n\
             \n\
             用法:\n\
               LKTool [选项] <镜像文件或目录> [更多文件...]\n\
             \n\
             模式:\n\
               (默认)             打补丁（自动备份并校验）\n\
               --scan             仅扫描分析，不修改任何文件\n\
               --verify           对比原始备份与补丁输出进行校验\n\
               --restore          从 *_original_backup 还原原始镜像\n\
             \n\
             选项:\n\
               --cli              强制使用命令行模式\n\
               --delay-only       仅打补丁 A（去警告与 5 秒延时，不清空文本）\n\
               --text-only        仅打补丁 B（仅清空警告文本）\n\
               --dm-verity-only   仅去除高版本 dm-verity 5 秒关机\n\
               --no-dm-verity     跳过 dm-verity 5 秒关机修补\n\
               --inplace          直接覆盖原文件（覆盖前强制自动备份）\n\
               --no-backup        不生成备份（--inplace 时会被强制忽略）\n\
               --en               使用英文输出\n\
               -v, --version      显示版本信息\n\
               -h, --help         显示此帮助"
        );
    } else {
        println!(
            "MTK LK Warning Patch v{APP_VERSION} (Rust Core Engine)\n\
             \n\
             Usage:\n\
               LKTool [options] <image_or_folder> [more files...]\n\
             \n\
             Modes:\n\
               (default)          Patch images (auto-backup & verify)\n\
               --scan             Scan and inspect images without modifying files\n\
               --verify           Verify patched output against *_original_backup\n\
               --restore          Restore original image(s) from *_original_backup\n\
             \n\
             Options:\n\
               --cli              Force CLI mode\n\
               --delay-only       Apply Patch A only (leave warning strings intact)\n\
               --text-only        Apply Patch B only (zero warning strings only)\n\
               --dm-verity-only   Apply Android 10+ dm-verity 5s power-off patch only\n\
               --no-dm-verity     Skip dm-verity 5s power-off patch\n\
               --inplace          Overwrite original file (always forces backup first)\n\
               --no-backup        Skip backup (ignored when --inplace is set)\n\
               --en               English output\n\
               -v, --version      Show version\n\
               -h, --help         Show this help"
        );
    }
}

fn file_name_str(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

fn do_scan(path: &Path, zh: bool) -> i32 {
    let data = match read_image_safe(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{} {}: {}", if zh { "读取失败" } else { "Read failed" }, path.display(), e);
            return 1;
        }
    };

    let s = scan(&data);
    let arch = s.patch_a.as_ref().map(|p| p.arch).unwrap_or(s.patched_arch);

    println!("[{}]  {}   MD5: {}", file_name_str(path), format_size(s.file_size as u64), s.md5);
    println!("  {} : {}", if zh { "适配状态" } else { "Status  " }, s.fit.summary(arch, zh));

    if s.header.valid {
        println!(
            "  {} : magic=0x{:08X} · ext=0x{:08X} · hdr=0x{:X} · size=0x{:X} · name={:?}",
            if zh { "头部    " } else { "Header  " },
            s.header.magic,
            s.header.ext_magic,
            s.header.hdr_size,
            s.header.data_size,
            s.header.name
        );
        println!(
            "  {} : 0x{:06X} ({} {})",
            if zh { "负载结束" } else { "Payload " },
            s.payload_end,
            s.tail_nonzero,
            if zh { "个尾部非零字节" } else { "non-zero tail bytes" }
        );
    } else {
        println!(
            "  {} : {} (magic=0x{:08X})",
            if zh { "头部    " } else { "Header  " },
            if zh { "异常/裸负载" } else { "NONE/RAW" },
            s.header.magic
        );
    }

    if s.warnings.is_empty() {
        println!("  {} : {}", if zh { "警告文本" } else { "Warnings" }, if zh { "无" } else { "none" });
    } else {
        println!("  {} : {} {}", if zh { "警告文本" } else { "Warnings" }, s.warnings.len(), if zh { "段" } else { "segment(s)" });
        for w in &s.warnings {
            println!("    @0x{:06X}-0x{:06X} ({:2} B)  {}", w.start, w.end - 1, w.len, w.preview);
        }
    }

    if let Some(ref pa) = s.patch_a {
        println!(
            "  {} : @0x{:06X} ({}, {} {})",
            if zh { "补丁点 A" } else { "Patch A " },
            pa.offset,
            pa.arch.label(zh),
            pa.match_count,
            if zh { "处命中" } else { "match(es)" }
        );
        println!("             {} -> {}", pa.old12_hex, pa.new12_hex);
        for ins in &pa.disasm_before {
            println!("    {}", ins.formatted);
        }
    } else if let Some(off) = s.patched_offset {
        println!(
            "  {} : @0x{:06X} ({})",
            if zh { "补丁点 A" } else { "Patch A " },
            off,
            if zh { "已打过补丁" } else { "already patched" }
        );
        for ins in &s.patched_disasm {
            println!("    {}", ins.formatted);
        }
    } else {
        println!(
            "  {} : {}",
            if zh { "补丁点 A" } else { "Patch A " },
            if zh { "未找到" } else { "not found" }
        );
    }

    if let Some(ref dm) = s.dm_verity {
        println!(
            "  dm-verity: {} ({} {})",
            dm.arch.label(),
            dm.entries.len(),
            if zh { "处 5 秒关机入口" } else { "5s power-off entry(s)" }
        );
        for e in &dm.entries {
            println!(
                "             @0x{:06X}  {} -> {}  [{}]{}",
                e.offset,
                e.orig_hex,
                e.patch_hex,
                dm.arch.patch_mnemonic(),
                if e.already_patched {
                    if zh { " (已修补)" } else { " (patched)" }
                } else {
                    ""
                }
            );
        }
    } else {
        println!(
            "  dm-verity: {}",
            if zh { "未检测到（仅 Android 10+ 高版本存在）" } else { "not present (Android 10+ only)" }
        );
    }

    for (k, &cnt) in &s.guards {
        if cnt > 0 {
            println!(
                "  {} : {:<30} {} {}",
                if zh { "内核参数" } else { "Kernel  " },
                k,
                cnt,
                if zh { "项（保护不改动）" } else { "item(s) (protected)" }
            );
        }
    }
    println!();
    if s.fit_ok { 0 } else { 2 }
}

fn do_patch(path: &Path, opts: ApplyOptions, do_backup: bool, inplace: bool, zh: bool) -> i32 {
    let orig = match read_image_safe(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{} {}: {}", if zh { "读取失败" } else { "Read failed" }, path.display(), e);
            return 1;
        }
    };

    let s = scan(&orig);
    let arch = s.patch_a.as_ref().map(|p| p.arch).unwrap_or(s.patched_arch);
    println!("[{}]  {}   MD5: {}", file_name_str(path), format_size(s.file_size as u64), s.md5);
    println!("  {} : {}", if zh { "适配状态" } else { "Status  " }, s.fit.summary(arch, zh));

    if !s.fit_ok {
        println!("  {}\n", if zh { "已拦截：镜像不匹配，未做任何改动。" } else { "Blocked: incompatible image, untouched." });
        return 2;
    }

    let dm_pending = opts.patch_dm_verity && s.dm_verity.as_ref().is_some_and(|d| !d.all_patched);
    if s.fit == FitStatus::AlreadyPatched && (!opts.patch_b || s.warnings.is_empty()) && !dm_pending {
        println!("  {}\n", if zh { "跳过：镜像已是完整补丁状态，无需重复处理。" } else { "Skipped: image is already fully patched." });
        return 0;
    }

    let (patched, report) = match apply(&orig, opts, zh) {
        Ok(res) => res,
        Err(e) => {
            eprintln!("  {}\n", e);
            return 2;
        }
    };

    // Always force backup when overwriting in place!
    let need_backup = (do_backup || inplace) && report.changed;
    if need_backup {
        let bak = backup_path(path);
        if !bak.exists() {
            if let Err(e) = write_file_atomic(&bak, &orig) {
                eprintln!("  {}: {}\n", if zh { "备份失败" } else { "Backup failed" }, e);
                return 1;
            }
            println!("  {} : {}", if zh { "已备份  " } else { "Backup  " }, file_name_str(&bak));
        } else {
            println!(
                "  {} : {} ({})",
                if zh { "备份存在" } else { "Backup  " },
                file_name_str(&bak),
                if zh { "保留原备份" } else { "existing preserved" }
            );
        }
    }

    for entry in &report.logs {
        println!("  {}", entry.message);
    }

    let out_path = if inplace {
        path.to_path_buf()
    } else {
        patched_path(path)
    };
    if let Err(e) = write_file_atomic(&out_path, &patched) {
        eprintln!("  {}: {}\n", if zh { "写出失败" } else { "Write failed" }, e);
        return 1;
    }

    let v = verify(&orig, &patched, opts.patch_a, opts.patch_b, opts.patch_dm_verity);
    println!("  {} : {}", if zh { "新 MD5  " } else { "New MD5 " }, v.md5_new);
    println!("  {} : {}", if zh { "输出    " } else { "Output  " }, out_path.display());
    println!(
        "  {} : {} · {} {} / {} · {}{} · {} {} · {}{}{}",
        if zh { "校验    " } else { "Verify  " },
        if v.passed { if zh { "通过" } else { "PASS" } } else { if zh { "异常" } else { "FAIL" } },
        if zh { "差异" } else { "diff" },
        v.diff_total_bytes,
        v.diffs.len(),
        if zh { "内核参数" } else { "guards " },
        if v.guards_ok { if zh { "完好" } else { "OK" } } else { if zh { "异常" } else { "ERR" } },
        if zh { "警告残留" } else { "residual" },
        v.residual_warnings,
        if zh { "头部" } else { "header " },
        if v.header_ok { if zh { "未变" } else { "OK" } } else { if zh { "异常" } else { "ERR" } },
        if v.dm_verity_checked {
            format!(" · dm-verity {}", if v.dm_verity_ok { "OK" } else { "ERR" })
        } else {
            String::new()
        }
    );
    for ins in &v.disasm {
        println!("    {}", ins.formatted);
    }
    println!();
    if v.passed { 0 } else { 1 }
}

fn do_verify(path: &Path, zh: bool) -> i32 {
    let bak = backup_path(path);
    if !bak.is_file() {
        println!(
            "[{}] {}\n",
            file_name_str(path),
            if zh {
                format!("无备份文件 {}，无法对比。", file_name_str(&bak))
            } else {
                format!("No backup {} found, cannot verify.", file_name_str(&bak))
            }
        );
        return 1;
    }

    let Some(target) = pick_verify_target(path) else {
        println!("[{}] {}\n", file_name_str(path), if zh { "无输出文件可校验。" } else { "No output file found." });
        return 1;
    };

    let (Ok(orig), Ok(cur)) = (read_image_safe(&bak), read_image_safe(&target)) else {
        eprintln!("{}", if zh { "读取文件失败" } else { "Failed to read files" });
        return 1;
    };

    let v = verify(&orig, &cur, true, false, false);
    println!("[{}]  vs  {}", file_name_str(&target), file_name_str(&bak));
    println!("  {} : {}", if zh { "大小一致" } else { "Size    " }, if v.size_same { "OK" } else { "MISMATCH" });
    println!("  {} : {}", if zh { "头部未变" } else { "Header  " }, if v.header_ok { "OK" } else { "CHANGED" });
    if v.dm_verity_checked {
        println!("  dm-verity: {}", if v.dm_verity_ok { "OK" } else { "NOT PATCHED" });
    }
    println!("  {} : {} bytes / {}", if zh { "差异    " } else { "Diff    " }, v.diff_total_bytes, v.diffs.len());
    for d in &v.diffs {
        println!("    0x{:06X}-0x{:06X} ({} B)", d.start, d.end, d.len);
    }
    for (k, (a, b)) in &v.guards {
        println!("  {} : {:<30} {} -> {}  {}", if zh { "内核参数" } else { "Kernel  " }, k, a, b, if a == b { "OK" } else { "ERR" });
    }
    println!("  {} : {}", if zh { "警告残留" } else { "Residual" }, v.residual_warnings);
    println!("  MD5 orig : {}", v.md5_orig);
    println!("  MD5 new  : {}", v.md5_new);
    for ins in &v.disasm {
        println!("    {}", ins.formatted);
    }
    println!();
    if v.passed { 0 } else { 1 }
}

fn do_restore(path: &Path, zh: bool) -> i32 {
    let bak = backup_path(path);
    if !bak.is_file() {
        println!(
            "[{}] {}",
            file_name_str(path),
            if zh { "未找到备份文件，跳过。" } else { "Backup not found, skipped." }
        );
        return 1;
    }
    let data = match read_image_safe(&bak) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{}: {}", bak.display(), e);
            return 1;
        }
    };
    if let Err(e) = write_file_atomic(path, &data) {
        eprintln!("{}: {}", path.display(), e);
        return 1;
    }
    println!(
        "{}: {}  <-  {}",
        if zh { "已还原" } else { "Restored" },
        file_name_str(path),
        file_name_str(&bak)
    );
    0
}

pub fn run_cli(args: &[String]) -> i32 {
    let mut mode = Mode::Patch;
    let mut delay_only = false;
    let mut text_only = false;
    let mut dm_verity_only = false;
    let mut no_dm_verity = false;
    let mut inplace = false;
    let mut do_backup = true;
    let mut zh = true;
    let mut targets: Vec<PathBuf> = Vec::new();

    for arg in args {
        match arg.as_str() {
            "--cli" => {}
            "--scan" => mode = Mode::Scan,
            "--verify" => mode = Mode::Verify,
            "--restore" => mode = Mode::Restore,
            "--delay-only" => delay_only = true,
            "--text-only" => text_only = true,
            "--dm-verity-only" => dm_verity_only = true,
            "--no-dm-verity" => no_dm_verity = true,
            "--inplace" => inplace = true,
            "--no-backup" => do_backup = false,
            "--en" => zh = false,
            "-v" | "--version" => {
                println!("MTK LK Warning Patch v{APP_VERSION}");
                return 0;
            }
            "-h" | "--help" | "/?" => {
                print_usage(zh);
                return 0;
            }
            s if s.starts_with('-') => {
                eprintln!(
                    "{}: {} ({})",
                    if zh { "未知选项" } else { "Unknown option" },
                    s,
                    if zh { "使用 --help 查看用法" } else { "use --help" }
                );
                return 1;
            }
            other => {
                let p = PathBuf::from(other);
                if p.is_dir() {
                    let found = detect_lk_files(&p);
                    if found.is_empty() {
                        eprintln!(
                            "{}: {}",
                            if zh { "目录中未检测到 lk 镜像" } else { "No LK images found in folder" },
                            p.display()
                        );
                        return 1;
                    }
                    targets.extend(found);
                } else if p.is_file() {
                    targets.push(p);
                } else {
                    eprintln!(
                        "{}: {}",
                        if zh { "找不到文件或目录" } else { "Not found" },
                        p.display()
                    );
                    return 1;
                }
            }
        }
    }

    if targets.is_empty() {
        print_usage(zh);
        return 1;
    }

    let opts = if dm_verity_only {
        ApplyOptions {
            patch_a: false,
            patch_b: false,
            patch_dm_verity: true,
        }
    } else if delay_only && text_only {
        eprintln!("{}", if zh { "错误: --delay-only 与 --text-only 不能同时使用" } else { "Error: --delay-only and --text-only conflict" });
        return 1;
    } else {
        ApplyOptions {
            patch_a: !text_only,
            patch_b: !delay_only,
            patch_dm_verity: !no_dm_verity && !text_only,
        }
    };

    let mut exit_code = 0;
    for t in &targets {
        let rc = match mode {
            Mode::Scan => do_scan(t, zh),
            Mode::Patch => do_patch(t, opts, do_backup, inplace, zh),
            Mode::Verify => do_verify(t, zh),
            Mode::Restore => do_restore(t, zh),
        };
        if rc != 0 && exit_code == 0 {
            exit_code = rc;
        }
    }

    if mode == Mode::Patch {
        println!(
            "{}",
            if zh {
                "提醒: lk 与 lk2（或 lk_a 与 lk_b）是 A/B 双槽，刷机时需同时刷入。"
            } else {
                "Reminder: lk & lk2 (or lk_a & lk_b) are A/B slots — flash both."
            }
        );
    }
    exit_code
}
