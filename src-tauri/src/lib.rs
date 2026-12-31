//! Tauri v2 desktop backend for MTK LK Warning Patch.

use lk_core::{
    apply, backup_path, detect_lk_files, files_identical, inspect_file, patched_path,
    pick_verify_target, read_image_safe, scan, verify, write_file_atomic, ApplyOptions,
    DetectedFile, FitStatus, LogEntry, LogLevel, VerifyResult, APP_VERSION,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

pub struct StartupState {
    pub initial_dir: Mutex<Option<String>>,
}

#[derive(Debug, Serialize)]
pub struct InitialStateResponse {
    pub version: String,
    pub start_dir: String,
}

#[derive(Debug, Serialize)]
pub struct DetectResponse {
    pub folder: String,
    pub files: Vec<DetectedFile>,
    pub all_identical: bool,
    pub folder_exists: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize)]
pub struct PatchRequest {
    pub paths: Vec<String>,
    pub patch_a: bool,
    pub patch_b: bool,
    #[serde(default = "default_true")]
    pub patch_dm_verity: bool,
    pub backup: bool,
    pub verify: bool,
    pub inplace: bool,
    pub zh: bool,
}

#[derive(Debug, Serialize)]
pub struct PatchFileResult {
    pub path: String,
    pub name: String,
    pub status: String, // "patched" | "skipped" | "blocked" | "error"
    pub output_path: Option<String>,
    pub backup_path: Option<String>,
    pub backup_created: bool,
    pub md5_orig: Option<String>,
    pub md5_new: Option<String>,
    pub logs: Vec<LogEntry>,
    pub verify: Option<VerifyResult>,
}

#[derive(Debug, Serialize)]
pub struct PatchBatchResponse {
    pub results: Vec<PatchFileResult>,
    pub patched_count: usize,
    pub skipped_count: usize,
    pub blocked_count: usize,
    pub error_count: usize,
}

#[derive(Debug, Serialize)]
pub struct VerifyFileResult {
    pub path: String,
    pub name: String,
    pub target_name: Option<String>,
    pub backup_name: Option<String>,
    pub status: String, // "ok" | "warn" | "no_backup" | "blocked" | "error"
    pub message: String,
    pub verify: Option<VerifyResult>,
}

#[derive(Debug, Serialize)]
pub struct RestoreFileResult {
    pub path: String,
    pub name: String,
    pub backup_name: String,
    pub restored: bool,
    pub message: String,
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.to_string_lossy().into_owned())
}

fn check_all_identical(paths: &[PathBuf]) -> bool {
    if paths.len() < 2 {
        return false;
    }
    let first = &paths[0];
    paths[1..].iter().all(|p| files_identical(first, p))
}

#[tauri::command]
fn get_initial_state(state: State<'_, StartupState>) -> InitialStateResponse {
    let mut dir = state
        .initial_dir
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_default();

    if dir.is_empty() {
        // Auto-check executable directory, then current working directory
        let mut cands: Vec<PathBuf> = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(p) = exe.parent() {
                cands.push(p.to_path_buf());
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            cands.push(cwd);
        }
        for c in &cands {
            if !detect_lk_files(c).is_empty() {
                dir = c.to_string_lossy().into_owned();
                break;
            }
        }
        if dir.is_empty() {
            if let Some(last) = cands.last() {
                dir = last.to_string_lossy().into_owned();
            }
        }
    }

    InitialStateResponse {
        version: APP_VERSION.to_string(),
        start_dir: dir,
    }
}

#[tauri::command]
fn detect_folder(folder: String) -> DetectResponse {
    let trimmed = folder.trim().trim_matches('"');
    let p = Path::new(trimmed);
    if trimmed.is_empty() || !p.is_dir() {
        return DetectResponse {
            folder: trimmed.to_string(),
            files: Vec::new(),
            all_identical: false,
            folder_exists: false,
        };
    }

    let paths = detect_lk_files(p);
    let all_identical = check_all_identical(&paths);
    let files = paths.iter().map(|f| inspect_file(f)).collect();

    DetectResponse {
        folder: trimmed.to_string(),
        files,
        all_identical,
        folder_exists: true,
    }
}

