//! High-version (Android 10+) MTK LK dm-verity corruption 5-second auto power-off patcher.
//!
//! Locates the LK function that displays "dm-verity corruption ... Or, device will power off in %ds"
//! and forces power-off after 5s if the power button is not pressed.
//! Rewrites its entry instruction to immediate return (`bx lr` on ARM32 Thumb, `ret` on ARM64),
//! equivalent to immediately pressing power to continue booting.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const DM_PATCH_ARM32: [u8; 2] = [0x70, 0x47]; // bx lr (Thumb)
pub const DM_PATCH_ARM64: [u8; 4] = [0xC0, 0x03, 0x5F, 0xD6]; // ret (AArch64)

const PAT_VERITY: [&[u8]; 3] = [b"dm-verity", b"device is corrupt", b"corrupt"];
const PAT_POWER: [&[u8]; 4] = [
    b"power off in",
    b"will power off",
    b"poweroff in",
    b"power off after",
];
const PAT_BUTTON: [&[u8]; 2] = [b"press power button", b"power button to continue"];

const KIND_VERITY: u8 = 1 << 0;
const KIND_POWER: u8 = 1 << 1;
const KIND_BUTTON: u8 = 1 << 2;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CpuArch {
    Arm32,
    Arm64,
}

impl CpuArch {
    pub fn label(self) -> &'static str {
        match self {
            CpuArch::Arm32 => "ARM32 (Thumb)",
            CpuArch::Arm64 => "ARM64 (AArch64)",
        }
    }

    pub fn patch_bytes(self) -> &'static [u8] {
        match self {
            CpuArch::Arm32 => &DM_PATCH_ARM32,
            CpuArch::Arm64 => &DM_PATCH_ARM64,
        }
    }

    pub fn patch_mnemonic(self) -> &'static str {
        match self {
            CpuArch::Arm32 => "bx lr",
            CpuArch::Arm64 => "ret",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DmVerityEntry {
    /// File offset (payload_off + payload_entry).
    pub offset: usize,
    /// Offset relative to LK payload start.
    pub payload_offset: usize,
    pub already_patched: bool,
    pub orig_hex: String,
    pub patch_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DmVerityInfo {
    pub arch: CpuArch,
    pub payload_offset: usize,
    pub entries: Vec<DmVerityEntry>,
    pub all_patched: bool,
}

#[inline]
fn rd_u16(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

#[inline]
fn rd_u32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

fn hex_upper(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn find_strings(payload: &[u8]) -> HashMap<usize, u8> {
    let lower: Vec<u8> = payload.iter().map(|b| b.to_ascii_lowercase()).collect();
    let mut found: HashMap<usize, u8> = HashMap::new();

    let groups: [(u8, &[&[u8]]); 3] = [
        (KIND_VERITY, &PAT_VERITY),
        (KIND_POWER, &PAT_POWER),
        (KIND_BUTTON, &PAT_BUTTON),
    ];

    for (kind, pats) in groups {
        for pat in pats {
            let plen = pat.len();
            if plen == 0 || plen > lower.len() {
                continue;
            }
            let first = pat[0];
            let limit = lower.len() - plen;
            let mut i = 0;
            while i <= limit {
                if lower[i] == first && &lower[i..i + plen] == *pat {
                    // Walk back to start of the enclosing NUL-terminated C string
                    let start = payload[..i]
                        .iter()
                        .rposition(|&b| b == 0)
                        .map(|p| p + 1)
                        .unwrap_or(0);
                    *found.entry(start).or_insert(0) |= kind;
                    i += plen;
                } else {
                    i += 1;
                }
            }
        }
    }

    found
}

fn scan_refs_arm32(payload: &[u8], targets: &HashSet<usize>) -> Vec<(usize, usize)> {
    let mut res = Vec::new();
    let n = payload.len();
    if n < 16 {
        return res;
    }

    let mut a = 0usize;
    while a + 16 <= n {
        let h = rd_u16(payload, a);
        if (h & 0xF800) == 0x4800 {
            // LDR Rt, [PC, #imm8*4]
            let rt = (h >> 8) & 7;
            let imm = usize::from(h & 0xFF) * 4;
            let pool = ((a + 4) & !3) + imm;
            if pool + 4 <= n {
                let v = rd_u32(payload, pool) as i32 as i64;
                for k in [2usize, 4, 6, 8] {
                    if a + k + 2 > n {
                        break;
                    }
                    let h2 = rd_u16(payload, a + k);
                    // ADD (register) T2: Rdn = Rdn + PC (Rm = 15)
                    if (h2 & 0xFF00) == 0x4400 && ((h2 >> 3) & 0xF) == 0xF && (h2 & 7) == rt {
                        let tgt_i = v + (a + k) as i64 + 4;
                        if tgt_i >= 0 && targets.contains(&(tgt_i as usize)) {
                            res.push((a, tgt_i as usize));
                        }
                    }
                }
            }
        } else if (h & 0xF800) == 0xA000 {
            // ADR Rd, label
            let imm = usize::from(h & 0xFF) * 4;
            let tgt = ((a + 4) & !3) + imm;
            if targets.contains(&tgt) {
                res.push((a, tgt));
            }
        }
        a += 2;
    }
    res
}

fn scan_refs_arm64(payload: &[u8], targets: &HashSet<usize>) -> Vec<(usize, usize)> {
    let mut res = Vec::new();
    let n = payload.len();
    if n < 24 {
        return res;
    }

    let mut a = 0usize;
    while a + 24 <= n {
        let w = rd_u32(payload, a);
        if (w & 0x9F00_0000) == 0x9000_0000 {
            // ADRP
            let immlo = ((w >> 29) & 3) as i64;
            let immhi = ((w >> 5) & 0x7FFFF) as i64;
            let mut imm = (immhi << 2) | immlo;
            if (imm & (1 << 20)) != 0 {
                imm -= 1 << 21;
            }
            let page = ((a & !0xFFF) as i64) + (imm << 12);
            let rd = w & 0x1F;
            for k in 1..6usize {
                if a + 4 * k + 4 > n {
                    break;
                }
                let w2 = rd_u32(payload, a + 4 * k);
                if (w2 & 0xFF80_0000) == 0x9100_0000 {
                    let rn = (w2 >> 5) & 0x1F;
                    if rn != rd {
                        continue;
                    }
                    let mut imm12 = ((w2 >> 10) & 0xFFF) as i64;
                    if ((w2 >> 22) & 1) != 0 {
                        imm12 <<= 12;
                    }
                    let tgt = page + imm12;
                    if tgt >= 0 && targets.contains(&(tgt as usize)) {
                        res.push((a, tgt as usize));
                    }
                }
            }
        } else if (w & 0x9F00_0000) == 0x1000_0000 {
            // ADR
            let immlo = ((w >> 29) & 3) as i64;
            let immhi = ((w >> 5) & 0x7FFFF) as i64;
            let mut imm = (immhi << 2) | immlo;
            if (imm & (1 << 20)) != 0 {
                imm -= 1 << 21;
            }
            let tgt = (a as i64) + imm;
            if tgt >= 0 && targets.contains(&(tgt as usize)) {
                res.push((a, tgt as usize));
            }
        }
        a += 4;
    }
    res
}

fn bl_targets_arm32(payload: &[u8]) -> Vec<usize> {
    let mut set = HashSet::new();
    let n = payload.len();
    let mut a = 0usize;
    while a + 4 <= n {
        let h1 = rd_u16(payload, a);
        if (h1 & 0xF800) == 0xF000 {
            let h2 = rd_u16(payload, a + 2);
            if (h2 & 0xD000) == 0xD000 {
                let s = ((h1 >> 10) & 1) as i32;
                let imm10 = (h1 & 0x3FF) as i32;
                let j1 = ((h2 >> 13) & 1) as i32;
                let j2 = ((h2 >> 11) & 1) as i32;
                let i1 = 1 - (j1 ^ s);
                let i2 = 1 - (j2 ^ s);
                let mut imm = (s << 24)
                    | (i1 << 23)
                    | (i2 << 22)
                    | (imm10 << 12)
                    | (((h2 & 0x7FF) as i32) << 1);
                if (imm & (1 << 24)) != 0 {
                    imm -= 1 << 25;
                }
                let tgt = (a as i64) + 4 + (imm as i64);
                if tgt >= 0 && (tgt as usize) < n && ((tgt as usize) & 1) == 0 {
                    set.insert(tgt as usize);
                }
            }
        }
        a += 2;
    }
    let mut out: Vec<usize> = set.into_iter().collect();
    out.sort_unstable();
    out
}

fn bl_targets_arm64(payload: &[u8]) -> Vec<usize> {
    let mut set = HashSet::new();
    let n = payload.len();
    let mut a = 0usize;
    while a + 4 <= n {
        let w = rd_u32(payload, a);
        if (w & 0xFC00_0000) == 0x9400_0000 {
            let mut imm = (w & 0x03FF_FFFF) as i64;
            if (imm & (1 << 25)) != 0 {
                imm -= 1 << 26;
            }
            let tgt = (a as i64) + imm * 4;
            if tgt >= 0 && (tgt as usize) < n && ((tgt as usize) & 3) == 0 {
                set.insert(tgt as usize);
            }
        }
        a += 4;
    }
    let mut out: Vec<usize> = set.into_iter().collect();
    out.sort_unstable();
    out
}

fn thumb_reaches(payload: &[u8], entry: usize, ref_off: usize) -> bool {
    let mut a = entry;
    let n = payload.len();
    let mut steps = 0usize;
    while a < ref_off {
        if a + 2 > n {
            return false;
        }
        let h = rd_u16(payload, a);
        let size = if h >= 0xE800 { 4 } else { 2 };
        if a + size > ref_off {
            return false;
        }
        a += size;
        steps += 1;
        if steps > 2000 {
            return false;
        }
    }
    a == ref_off
}

fn is_thumb_push_lr(payload: &[u8], e: usize) -> bool {
    if e + 2 > payload.len() {
        return false;
    }
    let h = rd_u16(payload, e);
    if (h & 0xFF00) == 0xB500 {
        return true; // push {..., lr}
    }
    if h == 0xE92D && e + 4 <= payload.len() && (rd_u16(payload, e + 2) & 0x4000) != 0 {
        return true; // push.w {..., lr}
    }
    false
}

fn is_aarch64_prologue(payload: &[u8], e: usize) -> bool {
    if e + 4 > payload.len() {
        return false;
    }
    let w = rd_u32(payload, e);
    // stp x29, x30, [sp, #-N]!
    if (w & 0xFFC0_0000) == 0xA980_0000
        && (w & 0x1F) == 29
        && ((w >> 10) & 0x1F) == 30
        && ((w >> 5) & 0x1F) == 31
    {
        return true;
    }
    // sub sp, sp, #imm
    if (w & 0xFF80_03FF) == 0xD100_03FF {
        return true;
    }
    // pacibsp / bti c / str x30, [sp, #-N]!
    if matches!(w, 0xD503_233F | 0xD503_245F | 0xD503_237F) {
        return true;
    }
    if (w & 0xFFC0_03FF) == 0xF800_03FF {
        return true;
    }
    false
}

fn find_entry_arm32(payload: &[u8], ref_off: usize, bl_sorted: &[usize]) -> Option<usize> {
    let idx = bl_sorted.partition_point(|&e| e < ref_off);
    for max_span in [0x600usize, 0x2000] {
        for &e in bl_sorted[..idx].iter().rev() {
            if ref_off - e > max_span {
                break;
            }
            let head_ok = is_thumb_push_lr(payload, e)
                || (e + 2 <= payload.len() && payload[e..e + 2] == DM_PATCH_ARM32);
            if head_ok && thumb_reaches(payload, e, ref_off) {
                return Some(e);
            }
        }
    }
    None
}

fn find_entry_arm64(payload: &[u8], ref_off: usize, bl_sorted: &[usize]) -> Option<usize> {
    let idx = bl_sorted.partition_point(|&e| e < ref_off);
    for max_span in [0x600usize, 0x2000] {
        for &e in bl_sorted[..idx].iter().rev() {
            if ref_off - e > max_span {
                break;
            }
            let head_ok = is_aarch64_prologue(payload, e)
                || (e + 4 <= payload.len() && payload[e..e + 4] == DM_PATCH_ARM64);
            if head_ok {
                return Some(e);
            }
        }
    }
    None
}

fn resolve_entries_for_arch(
    arch: CpuArch,
    payload: &[u8],
    payload_offset: usize,
    refs: &[(usize, usize)],
    p_targets: &HashSet<usize>,
    v_targets: &HashSet<usize>,
) -> Vec<DmVerityEntry> {
    if !refs.iter().any(|(_, t)| p_targets.contains(t)) {
        return Vec::new();
    }

    let bl_sorted = match arch {
        CpuArch::Arm32 => bl_targets_arm32(payload),
        CpuArch::Arm64 => bl_targets_arm64(payload),
    };

    let mut found_entries: BTreeMap<usize, ()> = BTreeMap::new();
    for &(a, tgt) in refs {
        if !p_targets.contains(&tgt) {
            continue;
        }
        // Require a companion verity/button string reference within 0x400 bytes
        let has_companion = refs
            .iter()
            .any(|&(ra, rt)| rt != tgt && ra.abs_diff(a) <= 0x400 && v_targets.contains(&rt));
        if !has_companion {
            continue;
        }
        let entry = match arch {
            CpuArch::Arm32 => find_entry_arm32(payload, a, &bl_sorted),
            CpuArch::Arm64 => find_entry_arm64(payload, a, &bl_sorted),
        };
        if let Some(e) = entry {
            found_entries.insert(e, ());
        }
    }

    let patch = arch.patch_bytes();
    found_entries
        .into_keys()
        .filter_map(|e| {
            if e + patch.len() > payload.len() {
                return None;
            }
            let cur = &payload[e..e + patch.len()];
            Some(DmVerityEntry {
                offset: payload_offset + e,
                payload_offset: e,
                already_patched: cur == patch,
                orig_hex: hex_upper(cur),
                patch_hex: hex_upper(patch),
            })
        })
        .collect()
}

/// Detect the Android 10+ dm-verity 5-second power-off warning function inside an LK payload.
pub fn find_dm_verity_shutdown(
    data: &[u8],
    payload_offset: usize,
    payload_size: usize,
) -> Option<DmVerityInfo> {
    if payload_offset >= data.len() {
        return None;
    }
    let avail = data.len() - payload_offset;
    let effective_size = if payload_size == 0 || payload_size > avail {
        avail
    } else {
        payload_size
    };
    let payload = &data[payload_offset..payload_offset + effective_size];
    if payload.len() < 64 {
        return None;
    }

    let strings = find_strings(payload);
    if strings.is_empty() {
        return None;
    }

    let p_targets: HashSet<usize> = strings
        .iter()
        .filter(|(_, &k)| (k & KIND_POWER) != 0)
        .map(|(&off, _)| off)
        .collect();
    if p_targets.is_empty() {
        return None;
    }

    let v_targets: HashSet<usize> = strings
        .iter()
        .filter(|(_, &k)| (k & (KIND_VERITY | KIND_BUTTON)) != 0)
        .map(|(&off, _)| off)
        .collect();
    if v_targets.is_empty() {
        return None;
    }

    let all_targets: HashSet<usize> = strings.keys().copied().collect();

    // Evaluate both ARM32 and ARM64 and pick the first that resolves verified entry points
    let refs32 = scan_refs_arm32(payload, &all_targets);
    let entries32 = resolve_entries_for_arch(
        CpuArch::Arm32,
        payload,
        payload_offset,
        &refs32,
        &p_targets,
        &v_targets,
    );
    if !entries32.is_empty() {
        let all_patched = entries32.iter().all(|e| e.already_patched);
        return Some(DmVerityInfo {
            arch: CpuArch::Arm32,
            payload_offset,
            entries: entries32,
            all_patched,
        });
    }

    let refs64 = scan_refs_arm64(payload, &all_targets);
    let entries64 = resolve_entries_for_arch(
        CpuArch::Arm64,
        payload,
        payload_offset,
        &refs64,
        &p_targets,
        &v_targets,
    );
    if !entries64.is_empty() {
        let all_patched = entries64.iter().all(|e| e.already_patched);
        return Some(DmVerityInfo {
            arch: CpuArch::Arm64,
            payload_offset,
            entries: entries64,
            all_patched,
        });
    }

    None
}
