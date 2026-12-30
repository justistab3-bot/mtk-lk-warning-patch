//! Core library for MTK LK Warning Patch.
//!
//! Reference: <https://www.hovatek.com/forum/thread-31664.html>
//!
//! Zero GUI dependencies — usable from both the CLI and the Tauri desktop backend.

pub mod dm_verity;
pub mod md5;
pub mod thumb;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MAGIC: u32 = 0x5888_1688;
pub const EXT_MAGIC: u32 = 0x5889_1689;
pub const DEFAULT_HDR_SIZE: usize = 0x200;
pub const MAX_IMAGE_SIZE: u64 = 64 * 1024 * 1024; // 64 MB safety cap

/// Patch A signatures (8 bytes following 08 B5 ?? ??).
pub const SIG_PRE_A10: [u8; 8] = [0x7B, 0x44, 0x1B, 0x68, 0x1B, 0x68, 0x01, 0x2B];
pub const SIG_A10PLUS: [u8; 8] = [0x7B, 0x44, 0x1B, 0x68, 0x1B, 0x68, 0x02, 0x2B];

/// Patch A replacement prologue: `push {r3, lr}; movs r0, #0; pop {r3, pc}`.
pub const PATCH_A_LEAD: [u8; 6] = [0x08, 0xB5, 0x00, 0x20, 0x08, 0xBD];
pub const PREFIX_PUSH: [u8; 2] = [0x08, 0xB5];

/// Exact 12-byte signatures after Patch A has been applied (zero false positives).
pub const PATCHED_PRE_A10: [u8; 12] = [
    0x08, 0xB5, 0x00, 0x20, 0x08, 0xBD, 0x1B, 0x68, 0x1B, 0x68, 0x01, 0x2B,
];
pub const PATCHED_A10PLUS: [u8; 12] = [
    0x08, 0xB5, 0x00, 0x20, 0x08, 0xBD, 0x1B, 0x68, 0x1B, 0x68, 0x02, 0x2B,
];

/// Warning strings cleared by Patch B.
pub const WARN_KEYS: [&str; 6] = [
    "Orange State",
    "Red State",
    "Your device will boot in 5 seconds",
    "Your device has been unlocked and can't be trusted",
    "Your device has failed verification and may not",
    "work properly",
];

/// Kernel boot parameters that MUST NEVER be modified.
pub const GUARD_KEYS: [&str; 3] = [
    "androidboot.verifiedbootstate",
    "androidboot.veritymode",
    "androidboot.atm",
];

const GUARD_PREFIX: &[u8] = b"androidboot.";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Arch {
    Unknown,
    PreA10,
    A10Plus,
}

impl Arch {
    pub fn label(self, zh: bool) -> &'static str {
        match (self, zh) {
            (Arch::PreA10, true) => "Android 10 以下",
            (Arch::PreA10, false) => "Android < 10",
            (Arch::A10Plus, true) => "Android 10 及以上",
            (Arch::A10Plus, false) => "Android 10+",
            (Arch::Unknown, true) => "未知平台",
            (Arch::Unknown, false) => "Unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FitStatus {
    Ready,
    AlreadyPatched,
    EmptyFile,
    AllZero,
    BadMagic,
    NoSignature,
    Ambiguous,
}

impl FitStatus {
    pub fn is_ok(self) -> bool {
        matches!(self, FitStatus::Ready | FitStatus::AlreadyPatched)
    }

