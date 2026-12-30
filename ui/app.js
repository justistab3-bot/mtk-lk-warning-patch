/* ==========================================================================
   MTK LK Warning Patch v2.0 — Frontend Controller (Tauri v2 IPC)
   Zero-dependency vanilla ES6; supports bilingual UI, Light/Dark themes,
   live pre-scanning, drag & drop, and rich verification output.
   ========================================================================== */
(() => {
  "use strict";

  const tauriCore = window.__TAURI__?.core;
  const tauriEvent = window.__TAURI__?.event;

  // -------------------------------------------------------------------------
  // Internationalization (zh-CN / en-US)
  // -------------------------------------------------------------------------
  const I18N = {
    zh: {
      title: "MTK LK 去警告工具",
      subtitle: "安全移除 Orange / Red State 警告与 5 秒启动延时",
      dirPlaceholder: "输入或拖入固件目录（如 GeekFlashTool readback 目录）",
      browseFolder: "选择目录",
      pickFiles: "选择文件",
      openFolder: "打开目录",
      emptyTitle: "拖入固件目录或 lk.img / lk_a.img / lk_b.img",
      emptySub: "自动识别 A/B 双槽镜像，并实时检测适配状态",
      optPatchA: "补丁 A（核心）",
      optPatchADesc: "跳过警告与 5 秒延时",
      optPatchB: "补丁 B（文本）",
      optPatchBDesc: "安全清空警告字符串",
      optBackup: "自动备份原镜像",
      optBackupDesc: "改动前保存 _original_backup",
      optInplace: "覆盖原文件",
      optInplaceDesc: "默认输出 _patched（更安全）",
      locked: "强制",
      btnPatch: "一键打补丁并校验",
      btnScan: "详细扫描",
      btnVerify: "校验对比",
      btnRestore: "还原备份",
      btnCopy: "复制日志",
      btnClear: "清空",
      logTitle: "分析与校验日志",
      ready: "就绪",
      abReminder: "刷机提醒：lk 与 lk2（或 lk_a 与 lk_b）是 A/B 双槽，需同时刷入",
      dragText: "松开鼠标以载入固件目录或 LK 镜像",
      themeDark: "深色",
      themeLight: "浅色",
      langBtn: "EN",
      dirNotFound: "目录不存在",
      noImagesFound: "该目录下未检测到 lk 镜像（lk.img / lk2.img / lk_a.img / lk_b.img）",
      detectedN: (n, same) =>
        `检测到 ${n} 个镜像${same ? " · 内容完全一致（A/B 双槽，刷机时需同时刷入）" : ""}`,
      hasBackup: "已备份",
      hasPatched: "已有输出",
      selectAtLeastOne: "请先选择目录或勾选至少一个镜像。",
      selectAtLeastOnePatch: "请至少启用「补丁 A」或「补丁 B」中的一项。",
      confirmInplaceTitle: "确认直接覆盖原文件",
      confirmInplaceBody: "已开启「覆盖原文件」，补丁将直接写入选中的原始镜像。\n系统已强制开启自动备份（*_original_backup.*），确认继续？",
      confirmRestoreTitle: "确认还原备份",
      confirmRestoreBody: (names) => `将用备份文件还原以下镜像：\n\n${names}\n\n确认还原？`,
      noBackupToRestore: "所选镜像均未找到备份文件，无需还原。",
      cancel: "取消",
      confirm: "确认",
      copied: "日志已复制到剪贴板",
      scanComplete: (n) => `扫描完成，共 ${n} 个镜像`,
      patchSummary: (ok, skip, blk, err) =>
        `完成：成功 ${ok} · 跳过 ${skip}${blk ? ` · 拦截 ${blk}` : ""}${err ? ` · 异常 ${err}` : ""}`,
      verifyComplete: "校验完成",
      restoreComplete: (n) => `已还原 ${n} 个镜像`,
      fitBadge: (fit, arch) => {
        const archTxt = arch === "pre_a10" ? "Android <10" : arch === "a10_plus" ? "Android 10+" : "";
        switch (fit) {
          case "ready": return { text: archTxt ? `适配 · ${archTxt}` : "适配", cls: "pill-ok" };
          case "already_patched": return { text: "已打补丁", cls: "pill-info" };
          case "empty_file": return { text: "拦截 · 空文件", cls: "pill-err" };
          case "all_zero": return { text: "拦截 · 空占位槽", cls: "pill-err" };
          case "bad_magic": return { text: "拦截 · 非 LK 镜像", cls: "pill-err" };
          case "no_signature": return { text: "拦截 · 不支持", cls: "pill-err" };
          case "ambiguous": return { text: "拦截 · 多重匹配", cls: "pill-err" };
          default: return { text: "未知", cls: "pill-muted" };
        }
      },
      fitDesc: (fit, arch) => {
        const a = arch === "pre_a10" ? "Android 10 以下" : arch === "a10_plus" ? "Android 10 及以上" : "未知";
        switch (fit) {
          case "ready": return `适配（${a}平台，可安全打补丁）`;
          case "already_patched": return "已打过补丁（检测到精确 12 字节补丁签名）";
          case "empty_file": return "不匹配（0 字节空文件）";
          case "all_zero": return "不匹配（全零文件，疑似空占位槽位）";
          case "bad_magic": return "不匹配（非 MTK LK 镜像：头部 magic 错误）";
          case "no_signature": return "不匹配（未找到延时特征码，该镜像不支持）";
          case "ambiguous": return "已拦截（检测到多处特征码命中，为安全起见拒绝修改）";
          default: return "未知状态";
        }
      },
    },
    en: {
      title: "MTK LK Warning Patch",
      subtitle: "Safely remove Orange / Red State warnings & 5-second boot delay",
      dirPlaceholder: "Enter or drop a firmware folder (e.g. GeekFlashTool readback dir)",
      browseFolder: "Browse Folder",
      pickFiles: "Add Files",
      openFolder: "Open Folder",
      emptyTitle: "Drop firmware folder or lk.img / lk_a.img / lk_b.img here",
      emptySub: "Auto-detects A/B slots and runs live compatibility inspection",
      optPatchA: "Patch A (Core)",
      optPatchADesc: "Skip warnings & 5s delay",
      optPatchB: "Patch B (Strings)",
      optPatchBDesc: "Safely zero warning text",
      optBackup: "Auto Backup",
      optBackupDesc: "Save _original_backup first",
      optInplace: "Overwrite Original",
      optInplaceDesc: "Default writes _patched",
      locked: "Forced",
      btnPatch: "Patch & Verify",
      btnScan: "Detailed Scan",
      btnVerify: "Verify",
      btnRestore: "Restore Backup",
      btnCopy: "Copy Log",
      btnClear: "Clear",
      logTitle: "Analysis & Verification Output",
      ready: "Ready",
      abReminder: "Reminder: lk & lk2 (or lk_a & lk_b) are A/B slots — flash both",
      dragText: "Release to load firmware folder or LK images",
      themeDark: "Dark",
      themeLight: "Light",
      langBtn: "中文",
      dirNotFound: "Directory does not exist",
      noImagesFound: "No LK images detected in this folder (lk.img / lk2.img / lk_a.img / lk_b.img)",
      detectedN: (n, same) =>
        `Detected ${n} image(s)${same ? " · Identical A/B slots (flash both!)" : ""}`,
      hasBackup: "Backed up",
      hasPatched: "Patched out",
      selectAtLeastOne: "Select a folder or check at least one image first.",
      selectAtLeastOnePatch: "Enable at least Patch A or Patch B.",
      confirmInplaceTitle: "Overwrite Original Files?",
      confirmInplaceBody: "Overwrite mode writes directly to the selected original images.\nAutomatic backup (*_original_backup.*) is forced ON. Continue?",
      confirmRestoreTitle: "Restore Original Backups?",
      confirmRestoreBody: (names) => `The following files will be restored from their backups:\n\n${names}\n\nProceed?`,
      noBackupToRestore: "No backup files found for the selected images.",
      cancel: "Cancel",
      confirm: "Confirm",
      copied: "Log copied to clipboard",
      scanComplete: (n) => `Scan complete (${n} image(s))`,
      patchSummary: (ok, skip, blk, err) =>
        `Done: ${ok} patched · ${skip} skipped${blk ? ` · ${blk} blocked` : ""}${err ? ` · ${err} error(s)` : ""}`,
      verifyComplete: "Verification complete",
      restoreComplete: (n) => `Restored ${n} image(s)`,
      fitBadge: (fit, arch) => {
        const archTxt = arch === "pre_a10" ? "Android <10" : arch === "a10_plus" ? "Android 10+" : "";
        switch (fit) {
          case "ready": return { text: archTxt ? `Ready · ${archTxt}` : "Ready", cls: "pill-ok" };
          case "already_patched": return { text: "Patched", cls: "pill-info" };
          case "empty_file": return { text: "Blocked · Empty", cls: "pill-err" };
          case "all_zero": return { text: "Blocked · Zero Slot", cls: "pill-err" };
          case "bad_magic": return { text: "Blocked · Bad Magic", cls: "pill-err" };
          case "no_signature": return { text: "Blocked · Unsupported", cls: "pill-err" };
          case "ambiguous": return { text: "Blocked · Ambiguous", cls: "pill-err" };
          default: return { text: "Unknown", cls: "pill-muted" };
        }
      },
      fitDesc: (fit, arch) => {
        const a = arch === "pre_a10" ? "Android < 10" : arch === "a10_plus" ? "Android 10+" : "Unknown";
        switch (fit) {
          case "ready": return `Compatible (${a}, safe to patch)`;
          case "already_patched": return "Already patched (exact 12-byte patched signature found)";
          case "empty_file": return "Incompatible (0-byte empty file)";
          case "all_zero": return "Incompatible (all-zero placeholder slot)";
          case "bad_magic": return "Incompatible (not an MTK LK image — invalid magic)";
          case "no_signature": return "Incompatible (delay signature not found)";
          case "ambiguous": return "Blocked (multiple signature matches — fail safe)";
          default: return "Unknown";
        }
      },
    },
  };

  // -------------------------------------------------------------------------
  // State
  // -------------------------------------------------------------------------
  const state = {
    lang: localStorage.getItem("lk_lang") || (navigator.language.startsWith("zh") ? "zh" : "zh"),
    theme: localStorage.getItem("lk_theme") ||
      (window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light"),
    folder: "",
    folderExists: false,
    files: [], // [{ ...DetectedFile, checked: boolean }]
    allIdentical: false,
    busy: false,
  };

  // DOM References
  const $ = (id) => document.getElementById(id);
  const elDir = $("dir-input");
  const elFileList = $("file-list");
  const elEmpty = $("empty-state");
  const elDetectSummary = $("detect-summary");
  const elBtnOpenDir = $("btn-open-dir");
  const elOptA = $("opt-patch-a");
  const elOptB = $("opt-patch-b");
  const elOptBak = $("opt-backup");
  const elOptInplace = $("opt-inplace");
  const elBackupLock = $("backup-lock");
  const elWrapBackup = $("wrap-opt-backup");
  const elLog = $("log-output");
  const elLogBadge = $("log-badge");
  const elStatusText = $("status-text");
  const elStatusDot = $("status-dot");

  function t() {
    return I18N[state.lang];
  }

  function fmtSize(bytes) {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }

  function hexOff(n) {
    return "0x" + n.toString(16).toUpperCase().padStart(6, "0");
  }

  // -------------------------------------------------------------------------
  // Theme & Language Application
  // -------------------------------------------------------------------------
  function applyTheme() {
    document.documentElement.setAttribute("data-theme", state.theme);
    localStorage.setItem("lk_theme", state.theme);
    const dark = state.theme === "dark";
    $("theme-label").textContent = dark ? t().themeLight : t().themeDark;
    $("theme-icon").innerHTML = dark
      ? '<circle cx="10" cy="10" r="3.5"/><path d="M10 2.5v2M10 15.5v2M2.5 10h2M15.5 10h2M4.7 4.7l1.4 1.4M13.9 13.9l1.4 1.4M15.3 4.7l-1.4 1.4M6.1 13.9l-1.4 1.4" stroke-linecap="round"/>'
      : '<path d="M15.8 12.2A6.5 6.5 0 0 1 7.8 4.2a6.5 6.5 0 1 0 8 8z"/>';
  }

  function applyLang() {
    localStorage.setItem("lk_lang", state.lang);
    const L = t();
    document.documentElement.lang = state.lang === "zh" ? "zh-CN" : "en";
    document.title = L.title;
    $("app-title").textContent = L.title;
    $("app-subtitle").textContent = L.subtitle;
    elDir.placeholder = L.dirPlaceholder;
    $("empty-title").textContent = L.emptyTitle;
    $("empty-sub").textContent = L.emptySub;
    $("ab-reminder").textContent = L.abReminder;
    $("drag-overlay-text").textContent = L.dragText;
    $("lang-label").textContent = L.langBtn;
    $("modal-cancel").textContent = L.cancel;
    $("modal-confirm").textContent = L.confirm;

    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const key = el.getAttribute("data-i18n");
      if (typeof L[key] === "string") {
        el.textContent = L[key];
      }
    });

    applyTheme();
    renderFiles();
  }

  // -------------------------------------------------------------------------
  // Logging & Status Helpers
  // -------------------------------------------------------------------------
  function clearLog() {
    elLog.innerHTML = "";
  }

  function logLine(text = "", cls = "") {
    const div = document.createElement("div");
    div.className = "log-line" + (cls ? ` log-${cls}` : "");
    div.textContent = text;
    elLog.appendChild(div);
    elLog.scrollTop = elLog.scrollHeight;
  }

  function logRule(title = "") {
    if (elLog.childElementCount > 0) logLine("");
    logLine("─".repeat(74), "muted");
    if (title) logLine(title, "head");
  }

  function setStatus(text, level = "ok") {
    elStatusText.textContent = text;
    elStatusDot.className = "status-dot" + (level === "ok" ? "" : ` ${level}`);
  }

  function setLogBadge(text, cls = "pill-muted") {
    elLogBadge.textContent = text;
    elLogBadge.className = `log-pill ${cls}`;
  }

  function showToast(msg, level = "ok") {
    const c = $("toast-container");
    const el = document.createElement("div");
    el.className = `toast ${level}`;
    el.textContent = msg;
    c.appendChild(el);
    setTimeout(() => el.remove(), 3200);
  }

  function confirmModal(title, body) {
    return new Promise((resolve) => {
      $("modal-title").textContent = title;
      $("modal-body").textContent = body;
      const backdrop = $("modal-backdrop");
      backdrop.hidden = false;

      const finish = (ok) => {
        backdrop.hidden = true;
        $("modal-confirm").onclick = null;
        $("modal-cancel").onclick = null;
        backdrop.onclick = null;
        resolve(ok);
      };

      $("modal-confirm").onclick = () => finish(true);
      $("modal-cancel").onclick = () => finish(false);
      backdrop.onclick = (e) => {
        if (e.target === backdrop) finish(false);
      };
    });
  }

  function setBusy(busy) {
    state.busy = busy;
    ["btn-patch", "btn-scan", "btn-verify", "btn-restore", "btn-browse", "btn-add-files", "btn-refresh"]
      .forEach((id) => { $(id).disabled = busy; });
    if (busy) {
      setStatus(state.lang === "zh" ? "处理中..." : "Working...", "busy");
    }
  }

  // -------------------------------------------------------------------------
  // Render Detected Files
  // -------------------------------------------------------------------------
  function renderFiles() {
    const L = t();
    elBtnOpenDir.hidden = !state.folderExists;

    if (!state.files.length) {
      elFileList.hidden = true;
      elEmpty.hidden = false;
      if (state.folder) {
        elDetectSummary.textContent = state.folderExists ? L.noImagesFound : L.dirNotFound;
      } else {
        elDetectSummary.textContent = L.ready;
      }
      return;
    }

    elEmpty.hidden = true;
    elFileList.hidden = false;
    elFileList.innerHTML = "";

    state.files.forEach((f, idx) => {
      const scan = f.scan;
      const fit = scan ? scan.fit : "bad_magic";
      const arch = scan?.patch_a?.arch || scan?.patched_arch || "unknown";
      const badge = f.error
        ? { text: state.lang === "zh" ? "读取失败" : "Read Error", cls: "pill-err" }
        : L.fitBadge(fit, arch);
      const isBlocked = !scan || !scan.fit_ok;

      const row = document.createElement("div");
      row.className = `file-row${f.checked ? " selected" : ""}${isBlocked ? " blocked" : ""}`;

      const left = document.createElement("div");
      left.className = "file-row-left";

      const cb = document.createElement("input");
      cb.type = "checkbox";
      cb.className = "file-check";
      cb.checked = f.checked;
      cb.addEventListener("click", (e) => e.stopPropagation());
      cb.addEventListener("change", () => {
        state.files[idx].checked = cb.checked;
        row.classList.toggle("selected", cb.checked);
      });

      const meta = document.createElement("div");
      meta.className = "file-meta";

      const nameEl = document.createElement("span");
      nameEl.className = "file-name";
      nameEl.textContent = f.name;

      const sizeEl = document.createElement("span");
      sizeEl.className = "file-size";
      sizeEl.textContent = fmtSize(f.size);

      meta.append(nameEl, sizeEl);

      if (f.has_backup) {
        const b = document.createElement("span");
        b.className = "file-extra-pill";
        b.textContent = L.hasBackup;
        meta.appendChild(b);
      }
      if (f.has_patched) {
        const p = document.createElement("span");
        p.className = "file-extra-pill";
        p.textContent = L.hasPatched;
        meta.appendChild(p);
      }

      left.append(cb, meta);

      const right = document.createElement("div");
      right.className = "file-row-right";
      const pill = document.createElement("span");
      pill.className = `pill ${badge.cls}`;
      pill.textContent = badge.text;
      right.appendChild(pill);

      row.append(left, right);
      row.addEventListener("click", () => {
        state.files[idx].checked = !state.files[idx].checked;
        cb.checked = state.files[idx].checked;
        row.classList.toggle("selected", cb.checked);
      });

      elFileList.appendChild(row);
    });

    elDetectSummary.textContent = L.detectedN(state.files.length, state.allIdentical);
  }

  function applyDetectResponse(res) {
    state.folder = res.folder || "";
    state.folderExists = !!res.folder_exists;
    state.allIdentical = !!res.all_identical;
    if (res.folder) {
      elDir.value = res.folder;
    }

    // Smart auto-check: check READY images (and ALREADY_PATCHED if warnings remain);
    // keep BLOCKED/incompatible images unchecked by default to prevent mistakes!
    state.files = (res.files || []).map((f) => {
      const autoCheck = Boolean(
        f.scan &&
          (f.scan.fit === "ready" ||
            (f.scan.fit === "already_patched" && f.scan.warnings.length > 0))
      );
      return { ...f, checked: autoCheck };
    });

    renderFiles();

    if (state.files.length > 0) {
      const readyCount = state.files.filter((f) => f.scan?.fit === "ready").length;
      setStatus(t().detectedN(state.files.length, state.allIdentical), readyCount > 0 ? "ok" : "warn");
    } else {
      setStatus(state.folderExists ? t().noImagesFound : t().dirNotFound, "warn");
    }
  }

  function selectedFiles() {
    return state.files.filter((f) => f.checked);
  }

  // -------------------------------------------------------------------------
  // Backend Invocation Helpers
  // -------------------------------------------------------------------------
  async function invoke(cmd, args = {}) {
    if (!tauriCore) {
      throw new Error("Tauri runtime unavailable (open inside LKTool desktop app)");
    }
    return tauriCore.invoke(cmd, args);
  }

  async function detectFolder(folderPath) {
    try {
      const res = await invoke("detect_folder", { folder: folderPath });
      applyDetectResponse(res);
    } catch (e) {
      showToast(String(e), "err");
    }
  }

  async function inspectPaths(paths) {
    if (!paths || !paths.length) return;
    try {
      const res = await invoke("inspect_paths", { paths });
      applyDetectResponse(res);
      logScanSummary(state.files);
    } catch (e) {
      showToast(String(e), "err");
    }
  }

  // -------------------------------------------------------------------------
  // Actions: Detailed Scan, Patch & Verify, Verify, Restore
  // -------------------------------------------------------------------------
  function logScanSummary(files) {
    const zh = state.lang === "zh";
    const L = t();
    clearLog();
    logRule(zh ? "详细扫描报告" : "Detailed Scan Report");

    for (const f of files) {
      if (f.error || !f.scan) {
        logLine(`【${f.name}】 ${f.error || "Read error"}`, "err");
        continue;
      }
      const s = f.scan;
      const arch = s.patch_a?.arch || s.patched_arch || "unknown";
      logLine(`【${f.name}】  ${fmtSize(s.file_size)}   MD5: ${s.md5}`, "head");
      logLine(
        `  ${zh ? "适配状态" : "Status  "}: ${L.fitDesc(s.fit, arch)}`,
        s.fit_ok ? "ok" : "err"
      );

      const h = s.header;
      if (h.valid) {
        logLine(
          `  ${zh ? "头部    " : "Header  "}: magic=0x${h.magic.toString(16).toUpperCase().padStart(8, "0")} · ext=0x${h.ext_magic.toString(16).toUpperCase().padStart(8, "0")} · hdr=0x${h.hdr_size.toString(16).toUpperCase()} · size=0x${h.data_size.toString(16).toUpperCase()} · name="${h.name}"`
        );
        logLine(
          zh
            ? `  负载尾部: 结束于 ${hexOff(s.payload_end)}，其后 ${s.tail_nonzero} 个非零字节`
            : `  Payload : ends at ${hexOff(s.payload_end)}, ${s.tail_nonzero} trailing non-zero bytes`,
          "muted"
        );
      } else {
        logLine(
          zh
            ? `  头部    : 异常 (magic=0x${h.magic.toString(16).toUpperCase().padStart(8, "0")})`
            : `  Header  : INVALID (magic=0x${h.magic.toString(16).toUpperCase().padStart(8, "0")})`,
          "err"
        );
      }

      if (s.warnings.length > 0) {
        logLine(
          zh ? `  警告文本: 检测到 ${s.warnings.length} 段（将按 NUL 边界安全清空）` : `  Warnings: ${s.warnings.length} segment(s) (safe NUL-bounded clearing)`
        );
        for (const w of s.warnings) {
          logLine(`    @${hexOff(w.start)}-${hexOff(w.end - 1)} (${String(w.len).padStart(2, " ")} B)  ${w.preview}`, "warn");
        }
      } else {
        logLine(zh ? "  警告文本: 无（可能已清空）" : "  Warnings: none", "ok");
      }

      if (s.patch_a) {
        const pa = s.patch_a;
        logLine(
          zh
            ? `  补丁点 A: @${hexOff(pa.offset)}  (${pa.match_count} 处命中)`
            : `  Patch A : @${hexOff(pa.offset)}  (${pa.match_count} match(es))`,
          pa.match_count === 1 ? "ok" : "err"
        );
        logLine(`            ${pa.old12_hex}  ->  ${pa.new12_hex}`, "muted");
        for (const ins of pa.disasm_before.slice(0, 6)) {
          logLine(`    ${ins.formatted}`, "asm");
        }
      } else if (s.already_patched && s.patched_offset !== null) {
        logLine(
          zh
            ? `  补丁点 A: @${hexOff(s.patched_offset)} 已打过补丁`
            : `  Patch A : already patched at @${hexOff(s.patched_offset)}`,
          "ok"
        );
        for (const ins of s.patched_disasm) {
          logLine(`    ${ins.formatted}`, "asm");
        }
      } else {
        logLine(
          zh ? "  补丁点 A: 未找到（安全拦截，拒绝修改）" : "  Patch A : not found (blocked for safety)",
          "err"
        );
      }

      for (const [k, cnt] of Object.entries(s.guards || {})) {
        if (cnt > 0) {
          logLine(
            zh
              ? `  内核参数: ${k.padEnd(30, " ")} ${cnt} 项（严格保护不改动）`
              : `  Kernel  : ${k.padEnd(30, " ")} ${cnt} item(s) (protected)`
          );
        }
      }
      logLine("");
    }

    setLogBadge(L.scanComplete(files.length), "pill-info");
    setStatus(L.scanComplete(files.length), "ok");
  }

  async function doScan() {
    const chosen = selectedFiles();
    const list = chosen.length ? chosen : state.files;
    if (!list.length) {
      showToast(t().selectAtLeastOne, "warn");
      return;
    }
    setBusy(true);
    try {
      const res = await invoke("inspect_paths", { paths: list.map((f) => f.path) });
      // Update cached scan data while keeping selection
      const map = new Map(res.files.map((f) => [f.path, f]));
      state.files = state.files.map((f) => (map.has(f.path) ? { ...map.get(f.path), checked: f.checked } : f));
      renderFiles();
      logScanSummary(list.map((f) => map.get(f.path) || f));
    } catch (e) {
      showToast(String(e), "err");
    } finally {
      setBusy(false);
    }
  }

  async function doPatch() {
    const L = t();
    const zh = state.lang === "zh";
    const chosen = selectedFiles();
    if (!chosen.length) {
      showToast(L.selectAtLeastOne, "warn");
      return;
    }
    if (!elOptA.checked && !elOptB.checked) {
      showToast(L.selectAtLeastOnePatch, "warn");
      return;
    }
    if (elOptInplace.checked) {
      const ok = await confirmModal(L.confirmInplaceTitle, L.confirmInplaceBody);
      if (!ok) return;
    }

    setBusy(true);
    clearLog();
    logRule(zh ? "开始打补丁并自动校验" : "Patching & Verifying Images");

    try {
      const batch = await invoke("patch_images", {
        req: {
          paths: chosen.map((f) => f.path),
          patch_a: elOptA.checked,
          patch_b: elOptB.checked,
          backup: elOptBak.checked || elOptInplace.checked,
          verify: true,
          inplace: elOptInplace.checked,
          zh,
        },
      });

      batch.results.forEach((r, idx) => {
        logLine("");
        logLine(`[${idx + 1}/${batch.results.length}] ${r.name}`, "head");
        if (r.md5_orig) logLine(`  ${zh ? "原始 MD5" : "Orig MD5"} : ${r.md5_orig}`, "muted");
        if (r.backup_path) {
          const bname = r.backup_path.split(/[\\/]/).pop();
          logLine(
            r.backup_created
              ? `  ${zh ? "已备份  " : "Backup  "} : ${bname}`
              : `  ${zh ? "已有备份" : "Backup  "} : ${bname} (${zh ? "保留原备份" : "preserved"})`,
            r.backup_created ? "ok" : "muted"
          );
        }

        for (const entry of r.logs) {
          logLine(`  ${entry.message}`, entry.level === "info" ? "" : entry.level);
        }

        if (r.output_path) {
          const oname = r.output_path.split(/[\\/]/).pop();
          if (r.md5_new) logLine(`  ${zh ? "新 MD5  " : "New MD5 "} : ${r.md5_new}`, "muted");
          logLine(`  ${zh ? "输出文件" : "Output  "} : ${oname}`, "ok");
        }

        if (r.verify) {
          const v = r.verify;
          logLine(
            zh
              ? `  自动校验 : ${v.passed ? "通过" : "异常"} · 差异 ${v.diff_total_bytes} 字节 / ${v.diffs.length} 段 · 内核参数${v.guards_ok ? "完好" : "异常"} · 警告残留 ${v.residual_warnings} · 头部${v.header_ok ? "未变" : "异常"}`
              : `  Verify   : ${v.passed ? "PASS" : "FAIL"} · diff ${v.diff_total_bytes} B / ${v.diffs.length} range(s) · guards ${v.guards_ok ? "OK" : "ERR"} · residual ${v.residual_warnings} · header ${v.header_ok ? "OK" : "ERR"}`,
            v.passed ? "ok" : "err"
          );
          for (const ins of v.disasm) {
            logLine(`    ${ins.formatted}`, "asm");
          }
        }
      });

      const summary = L.patchSummary(
        batch.patched_count,
        batch.skipped_count,
        batch.blocked_count,
        batch.error_count
      );
      logRule(summary);
      logLine(L.abReminder, "warn");

      const badgeCls = batch.error_count > 0 ? "pill-err" : batch.patched_count > 0 ? "pill-ok" : "pill-warn";
      setLogBadge(summary, badgeCls);
      setStatus(summary, batch.error_count > 0 ? "err" : "ok");
      showToast(summary, batch.error_count > 0 ? "err" : "ok");

      // Refresh file list state (backup / patched pills + scan status if inplace)
      if (state.folderExists) {
        await detectFolder(state.folder);
      }
    } catch (e) {
      logLine(String(e), "err");
      setLogBadge(zh ? "执行出错" : "Error", "pill-err");
      setStatus(String(e), "err");
      showToast(String(e), "err");
    } finally {
      setBusy(false);
    }
  }

  async function doVerify() {
    const L = t();
    const zh = state.lang === "zh";
    const chosen = selectedFiles();
    const list = chosen.length ? chosen : state.files;
    if (!list.length) {
      showToast(L.selectAtLeastOne, "warn");
      return;
    }

    setBusy(true);
    clearLog();
    logRule(zh ? "校验对比（原始备份 vs 当前输出）" : "Verification (Original Backup vs Output)");

    try {
      const results = await invoke("verify_images", {
        paths: list.map((f) => f.path),
        zh,
      });

      let allOk = true;
      for (const r of results) {
        if (!r.verify) {
          logLine(`【${r.name}】 ${r.message}`, r.status === "error" ? "err" : "warn");
          if (r.status === "error") allOk = false;
          continue;
        }
        const v = r.verify;
        if (!v.passed) allOk = false;
        logLine(`【${r.target_name}】  vs  ${r.backup_name}`, "head");
        logLine(`  ${zh ? "大小一致" : "Size    "} : ${v.size_same ? "OK" : "MISMATCH"}`, v.size_same ? "ok" : "err");
        logLine(`  ${zh ? "头部未变" : "Header  "} : ${v.header_ok ? "OK" : "CHANGED"}`, v.header_ok ? "ok" : "err");
        logLine(`  ${zh ? "补丁点 A" : "Patch A "} : ${v.patch_a_checked && v.patch_a_ok ? "OK" : "ERR"}`, v.patch_a_ok ? "ok" : "err");
        logLine(`  ${zh ? "差异统计" : "Diff    "} : ${v.diff_total_bytes} B / ${v.diffs.length}`);
        for (const d of v.diffs) {
          logLine(`    ${hexOff(d.start)}-${hexOff(d.end)} (${d.len} B)`, "muted");
        }
        for (const [k, [a, b]] of Object.entries(v.guards || {})) {
          logLine(
            `  ${zh ? "内核参数" : "Kernel  "} : ${k.padEnd(30, " ")} ${a} -> ${b}  ${a === b ? "OK" : "ERR"}`,
            a === b ? "ok" : "err"
          );
        }
        logLine(
          `  ${zh ? "警告残留" : "Residual"} : ${v.residual_warnings}`,
          v.residual_warnings === 0 ? "ok" : "warn"
        );
        logLine(`  MD5 orig : ${v.md5_orig}`, "muted");
        logLine(`  MD5 new  : ${v.md5_new}`, "muted");
        for (const ins of v.disasm) {
          logLine(`    ${ins.formatted}`, "asm");
        }
        logLine("");
      }

      setLogBadge(L.verifyComplete, allOk ? "pill-ok" : "pill-warn");
      setStatus(L.verifyComplete, allOk ? "ok" : "warn");
    } catch (e) {
      showToast(String(e), "err");
    } finally {
      setBusy(false);
    }
  }

  async function doRestore() {
    const L = t();
    const zh = state.lang === "zh";
    const chosen = selectedFiles();
    const list = chosen.length ? chosen : state.files;
    if (!list.length) {
      showToast(L.selectAtLeastOne, "warn");
      return;
    }

    const withBak = list.filter((f) => f.has_backup);
    if (!withBak.length) {
      showToast(L.noBackupToRestore, "warn");
      return;
    }

    const names = withBak.map((f) => `• ${f.name}`).join("\n");
    const ok = await confirmModal(L.confirmRestoreTitle, L.confirmRestoreBody(names));
    if (!ok) return;

    setBusy(true);
    clearLog();
    logRule(zh ? "还原原始备份" : "Restoring Backups");

    try {
      const results = await invoke("restore_images", {
        paths: withBak.map((f) => f.path),
        zh,
      });
      let restored = 0;
      for (const r of results) {
        logLine(r.message, r.restored ? "ok" : "err");
        if (r.restored) restored++;
      }
      const msg = L.restoreComplete(restored);
      setLogBadge(msg, restored > 0 ? "pill-ok" : "pill-warn");
      setStatus(msg, "ok");
      showToast(msg, "ok");

      if (state.folderExists) {
        await detectFolder(state.folder);
      }
    } catch (e) {
      showToast(String(e), "err");
    } finally {
      setBusy(false);
    }
  }

  // -------------------------------------------------------------------------
  // Event Wiring
  // -------------------------------------------------------------------------
  function syncInplaceBackupLock() {
    if (elOptInplace.checked) {
      elOptBak.checked = true;
      elOptBak.disabled = true;
      elBackupLock.hidden = false;
      elWrapBackup.classList.add("opt-locked");
    } else {
      elOptBak.disabled = false;
      elBackupLock.hidden = true;
      elWrapBackup.classList.remove("opt-locked");
    }
  }

  elOptInplace.addEventListener("change", syncInplaceBackupLock);

  $("btn-lang").addEventListener("click", () => {
    state.lang = state.lang === "zh" ? "en" : "zh";
    applyLang();
  });

  $("btn-theme").addEventListener("click", () => {
    state.theme = state.theme === "dark" ? "light" : "dark";
    applyTheme();
  });

  elDir.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      detectFolder(elDir.value);
    }
  });

  $("btn-refresh").addEventListener("click", () => detectFolder(elDir.value));

  $("btn-browse").addEventListener("click", async () => {
    try {
      const picked = await invoke("pick_folder", {
        initialDir: state.folderExists ? state.folder : null,
      });
      if (picked) {
        elDir.value = picked;
        await detectFolder(picked);
      }
    } catch (e) {
      showToast(String(e), "err");
    }
  });

  $("btn-add-files").addEventListener("click", async () => {
    try {
      const picked = await invoke("pick_files", {
        initialDir: state.folderExists ? state.folder : null,
      });
      if (picked && picked.length) {
        await inspectPaths(picked);
      }
    } catch (e) {
      showToast(String(e), "err");
    }
  });

  elBtnOpenDir.addEventListener("click", async () => {
    try {
      await invoke("open_folder", { folder: state.folder });
    } catch (e) {
      showToast(String(e), "err");
    }
  });

  $("btn-patch").addEventListener("click", doPatch);
  $("btn-scan").addEventListener("click", doScan);
  $("btn-verify").addEventListener("click", doVerify);
  $("btn-restore").addEventListener("click", doRestore);
  $("btn-clear-log").addEventListener("click", () => {
    clearLog();
    setLogBadge(t().ready, "pill-muted");
  });

  $("btn-copy-log").addEventListener("click", async () => {
    const text = elLog.innerText.trim();
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      showToast(t().copied, "ok");
    } catch (_) {
      // Fallback
    }
  });

  // -------------------------------------------------------------------------
  // Native Tauri v2 Drag & Drop
  // -------------------------------------------------------------------------
  async function setupDragDrop() {
    if (!tauriEvent) return;
    const overlay = $("drag-overlay");
    await tauriEvent.listen("tauri://drag-enter", () => {
      overlay.hidden = false;
    });
    await tauriEvent.listen("tauri://drag-leave", () => {
      overlay.hidden = true;
    });
    await tauriEvent.listen("tauri://drag-drop", (event) => {
      overlay.hidden = true;
      const paths = event?.payload?.paths;
      if (Array.isArray(paths) && paths.length > 0) {
        inspectPaths(paths);
      }
    });
  }

  // -------------------------------------------------------------------------
  // Bootstrap
  // -------------------------------------------------------------------------
  async function init() {
    applyLang();
    syncInplaceBackupLock();
    await setupDragDrop();

    if (tauriCore) {
      try {
        const initState = await invoke("get_initial_state");
        if (initState.version) {
          $("app-ver").textContent = `v${initState.version}`;
        }
        if (initState.start_dir) {
          elDir.value = initState.start_dir;
          await detectFolder(initState.start_dir);
        }
      } catch (e) {
        logLine(String(e), "err");
      }
    }
  }

  init();
})();