#[tauri::command]
fn inspect_paths(paths: Vec<String>) -> DetectResponse {
    let mut file_paths: Vec<PathBuf> = Vec::new();
    let mut folder = String::new();

    for raw in paths {
        let trimmed = raw.trim().trim_matches('"');
        let p = PathBuf::from(trimmed);
        if p.is_dir() {
            folder = trimmed.to_string();
            for f in detect_lk_files(&p) {
                if !file_paths.contains(&f) {
                    file_paths.push(f);
                }
            }
        } else if p.is_file() {
            if folder.is_empty() {
                if let Some(parent) = p.parent() {
                    folder = parent.to_string_lossy().into_owned();
                }
            }
            if !file_paths.contains(&p) {
                file_paths.push(p);
            }
        }
    }

    let all_identical = check_all_identical(&file_paths);
    let files = file_paths.iter().map(|f| inspect_file(f)).collect();

    let folder_exists = !folder.is_empty() && Path::new(&folder).is_dir();

    DetectResponse {
        folder,
        files,
        all_identical,
        folder_exists,
    }
}

#[tauri::command]
fn patch_images(req: PatchRequest) -> PatchBatchResponse {
    let zh = req.zh;
    let opts = ApplyOptions {
        patch_a: req.patch_a,
        patch_b: req.patch_b,
        patch_dm_verity: req.patch_dm_verity,
    };

    let mut results = Vec::new();
    let mut patched_count = 0usize;
    let mut skipped_count = 0usize;
    let mut blocked_count = 0usize;
    let mut error_count = 0usize;

    for raw in &req.paths {
        let path = Path::new(raw);
        let name = file_name(path);

        let orig = match read_image_safe(path) {
            Ok(d) => d,
            Err(e) => {
                error_count += 1;
                results.push(PatchFileResult {
                    path: raw.clone(),
                    name,
                    status: "error".into(),
                    output_path: None,
                    backup_path: None,
                    backup_created: false,
                    md5_orig: None,
                    md5_new: None,
                    logs: vec![LogEntry {
                        level: LogLevel::Err,
                        message: e,
                    }],
                    verify: None,
                });
                continue;
            }
        };

        let s = scan(&orig);
        let arch = s.patch_a.as_ref().map(|p| p.arch).unwrap_or(s.patched_arch);

        if !s.fit_ok {
            blocked_count += 1;
            results.push(PatchFileResult {
                path: raw.clone(),
                name,
                status: "blocked".into(),
                output_path: None,
                backup_path: None,
                backup_created: false,
                md5_orig: Some(s.md5),
                md5_new: None,
                logs: vec![LogEntry {
                    level: LogLevel::Err,
                    message: if zh {
                        format!("已拦截: {}", s.fit.summary(arch, true))
                    } else {
                        format!("Blocked: {}", s.fit.summary(arch, false))
                    },
                }],
                verify: None,
            });
            continue;
        }

        // Already patched & nothing left to modify: skip cleanly without creating bogus backup!
        let dm_pending =
            opts.patch_dm_verity && s.dm_verity.as_ref().is_some_and(|d| !d.all_patched);
        if s.fit == FitStatus::AlreadyPatched
            && (!opts.patch_b || s.warnings.is_empty())
            && !dm_pending
        {
            skipped_count += 1;
            results.push(PatchFileResult {
                path: raw.clone(),
                name,
                status: "skipped".into(),
                output_path: None,
                backup_path: None,
                backup_created: false,
                md5_orig: Some(s.md5),
                md5_new: None,
                logs: vec![LogEntry {
                    level: LogLevel::Info,
                    message: if zh {
                        "镜像已是完整补丁状态，无需重复处理。".into()
                    } else {
                        "Image is already fully patched; skipped.".into()
                    },
                }],
                verify: None,
            });
            continue;
        }

        let (patched, mut report) = match apply(&orig, opts, zh) {
            Ok(r) => r,
            Err(e) => {
                blocked_count += 1;
                results.push(PatchFileResult {
                    path: raw.clone(),
                    name,
                    status: "blocked".into(),
                    output_path: None,
                    backup_path: None,
                    backup_created: false,
                    md5_orig: Some(s.md5),
                    md5_new: None,
                    logs: vec![LogEntry {
                        level: LogLevel::Err,
                        message: e,
                    }],
                    verify: None,
                });
                continue;
            }
        };

        // Safety guarantee: overwriting original file ALWAYS forces backup first!
        let bak = backup_path(path);
        let mut backup_created = false;
        let need_backup = (req.backup || req.inplace) && report.changed;
        if need_backup {
            if !bak.exists() {
                if let Err(e) = write_file_atomic(&bak, &orig) {
                    error_count += 1;
                    report.logs.push(LogEntry {
                        level: LogLevel::Err,
                        message: if zh {
                            format!("备份失败: {}", e)
                        } else {
                            format!("Backup failed: {}", e)
                        },
                    });
                    results.push(PatchFileResult {
                        path: raw.clone(),
                        name,
                        status: "error".into(),
                        output_path: None,
                        backup_path: None,
                        backup_created: false,
                        md5_orig: Some(s.md5),
                        md5_new: None,
                        logs: report.logs,
                        verify: None,
                    });
                    continue;
                }
                backup_created = true;
            }
        }

        let out_path = if req.inplace {
            path.to_path_buf()
        } else {
            patched_path(path)
        };

        if let Err(e) = write_file_atomic(&out_path, &patched) {
            error_count += 1;
            report.logs.push(LogEntry {
                level: LogLevel::Err,
                message: if zh {
                    format!("写出失败: {}", e)
                } else {
                    format!("Write failed: {}", e)
                },
            });
            results.push(PatchFileResult {
                path: raw.clone(),
                name,
                status: "error".into(),
                output_path: None,
                backup_path: if bak.exists() {
                    Some(bak.to_string_lossy().into_owned())
                } else {
                    None
                },
                backup_created,
                md5_orig: Some(s.md5),
                md5_new: None,
                logs: report.logs,
                verify: None,
            });
            continue;
        }

        let ver = if req.verify {
            Some(verify(
                &orig,
                &patched,
                opts.patch_a,
                opts.patch_b,
                opts.patch_dm_verity,
            ))
        } else {
            None
        };
        let md5_new = ver
            .as_ref()
            .map(|v| v.md5_new.clone())
            .unwrap_or_else(|| lk_core::md5::md5_hex(&patched));

        if ver.as_ref().is_some_and(|v| !v.passed) {
            error_count += 1;
        } else {
            patched_count += 1;
        }

        results.push(PatchFileResult {
            path: raw.clone(),
            name,
            status: "patched".into(),
            output_path: Some(out_path.to_string_lossy().into_owned()),
            backup_path: if bak.exists() {
                Some(bak.to_string_lossy().into_owned())
            } else {
                None
            },
            backup_created,
            md5_orig: Some(s.md5),
            md5_new: Some(md5_new),
            logs: report.logs,
            verify: ver,
        });
    }

    PatchBatchResponse {
        results,
        patched_count,
        skipped_count,
        blocked_count,
        error_count,
    }
}