    pub fn summary(self, arch: Arch, zh: bool) -> String {
        match self {
            FitStatus::Ready => {
                if zh {
                    format!("适配（{}平台，可打补丁）", arch.label(true))
                } else {
                    format!("Compatible ({}, ready to patch)", arch.label(false))
                }
            }
            FitStatus::AlreadyPatched => {
                if zh {
                    "已打过补丁（检测到精确补丁签名）".into()
                } else {
                    "Already patched (exact patched signature found)".into()
                }
            }
            FitStatus::EmptyFile => {
                if zh {
                    "不匹配（空文件，0 字节）".into()
                } else {
                    "Incompatible (empty 0-byte file)".into()
                }
            }
            FitStatus::AllZero => {
                if zh {
                    "不匹配（全零文件，疑似空占位槽位，无需打补丁）".into()
                } else {
                    "Incompatible (all-zero placeholder slot)".into()
                }
            }
            FitStatus::BadMagic => {
                if zh {
                    "不匹配（非 MTK LK 镜像：头部 magic 错误）".into()
                } else {
                    "Incompatible (invalid MTK LK header magic)".into()
                }
            }
            FitStatus::NoSignature => {
                if zh {
                    "不匹配（未找到特征码，该镜像不支持去延时）".into()
                } else {
                    "Incompatible (signature not found, unsupported)".into()
                }
            }
            FitStatus::Ambiguous => {
                if zh {
                    "不匹配（存在多个特征码命中，为安全起见已拦截）".into()
                } else {
                    "Blocked (multiple signature matches — fail safe)".into()
                }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LkHeader {
    pub valid: bool,
    pub magic: u32,
    pub data_size: u64,
    pub maddr: u32,
    pub mode: u32,
    pub ext_magic: u32,
    pub hdr_size: usize,
    pub hdr_version: u32,
    pub align_size: u32,
    pub name: String,
    pub name_is_lk: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchAInfo {
    pub offset: usize,
    pub sig_offset: usize,
    pub arch: Arch,
    pub old12_hex: String,
    pub new12_hex: String,
    pub old12: [u8; 12],
    pub new12: [u8; 12],
    pub match_count: usize,
    pub disasm_before: Vec<thumb::ThumbInsn>,
    pub disasm_after: Vec<thumb::ThumbInsn>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WarningRange {
    pub start: usize,
    pub end: usize,
    pub len: usize,
    pub preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffRange {
    pub start: usize,
    pub end: usize,
    pub len: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResult {
    pub file_size: usize,
    pub md5: String,
    pub header: LkHeader,
    pub fit: FitStatus,
    pub fit_ok: bool,
    pub patch_a: Option<PatchAInfo>,
    pub already_patched: bool,
    pub patched_offset: Option<usize>,
    pub patched_arch: Arch,
    pub patched_disasm: Vec<thumb::ThumbInsn>,
    pub dm_verity: Option<dm_verity::DmVerityInfo>,
    pub warnings: Vec<WarningRange>,
    pub guards: BTreeMap<String, usize>,
    pub payload_end: u64,
    pub tail_nonzero: usize,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ApplyOptions {
    pub patch_a: bool,
    pub patch_b: bool,
    pub patch_dm_verity: bool,
}

impl Default for ApplyOptions {
    fn default() -> Self {
        Self {
            patch_a: true,
            patch_b: true,
            patch_dm_verity: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Info,
    Ok,
    Warn,
    Err,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyReport {
    pub applied_a: bool,
    pub applied_b: bool,
    pub applied_dm_verity: bool,
    pub changed: bool,
    pub cleared_warnings: usize,
    pub cleared_bytes: usize,
    pub logs: Vec<LogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyResult {
    pub size_same: bool,
    pub header_ok: bool,
    pub guards_ok: bool,
    pub patch_a_checked: bool,
    pub patch_a_ok: bool,
    pub patch_a_offset: Option<usize>,
    pub patch_b_checked: bool,
    pub dm_verity_checked: bool,
    pub dm_verity_ok: bool,
    pub passed: bool,
    pub guards: BTreeMap<String, (usize, usize)>,
    pub residual_warnings: usize,
    pub diffs: Vec<DiffRange>,
    pub diff_total_bytes: usize,
    pub md5_orig: String,
    pub md5_new: String,
    pub disasm: Vec<thumb::ThumbInsn>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedFile {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub has_backup: bool,
    pub has_patched: bool,
    pub scan: Option<ScanResult>,
    pub error: Option<String>,
}

// ---------------------------------------------------------------------------
// Internal Byte Search Helpers
// ---------------------------------------------------------------------------

fn find_all_bytes(haystack: &[u8], needle: &[u8], start: usize) -> Vec<usize> {
    let mut out = Vec::new();
    if needle.is_empty() || start + needle.len() > haystack.len() {
        return out;
    }
    let first = needle[0];
    let limit = haystack.len() - needle.len();
    let mut i = start;
    while i <= limit {
        if haystack[i] == first && &haystack[i..i + needle.len()] == needle {
            out.push(i);
            i += 1;
        } else {
            i += 1;
        }
    }
    out
}

fn count_bytes(haystack: &[u8], needle: &[u8]) -> usize {
    find_all_bytes(haystack, needle, 0).len()
}

pub fn hex_upper(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn rd_le32(data: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
}

fn is_safe_string_byte(b: u8) -> bool {
    (0x20..=0x7E).contains(&b) || b == b'\r' || b == b'\n' || b == b'\t'
}

fn sanitize_preview(slice: &[u8], max_chars: usize) -> String {
    let mut out = String::new();
    let mut last_space = false;
    for &b in slice {
        if b == 0 || out.len() >= max_chars {
            break;
        }
        if matches!(b, b'\r' | b'\n' | b'\t') {
            if !out.is_empty() && !last_space {
                out.push(' ');
                last_space = true;
            }
        } else if (0x20..=0x7E).contains(&b) {
            out.push(b as char);
            last_space = b == b' ';
        } else {
            out.push('?');
            last_space = false;
        }
    }
    out.trim().to_string()
}

// ---------------------------------------------------------------------------
// Header Parsing
// ---------------------------------------------------------------------------

pub fn parse_header(data: &[u8]) -> LkHeader {
    if data.len() < 0x38 {
        return LkHeader {
            valid: false,
            magic: 0,
            data_size: 0,
            maddr: 0,
            mode: 0,
            ext_magic: 0,
            hdr_size: DEFAULT_HDR_SIZE,
            hdr_version: 0,
            align_size: 0,
            name: String::new(),
            name_is_lk: false,
        };
    }

    let magic = rd_le32(data, 0x00);
    let dsize = rd_le32(data, 0x04);
    let maddr = rd_le32(data, 0x28);
    let mode = rd_le32(data, 0x2C);
    let ext_magic = rd_le32(data, 0x30);

    // Full 32-byte MTK partition name (0x08..0x28)
    let raw_name = &data[0x08..0x28];
    let name_end = raw_name.iter().position(|&b| b == 0).unwrap_or(raw_name.len());
    let name: String = raw_name[..name_end]
        .iter()
        .map(|&b| if (0x20..=0x7E).contains(&b) { b as char } else { '?' })
        .collect();
    let name_is_lk = name.to_ascii_lowercase().starts_with("lk");

    let mut hdr_size = DEFAULT_HDR_SIZE;
    let mut hdr_version = 0;
    let mut align_size = 0;
    let mut full_dsize = u64::from(dsize);

    if ext_magic == EXT_MAGIC && data.len() >= 0x50 {
        let hs = rd_le32(data, 0x34) as usize;
        hdr_version = rd_le32(data, 0x38);
        align_size = rd_le32(data, 0x44);
        let dsize_ext = rd_le32(data, 0x48);
        if (0x40..=0x1000).contains(&hs) && hs <= data.len() {
            hdr_size = hs;
        }
        full_dsize |= u64::from(dsize_ext) << 32;
    }

    LkHeader {
        valid: magic == MAGIC,
        magic,
        data_size: full_dsize,
        maddr,
        mode,
        ext_magic,
        hdr_size,
        hdr_version,
        align_size,
        name,
        name_is_lk,
    }
}

// ---------------------------------------------------------------------------
// Patch A Discovery (Unpatched & Exact 12-byte Patched)
// ---------------------------------------------------------------------------

pub fn find_patch_a(data: &[u8], min_offset: usize) -> Option<PatchAInfo> {
    if data.len() < 12 {
        return None;
    }

    let sigs = [(Arch::PreA10, &SIG_PRE_A10), (Arch::A10Plus, &SIG_A10PLUS)];
    let search_start = min_offset.max(4);
    let mut first_match: Option<PatchAInfo> = None;
    let mut match_count = 0usize;

    for (arch, sig) in sigs {
        for sig_off in find_all_bytes(data, sig, search_start) {
            if sig_off < 4 {
                continue;
            }
            let off = sig_off - 4;
            if off < min_offset || (off & 1) != 0 || off + 12 > data.len() {
                continue;
            }
            if data[off..off + 2] != PREFIX_PUSH {
                continue;
            }

            match_count += 1;
            if first_match.is_none() {
                let mut old12 = [0u8; 12];
                old12.copy_from_slice(&data[off..off + 12]);
                let mut new12 = [0u8; 12];
                new12[..6].copy_from_slice(&PATCH_A_LEAD);
                new12[6..12].copy_from_slice(&old12[6..12]);

                let disasm_before = thumb::disasm_block(data, off, 6);
                let mut preview_buf = new12.to_vec();
                let disasm_after = thumb::disasm_block(&preview_buf, 0, 3)
                    .into_iter()
                    .map(|mut ins| {
                        ins.address += off as u32;
                        ins.formatted = format!(
                            "{:06X}  {:11}  {:<8} {}",
                            ins.address, ins.bytes_hex, ins.mnemonic, ins.operands
                        );
                        ins
                    })
                    .collect();
                preview_buf.clear();

                first_match = Some(PatchAInfo {
                    offset: off,
                    sig_offset: sig_off,
                    arch,
                    old12_hex: hex_upper(&old12),
                    new12_hex: hex_upper(&new12),
                    old12,
                    new12,
                    match_count: 1,
                    disasm_before,
                    disasm_after,
                });
            }
        }
    }

    if let Some(ref mut info) = first_match {
        info.match_count = match_count;
    }
    first_match
}

pub fn find_patched_a(data: &[u8], min_offset: usize) -> Option<(usize, Arch)> {
    if data.len() < 12 {
        return None;
    }
    let sigs = [
        (Arch::PreA10, &PATCHED_PRE_A10),
        (Arch::A10Plus, &PATCHED_A10PLUS),
    ];
    for (arch, sig) in sigs {
        for off in find_all_bytes(data, sig, min_offset) {
            if (off & 1) == 0 {
                return Some((off, arch));
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Safe Patch B Warning Locator (NUL-bounded & Guard-protected)
// ---------------------------------------------------------------------------

fn clamp_against_guards(data: &[u8], s: usize, mut e: usize) -> Option<usize> {
    let plen = GUARD_PREFIX.len();
    let scan_from = s.saturating_sub(plen);
    for pos in find_all_bytes(data, GUARD_PREFIX, scan_from) {
        if pos >= e {
            break;
        }
        if pos <= s {
            let mut ge = pos + plen;
            while ge < data.len() && data[ge] != 0 && (ge - pos) < 256 {
                ge += 1;
            }
            if ge > s {
                return None; // Inside a kernel guard string — never touch!
            }
        } else if pos < e {
            e = pos; // Clamp strictly before guard string starts
        }
    }
    if e > s {
        Some(e)
    } else {
        None
    }
}

pub fn find_warnings(data: &[u8], min_offset: usize) -> Vec<WarningRange> {
    if data.is_empty() {
        return Vec::new();
    }

    let mut raw: Vec<(usize, usize, usize)> = Vec::new();
    let mut primary_positions: Vec<usize> = Vec::new();

    for (key_idx, key) in WARN_KEYS.iter().enumerate() {
        let kb = key.as_bytes();
        for pos in find_all_bytes(data, kb, min_offset) {
            let s = pos;
            let mut e = pos + kb.len();

            // Walk forward strictly inside the SAME NUL-terminated printable ASCII C-string
            while e < data.len()
                && data[e] != 0
                && (e - s) < 256
                && is_safe_string_byte(data[e])
            {
                e += 1;
            }

            if let Some(clamped_e) = clamp_against_guards(data, s, e) {
                raw.push((s, clamped_e, key_idx));
                if key_idx < 5 {
                    primary_positions.push(s);
                }
            }
        }
    }

    if raw.is_empty() {
        return Vec::new();
    }

    // Require "work properly" (index 5) to be either near a primary warning (<= 512 B)
    // or a standalone NUL-delimited string (<= 24 B) so unrelated text is never zeroed.
    let mut filtered: Vec<(usize, usize)> = raw
        .into_iter()
        .filter(|&(s, e, key_idx)| {
            if key_idx != 5 {
                return true;
            }
            let near_primary = primary_positions
                .iter()
                .any(|&p| s.abs_diff(p) <= 512);
            let standalone = s > 0 && data[s - 1] == 0 && (e - s) <= 24;
            near_primary || standalone
        })
        .map(|(s, e, _)| (s, e))
        .collect();

    if filtered.is_empty() {
        return Vec::new();
    }

    filtered.sort_unstable();

    // Merge ONLY overlapping ranges — NEVER span across NUL / unrelated rodata!
    let mut merged: Vec<WarningRange> = Vec::new();
    for (s, e) in filtered {
        if let Some(last) = merged.last_mut() {
            if s <= last.end {
                if e > last.end {
                    last.end = e;
                    last.len = last.end - last.start;
                    last.preview = sanitize_preview(&data[last.start..last.end], 96);
                }
                continue;
            }
        }
        merged.push(WarningRange {
            start: s,
            end: e,
            len: e - s,
            preview: sanitize_preview(&data[s..e], 96),
        });
    }

    merged
}

// ---------------------------------------------------------------------------
// Full Scan
// ---------------------------------------------------------------------------

pub fn scan(data: &[u8]) -> ScanResult {
    let md5_str = md5::md5_hex(data);
    let header = parse_header(data);

    if data.is_empty() {
        return ScanResult {
            file_size: 0,
            md5: md5_str,
            header,
            fit: FitStatus::EmptyFile,
            fit_ok: false,
            patch_a: None,
            already_patched: false,
            patched_offset: None,
            patched_arch: Arch::Unknown,
            patched_disasm: Vec::new(),
            dm_verity: None,
            warnings: Vec::new(),
            guards: BTreeMap::new(),
            payload_end: 0,
            tail_nonzero: 0,
        };
    }

    let min_off = if header.valid { header.hdr_size } else { 0 };
    let patch_a = find_patch_a(data, min_off);
    let (already_patched, patched_offset, patched_arch, patched_disasm) = if patch_a.is_none() {
        if let Some((off, arch)) = find_patched_a(data, min_off) {
            (true, Some(off), arch, thumb::disasm_block(data, off, 3))
        } else {
            (false, None, Arch::Unknown, Vec::new())
        }
    } else {
        (false, None, Arch::Unknown, Vec::new())
    };

    // High-version (Android 10+) dm-verity 5-second power-off detector
    let dm_verity = if header.valid {
        dm_verity::find_dm_verity_shutdown(data, header.hdr_size, header.data_size as usize)
    } else if !data.iter().all(|&b| b == 0) {
        // Also support bare LK payload dumps (e.g. mtkclient raw lk partition)
        dm_verity::find_dm_verity_shutdown(data, 0, data.len())
    } else {
        None
    };

    let warnings = find_warnings(data, min_off);

    let mut guards = BTreeMap::new();
    for key in GUARD_KEYS {
        guards.insert(key.to_string(), count_bytes(data, key.as_bytes()));
    }

    let (payload_end, tail_nonzero) = if header.valid {
        let end = (header.hdr_size as u64).saturating_add(header.data_size);
        let nz = if (end as usize) < data.len() {
            data[end as usize..].iter().filter(|&&b| b != 0).count()
        } else {
            0
        };
        (end, nz)
    } else {
        (0, 0)
    };

    let dm_has_pending = dm_verity.as_ref().is_some_and(|d| !d.all_patched);
    let dm_all_patched = dm_verity.as_ref().is_some_and(|d| d.all_patched);

    let fit = if !header.valid {
        if data.iter().all(|&b| b == 0) {
            FitStatus::AllZero
        } else if dm_has_pending {
            FitStatus::Ready
        } else if dm_all_patched {
            FitStatus::AlreadyPatched
        } else {
            FitStatus::BadMagic
        }
    } else if let Some(ref pa) = patch_a {
        if pa.match_count > 1 {
            FitStatus::Ambiguous
        } else {
            FitStatus::Ready
        }
    } else if dm_has_pending {
        FitStatus::Ready
    } else if already_patched || dm_all_patched {
        FitStatus::AlreadyPatched
    } else {
        FitStatus::NoSignature
    };

    ScanResult {
        file_size: data.len(),
        md5: md5_str,
        header,
        fit,
        fit_ok: fit.is_ok(),
        patch_a,
        already_patched,
        patched_offset,
        patched_arch,
        patched_disasm,
        dm_verity,
        warnings,
        guards,
        payload_end,
        tail_nonzero,
    }
}

// ---------------------------------------------------------------------------
// Patch Application
// ---------------------------------------------------------------------------

pub fn apply(data: &[u8], opts: ApplyOptions, zh: bool) -> Result<(Vec<u8>, ApplyReport), String> {
    let s = scan(data);
    if !s.fit_ok {
        let arch = s.patch_a.as_ref().map(|p| p.arch).unwrap_or(s.patched_arch);
        return Err(s.fit.summary(arch, zh));
    }

    let mut out = data.to_vec();
    let mut logs = Vec::new();
    let mut applied_a = false;
    let mut applied_b = false;
    let mut applied_dm_verity = false;
    let mut changed = false;
    let mut cleared_warnings = 0usize;
    let mut cleared_bytes = 0usize;

    if opts.patch_a {
        if let Some(pa) = s.patch_a {
            if pa.match_count == 1 {
                out[pa.offset..pa.offset + 12].copy_from_slice(&pa.new12);
                applied_a = true;
                changed = true;
                logs.push(LogEntry {
                    level: LogLevel::Ok,
                    message: if zh {
                        format!(
                            "补丁 A @0x{:06X}  {} -> {}  ({})",
                            pa.offset,
                            pa.old12_hex,
                            pa.new12_hex,
                            pa.arch.label(true)
                        )
                    } else {
                        format!(
                            "Patch A @0x{:06X}  {} -> {}  ({})",
                            pa.offset,
                            pa.old12_hex,
                            pa.new12_hex,
                            pa.arch.label(false)
                        )
                    },
                });
                logs.push(LogEntry {
                    level: LogLevel::Info,
                    message: if zh {
                        "       警告分发器已改写为 return 0（跳过警告画面与 5 秒等待）".into()
                    } else {
                        "       Warning dispatcher rewritten to return 0 (skips warning & 5s delay)".into()
                    },
                });
            }
        } else if let Some(off) = s.patched_offset {
            logs.push(LogEntry {
                level: LogLevel::Warn,
                message: if zh {
                    format!("补丁 A：@0x{:06X} 已是补丁状态，跳过", off)
                } else {
                    format!("Patch A: already patched at @0x{:06X}, skipped", off)
                },
            });
        }
    } else {
        logs.push(LogEntry {
            level: LogLevel::Info,
            message: if zh { "补丁 A：未启用".into() } else { "Patch A: disabled".into() },
        });
    }

    if opts.patch_b {
        let min_off = if s.header.valid { s.header.hdr_size } else { 0 };
        let ws = find_warnings(&out, min_off);
        if ws.is_empty() {
            logs.push(LogEntry {
                level: LogLevel::Warn,
                message: if zh {
                    "补丁 B：未找到警告文本（可能已清空）".into()
                } else {
                    "Patch B: no warning strings found (may already be cleared)".into()
                },
            });
        } else {
            for w in &ws {
                out[w.start..w.end].fill(0);
                applied_b = true;
                changed = true;
                cleared_warnings += 1;
                cleared_bytes += w.len;
                let short: String = w.preview.chars().take(48).collect();
                logs.push(LogEntry {
                    level: LogLevel::Ok,
                    message: if zh {
                        format!(
                            "补丁 B @0x{:06X}-0x{:06X} ({:2} 字节) 清空: {}",
                            w.start,
                            w.end - 1,
                            w.len,
                            short
                        )
                    } else {
                        format!(
                            "Patch B @0x{:06X}-0x{:06X} ({:2} bytes) zeroed: {}",
                            w.start,
                            w.end - 1,
                            w.len,
                            short
                        )
                    },
                });
            }
            logs.push(LogEntry {
                level: LogLevel::Info,
                message: if zh {
                    "       内核参数 androidboot.* 已保护，未改动".into()
                } else {
                    "       Kernel parameters androidboot.* protected and untouched".into()
                },
            });
        }
    } else {
        logs.push(LogEntry {
            level: LogLevel::Info,
            message: if zh { "补丁 B：未启用".into() } else { "Patch B: disabled".into() },
        });
    }

    // Patch C: High-version (Android 10+) dm-verity 5-second power-off removal
    if opts.patch_dm_verity {
        if let Some(ref dm) = s.dm_verity {
            let patch = dm.arch.patch_bytes();
            for entry in &dm.entries {
                if entry.already_patched {
                    logs.push(LogEntry {
                        level: LogLevel::Warn,
                        message: if zh {
                            format!(
                                "dm-verity 补丁 @0x{:06X} 已是 {}，跳过",
                                entry.offset,
                                dm.arch.patch_mnemonic()
                            )
                        } else {
                            format!(
                                "dm-verity @0x{:06X} already {}, skipped",
                                entry.offset,
                                dm.arch.patch_mnemonic()
                            )
                        },
                    });
                    continue;
                }
                if entry.offset + patch.len() <= out.len() {
                    out[entry.offset..entry.offset + patch.len()].copy_from_slice(patch);
                    applied_dm_verity = true;
                    changed = true;
                    logs.push(LogEntry {
                        level: LogLevel::Ok,
                        message: if zh {
                            format!(
                                "dm-verity 补丁 @0x{:06X}  {} -> {}  ({} · {})",
                                entry.offset,
                                entry.orig_hex,
                                entry.patch_hex,
                                dm.arch.label(),
                                dm.arch.patch_mnemonic()
                            )
                        } else {
                            format!(
                                "dm-verity @0x{:06X}  {} -> {}  ({} · {})",
                                entry.offset,
                                entry.orig_hex,
                                entry.patch_hex,
                                dm.arch.label(),
                                dm.arch.patch_mnemonic()
                            )
                        },
                    });
                }
            }
            if applied_dm_verity {
                logs.push(LogEntry {
                    level: LogLevel::Info,
                    message: if zh {
                        "       已跳过 dm-verity 损坏 5 秒倒计时与超时强制关机".into()
                    } else {
                        "       Skipped dm-verity corruption 5s countdown & forced power-off".into()
                    },
                });
            }
        } else {
            logs.push(LogEntry {
                level: LogLevel::Info,
                message: if zh {
                    "dm-verity 补丁：未检测到高版本 5 秒关机函数（低版本无需处理）".into()
                } else {
                    "dm-verity: no Android 10+ 5s power-off handler found (not needed)".into()
                },
            });
        }
    } else {
        logs.push(LogEntry {
            level: LogLevel::Info,
            message: if zh {
                "dm-verity 补丁：未启用".into()
            } else {
                "dm-verity: disabled".into()
            },
        });
    }

    Ok((
        out,
        ApplyReport {
            applied_a,
            applied_b,
            applied_dm_verity,
            changed,
            cleared_warnings,
            cleared_bytes,
            logs,
        },
    ))
}

// ---------------------------------------------------------------------------
// Verification
// ---------------------------------------------------------------------------

pub fn verify(
    orig: &[u8],
    patched: &[u8],
    expect_patch_a: bool,
    expect_patch_b: bool,
    expect_dm_verity: bool,
) -> VerifyResult {
    let size_same = orig.len() == patched.len();
    let hdr = parse_header(orig);
    let header_ok = if hdr.valid {
        let hdr_check = hdr.hdr_size.min(orig.len()).min(patched.len());
        hdr_check > 0 && orig[..hdr_check] == patched[..hdr_check]
    } else {
        true // Bare LK payload without MTK 0x200 header
    };

    // Diff ranges
    let min_len = orig.len().min(patched.len());
    let mut diffs = Vec::new();
    let mut diff_total_bytes = 0usize;
    let mut start: Option<usize> = None;
    for i in 0..min_len {
        if orig[i] != patched[i] {
            diff_total_bytes += 1;
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(s) = start.take() {
            diffs.push(DiffRange {
                start: s,
                end: i - 1,
                len: i - s,
            });
        }
    }
    if let Some(s) = start {
        diffs.push(DiffRange {
            start: s,
            end: min_len - 1,
            len: min_len - s,
        });
    }

    // Kernel guard params
    let mut guards = BTreeMap::new();
    let mut guards_ok = true;
    for key in GUARD_KEYS {
        let a = count_bytes(orig, key.as_bytes());
        let b = count_bytes(patched, key.as_bytes());
        if a != b {
            guards_ok = false;
        }
        guards.insert(key.to_string(), (a, b));
    }

    let min_off = if hdr.valid { hdr.hdr_size } else { 0 };
    let residual_warnings = find_warnings(patched, min_off).len();

    let (patch_a_checked, patch_a_ok, patch_a_offset, disasm) =
        if let Some(pa) = find_patch_a(orig, min_off) {
            let ok = pa.offset + 12 <= patched.len()
                && patched[pa.offset..pa.offset + 12] == pa.new12;
            let asm = thumb::disasm_block(patched, pa.offset, 3);
            (true, ok, Some(pa.offset), asm)
        } else if let Some((off, _arch)) = find_patched_a(patched, min_off) {
            let asm = thumb::disasm_block(patched, off, 3);
            (true, true, Some(off), asm)
        } else {
            (false, false, None, Vec::new())
        };

    // Verify dm-verity 5s power-off patch if present in original image
    let dm_orig = if hdr.valid {
        dm_verity::find_dm_verity_shutdown(orig, hdr.hdr_size, hdr.data_size as usize)
    } else {
        dm_verity::find_dm_verity_shutdown(orig, 0, orig.len())
    };
    let (dm_verity_checked, dm_verity_ok) = if let Some(ref dm) = dm_orig {
        let patch = dm.arch.patch_bytes();
        let all_ok = !dm.entries.is_empty()
            && dm.entries.iter().all(|e| {
                e.offset + patch.len() <= patched.len()
                    && &patched[e.offset..e.offset + patch.len()] == patch
            });
        (true, all_ok)
    } else {
        (false, false)
    };

    let a_pass = !expect_patch_a || !patch_a_checked || patch_a_ok;
    let b_pass = !expect_patch_b || residual_warnings == 0;
    let dm_pass = !expect_dm_verity || !dm_verity_checked || dm_verity_ok;
    let any_target = patch_a_checked || dm_verity_checked || expect_patch_b;
    let passed = size_same && header_ok && guards_ok && a_pass && b_pass && dm_pass && any_target;

    VerifyResult {
        size_same,
        header_ok,
        guards_ok,
        patch_a_checked,
        patch_a_ok,
        patch_a_offset,
        patch_b_checked: expect_patch_b,
        dm_verity_checked,
        dm_verity_ok,
        passed,
        guards,
        residual_warnings,
        diffs,
        diff_total_bytes,
        md5_orig: md5::md5_hex(orig),
        md5_new: md5::md5_hex(patched),
        disasm,
    }
}

// ---------------------------------------------------------------------------
// File & Path Helpers
// ---------------------------------------------------------------------------

pub fn backup_path(src: &Path) -> PathBuf {
    append_stem_suffix(src, "_original_backup")
}

pub fn patched_path(src: &Path) -> PathBuf {
    append_stem_suffix(src, "_patched")
}

fn append_stem_suffix(src: &Path, suffix: &str) -> PathBuf {
    let parent = src.parent().unwrap_or_else(|| Path::new(""));
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let new_name = match src.extension() {
        Some(ext) => format!("{}{}.{}", stem, suffix, ext.to_string_lossy()),
        None => format!("{}{}", stem, suffix),
    };
    parent.join(new_name)
}

pub fn read_image_safe(path: &Path) -> Result<Vec<u8>, String> {
    let meta = fs::metadata(path).map_err(|e| format!("无法读取文件信息: {}", e))?;
    if !meta.is_file() {
        return Err("目标不是普通文件".into());
    }
    if meta.len() > MAX_IMAGE_SIZE {
        return Err(format!(
            "文件过大（{}），超过安全上限 64 MB",
            format_size(meta.len())
        ));
    }
    fs::read(path).map_err(|e| format!("读取失败: {}", e))
}

/// Write data atomically via a temp file in the same directory so crashes never corrupt images.
pub fn write_file_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    let tmp_name = format!(
        "{}.lktool.tmp",
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "out".into())
    );
    let tmp_path = path.with_file_name(tmp_name);

    {
        let mut f = File::create(&tmp_path).map_err(|e| format!("创建临时文件失败: {}", e))?;
        f.write_all(data)
            .map_err(|e| format!("写入失败: {}", e))?;
        f.sync_all().map_err(|e| format!("刷盘失败: {}", e))?;
    }

    #[cfg(windows)]
    {
        if path.exists() {
            // Replace existing cleanly on Windows
            if let Err(e) = fs::rename(&tmp_path, path) {
                let _ = fs::remove_file(path);
                fs::rename(&tmp_path, path).map_err(|e2| {
                    let _ = fs::remove_file(&tmp_path);
                    format!("替换目标文件失败: {} / {}", e, e2)
                })?;
            }
            return Ok(());
        }
    }

    fs::rename(&tmp_path, path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!("重命名目标文件失败: {}", e)
    })
}

pub fn files_identical(a: &Path, b: &Path) -> bool {
    let (Ok(ma), Ok(mb)) = (fs::metadata(a), fs::metadata(b)) else {
        return false;
    };
    if !ma.is_file() || !mb.is_file() || ma.len() != mb.len() || ma.len() > MAX_IMAGE_SIZE {
        return false;
    }
    match (fs::read(a), fs::read(b)) {
        (Ok(da), Ok(db)) => da == db,
        _ => false,
    }
}

pub fn pick_verify_target(src: &Path) -> Option<PathBuf> {
    let bak = backup_path(src);
    let pat = patched_path(src);
    let has_pat = pat.is_file();
    let has_src = src.is_file();
    let src_changed = has_src && bak.is_file() && !files_identical(&bak, src);

    if has_pat && src_changed {
        let mt_src = fs::metadata(src)
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        let mt_pat = fs::metadata(&pat)
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        return Some(if mt_src > mt_pat {
            src.to_path_buf()
        } else {
            pat
        });
    }
    if has_pat {
        return Some(pat);
    }
    if has_src {
        return Some(src.to_path_buf());
    }
    None
}

fn is_generated_output(name_lower: &str) -> bool {
    name_lower.contains("_original_backup")
        || name_lower.contains("_patched")
        || name_lower.ends_with(".tmp")
}

fn lk_priority_rank(name_lower: &str) -> usize {
    const PRIORITY: [&str; 8] = [
        "lk.img", "lk2.img", "lk_a.img", "lk_b.img",
        "lk.bin", "lk2.bin", "lk_a.bin", "lk_b.bin",
    ];
    PRIORITY
        .iter()
        .position(|&p| p == name_lower)
        .unwrap_or(100)
}

/// Detect `lk` / `lk2` / `lk_a` / `lk_b` / `lk*.img|bin` in a folder,
/// strictly excluding `*_original_backup.*`, `*_patched.*`, and `*.tmp`.
pub fn detect_lk_files(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<(usize, String, PathBuf)> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let low = name.to_ascii_lowercase();
        if !low.starts_with("lk") {
            continue;
        }
        if !(low.ends_with(".img") || low.ends_with(".bin")) {
            continue;
        }
        if is_generated_output(&low) {
            continue;
        }
        found.push((lk_priority_rank(&low), low, path));
    }

    found.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().map(|(_, _, p)| p).collect()
}

pub fn inspect_file(path: &Path) -> DetectedFile {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let has_backup = backup_path(path).is_file();
    let has_patched = patched_path(path).is_file();

    match read_image_safe(path) {
        Ok(data) => DetectedFile {
            path: path.to_string_lossy().into_owned(),
            name,
            size,
            has_backup,
            has_patched,
            scan: Some(scan(&data)),
            error: None,
        },
        Err(err) => DetectedFile {
            path: path.to_string_lossy().into_owned(),
            name,
            size,
            has_backup,
            has_patched,
            scan: None,
            error: Some(err),
        },
    }
}

pub fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

#[cfg(test)]
mod tests;
