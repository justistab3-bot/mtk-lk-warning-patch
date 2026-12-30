// Prevents additional console window on Windows in release GUI mode
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::Path;

fn should_run_cli(args: &[String]) -> bool {
    if args.is_empty() {
        return false;
    }
    for a in args {
        if matches!(
            a.as_str(),
            "--cli"
                | "--scan"
                | "--verify"
                | "--restore"
                | "--delay-only"
                | "--text-only"
                | "--dm-verity-only"
                | "--no-dm-verity"
                | "--inplace"
                | "--no-backup"
                | "--en"
                | "-h"
                | "--help"
                | "/?"
                | "-v"
                | "--version"
        ) {
            return true;
        }
    }
    // Passing a file path directly enters CLI mode; passing a directory opens GUI at that directory
    let first = Path::new(&args[0]);
    first.is_file()
}

#[cfg(windows)]
fn attach_parent_console_if_needed() {
    extern "system" {
        fn AttachConsole(dwProcessId: u32) -> i32;
        fn SetConsoleOutputCP(wCodePageID: u32) -> i32;
    }
    unsafe {
        let _ = AttachConsole(0xFFFF_FFFF); // ATTACH_PARENT_PROCESS
        let _ = SetConsoleOutputCP(65001); // UTF-8
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if should_run_cli(&args) {
        #[cfg(windows)]
        attach_parent_console_if_needed();
        std::process::exit(lk_cli::run_cli(&args));
    }

    let initial_dir = args
        .first()
        .filter(|a| Path::new(a).is_dir())
        .cloned();

    lktool_lib::run(initial_dir);
}