#[tauri::command]
fn verify_images(paths: Vec<String>, zh: bool) -> Vec<VerifyFileResult> {
    let mut out = Vec::new();
    for raw in paths {
        let path = Path::new(&raw);
        let name = file_name(path);
        let bak = backup_path(path);

        if !bak.is_file() {
            // Distinguish incompatible blocked image vs never-patched image
            let blocked_msg = read_image_safe(path).ok().and_then(|d| {
                let s = scan(&d);
                if !s.fit_ok {
                    let arch = s.patch_a.as_ref().map(|p| p.arch).unwrap_or(s.patched_arch);
                    Some(s.fit.summary(arch, zh))
                } else {
                    None
                }
            });

            if let Some(reason) = blocked_msg {
                out.push(VerifyFileResult {
                    path: raw,
                    name,
                    target_name: None,
                    backup_name: None,
                    status: "blocked".into(),
                    message: if zh {
                        format!("不匹配镜像，已拦截未处理 —— {}（因此无备份与补丁输出）", reason)
                    } else {
                        format!("Incompatible image (blocked) — {} (no backup/output)", reason)
                    },
                    verify: None,
                });
            } else {
                out.push(VerifyFileResult {
                    path: raw,
                    name,
                    target_name: None,
                    backup_name: Some(file_name(&bak)),
                    status: "no_backup".into(),
                    message: if zh {
                        format!("未找到备份文件 {}，无法对比。", file_name(&bak))
                    } else {
                        format!("Backup {} not found, cannot compare.", file_name(&bak))
                    },
                    verify: None,
                });
            }
            continue;
        }

        let Some(target) = pick_verify_target(path) else {
            out.push(VerifyFileResult {
                path: raw,
                name,
                target_name: None,
                backup_name: Some(file_name(&bak)),
                status: "error".into(),
                message: if zh {
                    "未找到可校验的输出文件。".into()
                } else {
                    "No output file available to verify.".into()
                },
                verify: None,
            });
            continue;
        };

        let (orig, cur) = match (read_image_safe(&bak), read_image_safe(&target)) {
            (Ok(o), Ok(c)) => (o, c),
            (Err(e), _) | (_, Err(e)) => {
                out.push(VerifyFileResult {
                    path: raw,
                    name,
                    target_name: Some(file_name(&target)),
                    backup_name: Some(file_name(&bak)),
                    status: "error".into(),
                    message: e,
                    verify: None,
                });
                continue;
            }
        };

        let v = verify(&orig, &cur, true, false, false);
        let status = if v.passed { "ok" } else { "warn" }.to_string();
        out.push(VerifyFileResult {
            path: raw,
            name,
            target_name: Some(file_name(&target)),
            backup_name: Some(file_name(&bak)),
            status,
            message: String::new(),
            verify: Some(v),
        });
    }
    out
}

