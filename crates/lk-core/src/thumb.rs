//! Built-in ARM Thumb-16/32 disassembler for LK patch site verification.
//! Eliminates any dependency on Capstone while producing accurate assembly listings.

use serde::{Deserialize, Serialize};

const REG_NAME: [&str; 16] = [
    "r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7",
    "r8", "r9", "r10", "r11", "ip", "sp", "lr", "pc",
];

const COND_NAME: [&str; 16] = [
    "eq", "ne", "cs", "cc", "mi", "pl", "vs", "vc",
    "hi", "ls", "ge", "lt", "gt", "le", "al", "nv",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ThumbInsn {
    pub address: u32,
    pub bytes_hex: String,
    pub mnemonic: String,
    pub operands: String,
    pub formatted: String,
}

fn format_reglist(mask: u16, extra: Option<&str>) -> String {
    let mut regs = Vec::new();
    for r in 0..8 {
        if (mask & (1 << r)) != 0 {
            regs.push(REG_NAME[r]);
        }
    }
    if let Some(ex) = extra {
        regs.push(ex);
    }
    format!("{{{}}}", regs.join(", "))
}

fn sign_extend(val: u32, bits: u32) -> i32 {
    let shift = 32 - bits;
    ((val << shift) as i32) >> shift
}

fn is_thumb32_prefix(hw: u16) -> bool {
    matches!(hw >> 11, 0x1d | 0x1e | 0x1f)
}

/// Disassemble a single Thumb instruction starting at `offset`.
/// Returns `Some((ThumbInsn, instruction_byte_len))` or `None` if out of bounds.
pub fn disasm_one(data: &[u8], offset: usize) -> Option<(ThumbInsn, usize)> {
    if offset + 2 > data.len() {
        return None;
    }

    let hw1 = u16::from_le_bytes([data[offset], data[offset + 1]]);
    let addr = offset as u32;

    if is_thumb32_prefix(hw1) && offset + 4 <= data.len() {
        let hw2 = u16::from_le_bytes([data[offset + 2], data[offset + 3]]);
        let bytes_hex = format!(
            "{:02X} {:02X} {:02X} {:02X}",
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3]
        );

        let (mnemonic, operands) = if (hw1 & 0xf800) == 0xf000 && (hw2 & 0x8000) != 0 {
            let s = u32::from((hw1 >> 10) & 1);
            let j1 = u32::from((hw2 >> 13) & 1);
            let j2 = u32::from((hw2 >> 11) & 1);
            let i1 = (!(j1 ^ s)) & 1;
            let i2 = (!(j2 ^ s)) & 1;
            let imm10 = u32::from(hw1 & 0x03ff);
            let imm11 = u32::from(hw2 & 0x07ff);
            let off25 = (s << 24) | (i1 << 23) | (i2 << 22) | (imm10 << 12) | (imm11 << 1);
            let rel = sign_extend(off25, 25);
            let target = (addr.wrapping_add(4) as i32).wrapping_add(rel) as u32;

            match hw2 & 0xd000 {
                0xd000 => ("bl".to_string(), format!("#0x{:x}", target)),
                0xc000 => ("blx".to_string(), format!("#0x{:x}", target & !3)),
                0x9000 => ("b.w".to_string(), format!("#0x{:x}", target)),
                _ => (".inst.w".to_string(), format!("0x{:04x}{:04x}", hw1, hw2)),
            }
        } else {
            (".inst.w".to_string(), format!("0x{:04x}{:04x}", hw1, hw2))
        };

        let formatted = format!("{:06X}  {:11}  {:<8} {}", addr, bytes_hex, mnemonic, operands);
        return Some((
            ThumbInsn {
                address: addr,
                bytes_hex,
                mnemonic,
                operands,
                formatted,
            },
            4,
        ));
    }

    let bytes_hex = format!("{:02X} {:02X}", data[offset], data[offset + 1]);
    let (mnemonic, operands): (String, String) = if (hw1 & 0xe000) == 0x0000 {
        let op = (hw1 >> 11) & 3;
        let rd = (hw1 & 7) as usize;
        let rm = ((hw1 >> 3) & 7) as usize;
        if op < 3 {
            let imm5 = (hw1 >> 6) & 0x1f;
            if op == 0 && imm5 == 0 {
                ("movs".into(), format!("{}, {}", REG_NAME[rd], REG_NAME[rm]))
            } else {
                let mn = ["lsls", "lsrs", "asrs"][op as usize];
                (mn.into(), format!("{}, {}, #{}", REG_NAME[rd], REG_NAME[rm], imm5))
            }
        } else {
            let sub_op = (hw1 >> 9) & 3;
            let rn_imm = ((hw1 >> 6) & 7) as usize;
            let mn = if (sub_op & 1) != 0 { "subs" } else { "adds" };
            let ops = if (sub_op & 2) != 0 {
                format!("{}, {}, #{}", REG_NAME[rd], REG_NAME[rm], rn_imm)
            } else {
                format!("{}, {}, {}", REG_NAME[rd], REG_NAME[rm], REG_NAME[rn_imm])
            };
            (mn.into(), ops)
        }
    } else if (hw1 & 0xe000) == 0x2000 {
        let mn = ["movs", "cmp", "adds", "subs"][((hw1 >> 11) & 3) as usize];
        let rn = ((hw1 >> 8) & 7) as usize;
        let imm8 = hw1 & 0xff;
        (mn.into(), format!("{}, #{}", REG_NAME[rn], imm8))
    } else if (hw1 & 0xfc00) == 0x4000 {
        const DP: [&str; 16] = [
            "ands", "eors", "lsls", "lsrs", "asrs", "adcs", "sbcs", "rors",
            "tst", "rsbs", "cmp", "cmn", "orrs", "muls", "bics", "mvns",
        ];
        let op = ((hw1 >> 6) & 0xf) as usize;
        let rd = (hw1 & 7) as usize;
        let rm = ((hw1 >> 3) & 7) as usize;
        let ops = if op == 9 {
            format!("{}, {}, #0", REG_NAME[rd], REG_NAME[rm])
        } else {
            format!("{}, {}", REG_NAME[rd], REG_NAME[rm])
        };
        (DP[op].into(), ops)
    } else if (hw1 & 0xfc00) == 0x4400 {
        let op = (hw1 >> 8) & 3;
        let rm = ((hw1 >> 3) & 0xf) as usize;
        let rd = ((hw1 & 7) | ((hw1 >> 4) & 8)) as usize;
        if op == 3 {
            let mn = if (hw1 & 0x80) != 0 { "blx" } else { "bx" };
            (mn.into(), REG_NAME[rm].into())
        } else {
            let mn = ["add", "cmp", "mov"][op as usize];
            (mn.into(), format!("{}, {}", REG_NAME[rd], REG_NAME[rm]))
        }
    } else if (hw1 & 0xf800) == 0x4800 {
        let rt = ((hw1 >> 8) & 7) as usize;
        let imm = u32::from(hw1 & 0xff) * 4;
        ("ldr".into(), format!("{}, [pc, #0x{:x}]", REG_NAME[rt], imm))
    } else if (hw1 & 0xf000) == 0x5000 {
        const LS: [&str; 8] = ["str", "strh", "strb", "ldrsb", "ldr", "ldrh", "ldrb", "ldrsh"];
        let op = ((hw1 >> 9) & 7) as usize;
        let rt = (hw1 & 7) as usize;
        let rn = ((hw1 >> 3) & 7) as usize;
        let rm = ((hw1 >> 6) & 7) as usize;
        (LS[op].into(), format!("{}, [{}, {}]", REG_NAME[rt], REG_NAME[rn], REG_NAME[rm]))
    } else if (hw1 & 0xe000) == 0x6000 {
        let is_byte = (hw1 & 0x1000) != 0;
        let is_load = (hw1 & 0x0800) != 0;
        let imm5 = u32::from((hw1 >> 6) & 0x1f);
        let rn = ((hw1 >> 3) & 7) as usize;
        let rt = (hw1 & 7) as usize;
        let off = if is_byte { imm5 } else { imm5 * 4 };
        let mn = format!("{}{}", if is_load { "ldr" } else { "str" }, if is_byte { "b" } else { "" });
        let ops = if off == 0 {
            format!("{}, [{}]", REG_NAME[rt], REG_NAME[rn])
        } else {
            format!("{}, [{}, #0x{:x}]", REG_NAME[rt], REG_NAME[rn], off)
        };
        (mn, ops)
    } else if (hw1 & 0xf000) == 0x8000 {
        let is_load = (hw1 & 0x0800) != 0;
        let off = u32::from((hw1 >> 6) & 0x1f) * 2;
        let rn = ((hw1 >> 3) & 7) as usize;
        let rt = (hw1 & 7) as usize;
        let mn = if is_load { "ldrh" } else { "strh" };
        let ops = if off == 0 {
            format!("{}, [{}]", REG_NAME[rt], REG_NAME[rn])
        } else {
            format!("{}, [{}, #0x{:x}]", REG_NAME[rt], REG_NAME[rn], off)
        };
        (mn.into(), ops)
    } else if (hw1 & 0xf000) == 0x9000 {
        let is_load = (hw1 & 0x0800) != 0;
        let rt = ((hw1 >> 8) & 7) as usize;
        let off = u32::from(hw1 & 0xff) * 4;
        let mn = if is_load { "ldr" } else { "str" };
        let ops = if off == 0 {
            format!("{}, [sp]", REG_NAME[rt])
        } else {
            format!("{}, [sp, #0x{:x}]", REG_NAME[rt], off)
        };
        (mn.into(), ops)
    } else if (hw1 & 0xfe00) == 0xb400 {
        let extra = if (hw1 & 0x0100) != 0 { Some("lr") } else { None };
        ("push".into(), format_reglist(hw1 & 0xff, extra))
    } else if (hw1 & 0xfe00) == 0xbc00 {
        let extra = if (hw1 & 0x0100) != 0 { Some("pc") } else { None };
        ("pop".into(), format_reglist(hw1 & 0xff, extra))
    } else if hw1 == 0xbf00 {
        ("nop".into(), String::new())
    } else if (hw1 & 0xf500) == 0xb100 {
        let nz = (hw1 & 0x0800) != 0;
        let i_bit = u32::from((hw1 >> 9) & 1);
        let imm5 = u32::from((hw1 >> 3) & 0x1f);
        let off = (i_bit << 6) | (imm5 << 1);
        let rn = (hw1 & 7) as usize;
        let mn = if nz { "cbnz" } else { "cbz" };
        (mn.into(), format!("{}, #0x{:x}", REG_NAME[rn], addr.wrapping_add(4 + off)))
    } else if (hw1 & 0xff00) == 0xb000 {
        let is_sub = (hw1 & 0x80) != 0;
        let imm = u32::from(hw1 & 0x7f) * 4;
        let mn = if is_sub { "sub" } else { "add" };
        (mn.into(), format!("sp, #0x{:x}", imm))
    } else if (hw1 & 0xf000) == 0xd000 && ((hw1 >> 8) & 0xf) < 14 {
        let cond = ((hw1 >> 8) & 0xf) as usize;
        let rel = sign_extend(u32::from(hw1 & 0xff) << 1, 9);
        let target = (addr.wrapping_add(4) as i32).wrapping_add(rel) as u32;
        (format!("b{}", COND_NAME[cond]), format!("#0x{:x}", target))
    } else if (hw1 & 0xf800) == 0xe000 {
        let rel = sign_extend(u32::from(hw1 & 0x7ff) << 1, 12);
        let target = (addr.wrapping_add(4) as i32).wrapping_add(rel) as u32;
        ("b".into(), format!("#0x{:x}", target))
    } else {
        (".inst.n".into(), format!("0x{:04x}", hw1))
    };

    let formatted = if operands.is_empty() {
        format!("{:06X}  {:11}  {}", addr, bytes_hex, mnemonic)
    } else {
        format!("{:06X}  {:11}  {:<8} {}", addr, bytes_hex, mnemonic, operands)
    };

    Some((
        ThumbInsn {
            address: addr,
            bytes_hex,
            mnemonic,
            operands,
            formatted,
        },
        2,
    ))
}

/// Disassemble up to `count` instructions starting at `offset`.
pub fn disasm_block(data: &[u8], offset: usize, count: usize) -> Vec<ThumbInsn> {
    let mut out = Vec::with_capacity(count);
    let mut cur = offset;
    while out.len() < count {
        match disasm_one(data, cur) {
            Some((insn, step)) => {
                cur += step;
                out.push(insn);
            }
            None => break,
        }
    }
    out
}
