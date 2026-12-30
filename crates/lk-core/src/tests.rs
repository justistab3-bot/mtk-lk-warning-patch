use super::*;
use std::env;

fn wr_le32(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn make_fake_lk(img_size: usize, a10plus: bool) -> (Vec<u8>, usize) {
    let mut buf = vec![0u8; img_size];

    wr_le32(&mut buf, 0x00, MAGIC);
    wr_le32(&mut buf, 0x04, (img_size - 0x400) as u32);
    buf[0x08..0x0B].copy_from_slice(b"lk\0");
    wr_le32(&mut buf, 0x30, EXT_MAGIC);
    wr_le32(&mut buf, 0x34, DEFAULT_HDR_SIZE as u32);

    let p_off = 0x3538;
    let pre_a10 = [0x08, 0xB5, 0x0A, 0x4B, 0x7B, 0x44, 0x1B, 0x68, 0x1B, 0x68, 0x01, 0x2B];
    let a10_plus = [0x08, 0xB5, 0x0C, 0x4B, 0x7B, 0x44, 0x1B, 0x68, 0x1B, 0x68, 0x02, 0x2B];
    buf[p_off..p_off + 12].copy_from_slice(if a10plus { &a10_plus } else { &pre_a10 });

    // Place kernel guard strings BEFORE, BETWEEN, and AFTER warnings
    let strings = [
        "androidboot.verifiedbootstate=orange",
        "Orange State\n\n",
        "CRITICAL_LK_FORMAT_STRING_%s_%d",
        "androidboot.veritymode=enforcing",
        "Your device has been unlocked and can't be trusted\n",
        "Your device will boot in 5 seconds\n",
        "MTK_DISPLAY_INIT_OK",
        "Red State\n",
        "Your device has failed verification and may not\n",
        "work properly.\n",
        "androidboot.atm=disabled",
    ];

    let mut cur = 0x8000;
    for s in strings {
        let bytes = s.as_bytes();
        buf[cur..cur + bytes.len()].copy_from_slice(bytes);
        buf[cur + bytes.len()] = 0;
        cur += ((bytes.len() + 1) + 3) & !3;
    }

    (buf, p_off)
}

#[test]
fn test_md5_rfc1321_vectors() {
    assert_eq!(md5::md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
    assert_eq!(md5::md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
    assert_eq!(
        md5::md5_hex(b"message digest"),
        "f96b697d7cb7938d525a2f31aaf161d0"
    );
}

#[test]
fn test_thumb_disasm_before_and_after() {
    let orig = [0x08, 0xB5, 0x0A, 0x4B, 0x7B, 0x44, 0x1B, 0x68, 0x1B, 0x68, 0x01, 0x2B];
    let insns = thumb::disasm_block(&orig, 0, 6);
    assert_eq!(insns.len(), 6);
    assert_eq!((insns[0].mnemonic.as_str(), insns[0].operands.as_str()), ("push", "{r3, lr}"));
    assert_eq!((insns[1].mnemonic.as_str(), insns[1].operands.as_str()), ("ldr", "r3, [pc, #0x28]"));
    assert_eq!((insns[2].mnemonic.as_str(), insns[2].operands.as_str()), ("add", "r3, pc"));
    assert_eq!((insns[3].mnemonic.as_str(), insns[3].operands.as_str()), ("ldr", "r3, [r3]"));
    assert_eq!((insns[4].mnemonic.as_str(), insns[4].operands.as_str()), ("ldr", "r3, [r3]"));
    assert_eq!((insns[5].mnemonic.as_str(), insns[5].operands.as_str()), ("cmp", "r3, #1"));

    let patched = [0x08, 0xB5, 0x00, 0x20, 0x08, 0xBD];
    let insns = thumb::disasm_block(&patched, 0, 3);
    assert_eq!(insns.len(), 3);
    assert_eq!((insns[0].mnemonic.as_str(), insns[0].operands.as_str()), ("push", "{r3, lr}"));
    assert_eq!((insns[1].mnemonic.as_str(), insns[1].operands.as_str()), ("movs", "r0, #0"));
    assert_eq!((insns[2].mnemonic.as_str(), insns[2].operands.as_str()), ("pop", "{r3, pc}"));
}

#[test]
fn test_header_and_fit_classification() {
    assert_eq!(scan(b"").fit, FitStatus::EmptyFile);
    assert_eq!(scan(&vec![0u8; 4096]).fit, FitStatus::AllZero);
    assert_eq!(scan(&vec![0xAAu8; 4096]).fit, FitStatus::BadMagic);

    let mut no_sig = vec![0u8; 4096];
    wr_le32(&mut no_sig, 0x00, MAGIC);
    wr_le32(&mut no_sig, 0x04, 2048);
    let long_name = b"lk_main_long_name_v2\0";
    no_sig[0x08..0x08 + long_name.len()].copy_from_slice(long_name);
    let s = scan(&no_sig);
    assert!(s.header.valid);
    assert_eq!(s.header.name, "lk_main_long_name_v2");
    assert!(s.header.name_is_lk);
    assert_eq!(s.fit, FitStatus::NoSignature);
    assert!(!s.fit_ok);
}

#[test]
fn test_regression_no_false_already_patched() {
    // An unsupported LK image containing a generic `push {r3,lr}; movs r0,#0; pop {r3,pc}`
    // stub MUST NOT be falsely classified as AlreadyPatched.
    let mut img = vec![0u8; 8192];
    wr_le32(&mut img, 0x00, MAGIC);
    wr_le32(&mut img, 0x04, 4096);
    img[0x08..0x0B].copy_from_slice(b"lk\0");
    img[0x1000..0x1006].copy_from_slice(&PATCH_A_LEAD);

    let s = scan(&img);
    assert!(!s.already_patched);
    assert_eq!(s.fit, FitStatus::NoSignature);
    assert!(!s.fit_ok);

    // Exact 12-byte patched dispatcher signature MUST be detected cleanly.
    img[0x1200..0x120C].copy_from_slice(&PATCHED_A10PLUS);
    let s2 = scan(&img);
    assert!(s2.already_patched);
    assert_eq!(s2.patched_offset, Some(0x1200));
    assert_eq!(s2.patched_arch, Arch::A10Plus);
    assert_eq!(s2.fit, FitStatus::AlreadyPatched);
    assert!(s2.fit_ok);
}

#[test]
fn test_regression_safe_warning_clearing_and_guard_protection() {
    let (orig, p_off) = make_fake_lk(65536, false);
    let s = scan(&orig);
    assert_eq!(s.fit, FitStatus::Ready);
    assert_eq!(s.warnings.len(), 6);
    assert_eq!(s.patch_a.as_ref().unwrap().offset, p_off);

    let (patched, report) = apply(&orig, ApplyOptions::default(), true).unwrap();
    assert!(report.applied_a && report.applied_b && report.changed);
    assert_eq!(report.cleared_warnings, 6);

    // Innocent strings and ALL androidboot.* params between/before/after warnings MUST survive!
    for must_keep in [
        b"CRITICAL_LK_FORMAT_STRING_%s_%d".as_slice(),
        b"MTK_DISPLAY_INIT_OK".as_slice(),
        b"androidboot.verifiedbootstate=orange".as_slice(),
        b"androidboot.veritymode=enforcing".as_slice(),
        b"androidboot.atm=disabled".as_slice(),
    ] {
        assert!(
            !find_all_bytes(&patched, must_keep, 0).is_empty(),
            "String was corrupted: {:?}",
            String::from_utf8_lossy(must_keep)
        );
    }

    let v = verify(&orig, &patched, true, true, true);
    assert!(v.passed);
    assert!(v.size_same && v.header_ok && v.guards_ok);
    assert!(v.patch_a_checked && v.patch_a_ok);
    assert_eq!(v.residual_warnings, 0);

    let s2 = scan(&patched);
    assert_eq!(s2.fit, FitStatus::AlreadyPatched);
    assert_eq!(s2.warnings.len(), 0);
}

#[test]
fn test_delay_only_a10plus_passes_verification() {
    let (orig, _) = make_fake_lk(65536, true);
    let opts = ApplyOptions {
        patch_a: true,
        patch_b: false,
        patch_dm_verity: false,
    };
    let (patched, report) = apply(&orig, opts, false).unwrap();
    assert!(report.applied_a && !report.applied_b);

    let v = verify(&orig, &patched, true, false, false);
    assert!(v.passed);
    assert!(v.patch_a_ok);
    assert!(v.diff_total_bytes <= 4);
    assert_eq!(v.residual_warnings, 6);
}

#[test]
fn test_ambiguous_multi_match_fails_safe() {
    let (mut img, p_off) = make_fake_lk(65536, false);
    let dup = img[p_off..p_off + 12].to_vec();
    img[0x5000..0x500C].copy_from_slice(&dup);

    let s = scan(&img);
    assert_eq!(s.fit, FitStatus::Ambiguous);
    assert!(!s.fit_ok);
    assert!(apply(&img, ApplyOptions::default(), false).is_err());
}

#[test]
fn test_full_header_verification_catches_mid_header_corruption() {
    let (orig, _) = make_fake_lk(65536, false);
    let (mut patched, _) = apply(&orig, ApplyOptions::default(), false).unwrap();

    // Corrupt byte at 0x150 (inside 0x200 header, missed by v1's 0x50 check)
    patched[0x150] ^= 0xFF;
    let v = verify(&orig, &patched, true, true, true);
    assert!(!v.header_ok);
    assert!(!v.passed);
}

#[test]
fn test_dm_verity_shutdown_arm32_and_arm64() {
    // --- Synthetic ARM32 Thumb dm-verity 5s power-off handler ---
    let mut img = vec![0u8; 65536];
    wr_le32(&mut img, 0x00, MAGIC);
    wr_le32(&mut img, 0x04, 0xE000);
    img[0x08..0x0B].copy_from_slice(b"lk\0");
    wr_le32(&mut img, 0x30, EXT_MAGIC);
    wr_le32(&mut img, 0x34, DEFAULT_HDR_SIZE as u32);

    let pay = DEFAULT_HDR_SIZE;
    // Strings in payload
    let str_verity_off = 0x8000usize;
    let str_power_off = 0x8040usize;
    let s1 = b"dm-verity corruption\n\0";
    let s2 = b"Or, device will power off in %ds\n\0";
    img[pay + str_verity_off..pay + str_verity_off + s1.len()].copy_from_slice(s1);
    img[pay + str_power_off..pay + str_power_off + s2.len()].copy_from_slice(s2);

    // Caller BL at payload+0x0100 targeting entry payload+0x0200 (rel = +0xFC)
    // Thumb-2 BL: S=0, I1=1(J1=1), I2=1(J2=1), imm10=0, imm11=0xFC>>1=0x7E
    let bl_hw1: u16 = 0xF000;
    let bl_hw2: u16 = 0xF800 | (0xFC >> 1);
    img[pay + 0x100..pay + 0x102].copy_from_slice(&bl_hw1.to_le_bytes());
    img[pay + 0x102..pay + 0x104].copy_from_slice(&bl_hw2.to_le_bytes());

    // Function entry at payload+0x0200:
    // +0x200: 10 B5   push {r4, lr}
    // +0x202: 03 48   ldr r0, [pc, #0x0C]  -> pool at ((0x202+4)&~3)+0x0C = 0x210
    // +0x204: 78 44   add r0, pc           -> tgt = literal + 0x204 + 4
    // +0x206: 03 48   ldr r0, [pc, #0x0C]  -> pool at ((0x206+4)&~3)+0x0C = 0x214
    // +0x208: 78 44   add r0, pc           -> tgt = literal + 0x208 + 4
    // +0x20A: 10 BD   pop {r4, pc}
    let fn_code: [u8; 12] = [
        0x10, 0xB5,
        0x03, 0x48,
        0x78, 0x44,
        0x03, 0x48,
        0x78, 0x44,
        0x10, 0xBD,
    ];
    img[pay + 0x200..pay + 0x20C].copy_from_slice(&fn_code);
    wr_le32(&mut img, pay + 0x210, (str_verity_off - (0x204 + 4)) as u32);
    wr_le32(&mut img, pay + 0x214, (str_power_off - (0x208 + 4)) as u32);

    let s = scan(&img);
    assert_eq!(s.fit, FitStatus::Ready);
    let dm = s.dm_verity.as_ref().expect("ARM32 dm-verity handler must be found");
    assert_eq!(dm.arch, dm_verity::CpuArch::Arm32);
    assert_eq!(dm.entries.len(), 1);
    assert_eq!(dm.entries[0].offset, pay + 0x200);
    assert!(!dm.entries[0].already_patched);

    let opts = ApplyOptions {
        patch_a: false,
        patch_b: false,
        patch_dm_verity: true,
    };
    let (patched, rep) = apply(&img, opts, true).unwrap();
    assert!(rep.applied_dm_verity && rep.changed);
    assert_eq!(&patched[pay + 0x200..pay + 0x202], &dm_verity::DM_PATCH_ARM32);

    let v = verify(&img, &patched, false, false, true);
    assert!(v.passed && v.dm_verity_checked && v.dm_verity_ok);
    assert_eq!(v.diff_total_bytes, 2);

    // Rescan must show AlreadyPatched
    let s2 = scan(&patched);
    assert_eq!(s2.fit, FitStatus::AlreadyPatched);
    assert!(s2.dm_verity.as_ref().unwrap().all_patched);
}

#[test]
fn test_detect_lk_files_excludes_generated_outputs() {
    let dir = env::temp_dir().join("lktool_rust_detect_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    for name in [
        "lk.img",
        "lk2.img",
        "lk_a.bin",
        "lk_custom.img",
        "lk_original_backup.img",
        "lk_patched.img",
        "lk_custom_original_backup.img",
        "lk_custom_patched.img",
        "boot.img",
        "lk.img.lktool.tmp",
    ] {
        write_file_atomic(&dir.join(name), &[1, 2, 3, 4]).unwrap();
    }

    let found = detect_lk_files(&dir);
    let names: Vec<String> = found
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["lk.img", "lk2.img", "lk_a.bin", "lk_custom.img"]);

    let _ = fs::remove_dir_all(&dir);
}