#[tauri::command]
fn restore_images(paths: Vec<String>, zh: bool) -> Vec<RestoreFileResult> {
    let mut out = Vec::new();
    for raw in paths {
        let path = Path::new(&raw);
        let name = file_name(path);
        let bak = backup_path(path);
        let bak_name = file_name(&bak);

        if !bak.is_file() {
            out.push(RestoreFileResult {
                path: raw,
                name,
                backup_name: bak_name,
                restored: false,
                message: if zh {
                    "未找到备份文件，跳过".into()
                } else {
                    "Backup not found, skipped".into()
                },
            });
            continue;
        }

        match read_image_safe(&bak).and_then(|data| write_file_atomic(path, &data)) {
            Ok(()) => out.push(RestoreFileResult {
                path: raw,
                name: name.clone(),
                backup_name: bak_name.clone(),
                restored: true,
                message: if zh {
                    format!("已还原 {} <- {}", name, bak_name)
                } else {
                    format!("Restored {} <- {}", name, bak_name)
                },
            }),
            Err(e) => out.push(RestoreFileResult {
                path: raw,
                name,
                backup_name: bak_name,
                restored: false,
                message: e,
            }),
        }
    }
    out
}

#[tauri::command]
async fn pick_folder(app: AppHandle, initial_dir: Option<String>) -> Option<String> {
    let mut builder = app.dialog().file();
    if let Some(ref d) = initial_dir {
        let p = Path::new(d);
        if p.is_dir() {
            builder = builder.set_directory(p);
        }
    }
    builder
        .blocking_pick_folder()
        .and_then(|fp| fp.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
async fn pick_files(app: AppHandle, initial_dir: Option<String>) -> Vec<String> {
    let mut builder = app
        .dialog()
        .file()
        .add_filter("MTK LK Image (*.img, *.bin)", &["img", "bin"])
        .add_filter("All Files (*.*)", &["*"]);
    if let Some(ref d) = initial_dir {
        let p = Path::new(d);
        if p.is_dir() {
            builder = builder.set_directory(p);
        }
    }
    builder
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|fp| fp.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

#[tauri::command]
fn open_folder(app: AppHandle, folder: String) -> Result<(), String> {
    let trimmed = folder.trim().trim_matches('"');
    let p = Path::new(trimmed);
    if !p.is_dir() {
        return Err("目录不存在 / Directory does not exist".into());
    }
    app.opener()
        .open_path(trimmed, None::<&str>)
        .map_err(|e| format!("{}", e))
}

/// Remove inherited WebView2 environment variables that override Tauri's isolated
/// per-app user data directory or browser arguments on Windows.
///
/// Microsoft's WebView2 Loader gives `WEBVIEW2_USER_DATA_FOLDER` and
/// `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` higher precedence than the options passed
/// to `CreateCoreWebView2EnvironmentWithOptions`. When another application or tool sets
/// these globally, WebView2 forces LKTool into a shared user data folder with
/// mismatched environment options and aborts immediately with `HRESULT(0x8007139F)`
/// (`ERROR_INVALID_STATE`).
#[cfg(windows)]
fn sanitize_webview2_env() {
    std::env::remove_var("WEBVIEW2_USER_DATA_FOLDER");
    std::env::remove_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS");

    if let Some(dir) = std::env::var_os("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER") {
        if dir.is_empty() || !Path::new(&dir).is_dir() {
            std::env::remove_var("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER");
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run(initial_dir: Option<String>) {
    #[cfg(windows)]
    sanitize_webview2_env();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(StartupState {
            initial_dir: Mutex::new(initial_dir),
        })
        .invoke_handler(tauri::generate_handler![
            get_initial_state,
            detect_folder,
            inspect_paths,
            patch_images,
            verify_images,
            restore_images,
            pick_folder,
            pick_files,
            open_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running MTK LK Warning Patch");
}

#[cfg(all(test, windows))]
mod tests {
    use super::sanitize_webview2_env;

    #[test]
    fn sanitize_webview2_env_clears_conflicting_and_invalid_vars() {
        let orig_udf = std::env::var_os("WEBVIEW2_USER_DATA_FOLDER");
        let orig_args = std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS");
        let orig_exe = std::env::var_os("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER");

        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", r"C:\Temp\shared-webview2");
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--remote-debugging-port=9334",
        );
        std::env::set_var(
            "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER",
            r"C:\nonexistent-webview2-runtime-dir-for-test",
        );

        sanitize_webview2_env();

        assert!(std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_none());
        assert!(std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none());
        assert!(std::env::var_os("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER").is_none());

        // Existing directory for Fixed-Version WebView2 runtime should be preserved.
        let valid_dir = std::env::temp_dir();
        std::env::set_var("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", &valid_dir);
        sanitize_webview2_env();
        assert_eq!(
            std::env::var_os("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER").as_deref(),
            Some(valid_dir.as_os_str())
        );

        // Restore original process environment.
        match orig_udf {
            Some(v) => std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", v),
            None => std::env::remove_var("WEBVIEW2_USER_DATA_FOLDER"),
        }
        match orig_args {
            Some(v) => std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", v),
            None => std::env::remove_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"),
        }
        match orig_exe {
            Some(v) => std::env::set_var("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", v),
            None => std::env::remove_var("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER"),
        }
    }
}
