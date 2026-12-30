/* ==========================================================================
   MTK LK Warning Patch — Single-Column Soft Sage Frontend Controller
   ========================================================================== */
(() => {
  "use strict";

  const tauriCore = window.__TAURI__?.core;
  const tauriEvent = window.__TAURI__?.event;

  const I18N = {
    zh: {
      title: "MTK LK 去警告工具",
      dirPlaceholder: "固件目录路径",
      browseFolder: "目录",
      pickFiles: "文件",
      slotsTitle: "镜像分区",
      emptyTitle: "把回读出来的 lk 镜像拖进来",
      abSame: "双槽内容一致，刷机时两个都要刷入",
      abMulti: "检测到多个 lk 槽位，刷机时请成对刷入",
      patchModeTitle: "处理方式",
      optPatchA: "跳过 5 秒警告",
      optPatchB: "清空文字",
      optPatchDm: "去除 dm-verity 5 秒关机",
      dmHintDefault: "Android 10+",
      dmHintHit: (arch) => `已命中 · ${arch === "arm64" ? "ARM64" : "ARM32"}`,
      dmHintPatched: "已修补",
      dmHintUnavailable: "低版本无此项",
      outNewFile: "另存 _patched",
      outInplace: "覆盖原文件（自动备份）",
      btnPatch: "移除开机 5 秒警告",
      btnRestore: "还原原始备份",
      ready: "就绪",
      working: "正在处理...",
      dragText: "松开鼠标交给我就好",
      langBtn: "EN",
      dirNotFound: "目录不存在",
      noImagesFound: "该目录下还没有 lk 镜像",
      hasBackup: "有备份",
      selectAtLeastOne: "先选一个可处理的 lk 镜像吧",
      selectAtLeastOnePatch: "至少要开启一种处理方式哦",
      confirmInplaceTitle: "覆盖原始镜像？",
      confirmInplaceBody: "将直接写入选中的原文件。\n修改前会自动保存 *_original_backup.*，随时可以还原。",
      confirmRestoreTitle: "还原原始备份？",
      confirmRestoreBody: (names) => `将用备份恢复以下镜像：\n\n${names}`,
      cancel: "取消",
      confirm: "继续",
      detectedN: (n) => `已识别 ${n} 个镜像`,
      patchOkTitle: (n) => `搞定！已生成 ${n} 个补丁镜像并校验通过`,
      patchOkSub: "记得把 A/B 双槽一起刷入，原始备份已妥善留好",
      patchSkippedTitle: "这些镜像已经是修补过的状态了",
      patchBlockedTitle: "选中的镜像不支持修补，已安全拦截",
      patchErrTitle: "处理时遇到一点问题，原文件未受损",
      restoreOkTitle: (n) => `已从备份还原 ${n} 个原始镜像`,
      specialTag: (fit) => {
        switch (fit) {
          case "already_patched": return { text: "已修补", cls: "tag-info" };
          case "empty_file": return { text: "空文件", cls: "tag-err" };
          case "all_zero": return { text: "空槽跳过", cls: "tag-err" };
          case "bad_magic": return { text: "非 LK", cls: "tag-err" };
          case "no_signature": return { text: "不支持", cls: "tag-err" };
          case "ambiguous": return { text: "多重命中", cls: "tag-err" };
          default: return null;
        }
      },
      archShort: (arch) => {
        if (arch === "pre_a10") return "Android <10";
        if (arch === "a10_plus") return "Android 10+";
        return "";
      },
    },
    en: {
      title: "MTK LK Warning Patch",
      dirPlaceholder: "Firmware folder path",
      browseFolder: "Folder",
      pickFiles: "Files",
      slotsTitle: "Partitions",
      emptyTitle: "Drop your dumped lk.img folder here",
      abSame: "Identical A/B slots — remember to flash both",
      abMulti: "Multiple lk slots detected — flash both active slots",
      patchModeTitle: "Patch Mode",
      optPatchA: "Skip 5s Warning",
      optPatchB: "Zero Text",
      optPatchDm: "Remove dm-verity 5s Power-Off",
      dmHintDefault: "Android 10+",
      dmHintHit: (arch) => `Detected · ${arch === "arm64" ? "ARM64" : "ARM32"}`,
      dmHintPatched: "Patched",
      dmHintUnavailable: "Android 10+ only",
      outNewFile: "Save _patched",
      outInplace: "Overwrite (auto backup)",
      btnPatch: "Remove 5s Boot Warning",
      btnRestore: "Restore Backups",
      ready: "Ready",
      working: "Patching...",
      dragText: "Drop files right here",
      langBtn: "中文",
      dirNotFound: "Folder not found",
      noImagesFound: "No lk images found here",
      hasBackup: "Backup",
      selectAtLeastOne: "Pick at least one compatible lk image first",
      selectAtLeastOnePatch: "Enable at least one patch option",
      confirmInplaceTitle: "Overwrite original files?",
      confirmInplaceBody: "Selected images will be modified in place.\nBackups (*_original_backup.*) are saved automatically first.",
      confirmRestoreTitle: "Restore original backups?",
      confirmRestoreBody: (names) => `Restore these images from backup:\n\n${names}`,
      cancel: "Cancel",
      confirm: "Continue",
      detectedN: (n) => `${n} image(s) detected`,
      patchOkTitle: (n) => `All set! ${n} image(s) patched & verified`,
      patchOkSub: "Flash both A/B slots together; original backups are safe",
      patchSkippedTitle: "Selected images are already patched",
      patchBlockedTitle: "Selected images aren't supported — safely skipped",
      patchErrTitle: "Something went wrong — originals are untouched",
      restoreOkTitle: (n) => `Restored ${n} original image(s)`,
      specialTag: (fit) => {
        switch (fit) {
          case "already_patched": return { text: "Patched", cls: "tag-info" };
          case "empty_file": return { text: "Empty", cls: "tag-err" };
          case "all_zero": return { text: "Zero Slot", cls: "tag-err" };
          case "bad_magic": return { text: "Not LK", cls: "tag-err" };
          case "no_signature": return { text: "Unsupported", cls: "tag-err" };
          case "ambiguous": return { text: "Ambiguous", cls: "tag-err" };
          default: return null;
        }
      },
      archShort: (arch) => {
        if (arch === "pre_a10") return "Android <10";
        if (arch === "a10_plus") return "Android 10+";
        return "";
      },
    },
  };

  const state = {
    lang: localStorage.getItem("lk_lang") || "zh",
    theme: localStorage.getItem("lk_theme") ||
      (window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light"),
    folder: "",
    folderExists: false,
    files: [],
    allIdentical: false,
    patchA: true,
    patchB: true,
    patchDmVerity: true,
    inplace: false,
    busy: false,
    banner: null,
  };

  const $ = (id) => document.getElementById(id);
  const elDir = $("dir-input");
  const elFileList = $("file-list");
  const elEmpty = $("empty-state");
  const elSummary = $("detect-summary");
  const elOpenDir = $("btn-open-dir");
  const elBanner = $("mascot-banner");
  const elMascotImg = $("mascot-img");
  const elMascotMsg = $("mascot-msg");
  const elMascotSub = $("mascot-sub");
  const elTileA = $("tile-patch-a");
  const elTileB = $("tile-patch-b");
  const elTileDm = $("tile-patch-dm");
  const elDmHint = $("dm-tile-hint");
  const elSegPatched = $("seg-patched");
  const elSegInplace = $("seg-inplace");
  const elStatus = $("status-text");
  const elBtnRestore = $("btn-restore");

  function t() {
    return I18N[state.lang];
  }

  function fmtSize(bytes) {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  }

  // -------------------------------------------------------------------------
  // Theme & Language
  // -------------------------------------------------------------------------
  function applyTheme() {
    document.documentElement.setAttribute("data-theme", state.theme);
    localStorage.setItem("lk_theme", state.theme);
    const dark = state.theme === "dark";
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
    elDir.placeholder = L.dirPlaceholder;
    $("empty-title").textContent = L.emptyTitle;
    $("drag-overlay-text").textContent = L.dragText;
    $("btn-lang").textContent = L.langBtn;
    $("modal-cancel").textContent = L.cancel;
    $("modal-confirm").textContent = L.confirm;

    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const key = el.getAttribute("data-i18n");
      if (typeof L[key] === "string") el.textContent = L[key];
    });

    applyTheme();
    renderFiles();
    syncPatchTiles();
    renderDefaultBannerIfNeeded();
    if (!state.files.length && !state.folder) {
      elStatus.textContent = L.ready;
    }
  }

  // -------------------------------------------------------------------------
  // Character Prompt Banner
  // -------------------------------------------------------------------------
  function showBanner(mood, imgFile, msg, sub = "") {
    state.banner = { mood, imgFile, msg, sub };
    elBanner.hidden = false;
    elBanner.className = "mascot-banner" + (mood ? ` is-${mood}` : "");
    elMascotImg.src = `assets/${imgFile}`;
    elMascotMsg.textContent = msg;
    if (sub) {
      elMascotSub.hidden = false;
      elMascotSub.textContent = sub;
    } else {
      elMascotSub.hidden = true;
    }
  }

  function hideBanner() {
    state.banner = null;
    elBanner.hidden = true;
  }

  function renderDefaultBannerIfNeeded() {
    const L = t();
    const readyCount = state.files.filter((f) => f.scan?.fit_ok).length;
    if (!state.files.length) {
      hideBanner();
      return;
    }
    if (readyCount >= 2) {
      showBanner("warn", "mascot-remind.png", state.allIdentical ? L.abSame : L.abMulti);
    } else if (readyCount === 0) {
      showBanner("err", "mascot-remind.png", L.patchBlockedTitle);
    } else {
      hideBanner();
    }
  }

  function confirmModal(title, body) {
    return new Promise((resolve) => {
      $("modal-title").textContent = title;
      $("modal-body").textContent = body;
      const backdrop = $("modal-backdrop");
      backdrop.hidden = false;

      const done = (ok) => {
        backdrop.hidden = true;
        $("modal-confirm").onclick = null;
        $("modal-cancel").onclick = null;
        backdrop.onclick = null;
        resolve(ok);
      };

      $("modal-confirm").onclick = () => done(true);
      $("modal-cancel").onclick = () => done(false);
      backdrop.onclick = (e) => { if (e.target === backdrop) done(false); };
    });
  }

  function setBusy(busy) {
    state.busy = busy;
    ["btn-patch", "btn-browse", "btn-add-files", "btn-refresh", "btn-restore"]
      .forEach((id) => { $(id).disabled = busy; });
    if (busy) elStatus.textContent = t().working;
  }

  // -------------------------------------------------------------------------
  // Render Partition Cards
  // -------------------------------------------------------------------------
  function renderFiles() {
    const L = t();
    elOpenDir.hidden = !state.folderExists;
    const anyBackup = state.files.some((f) => f.has_backup);
    elBtnRestore.hidden = !anyBackup;

    if (!state.files.length) {
      elFileList.hidden = true;
      elEmpty.hidden = false;
      elSummary.textContent = "";
      return;
    }

    elEmpty.hidden = true;
    elFileList.hidden = false;
    elFileList.innerHTML = "";
    elSummary.textContent = `${state.files.length}`;

    state.files.forEach((f, idx) => {
      const s = f.scan;
      const isBlocked = !s || !s.fit_ok;
      const arch = s?.patch_a?.arch || s?.patched_arch || "unknown";

      const item = document.createElement("div");
      item.className = `slot-item${f.checked ? " selected" : ""}${isBlocked ? " blocked" : ""}`;

      const top = document.createElement("div");
      top.className = "slot-top";

      const idBox = document.createElement("div");
      idBox.className = "slot-id";

      const chk = document.createElement("span");
      chk.className = "slot-check";

      const nameEl = document.createElement("span");
      nameEl.className = "slot-name";
      nameEl.textContent = f.name;

      const sizeEl = document.createElement("span");
      sizeEl.className = "slot-size";
      sizeEl.textContent = fmtSize(f.size);

      idBox.append(chk, nameEl, sizeEl);

      const right = document.createElement("div");
      right.className = "slot-right";

      if (f.has_backup) {
        const bakTag = document.createElement("span");
        bakTag.className = "tag tag-bak";
        bakTag.textContent = L.hasBackup;
        right.appendChild(bakTag);
      }

      const special = f.error
        ? { text: state.lang === "zh" ? "读取失败" : "Error", cls: "tag-err" }
        : (s ? L.specialTag(s.fit) : null);

      if (special) {
        const tag = document.createElement("span");
        tag.className = `tag ${special.cls}`;
        tag.textContent = special.text;
        right.appendChild(tag);
      } else {
        const archTxt = L.archShort(arch);
        if (archTxt) {
          const archEl = document.createElement("span");
          archEl.className = "slot-arch";
          archEl.textContent = archTxt;
          right.appendChild(archEl);
        }
      }

      top.append(idBox, right);

      const barWrap = document.createElement("div");
      barWrap.className = "slot-bar-wrap";

      const bar = document.createElement("div");
      bar.className = "slot-bar";

      const fill = document.createElement("div");
      fill.className = "slot-bar-fill";
      const pct = s && s.header.valid && s.file_size > 0
        ? Math.max(5, Math.min(100, Math.round((s.payload_end / s.file_size) * 100)))
        : 0;
      fill.style.width = `${pct}%`;
      bar.appendChild(fill);

      const barLbl = document.createElement("span");
      barLbl.className = "slot-bar-label";
      if (s && s.header.valid) {
        barLbl.textContent = `${pct}%`;
      } else if (s && s.fit === "all_zero") {
        barLbl.textContent = "0x00";
      } else {
        barLbl.textContent = "--";
      }

      barWrap.append(bar, barLbl);
      item.append(top, barWrap);

      item.addEventListener("click", () => {
        state.files[idx].checked = !state.files[idx].checked;
        item.classList.toggle("selected", state.files[idx].checked);
      });

      elFileList.appendChild(item);
    });
  }

  function applyDetectResponse(res, keepBanner = false) {
    state.folder = res.folder || "";
    state.folderExists = !!res.folder_exists;
    state.allIdentical = !!res.all_identical;
    if (res.folder) elDir.value = res.folder;

    state.files = (res.files || []).map((f) => {
      const dmPending = Boolean(f.scan?.dm_verity && !f.scan.dm_verity.all_patched);
      const autoCheck = Boolean(
        f.scan &&
          (f.scan.fit === "ready" ||
            dmPending ||
            (f.scan.fit === "already_patched" && f.scan.warnings.length > 0))
      );
      return { ...f, checked: autoCheck };
    });

    renderFiles();
    syncPatchTiles();
    if (!keepBanner) {
      renderDefaultBannerIfNeeded();
    }

    if (state.files.length > 0) {
      elStatus.textContent = t().detectedN(state.files.length);
    } else {
      elStatus.textContent = state.folder
        ? (state.folderExists ? t().noImagesFound : t().dirNotFound)
        : t().ready;
    }
  }

  function selectedFiles() {
    return state.files.filter((f) => f.checked);
  }

  // -------------------------------------------------------------------------
  // Backend Calls
  // -------------------------------------------------------------------------
  async function invoke(cmd, args = {}) {
    if (!tauriCore) throw new Error("Tauri runtime unavailable");
    return tauriCore.invoke(cmd, args);
  }

  async function detectFolder(folderPath) {
    try {
      const res = await invoke("detect_folder", { folder: folderPath });
      applyDetectResponse(res);
    } catch (e) {
      showBanner("err", "mascot-remind.png", String(e));
    }
  }

  async function inspectPaths(paths) {
    if (!paths?.length) return;
    try {
      const res = await invoke("inspect_paths", { paths });
      applyDetectResponse(res);
    } catch (e) {
      showBanner("err", "mascot-remind.png", String(e));
    }
  }

  async function doPatch() {
    const L = t();
    const zh = state.lang === "zh";
    const chosen = selectedFiles();
    if (!chosen.length) {
      showBanner("warn", "mascot-remind.png", L.selectAtLeastOne);
      return;
    }
    const dmAvailable = chosen.some((f) => Boolean(f.scan?.dm_verity));
    const effectiveDm = state.patchDmVerity && dmAvailable;
    if (!state.patchA && !state.patchB && !effectiveDm) {
      showBanner("warn", "mascot-remind.png", L.selectAtLeastOnePatch);
      return;
    }
    if (state.inplace) {
      const ok = await confirmModal(L.confirmInplaceTitle, L.confirmInplaceBody);
      if (!ok) return;
    }

    setBusy(true);
    try {
      const batch = await invoke("patch_images", {
        req: {
          paths: chosen.map((f) => f.path),
          patch_a: state.patchA,
          patch_b: state.patchB,
          patch_dm_verity: state.patchDmVerity,
          backup: true,
          verify: true,
          inplace: state.inplace,
          zh,
        },
      });

      if (batch.error_count > 0) {
        showBanner("err", "mascot-remind.png", L.patchErrTitle);
        elStatus.textContent = L.patchErrTitle;
      } else if (batch.patched_count > 0) {
        showBanner(
          "ok",
          "mascot-done.png",
          L.patchOkTitle(batch.patched_count),
          batch.patched_count >= 2 ? L.patchOkSub : ""
        );
        elStatus.textContent = L.patchOkTitle(batch.patched_count);
      } else if (batch.skipped_count > 0) {
        showBanner("ok", "mascot-done.png", L.patchSkippedTitle);
        elStatus.textContent = L.patchSkippedTitle;
      } else {
        showBanner("err", "mascot-remind.png", L.patchBlockedTitle);
        elStatus.textContent = L.patchBlockedTitle;
      }

      if (state.folderExists) {
        const res = await invoke("detect_folder", { folder: state.folder });
        applyDetectResponse(res, true);
      }
    } catch (e) {
      showBanner("err", "mascot-remind.png", String(e));
      elStatus.textContent = String(e);
    } finally {
      setBusy(false);
    }
  }

  async function doRestore() {
    const L = t();
    const zh = state.lang === "zh";
    const withBak = state.files.filter((f) => f.has_backup);
    if (!withBak.length) return;

    const names = withBak.map((f) => f.name).join("\n");
    const ok = await confirmModal(L.confirmRestoreTitle, L.confirmRestoreBody(names));
    if (!ok) return;

    setBusy(true);
    try {
      const results = await invoke("restore_images", {
        paths: withBak.map((f) => f.path),
        zh,
      });
      const restored = results.filter((r) => r.restored).length;
      if (restored > 0) {
        showBanner("ok", "mascot-done.png", L.restoreOkTitle(restored));
        elStatus.textContent = L.restoreOkTitle(restored);
      }
      if (state.folderExists) {
        const res = await invoke("detect_folder", { folder: state.folder });
        applyDetectResponse(res, true);
      }
    } catch (e) {
      showBanner("err", "mascot-remind.png", String(e));
    } finally {
      setBusy(false);
    }
  }

  // -------------------------------------------------------------------------
  // Controls Wiring
  // -------------------------------------------------------------------------
  function syncPatchTiles() {
    const L = t();
    elTileA.classList.toggle("active", state.patchA);
    elTileA.setAttribute("aria-pressed", String(state.patchA));
    elTileB.classList.toggle("active", state.patchB);
    elTileB.setAttribute("aria-pressed", String(state.patchB));

    // Context-aware dm-verity tile (Android 10+ only)
    const dmSample = state.files.find((f) => f.scan?.dm_verity)?.scan?.dm_verity || null;
    const hasLoaded = state.files.length > 0;
    const unavailable = hasLoaded && !dmSample;

    elTileDm.classList.toggle("is-unavailable", unavailable);
    elTileDm.classList.toggle("active", !unavailable && state.patchDmVerity);
    elTileDm.setAttribute("aria-pressed", String(!unavailable && state.patchDmVerity));
    elTileDm.disabled = unavailable;

    if (!hasLoaded) {
      elDmHint.textContent = L.dmHintDefault;
    } else if (!dmSample) {
      elDmHint.textContent = L.dmHintUnavailable;
    } else if (dmSample.all_patched) {
      elDmHint.textContent = L.dmHintPatched;
    } else {
      elDmHint.textContent = L.dmHintHit(dmSample.arch);
    }
  }

  function syncOutputSwitch() {
    elSegPatched.classList.toggle("active", !state.inplace);
    elSegPatched.setAttribute("aria-checked", String(!state.inplace));
    elSegInplace.classList.toggle("active", state.inplace);
    elSegInplace.classList.toggle("warn-mode", state.inplace);
    elSegInplace.setAttribute("aria-checked", String(state.inplace));
  }

  elTileA.addEventListener("click", () => {
    state.patchA = !state.patchA;
    syncPatchTiles();
  });

  elTileB.addEventListener("click", () => {
    state.patchB = !state.patchB;
    syncPatchTiles();
  });

  elTileDm.addEventListener("click", () => {
    if (elTileDm.disabled) return;
    state.patchDmVerity = !state.patchDmVerity;
    syncPatchTiles();
  });

  elSegPatched.addEventListener("click", () => {
    state.inplace = false;
    syncOutputSwitch();
  });

  elSegInplace.addEventListener("click", () => {
    state.inplace = true;
    syncOutputSwitch();
  });

  $("btn-lang").addEventListener("click", () => {
    state.lang = state.lang === "zh" ? "en" : "zh";
    applyLang();
  });

  $("btn-theme").addEventListener("click", () => {
    state.theme = state.theme === "dark" ? "light" : "dark";
    applyTheme();
  });

  elDir.addEventListener("keydown", (e) => {
    if (e.key === "Enter") detectFolder(elDir.value);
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
      showBanner("err", "mascot-remind.png", String(e));
    }
  });

  $("btn-add-files").addEventListener("click", async () => {
    try {
      const picked = await invoke("pick_files", {
        initialDir: state.folderExists ? state.folder : null,
      });
      if (picked?.length) await inspectPaths(picked);
    } catch (e) {
      showBanner("err", "mascot-remind.png", String(e));
    }
  });

  elOpenDir.addEventListener("click", async () => {
    try {
      await invoke("open_folder", { folder: state.folder });
    } catch (e) {
      showBanner("err", "mascot-remind.png", String(e));
    }
  });

  $("btn-patch").addEventListener("click", doPatch);
  elBtnRestore.addEventListener("click", doRestore);

  async function setupDragDrop() {
    if (!tauriEvent) return;
    const overlay = $("drag-overlay");
    await tauriEvent.listen("tauri://drag-enter", () => { overlay.hidden = false; });
    await tauriEvent.listen("tauri://drag-leave", () => { overlay.hidden = true; });
    await tauriEvent.listen("tauri://drag-drop", (event) => {
      overlay.hidden = true;
      const paths = event?.payload?.paths;
      if (Array.isArray(paths) && paths.length > 0) inspectPaths(paths);
    });
  }

  async function init() {
    applyLang();
    syncPatchTiles();
    syncOutputSwitch();
    await setupDragDrop();

    if (tauriCore) {
      try {
        const initState = await invoke("get_initial_state");
        if (initState.start_dir) {
          elDir.value = initState.start_dir;
          await detectFolder(initState.start_dir);
        }
      } catch (e) {
        showBanner("err", "mascot-remind.png", String(e));
      }
    }
  }

  init();
})();
