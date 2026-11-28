(() => {
  "use strict";

  const POLLING_HEIGHTS = {
    125: 34,
    250: 52,
    500: 74,
    1000: 96,
  };

  const DEBOUNCE_OPTIONS = [1, 2, 4, 8, 12, 15, 20];

  // Browser KeyboardEvent.code -> USB HID Usage ID
  const CODE_TO_HID = (() => {
    const m = {};
    for (let i = 0; i < 26; i++) {
      m["Key" + String.fromCharCode(65 + i)] = 0x04 + i;
    }
    const digits = [1, 2, 3, 4, 5, 6, 7, 8, 9, 0];
    digits.forEach((d, idx) => {
      m["Digit" + d] = 0x1e + idx;
    });
    for (let f = 1; f <= 12; f++) m["F" + f] = 0x3a + (f - 1);
    Object.assign(m, {
      Enter: 0x28, Escape: 0x29, Backspace: 0x2a, Tab: 0x2b, Space: 0x2c,
      Minus: 0x2d, Equal: 0x2e, BracketLeft: 0x2f, BracketRight: 0x30, Backslash: 0x31,
      Semicolon: 0x33, Quote: 0x34, Backquote: 0x35, Comma: 0x36, Period: 0x37, Slash: 0x38,
      CapsLock: 0x39, PrintScreen: 0x46, ScrollLock: 0x47, Pause: 0x48,
      Insert: 0x49, Home: 0x4a, PageUp: 0x4b, Delete: 0x4c, End: 0x4d, PageDown: 0x4e,
      ArrowRight: 0x4f, ArrowLeft: 0x50, ArrowDown: 0x51, ArrowUp: 0x52,
      NumLock: 0x53, NumpadDivide: 0x54, NumpadMultiply: 0x55, NumpadSubtract: 0x56,
      NumpadAdd: 0x57, NumpadEnter: 0x58,
      Numpad1: 0x59, Numpad2: 0x5a, Numpad3: 0x5b, Numpad4: 0x5c, Numpad5: 0x5d,
      Numpad6: 0x5e, Numpad7: 0x5f, Numpad8: 0x60, Numpad9: 0x61, Numpad0: 0x62,
      NumpadDecimal: 0x63, ContextMenu: 0x65,
      ControlLeft: 224, ShiftLeft: 225, AltLeft: 226, MetaLeft: 227,
      ControlRight: 228, ShiftRight: 229, AltRight: 230, MetaRight: 231,
    });
    return m;
  })();

  const WALLPAPER_PRESETS = [
    "m3-crimson",
    "obsidian-aurora",
    "cyber-indigo",
    "wolf-gold",
    "emerald-pulse",
    "pure-minimal",
  ];
  const MOUSE_FINISHES = ["obsidian", "frost", "sakura", "sunset"];
  const DEFAULT_DPI_COLORS = ["#ff0000", "#00ff00", "#0000ff", "#800080", "#ffff00", "#00ffff"];
  const DEFAULT_WALLPAPER = {
    mode: "preset",
    preset: "m3-crimson",
    custom_path: "",
    custom_url: "",
    blur: 0,
    dim: 28,
    opacity: 88,
  };

  const store = {
    view: "lobby",
    connected: false,
    error: "",
    state: null,
    devices: [],
    config: {
      lang: "vi",
      theme: "glass",
      mouse_finish: "obsidian",
      wallpaper: { ...DEFAULT_WALLPAPER },
      macros: [],
    },
    catalog: { actions: [], hid_keys: [], supported_models: [], app_version: "0.1.0", platform: "windows", udev_rule_installed: true },
    page: "keys",
    selectedSlot: 0,
    keyTab: "system",
    keySearch: "",
    comboKeys: [],
    macroLoop: 0,
    selectedMacroForBind: 0,
    selectedMacroSlot: 0,
    isRecording: false,
    lastRecTime: 0,
    wallpaperOpen: false,
    addDeviceOpen: false,
    scanningDevices: false,
  };

  let wpCommitTimer = null;
  let dpiSelectTimer = null;
  let dpiReqSeq = 0;

  async function rpc(action, params = {}) {
    const invoke = window.__TAURI__?.core?.invoke;
    if (!invoke) {
      throw new Error("Tauri IPC bridge unavailable");
    }
    return await invoke("rpc", { action, params });
  }

  function handleHostEvent(name, data) {
    if (!store.state) return;
    if (name === "dpi_changed" && typeof data.active_dpi === "number") {
      store.state.active_dpi = data.active_dpi;
      if (store.view === "lobby") renderLobby();
      else renderAll();
    } else if (name === "battery") {
      if (typeof data.battery === "number") store.state.battery = data.battery;
      if (typeof data.is_sleep === "boolean") store.state.is_sleep = data.is_sleep;
      if (typeof data.charging === "boolean") store.state.charging = data.charging;
      renderChrome();
      if (store.view === "lobby") renderLobby();
    }
  }

  if (window.__TAURI__?.event?.listen) {
    window.__TAURI__.event.listen("smailwolf-event", (event) => {
      const payload = event?.payload;
      if (payload?.name) {
        handleHostEvent(payload.name, payload.data || {});
      }
    });
  }

  function tr() {
    return window.SW_I18N[store.config.lang] || window.SW_I18N.vi;
  }

  function escHtml(str) {
    return String(str ?? "")
      .replace(/&/g, "&amp;")
      .replace(/"/g, "&quot;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;");
  }

  function hidLabel(code) {
    const found = store.catalog.hid_keys.find((k) => k.code === code);
    return found ? found.label : `0x${code.toString(16)}`;
  }

  function showToast(msg, isErr = false) {
    const box = document.getElementById("toast-container");
    const el = document.createElement("div");
    el.className = `toast ${isErr ? "is-err" : ""}`;
    el.textContent = msg;
    box.appendChild(el);
    setTimeout(() => el.remove(), 2600);
  }

  function openConfirm(title, body, onConfirm) {
    const backdrop = document.getElementById("modal-backdrop");
    document.getElementById("modal-title").textContent = title;
    document.getElementById("modal-body").textContent = body;
    const cancelBtn = document.getElementById("modal-cancel");
    const okBtn = document.getElementById("modal-confirm");
    cancelBtn.textContent = tr().cancel;
    okBtn.textContent = tr().confirm;
    backdrop.hidden = false;
    const close = () => { backdrop.hidden = true; };
    cancelBtn.onclick = close;
    okBtn.onclick = () => {
      close();
      onConfirm();
    };
  }

  async function mutate(action, params = {}, quiet = false) {
    try {
      const res = await rpc(action, params);
      if (res && res.state) {
        store.state = res.state;
        renderAll();
      }
      if (!quiet) showToast(tr().saved);
      return res;
    } catch (err) {
      showToast(tr().errorPrefix + (err?.message || err), true);
      throw err;
    }
  }

  function navIcon(id) {
    const icons = {
      keys: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="6" y="2" width="12" height="20" rx="6"/><line x1="12" y1="6" x2="12" y2="10"/></svg>`,
      dpi: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 3"/></svg>`,
      performance: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M13 2L3 14h9l-1 8 10-12h-9l1-8z"/></svg>`,
      macros: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/></svg>`,
      params: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/></svg>`,
      system: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>`,
    };
    return icons[id] || "";
  }

  function formatSleepMinutes(min) {
    const t = tr();
    if (!min || min <= 0) return t.params.offLabel;
    return `${min} ${t.params.minuteUnit}`;
  }

  function activeLedColor() {
    if (!store.state || !store.state.dpi_stages.length) return "#00ff00";
    const st = store.state.dpi_stages[store.state.active_dpi] || store.state.dpi_stages[0];
    return st.color || "#00ff00";
  }

  function cssUrl(url) {
    return `url("${String(url || "").replace(/\\/g, "\\\\").replace(/"/g, '\\"')}")`;
  }

  function resolveCustomWallpaperUrl(wp) {
    if (wp.custom_path) {
      const convert = window.__TAURI__?.core?.convertFileSrc;
      if (convert) return convert(wp.custom_path);
      return wp.custom_url || wp.custom_path;
    }
    return wp.custom_url || "";
  }

  function getWallpaper() {
    const raw = store.config?.wallpaper;
    const wp = { ...DEFAULT_WALLPAPER, ...(raw && typeof raw === "object" ? raw : {}) };
    if (!WALLPAPER_PRESETS.includes(wp.preset)) wp.preset = DEFAULT_WALLPAPER.preset;
    wp.custom_url = resolveCustomWallpaperUrl(wp);
    if (wp.mode !== "custom" || !wp.custom_url) wp.mode = "preset";
    wp.blur = Math.max(0, Math.min(24, Number(wp.blur) || 0));
    wp.dim = Math.max(0, Math.min(85, Number(wp.dim ?? DEFAULT_WALLPAPER.dim)));
    wp.opacity = Math.max(25, Math.min(100, Number(wp.opacity ?? DEFAULT_WALLPAPER.opacity)));
    return wp;
  }

  function applyWallpaper() {
    const wp = getWallpaper();
    const root = document.documentElement.style;
    root.setProperty("--wp-blur", `${wp.blur}px`);
    root.setProperty("--wp-dim", (wp.dim / 100).toFixed(2));
    root.setProperty("--wp-opacity", (wp.opacity / 100).toFixed(2));
    document.body.classList.toggle("wp-no-blur", wp.blur === 0);

    const presetLayer = document.getElementById("bg-preset-layer");
    const customLayer = document.getElementById("bg-custom-layer");
    const swatchEl = document.getElementById("wp-trigger-swatch");

    if (presetLayer) {
      presetLayer.className = `bg-preset-layer wp-preset-${wp.preset}`;
      presetLayer.hidden = wp.mode === "custom" && Boolean(wp.custom_url);
    }
    if (customLayer) {
      const hasCustom = wp.mode === "custom" && Boolean(wp.custom_url);
      customLayer.hidden = !hasCustom;
      customLayer.style.backgroundImage = hasCustom ? cssUrl(wp.custom_url) : "";
    }
    if (swatchEl) {
      if (wp.mode === "custom" && wp.custom_url) {
        swatchEl.className = "wp-trigger-swatch";
        swatchEl.style.backgroundImage = cssUrl(wp.custom_url);
      } else {
        swatchEl.className = `wp-trigger-swatch wp-preset-${wp.preset}`;
        swatchEl.style.backgroundImage = "";
      }
    }
  }

  function commitWallpaperPrefs(partial, immediate = false) {
    const nextWp = { ...getWallpaper(), ...partial };
    store.config.wallpaper = nextWp;
    applyWallpaper();

    const flush = () => {
      wpCommitTimer = null;
      rpc("set_ui_prefs", { wallpaper: store.config.wallpaper }).catch(() => {});
    };
    if (wpCommitTimer) {
      clearTimeout(wpCommitTimer);
      wpCommitTimer = null;
    }
    if (immediate) flush();
    else wpCommitTimer = setTimeout(flush, 180);
  }

  function currentFinish() {
    return MOUSE_FINISHES.includes(store.config.mouse_finish)
      ? store.config.mouse_finish
      : "obsidian";
  }

  function renderChrome() {
    const t = tr();
    const isSolid = store.config.theme === "solid";
    document.body.classList.toggle("theme-solid", isSolid);
    document.body.classList.toggle("theme-glass", !isSolid);
    document.body.classList.toggle("view-lobby", store.view === "lobby");
    document.body.classList.toggle("view-editor", store.view === "editor");
    document.body.setAttribute("data-finish", currentFinish());

    document.getElementById("btn-back-lobby").hidden = store.view !== "editor";
    document.getElementById("btn-wallpaper").classList.toggle("is-open", store.wallpaperOpen);
    document.getElementById("btn-theme").textContent = isSolid ? "Solid" : "Glass";
    document.getElementById("btn-lang").textContent = store.config.lang.toUpperCase();
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const k = el.getAttribute("data-i18n");
      if (t[k]) el.textContent = t[k];
    });
    applyWallpaper();

    const connPill = document.getElementById("conn-pill");
    const batPill = document.getElementById("battery-pill");
    const demoBtn = document.getElementById("btn-demo-toggle");

    if (store.connected && store.state) {
      const s = store.state;
      const modeText = s.is_demo ? t.demoMode : (s.is_wireless ? t.wirelessMode : t.wiredMode);
      connPill.className = `pill ${s.is_demo ? "pill-demo" : "pill-ok"}`;
      connPill.textContent = modeText;
      batPill.hidden = false;
      const batPrefix = s.charging ? `⚡ ` : s.is_sleep ? `${t.sleeping} · ` : "";
      batPill.textContent = `${batPrefix}${s.battery}%`;

      document.getElementById("sidebar-device-name").textContent = s.device_name;
      document.getElementById("sidebar-bat").textContent = s.charging ? `⚡ ${s.battery}%` : `${s.battery}%`;
      document.getElementById("sidebar-mode").textContent = modeText;
      document.getElementById("sidebar-fw").textContent = `fw v${s.firmware} · ${s.sensor}`;
      document.getElementById("sidebar-thumb").innerHTML = window.SwMouseSvg.renderTop({
        ledColor: activeLedColor(),
        compact: true,
      });
      demoBtn.textContent = s.is_demo ? t.connectReal : t.tryDemo;
    } else {
      connPill.className = "pill pill-err";
      connPill.textContent = t.disconnectedTitle;
      batPill.hidden = true;
      document.getElementById("sidebar-device-name").textContent = "Smailwolf M3 Pro";
      document.getElementById("sidebar-bat").textContent = "--";
      document.getElementById("sidebar-mode").textContent = "Offline";
      document.getElementById("sidebar-fw").textContent = "A8A4 / A8A5 · PAW3311";
      document.getElementById("sidebar-thumb").innerHTML = window.SwMouseSvg.renderTop({ compact: true });
      demoBtn.textContent = t.tryDemo;
    }

    const navList = document.getElementById("nav-list");
    const pages = ["keys", "dpi", "performance", "macros", "params", "system"];
    navList.innerHTML = pages
      .map(
        (id) => `
      <button class="nav-item ${store.page === id ? "is-active" : ""}" data-page="${id}">
        ${navIcon(id)}
        <span>${t.nav[id]}</span>
      </button>`
      )
      .join("");
    navList.querySelectorAll("[data-page]").forEach((btn) => {
      btn.onclick = () => {
        store.page = btn.getAttribute("data-page");
        renderChrome();
        renderStage();
      };
    });

    renderRightPanel();
  }

  function renderRightPanel() {
    const t = tr();
    const profList = document.getElementById("profile-list");
    const telGrid = document.getElementById("telemetry-grid");
    if (store.connected && store.state) {
      const s = store.state;
      const led = activeLedColor();
      const ledOff = !led || led.toLowerCase() === "#000000";
      const ledDotStyle = ledOff
        ? "background:#111;box-shadow:inset 0 0 0 1px rgba(255,255,255,0.45)"
        : `background:${led}`;
      profList.innerHTML = Array.from({ length: s.profile_count }, (_, i) => `
        <button class="profile-btn ${s.profile === i ? "is-active" : ""}" data-profile="${i}">
          <span>${t.profileItem} ${i + 1}</span>
          ${s.profile === i ? `<span class="dot" style="${ledDotStyle}"></span>` : ""}
        </button>`).join("");
      profList.querySelectorAll("[data-profile]").forEach((b) => {
        b.onclick = () => mutate("set_profile", { profile: Number(b.dataset.profile) });
      });

      const curDpi = s.dpi_stages[s.active_dpi] || { x: 800, y: 800, color: "#00ff00" };
      const curOff = !curDpi.color || curDpi.color.toLowerCase() === "#000000";
      const curDotStyle = curOff
        ? "background:#111;box-shadow:inset 0 0 0 1px rgba(255,255,255,0.45)"
        : `background:${curDpi.color}`;
      const lightName = t.params.lightModes[s.light_mode] || `#${s.light_mode}`;
      const scrollTxt = s.scroll_reverse ? t.perf.scrollReverse : t.perf.scrollNormal;

      telGrid.innerHTML = `
        <div class="tel-row"><span class="tel-k">${t.tel.activeDpi}</span><span class="tel-v"><span class="dot" style="${curDotStyle}"></span>${curDpi.x}</span></div>
        <div class="tel-row"><span class="tel-k">${t.tel.polling}</span><span class="tel-v">${s.polling_hz} Hz</span></div>
        <div class="tel-row"><span class="tel-k">${t.tel.lod}</span><span class="tel-v">${s.lod_mm}</span></div>
        <div class="tel-row"><span class="tel-k">${t.tel.debounce}</span><span class="tel-v">${s.debounce_ms} ms</span></div>
        <div class="tel-row"><span class="tel-k">${t.tel.sleep}</span><span class="tel-v">${formatSleepMinutes(s.sleep_minutes)}</span></div>
        <div class="tel-row"><span class="tel-k">${t.tel.scroll}</span><span class="tel-v">${escHtml(scrollTxt)}</span></div>
        <div class="tel-row"><span class="tel-k">${t.tel.light}</span><span class="tel-v">${escHtml(lightName)}</span></div>
      `;
    } else {
      profList.innerHTML = `<div style="color:var(--text-dim);font-size:12px;">--</div>`;
      telGrid.innerHTML = `<div style="color:var(--text-dim);font-size:12px;">--</div>`;
    }
  }

  function renderLobby() {
    const t = tr();
    const stage = document.getElementById("lobby-stage");
    const finish = currentFinish();

    const finishDotsHtml = MOUSE_FINISHES.map(
      (f) =>
        `<button type="button" class="finish-dot ${finish === f ? "is-active" : ""}" data-finish-btn="${f}" title="${escHtml(t.lobby.finishNames[f] || f)}"></button>`
    ).join("");

    let cardHtml = "";
    if (store.connected && store.state) {
      const s = store.state;
      const connLabel = s.is_demo
        ? t.lobby.demoConn
        : s.is_wireless
          ? t.lobby.wirelessConn
          : t.lobby.wiredConn;
      const batPct = Math.max(0, Math.min(100, Number(s.battery ?? 100)));
      const connSvg = s.is_wireless
        ? `<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M5 12.55a11 11 0 0 1 14.08 0"/><path d="M8.53 16.11a6 6 0 0 1 6.95 0"/><line x1="12" y1="20" x2="12.01" y2="20"/></svg>`
        : `<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2v13"/><path d="m8 11 4 4 4-4"/><rect x="8" y="17" width="8" height="4" rx="1"/></svg>`;

      cardHtml = `
        <div id="lobby-device-card" class="lobby-device-card" data-finish="${finish}" role="button" tabindex="0" title="${escHtml(t.lobby.cardHint)}">
          <div class="lobby-card-top">
            <div class="lobby-card-title">${escHtml(s.device_name)}</div>
            <div class="finish-dots">${finishDotsHtml}</div>
            ${s.is_demo ? `<span class="lobby-demo-badge">${escHtml(t.demoMode)}</span>` : ""}
          </div>

          <div class="lobby-mouse-wrap">
            <div class="lobby-mouse-halo" aria-hidden="true"></div>
            ${window.SwMouseSvg.renderTop({ ledColor: activeLedColor(), lobby: true })}
            <span class="lobby-cta-pill">${escHtml(t.lobby.configureCta)} →</span>
          </div>

          <div class="lobby-card-status">
            <span class="lobby-status-item">
              <span class="lobby-bat-pill"><span class="lobby-bat-fill" style="width:${Math.max(10, batPct)}%"></span></span>
              <span>${s.charging ? "⚡ " : ""}${batPct}%</span>
            </span>
            <span class="lobby-status-sep">|</span>
            <span class="lobby-status-item">
              ${connSvg}
              <span>${escHtml(connLabel)}</span>
            </span>
          </div>
        </div>
      `;
    } else {
      cardHtml = `
        <div class="lobby-device-card is-offline" data-finish="${finish}">
          <div class="lobby-card-top">
            <div class="lobby-card-title">${escHtml(t.lobby.standbyTitle)}</div>
            <div class="finish-dots">${finishDotsHtml}</div>
          </div>

          <div class="lobby-mouse-wrap">
            <div class="lobby-mouse-halo" aria-hidden="true"></div>
            ${window.SwMouseSvg.renderTop({ ledColor: "#000000", lobby: true })}
          </div>

          <div style="width:100%;z-index:1;">
            <p class="lobby-offline-desc">${escHtml(store.error || t.lobby.standbyDesc)}</p>
            <div class="lobby-offline-actions">
              <button id="lobby-retry" class="btn-primary">${escHtml(t.retryBtn)}</button>
              <button id="lobby-demo" class="btn-secondary">${escHtml(t.tryDemo)}</button>
            </div>
          </div>
        </div>
      `;
    }

    stage.innerHTML = `
      <div class="lobby-content">
        ${cardHtml}
        <div class="lobby-actions">
          <button id="lobby-add-device" class="btn-lobby-add">${escHtml(t.lobby.addDevice)}</button>
          <p class="lobby-bt-note">${escHtml(t.lobby.btNotice)}</p>
        </div>
      </div>
    `;

    stage.querySelectorAll("[data-finish-btn]").forEach((btn) => {
      btn.onclick = (ev) => {
        ev.stopPropagation();
        setUiPrefs({ mouse_finish: btn.dataset.finishBtn });
      };
      btn.onkeydown = (ev) => {
        if (ev.key === "Enter" || ev.key === " ") ev.stopPropagation();
      };
    });

    const card = document.getElementById("lobby-device-card");
    if (card) {
      const enterEditor = () => {
        store.view = "editor";
        renderAll();
      };
      card.onclick = enterEditor;
      card.onkeydown = (ev) => {
        if (ev.key === "Enter" || ev.key === " ") {
          ev.preventDefault();
          enterEditor();
        }
      };
    }

    const retryBtn = document.getElementById("lobby-retry");
    if (retryBtn) retryBtn.onclick = boot;

    const demoBtn = document.getElementById("lobby-demo");
    if (demoBtn) {
      demoBtn.onclick = async () => {
        try {
          const res = await rpc("enter_demo");
          applyBundle(res);
          showToast(tr().lobby.enterDemoToast);
        } catch (err) {
          showToast(tr().errorPrefix + (err?.message || err), true);
        }
      };
    }

    document.getElementById("lobby-add-device").onclick = openAddDeviceModal;
  }

  function renderWallpaperPopover() {
    const pop = document.getElementById("wallpaper-popover");
    if (!store.wallpaperOpen) {
      pop.hidden = true;
      return;
    }

    const t = tr();
    const wp = getWallpaper();
    const hasCustom = Boolean(wp.custom_url);
    const thumbStyle = hasCustom ? `style="background-image:${cssUrl(wp.custom_url)}"` : "";

    const presetsHtml = WALLPAPER_PRESETS.map((id) => {
      const active = wp.mode === "preset" && wp.preset === id;
      const name = t.wallpaper.presets[id] || id;
      return `
        <button type="button" class="wp-swatch ${active ? "is-active" : ""}" data-wp-preset="${id}">
          <div class="wp-swatch-preview wp-preset-${id}">
            <span class="wp-swatch-check">✓</span>
          </div>
          <div class="wp-swatch-name">${escHtml(name)}</div>
        </button>
      `;
    }).join("");

    pop.hidden = false;
    pop.innerHTML = `
      <div class="wp-popover-head">
        <div class="wp-popover-title">${escHtml(t.wallpaper.title)}</div>
        <button id="wp-close" class="wp-close-btn" type="button" aria-label="Close">✕</button>
      </div>

      <div>
        <div class="wp-section-label">${escHtml(t.wallpaper.customSection)}</div>
        <div class="wp-custom-card">
          <div class="wp-custom-row">
            <div class="wp-custom-thumb" ${thumbStyle}>
              ${hasCustom ? "" : `<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="3" y="3" width="18" height="18" rx="3"/><circle cx="8.5" cy="8.5" r="1.5"/><path d="m21 15-5-5L5 21"/></svg>`}
            </div>
            <div class="wp-custom-actions">
              <button id="wp-choose-file" class="btn-primary" type="button">${escHtml(hasCustom ? t.wallpaper.changeImage : t.wallpaper.chooseImage)}</button>
              ${hasCustom ? `<button id="wp-remove-file" class="btn-secondary" type="button">${escHtml(t.wallpaper.removeImage)}</button>` : ""}
            </div>
          </div>
          <div class="wp-hint">${escHtml(t.wallpaper.customHint)}</div>
        </div>
      </div>

      <div>
        <div class="wp-section-label">${escHtml(t.wallpaper.presetsSection)}</div>
        <div class="wp-preset-grid">${presetsHtml}</div>
      </div>

      <div class="wp-slider-group">
        <label class="wp-slider-row">
          <div class="wp-slider-meta">
            <span>${escHtml(t.wallpaper.blur)}</span>
            <strong id="wp-blur-val">${wp.blur}px</strong>
          </div>
          <input id="wp-blur" class="range-slider" type="range" min="0" max="24" step="1" value="${wp.blur}"/>
        </label>

        <label class="wp-slider-row">
          <div class="wp-slider-meta">
            <span>${escHtml(t.wallpaper.dim)}</span>
            <strong id="wp-dim-val">${wp.dim}%</strong>
          </div>
          <input id="wp-dim" class="range-slider" type="range" min="0" max="85" step="1" value="${wp.dim}"/>
        </label>

        <label class="wp-slider-row">
          <div class="wp-slider-meta">
            <span>${escHtml(t.wallpaper.opacity)}</span>
            <strong id="wp-opacity-val">${wp.opacity}%</strong>
          </div>
          <input id="wp-opacity" class="range-slider" type="range" min="25" max="100" step="1" value="${wp.opacity}"/>
        </label>
      </div>

      <button id="wp-reset" class="btn-secondary full-width" type="button">${escHtml(t.wallpaper.reset)}</button>
    `;

    document.getElementById("wp-close").onclick = () => {
      store.wallpaperOpen = false;
      renderChrome();
      renderWallpaperPopover();
    };

    document.getElementById("wp-choose-file").onclick = async () => {
      try {
        const res = await rpc("choose_wallpaper_dialog");
        if (res && !res.cancelled && res.config) {
          store.config = res.config;
          applyWallpaper();
          renderWallpaperPopover();
          showToast(tr().wallpaper.applied);
        }
      } catch (err) {
        showToast(tr().errorPrefix + (err?.message || err), true);
      }
    };

    const removeBtn = document.getElementById("wp-remove-file");
    if (removeBtn) {
      removeBtn.onclick = async () => {
        try {
          const res = await rpc("clear_custom_wallpaper");
          if (res && res.config) store.config = res.config;
          applyWallpaper();
          renderWallpaperPopover();
          showToast(tr().wallpaper.cleared);
        } catch (err) {
          showToast(tr().errorPrefix + (err?.message || err), true);
        }
      };
    }

    pop.querySelectorAll("[data-wp-preset]").forEach((btn) => {
      btn.onclick = () => {
        commitWallpaperPrefs({ mode: "preset", preset: btn.dataset.wpPreset }, true);
        renderWallpaperPopover();
      };
    });

    const bindSlider = (id, valId, key, unit) => {
      const inp = document.getElementById(id);
      const valEl = document.getElementById(valId);
      inp.oninput = () => {
        const num = Number(inp.value);
        valEl.textContent = `${num}${unit}`;
        commitWallpaperPrefs({ [key]: num }, false);
      };
      inp.onchange = () => {
        commitWallpaperPrefs({ [key]: Number(inp.value) }, true);
      };
    };

    bindSlider("wp-blur", "wp-blur-val", "blur", "px");
    bindSlider("wp-dim", "wp-dim-val", "dim", "%");
    bindSlider("wp-opacity", "wp-opacity-val", "opacity", "%");

    document.getElementById("wp-reset").onclick = () => {
      const cur = getWallpaper();
      commitWallpaperPrefs(
        {
          mode: "preset",
          preset: DEFAULT_WALLPAPER.preset,
          custom_path: cur.custom_path || "",
          custom_url: cur.custom_url || "",
          blur: DEFAULT_WALLPAPER.blur,
          dim: DEFAULT_WALLPAPER.dim,
          opacity: DEFAULT_WALLPAPER.opacity,
        },
        true
      );
      renderWallpaperPopover();
      showToast(tr().wallpaper.applied);
    };
  }

  function renderAddDeviceModal() {
    const backdrop = document.getElementById("add-device-backdrop");
    const card = document.getElementById("add-device-card");
    if (!store.addDeviceOpen) {
      backdrop.hidden = true;
      return;
    }

    const t = tr();
    const m = t.addDeviceModal;
    const devices = Array.isArray(store.devices) ? store.devices : [];
    const activePath = store.connected && store.state && !store.state.is_demo ? store.state.hidraw_path : "";

    let listHtml = "";
    if (store.scanningDevices) {
      listHtml = `
        <div class="loading-box" style="padding:24px 10px;">
          <div class="spinner"></div>
          <p style="color:var(--text-muted);">${escHtml(m.scanning)}</p>
        </div>
      `;
    } else if (devices.length) {
      listHtml = `
        <div class="scan-device-list">
          ${devices
            .map((d) => {
              const title = d.model_name || d.name || "Smailwolf M3 Pro";
              const modeStr = d.is_wireless ? t.wirelessMode : t.wiredMode;
              const isActive = activePath && activePath === d.path;
              const actionBtn = !d.accessible
                ? `<span class="pill pill-err">${escHtml(m.noPermission)}</span>`
                : isActive
                  ? `<span class="pill pill-ok">${escHtml(m.active)}</span>`
                  : `<button class="btn-primary" type="button" data-connect-path="${escHtml(d.path)}">${escHtml(m.connect)}</button>`;
              return `
                <div class="scan-device-row">
                  <div class="scan-device-info">
                    <div class="scan-device-name">${escHtml(title)}</div>
                    <div class="scan-device-meta">${escHtml(d.vid_pid)} · ${escHtml(modeStr)}${d.sensor ? ` · ${escHtml(d.sensor)}` : ""}</div>
                    ${!d.accessible && d.error ? `<div class="scan-device-meta" style="color:#fda4af;">${escHtml(d.error)}</div>` : ""}
                  </div>
                  ${actionBtn}
                </div>
              `;
            })
            .join("")}
        </div>
      `;
    } else {
      listHtml = `
        <div style="padding:18px 14px;border-radius:var(--radius-md);border:1px dashed var(--border-subtle);text-align:center;">
          <div style="font-weight:700;margin-bottom:4px;">${escHtml(m.emptyTitle)}</div>
          <p style="margin-bottom:12px;">${escHtml(m.emptyDesc)}</p>
          <button id="scan-enter-demo" class="btn-secondary" type="button">${escHtml(m.tryDemo)}</button>
        </div>
      `;
    }

    const udevNotice =
      store.catalog.platform === "linux" && !store.catalog.udev_rule_installed
        ? `<div class="pill pill-err" style="border-radius:10px;padding:8px 12px;line-height:1.4;">${escHtml(m.udevTip)}</div>`
        : "";

    const supportedHtml = (store.catalog.supported_models || [])
      .map((model) => `<span class="supported-chip">${escHtml(model.name)} (${escHtml(model.sensor)})</span>`)
      .join("");

    backdrop.hidden = false;
    card.innerHTML = `
      <div style="display:flex;justify-content:space-between;align-items:flex-start;gap:12px;">
        <div>
          <h3>${escHtml(m.title)}</h3>
          <p>${escHtml(m.subtitle)}</p>
        </div>
        <button id="scan-close-x" class="wp-close-btn" type="button" aria-label="Close">✕</button>
      </div>

      ${listHtml}
      ${udevNotice}

      <div>
        <div class="wp-section-label">${escHtml(m.supportedTitle)}</div>
        <div class="supported-chips">${supportedHtml}</div>
      </div>

      <div class="modal-actions">
        <button id="scan-rescan" class="btn-secondary" type="button" ${store.scanningDevices ? "disabled" : ""}>${escHtml(m.rescan)}</button>
        <button id="scan-close" class="btn-primary" type="button">${escHtml(m.close)}</button>
      </div>
    `;

    const closeModal = () => {
      store.addDeviceOpen = false;
      renderAddDeviceModal();
    };

    document.getElementById("scan-close-x").onclick = closeModal;
    document.getElementById("scan-close").onclick = closeModal;
    document.getElementById("scan-rescan").onclick = openAddDeviceModal;

    const demoBtn = document.getElementById("scan-enter-demo");
    if (demoBtn) {
      demoBtn.onclick = async () => {
        try {
          const bundle = await rpc("enter_demo");
          store.addDeviceOpen = false;
          renderAddDeviceModal();
          applyBundle(bundle);
          showToast(tr().lobby.enterDemoToast);
        } catch (err) {
          showToast(tr().errorPrefix + (err?.message || err), true);
        }
      };
    }

    card.querySelectorAll("[data-connect-path]").forEach((btn) => {
      btn.onclick = async () => {
        try {
          const bundle = await rpc("connect_real", { device_path: btn.dataset.connectPath });
          store.addDeviceOpen = false;
          renderAddDeviceModal();
          applyBundle(bundle);
        } catch (err) {
          showToast(tr().errorPrefix + (err?.message || err), true);
        }
      };
    });
  }

  async function openAddDeviceModal() {
    store.addDeviceOpen = true;
    store.scanningDevices = true;
    renderAddDeviceModal();
    try {
      const res = await rpc("scan_devices");
      if (Array.isArray(res?.devices)) store.devices = res.devices;
      if (typeof res?.udev_rule_installed === "boolean") {
        store.catalog.udev_rule_installed = res.udev_rule_installed;
      }
    } catch (err) {
      showToast(tr().errorPrefix + (err?.message || err), true);
    } finally {
      store.scanningDevices = false;
      if (store.addDeviceOpen) renderAddDeviceModal();
    }
  }

  function renderDisconnected() {
    const t = tr();
    const stage = document.getElementById("main-stage");
    stage.innerHTML = `
      <div class="empty-state card">
        ${window.SwMouseSvg.renderTop({ compact: false })}
        <h2>${t.disconnectedTitle}</h2>
        <p style="color:var(--text-muted);max-width:440px;">${escHtml(store.error || t.disconnectedDesc)}</p>
        <div style="display:flex;gap:10px;margin-top:8px;">
          <button id="empty-retry" class="btn-primary">${t.retryBtn}</button>
          <button id="empty-demo" class="btn-secondary">${t.tryDemo}</button>
        </div>
      </div>
    `;
    document.getElementById("empty-retry").onclick = boot;
    document.getElementById("empty-demo").onclick = async () => {
      const res = await rpc("enter_demo");
      applyBundle(res);
    };
  }

  function renderKeysPage() {
    const t = tr();
    const s = store.state;
    const lang = store.config.lang;
    const stage = document.getElementById("main-stage");
    const activeBtn = s.buttons[store.selectedSlot] || s.buttons[0];

    const calloutsHtml = s.buttons
      .map((b) => {
        const slotName = lang === "vi" ? b.label_vi : b.label_en;
        const actionName = lang === "vi" ? b.action_label_vi : b.action_label_en;
        return `
          <button class="callout-badge callout-slot-${b.slot} ${store.selectedSlot === b.slot ? "is-active" : ""}" data-slot="${b.slot}">
            <div class="callout-name">${escHtml(slotName)}</div>
            <div class="callout-val">${escHtml(actionName)}</div>
          </button>`;
      })
      .join("");

    let paletteBody = "";
    const q = store.keySearch.trim().toLowerCase();
    const actions = store.catalog.actions.filter((a) => {
      if (!q) return true;
      return a.label_en.toLowerCase().includes(q) || a.label_vi.toLowerCase().includes(q) || a.id.includes(q);
    });

    if (store.keyTab === "system") {
      const renderGroup = (title, cats) => {
        const list = actions.filter((a) => cats.includes(a.category));
        if (!list.length) return "";
        return `
          <div class="cat-heading">${title}</div>
          <div class="action-grid">
            ${list
              .map((a) => {
                const lbl = lang === "vi" ? a.label_vi : a.label_en;
                const isCur = activeBtn.action_id === a.id;
                return `<button class="action-tile ${isCur ? "is-current" : ""}" data-act="${a.id}">${escHtml(lbl)}</button>`;
              })
              .join("")}
          </div>`;
      };
      paletteBody =
        renderGroup(t.keybinding.catMouse, ["disable", "mouse"]) +
        renderGroup(t.keybinding.catDpi, ["dpi"]) +
        renderGroup(t.keybinding.catScroll, ["scroll"]);
    } else if (store.keyTab === "media") {
      const renderGroup = (title, cats) => {
        const list = actions.filter((a) => cats.includes(a.category));
        if (!list.length) return "";
        return `
          <div class="cat-heading">${title}</div>
          <div class="action-grid">
            ${list
              .map((a) => {
                const lbl = lang === "vi" ? a.label_vi : a.label_en;
                const isCur = activeBtn.action_id === a.id;
                return `<button class="action-tile ${isCur ? "is-current" : ""}" data-act="${a.id}">${escHtml(lbl)}</button>`;
              })
              .join("")}
          </div>`;
      };
      paletteBody =
        renderGroup(t.keybinding.catMedia, ["media"]) +
        renderGroup(t.keybinding.catSystem, ["system"]);
    } else if (store.keyTab === "keyboard") {
      const comboText = store.comboKeys.map(hidLabel).join(" + ");
      paletteBody = `
        <p class="card-sub">${t.keybinding.comboHint}</p>
        <div style="display:flex;gap:10px;align-items:center;flex-wrap:wrap;">
          <input id="combo-capture" class="text-input" style="min-width:260px;" readonly
                 value="${escHtml(comboText)}" placeholder="${escHtml(t.keybinding.comboPlaceholder)}"/>
          <button id="combo-apply" class="btn-primary" ${store.comboKeys.length ? "" : "disabled"}>${t.keybinding.applyCombo}</button>
          <button id="combo-clear" class="btn-secondary">${t.keybinding.clearCombo}</button>
        </div>
      `;
    } else if (store.keyTab === "macros") {
      const macroOptions = store.config.macros
        .map((m) => `<option value="${m.slot}" ${store.selectedMacroForBind === m.slot ? "selected" : ""}>${escHtml(m.name)} (${m.events.length})</option>`)
        .join("");
      paletteBody = `
        <div style="display:flex;gap:10px;align-items:center;flex-wrap:wrap;">
          <select id="bind-macro-select" class="select-input">${macroOptions}</select>
          <select id="bind-macro-loop" class="select-input">
            <option value="0" ${store.macroLoop === 0 ? "selected" : ""}>${t.keybinding.macroModeRepeat}</option>
            <option value="1" ${store.macroLoop === 1 ? "selected" : ""}>${t.keybinding.macroModeHold}</option>
            <option value="2" ${store.macroLoop === 2 ? "selected" : ""}>${t.keybinding.macroModeToggle}</option>
          </select>
          <button id="bind-macro-apply" class="btn-primary">${t.keybinding.assignMacro}</button>
        </div>
      `;
    }

    stage.innerHTML = `
      <section class="keybind-hero">
        <div class="keybind-canvas">
          ${window.SwMouseSvg.renderTop({
            ledColor: activeLedColor(),
            activeSlot: store.selectedSlot,
            interactive: true,
          })}
          ${calloutsHtml}
        </div>
        <button id="btn-restore-default" class="ghost-btn">${t.restoreDefault}</button>
      </section>

      <section class="stage-lower binding-panel">
        <div class="palette-toolbar">
          <div class="tab-strip">
            ${["system", "keyboard", "media", "macros"]
              .map((k) => `<button class="tab-btn ${store.keyTab === k ? "is-active" : ""}" data-ktab="${k}">${t.keybinding.tabs[k]}</button>`)
              .join("")}
          </div>
          <input id="key-search" class="search-input" type="search" value="${escHtml(store.keySearch)}" placeholder="${escHtml(t.keybinding.searchPlaceholder)}" />
        </div>
        <div class="palette-meta">
          <span class="palette-slot-label">${t.keybinding.editingSlot}: <strong class="palette-slot-accent">${escHtml(lang === "vi" ? activeBtn.label_vi : activeBtn.label_en)}</strong></span>
          <span class="palette-hint">${t.keybinding.hint}</span>
        </div>
        <div class="action-groups">${paletteBody}</div>
      </section>
    `;

    stage.querySelectorAll("[data-slot]").forEach((el) => {
      el.onclick = () => {
        store.selectedSlot = Number(el.getAttribute("data-slot"));
        renderKeysPage();
      };
    });

    stage.querySelectorAll("[data-ktab]").forEach((el) => {
      el.onclick = () => {
        store.keyTab = el.getAttribute("data-ktab");
        renderKeysPage();
      };
    });

    const searchInput = document.getElementById("key-search");
    searchInput.oninput = () => {
      store.keySearch = searchInput.value;
      renderKeysPage();
      const refocused = document.getElementById("key-search");
      if (refocused) {
        refocused.focus();
        refocused.setSelectionRange(refocused.value.length, refocused.value.length);
      }
    };

    stage.querySelectorAll("[data-act]").forEach((el) => {
      el.onclick = () =>
        mutate("set_button_binding", {
          slot: store.selectedSlot,
          action_id: el.getAttribute("data-act"),
        });
    });

    const comboCap = document.getElementById("combo-capture");
    if (comboCap) {
      comboCap.onkeydown = (ev) => {
        ev.preventDefault();
        const hid = CODE_TO_HID[ev.code];
        if (!hid) return;
        if (!store.comboKeys.includes(hid) && store.comboKeys.length < 4) {
          store.comboKeys.push(hid);
          renderKeysPage();
          document.getElementById("combo-capture")?.focus();
        }
      };
      document.getElementById("combo-apply").onclick = () =>
        mutate("set_button_binding", { slot: store.selectedSlot, keys: store.comboKeys });
      document.getElementById("combo-clear").onclick = () => {
        store.comboKeys = [];
        renderKeysPage();
      };
    }

    const bindMacroSel = document.getElementById("bind-macro-select");
    if (bindMacroSel) {
      bindMacroSel.onchange = () => { store.selectedMacroForBind = Number(bindMacroSel.value); };
      document.getElementById("bind-macro-loop").onchange = (ev) => {
        store.macroLoop = Number(ev.target.value);
      };
      document.getElementById("bind-macro-apply").onclick = () =>
        mutate("set_button_binding", {
          slot: store.selectedSlot,
          macro_id: store.selectedMacroForBind,
          macro_loop: store.macroLoop,
        });
    }

    document.getElementById("btn-restore-default").onclick = () => {
      openConfirm(t.restoreConfirmTitle, t.restoreConfirmBody, () => mutate("restore_factory"));
    };
  }

  function syncDpiVisuals() {
    renderRightPanel();
    if (store.view === "editor" && store.page === "dpi") {
      renderDpiPage();
    }
  }

  async function runDpiMutation(action, params) {
    const seq = ++dpiReqSeq;
    try {
      const res = await rpc(action, params);
      if (seq === dpiReqSeq && res?.state) {
        store.state = res.state;
        syncDpiVisuals();
      }
      showToast(tr().saved);
    } catch (err) {
      showToast(tr().errorPrefix + (err?.message || err), true);
      try {
        const bundle = await rpc("refresh");
        applyBundle(bundle);
      } catch (_) {}
    }
  }

  function renderDpiPage() {
    const t = tr();
    const s = store.state;
    const stage = document.getElementById("main-stage");
    const active = s.dpi_stages[s.active_dpi] || s.dpi_stages[0];
    const allOff = s.dpi_stages.every((st) => !st.color || st.color.toLowerCase() === "#000000");

    const rowsHtml = s.dpi_stages
      .map((st, idx) => {
        const isOff = !st.color || st.color.toLowerCase() === "#000000";
        return `
      <div class="dpi-stage-row ${idx === s.active_dpi ? "is-active" : ""}" data-dpi-row="${idx}">
        <div class="color-input-wrap ${isOff ? "is-off" : ""}" style="background:${escHtml(st.color)}" title="${escHtml(isOff ? t.dpi.colorOff : t.dpi.colorLabel)}">
          <input type="color" value="${escHtml(st.color)}" data-dpi-color="${idx}"/>
        </div>
        <span class="dpi-stage-name">DPI ${idx + 1}</span>
        <span class="dpi-stage-val">${st.x}</span>
      </div>`;
      })
      .join("");

    stage.innerHTML = `
      <section class="dpi-hero">
        ${window.SwMouseSvg.renderBottom({ ledColor: active.color })}
      </section>

      <section class="stage-lower">
        <div class="dpi-grid">
          <section class="card">
            <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px;">
              <div class="card-title" style="margin:0;">${t.dpi.levels} ${s.dpi_stages.length}/${s.max_dpi_stages}</div>
              <div style="display:flex;gap:6px;">
                <button id="dpi-rem" class="seg-btn" ${s.dpi_stages.length <= 1 ? "disabled" : ""}>-</button>
                <button id="dpi-add" class="seg-btn" ${s.dpi_stages.length >= s.max_dpi_stages ? "disabled" : ""}>+</button>
              </div>
            </div>
            <div class="dpi-stage-list">${rowsHtml}</div>
            <button id="dpi-reset-colors" class="ghost-btn dpi-reset-colors-btn ${allOff ? "is-highlight" : ""}" type="button">${escHtml(t.dpi.resetColors)}</button>
          </section>

          <section class="card">
            <div style="display:flex;justify-content:space-between;align-items:flex-start;gap:12px;">
              <div>
                <div class="card-title">${t.dpi.settingsTitle} (DPI ${s.active_dpi + 1})</div>
                <div class="card-sub">${t.dpi.settingsSub}</div>
              </div>
            </div>

            <div style="margin-top:8px;">
              <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:6px;">
                <span style="font-weight:600;">${t.dpi.axisXY}</span>
                <input id="dpi-x-num" class="num-input" type="number" min="${s.dpi_min}" max="${s.dpi_max}" step="${s.dpi_step}" value="${active.x}" style="width:100px;text-align:right;font-weight:700;"/>
              </div>
              <input id="dpi-x-slider" class="range-slider" type="range" min="${s.dpi_min}" max="${s.dpi_max}" step="${s.dpi_step}" value="${active.x}"/>
              <div style="display:flex;justify-content:space-between;font-size:10.5px;color:var(--text-dim);margin-top:4px;">
                <span>${s.dpi_min}</span><span>3000</span><span>6000</span><span>9000</span><span>${s.dpi_max}</span>
              </div>
            </div>

            <div class="cat-heading" style="margin-top:16px;">${t.dpi.presets}</div>
            <div class="preset-row">
              ${[400, 800, 1600, 2400, 3200, 6400]
                .map((v) => `<button class="choice-btn ${active.x === v ? "is-active" : ""}" data-preset="${v}">${v}</button>`)
                .join("")}
            </div>
          </section>
        </div>
      </section>
    `;

    stage.querySelectorAll("[data-dpi-row]").forEach((row) => {
      row.onclick = (ev) => {
        if (ev.target.closest(".color-input-wrap")) return;
        const nextIdx = Number(row.dataset.dpiRow);
        if (nextIdx === store.state.active_dpi) return;
        store.state.active_dpi = nextIdx;
        syncDpiVisuals();
        clearTimeout(dpiSelectTimer);
        dpiSelectTimer = setTimeout(() => {
          runDpiMutation("set_current_dpi", { stage: nextIdx });
        }, 40);
      };
    });

    stage.querySelectorAll("[data-dpi-color]").forEach((inp) => {
      inp.onclick = (ev) => ev.stopPropagation();
      inp.oninput = () => {
        const wrap = inp.closest(".color-input-wrap");
        if (wrap) {
          wrap.style.background = inp.value;
          wrap.classList.toggle("is-off", inp.value.toLowerCase() === "#000000");
        }
      };
      inp.onchange = () => {
        const idx = Number(inp.dataset.dpiColor);
        const color = inp.value;
        if (store.state.dpi_stages[idx]) {
          store.state.dpi_stages[idx].color = color;
        }
        syncDpiVisuals();
        runDpiMutation("set_dpi_color", { stage: idx, color });
      };
    });

    document.getElementById("dpi-reset-colors").onclick = () => {
      clearTimeout(dpiSelectTimer);
      const next = store.state.dpi_stages.map((st, idx) => ({
        ...st,
        color: DEFAULT_DPI_COLORS[idx % DEFAULT_DPI_COLORS.length],
      }));
      store.state.dpi_stages = next;
      syncDpiVisuals();
      runDpiMutation("set_dpi_stages", { stages: next, active_dpi: store.state.active_dpi });
    };

    document.getElementById("dpi-add").onclick = () => {
      clearTimeout(dpiSelectTimer);
      const defaults = [800, 1600, 2400, 3200, 6400, 12000];
      const idx = store.state.dpi_stages.length;
      const val = defaults[idx] || 1600;
      const next = [
        ...store.state.dpi_stages,
        {
          x: val,
          y: val,
          color: DEFAULT_DPI_COLORS[idx % DEFAULT_DPI_COLORS.length],
        },
      ];
      store.state.dpi_stages = next;
      syncDpiVisuals();
      runDpiMutation("set_dpi_stages", { stages: next, active_dpi: store.state.active_dpi });
    };

    document.getElementById("dpi-rem").onclick = () => {
      clearTimeout(dpiSelectTimer);
      const next = store.state.dpi_stages.slice(0, -1);
      const nextActive = Math.min(store.state.active_dpi, next.length - 1);
      store.state.dpi_stages = next;
      store.state.active_dpi = nextActive;
      syncDpiVisuals();
      runDpiMutation("set_dpi_stages", { stages: next, active_dpi: nextActive });
    };

    const xSlider = document.getElementById("dpi-x-slider");
    const xNum = document.getElementById("dpi-x-num");
    const commitDpi = (val) => {
      const clamped = Math.max(s.dpi_min, Math.min(s.dpi_max, Math.round(val / s.dpi_step) * s.dpi_step));
      const stageIdx = store.state.active_dpi;
      if (store.state.dpi_stages[stageIdx]) {
        store.state.dpi_stages[stageIdx].x = clamped;
        store.state.dpi_stages[stageIdx].y = clamped;
      }
      syncDpiVisuals();
      runDpiMutation("set_dpi_stage", { stage: stageIdx, x: clamped });
    };

    xSlider.oninput = () => {
      dpiReqSeq++;
      xNum.value = xSlider.value;
    };
    xSlider.onchange = () => commitDpi(Number(xSlider.value));
    xNum.onchange = () => commitDpi(Number(xNum.value));

    stage.querySelectorAll("[data-preset]").forEach((btn) => {
      btn.onclick = () => commitDpi(Number(btn.dataset.preset));
    });
  }

  function renderPerformancePage() {
    const t = tr();
    const s = store.state;
    const stage = document.getElementById("main-stage");
    const rates = s.polling_options.length ? s.polling_options : [125, 250, 500, 1000];

    stage.innerHTML = `
      <section class="dpi-hero">
        ${window.SwMouseSvg.renderTop({ ledColor: activeLedColor(), compact: false })}
      </section>

      <section class="stage-lower">
        <div class="perf-grid">
          <section class="card">
            <div class="card-title">${t.perf.pollingTitle}</div>
            <div class="card-sub">${t.perf.pollingDesc}</div>
            <div class="polling-bars">
              ${rates
                .map(
                  (hz) => `
                <button class="poll-bar ${s.polling_hz === hz ? "is-active" : ""}"
                        style="height:${POLLING_HEIGHTS[hz] || 55}%"
                        data-hz="${hz}">${hz}Hz</button>`
                )
                .join("")}
            </div>
            <div style="display:flex;justify-content:space-between;font-size:11px;color:var(--text-dim);">
              <span>${t.perf.pollingLow}</span>
              <span>${t.perf.pollingHigh}</span>
            </div>
            ${!s.is_wireless && !s.is_demo ? `<div class="wired-note">${escHtml(t.perf.wiredPollingNote)}</div>` : ""}
          </section>

          <section class="card">
            <div class="card-title">${t.perf.scrollTitle}</div>
            <div class="card-sub">${t.perf.scrollDesc}</div>
            <div class="sampling-cards">
              <button class="mode-card ${!s.scroll_reverse ? "is-active" : ""}" data-scroll-rev="0">
                <div class="mode-card-title">${t.perf.scrollNormal}</div>
              </button>
              <button class="mode-card ${s.scroll_reverse ? "is-active" : ""}" data-scroll-rev="1">
                <div class="mode-card-title">${t.perf.scrollReverse}</div>
              </button>
            </div>
          </section>
        </div>
      </section>
    `;

    stage.querySelectorAll("[data-hz]").forEach((b) => {
      b.onclick = () => mutate("set_polling_rate", { hz: Number(b.dataset.hz) });
    });
    stage.querySelectorAll("[data-scroll-rev]").forEach((b) => {
      b.onclick = () => mutate("set_scroll_direction", { reverse: b.dataset.scrollRev === "1" });
    });
  }

  function renderMacrosPage() {
    const t = tr();
    const stage = document.getElementById("main-stage");
    const macros = store.config.macros;
    const cur = macros[store.selectedMacroSlot] || { slot: 0, name: "Macro 1", repeat: 1, loop_mode: 0, events: [] };

    const slotsHtml = macros
      .map(
        (m) => `
      <button class="macro-slot-btn ${m.slot === store.selectedMacroSlot ? "is-active" : ""}" data-mslot="${m.slot}">
        <span>${escHtml(m.name)}</span>
        <span style="opacity:0.7;">${m.events.length}</span>
      </button>`
      )
      .join("");

    const stepsHtml = cur.events.length
      ? cur.events
          .map((ev, idx) => {
            const label =
              ev.device === "mouse"
                ? `Mouse #${ev.code}`
                : hidLabel(ev.code);
            return `
              <div class="macro-step-row">
                <span style="width:22px;color:var(--text-dim);">#${idx + 1}</span>
                <span style="font-weight:700;flex:1;">${escHtml(label)}</span>
                <span style="color:${ev.down ? "#6ee7b7" : "#fbbf24"};width:76px;">${ev.down ? "↓ " + t.macro.down : "↑ " + t.macro.up}</span>
                <input class="num-input" type="number" min="2" max="65535" value="${ev.delay_ms}" data-mdelay="${idx}" style="width:74px;"/>
                <span style="font-size:11px;color:var(--text-dim);">ms</span>
                <button class="seg-btn" data-mdel="${idx}">✕</button>
              </div>`;
          })
          .join("")
      : `<div style="color:var(--text-dim);padding:24px;text-align:center;">${t.macro.emptySteps}</div>`;

    stage.innerHTML = `
      <div class="macro-grid">
        <section class="card" style="padding:12px;">
          <div class="card-title" style="margin-bottom:8px;">${t.macro.listTitle}</div>
          <div class="macro-list">${slotsHtml}</div>
        </section>

        <section class="card" style="display:flex;flex-direction:column;">
          <div style="display:flex;justify-content:space-between;align-items:center;gap:10px;flex-wrap:wrap;">
            <div class="card-title" style="margin:0;">${t.macro.editorTitle}</div>
            <div style="display:flex;gap:8px;">
              <button id="macro-add-key" class="btn-secondary">${t.macro.addKeyStep}</button>
              <button id="macro-clear" class="btn-secondary">${t.macro.clearEvents}</button>
            </div>
          </div>
          <div style="display:flex;gap:10px;margin-top:10px;">
            <label style="flex:1;font-size:11.5px;color:var(--text-muted);">${t.macro.nameLabel}
              <input id="macro-name" class="text-input full-width" style="margin-top:4px;" value="${escHtml(cur.name)}"/>
            </label>
            <label style="width:170px;font-size:11.5px;color:var(--text-muted);">${t.macro.loopModeLabel}
              <select id="macro-loop-mode" class="select-input full-width" style="margin-top:4px;">
                <option value="0" ${cur.loop_mode === 0 ? "selected" : ""}>${t.keybinding.macroModeRepeat}</option>
                <option value="1" ${cur.loop_mode === 1 ? "selected" : ""}>${t.keybinding.macroModeHold}</option>
                <option value="2" ${cur.loop_mode === 2 ? "selected" : ""}>${t.keybinding.macroModeToggle}</option>
              </select>
            </label>
          </div>
          <div class="macro-steps">${stepsHtml}</div>
        </section>

        <section class="card" style="display:flex;flex-direction:column;justify-content:space-between;">
          <div>
            <div class="card-title">${t.macro.recorderTitle}</div>
            <div id="rec-box" class="rec-box ${store.isRecording ? "is-recording" : ""}" tabindex="0">
              <p style="font-size:12px;color:var(--text-muted);line-height:1.45;">
                ${store.isRecording ? t.macro.recordingHint : t.macro.idleHint}
              </p>
              <button id="btn-rec-toggle" class="${store.isRecording ? "btn-danger" : "btn-primary"}" style="margin-top:12px;">
                ${store.isRecording ? t.macro.stopRec : t.macro.startRec}
              </button>
            </div>
          </div>
          <div style="display:flex;flex-direction:column;gap:8px;">
            <button id="macro-save" class="btn-primary full-width">${t.macro.saveToMouse}</button>
            <button id="macro-read" class="btn-secondary full-width">${t.macro.readFromMouse}</button>
          </div>
        </section>
      </div>
    `;

    stage.querySelectorAll("[data-mslot]").forEach((b) => {
      b.onclick = () => {
        store.isRecording = false;
        store.selectedMacroSlot = Number(b.dataset.mslot);
        renderMacrosPage();
      };
    });

    document.getElementById("macro-name").onchange = (ev) => {
      cur.name = ev.target.value.trim() || `Macro ${cur.slot + 1}`;
      renderMacrosPage();
    };
    document.getElementById("macro-loop-mode").onchange = (ev) => {
      cur.loop_mode = Number(ev.target.value) || 0;
    };

    stage.querySelectorAll("[data-mdelay]").forEach((inp) => {
      inp.onchange = () => {
        cur.events[Number(inp.dataset.mdelay)].delay_ms = Math.max(2, Math.min(65535, Number(inp.value) || 2));
      };
    });

    stage.querySelectorAll("[data-mdel]").forEach((btn) => {
      btn.onclick = () => {
        cur.events.splice(Number(btn.dataset.mdel), 1);
        renderMacrosPage();
      };
    });

    document.getElementById("macro-add-key").onclick = () => {
      if (cur.events.length + 2 > 63) return;
      cur.events.push({ device: "keyboard", code: 0x04, down: true, delay_ms: 20 });
      cur.events.push({ device: "keyboard", code: 0x04, down: false, delay_ms: 20 });
      renderMacrosPage();
    };

    document.getElementById("macro-clear").onclick = () => {
      cur.events = [];
      renderMacrosPage();
    };

    const recBox = document.getElementById("rec-box");
    const pushRecorded = (device, code, down) => {
      if (!store.isRecording || cur.events.length >= 63) return;
      const now = performance.now();
      const delay = store.lastRecTime ? Math.min(65535, Math.max(2, Math.round(now - store.lastRecTime))) : 10;
      store.lastRecTime = now;
      cur.events.push({ device, code, down, delay_ms: delay });
      renderMacrosPage();
      document.getElementById("rec-box")?.focus();
    };

    document.getElementById("btn-rec-toggle").onclick = (ev) => {
      ev.stopPropagation();
      store.isRecording = !store.isRecording;
      store.lastRecTime = 0;
      renderMacrosPage();
      if (store.isRecording) document.getElementById("rec-box")?.focus();
    };

    if (store.isRecording) {
      recBox.focus();
      recBox.onkeydown = (ev) => {
        ev.preventDefault();
        if (ev.repeat) return;
        const hid = CODE_TO_HID[ev.code];
        if (hid) pushRecorded("keyboard", hid, true);
      };
      recBox.onkeyup = (ev) => {
        ev.preventDefault();
        const hid = CODE_TO_HID[ev.code];
        if (hid) pushRecorded("keyboard", hid, false);
      };
      recBox.onmousedown = (ev) => {
        if (ev.target.tagName === "BUTTON") return;
        const btnMap = { 0: 1, 2: 2, 1: 4, 4: 16, 3: 8 };
        const code = btnMap[ev.button];
        if (code) pushRecorded("mouse", code, true);
      };
      recBox.onmouseup = (ev) => {
        if (ev.target.tagName === "BUTTON") return;
        const btnMap = { 0: 1, 2: 2, 1: 4, 4: 16, 3: 8 };
        const code = btnMap[ev.button];
        if (code) pushRecorded("mouse", code, false);
      };
    }

    document.getElementById("macro-save").onclick = async () => {
      store.isRecording = false;
      try {
        const res = await rpc("save_macro", cur);
        if (res?.macros) store.config.macros = res.macros;
        showToast(tr().saved);
        renderMacrosPage();
      } catch (err) {
        showToast(tr().errorPrefix + (err?.message || err), true);
      }
    };

    document.getElementById("macro-read").onclick = async () => {
      try {
        const res = await rpc("read_macro", { slot: cur.slot });
        if (res?.macro) {
          store.config.macros[cur.slot] = res.macro;
          renderMacrosPage();
        }
      } catch (err) {
        showToast(tr().errorPrefix + (err?.message || err), true);
      }
    };
  }

  function renderParamsPage() {
    const t = tr();
    const s = store.state;
    const stage = document.getElementById("main-stage");
    const sleepMin = Number(s.sleep_minutes ?? 10);
    const neverSleep = sleepMin === 0;
    const sliderMinutes = neverSleep ? 10 : sleepMin;

    stage.innerHTML = `
      <div class="params-grid">
        <section class="card" style="grid-column: 1 / -1;">
          <div class="card-title">${t.params.lightTitle}</div>
          <div class="card-sub">${t.params.lightDesc}</div>
          <div class="light-mode-grid">
            ${t.params.lightModes
              .map(
                (name, mode) =>
                  `<button class="choice-btn ${s.light_mode === mode ? "is-active" : ""}" data-light="${mode}">${escHtml(name)}</button>`
              )
              .join("")}
          </div>
        </section>

        <section class="card">
          <div class="card-title">${t.params.lodTitle}</div>
          <div class="card-sub">${t.params.lodDesc}</div>
          <div class="pill-choices">
            ${s.lod_options
              .map((o) => `<button class="choice-btn ${s.lod_code === o.code ? "is-active" : ""}" data-lod="${o.code}">${o.label}</button>`)
              .join("")}
          </div>
        </section>

        <section class="card">
          <div class="card-title">${t.params.debounceTitle}</div>
          <div class="card-sub">${t.params.debounceDesc}</div>
          <div class="pill-choices">
            ${DEBOUNCE_OPTIONS.map((ms) => `<button class="choice-btn ${s.debounce_ms === ms ? "is-active" : ""}" data-deb="${ms}">${ms}ms</button>`).join("")}
          </div>
        </section>

        <section class="card">
          <div class="param-header">
            <div>
              <div class="card-title">${t.params.angleSnapTitle}</div>
              <div class="card-sub" style="margin:0;">${t.params.angleSnapDesc}</div>
            </div>
            <label class="switch">
              <input type="checkbox" id="sw-angle" ${s.angle_snap ? "checked" : ""}/>
              <span class="switch-track"></span>
            </label>
          </div>
        </section>

        <section class="card">
          <div class="param-header" style="margin-bottom:6px;">
            <div>
              <div class="card-title">${t.params.sleepTitle}</div>
              <div class="card-sub" style="margin:0;">${t.params.sleepDesc}</div>
            </div>
            <label style="display:flex;align-items:center;gap:8px;font-size:12px;font-weight:600;white-space:nowrap;">
              <span>${t.params.neverSleep}</span>
              <span class="switch">
                <input type="checkbox" id="sw-never-sleep" ${neverSleep ? "checked" : ""}/>
                <span class="switch-track"></span>
              </span>
            </label>
          </div>
          <div class="sleep-slider-row">
            <div class="sleep-slider-wrap">
              <input id="sleep-slider" class="range-slider" type="range" min="1" max="100" step="1" value="${sliderMinutes}" ${neverSleep ? "disabled" : ""}/>
            </div>
            <span id="sleep-val-label" class="sleep-slider-val">${neverSleep ? t.params.offLabel : `${sleepMin} ${t.params.minuteUnit}`}</span>
          </div>
        </section>
      </div>
    `;

    stage.querySelectorAll("[data-light]").forEach((b) => {
      b.onclick = () => mutate("set_light_mode", { mode: Number(b.dataset.light) });
    });
    stage.querySelectorAll("[data-lod]").forEach((b) => {
      b.onclick = () => mutate("set_lod", { code: Number(b.dataset.lod) });
    });
    stage.querySelectorAll("[data-deb]").forEach((b) => {
      b.onclick = () => mutate("set_debounce", { ms: Number(b.dataset.deb) });
    });
    document.getElementById("sw-angle").onchange = (ev) =>
      mutate("set_angle_snap", { enabled: ev.target.checked });

    const sleepSlider = document.getElementById("sleep-slider");
    const sleepValLabel = document.getElementById("sleep-val-label");
    const neverSw = document.getElementById("sw-never-sleep");

    sleepSlider.oninput = () => {
      sleepValLabel.textContent = `${sleepSlider.value} ${t.params.minuteUnit}`;
    };
    sleepSlider.onchange = () => {
      mutate("set_sleep_time", { minutes: Number(sleepSlider.value) });
    };
    neverSw.onchange = () => {
      const nextMin = neverSw.checked ? 0 : Math.max(1, Number(sleepSlider.value) || 10);
      mutate("set_sleep_time", { minutes: nextMin });
    };
  }

  function renderSystemPage() {
    const t = tr();
    const s = store.state;
    const stage = document.getElementById("main-stage");
    const modelsHtml = store.catalog.supported_models
      .map(
        (m) => `
      <div class="tel-row" style="padding:6px 0;border-bottom:1px solid var(--border-subtle);">
        <span style="font-weight:600;">${escHtml(m.name)}</span>
        <span style="color:var(--text-muted);font-size:11.5px;">${escHtml(m.sensor)} · ${m.dpi_max} DPI · ${escHtml(m.wired_vid)} / ${escHtml(m.wireless_vid)}</span>
      </div>`
      )
      .join("");

    stage.innerHTML = `
      <div class="params-grid">
        <section class="card">
          <div class="card-title">${t.system.backupTitle}</div>
          <div class="card-sub">${t.system.backupDesc}</div>
          <div style="display:flex;gap:10px;flex-wrap:wrap;">
            <button id="sys-export" class="btn-primary">${t.system.exportBtn}</button>
            <button id="sys-import" class="btn-secondary">${t.system.importBtn}</button>
          </div>
        </section>

        <section class="card">
          <div class="card-title">${t.system.prefsTitle}</div>
          <div class="card-sub">v${escHtml(store.catalog.app_version || "0.1.0")}</div>
          <div class="pill-choices">
            <button class="choice-btn ${store.config.theme === "glass" ? "is-active" : ""}" data-set-theme="glass">${t.system.glassLabel}</button>
            <button class="choice-btn ${store.config.theme === "solid" ? "is-active" : ""}" data-set-theme="solid">${t.system.solidLabel}</button>
            <button class="choice-btn ${store.config.lang === "vi" ? "is-active" : ""}" data-set-lang="vi">Tiếng Việt</button>
            <button class="choice-btn ${store.config.lang === "en" ? "is-active" : ""}" data-set-lang="en">English</button>
            <button id="sys-wallpaper" class="choice-btn">${t.system.wallpaperBtn}</button>
          </div>
        </section>
      </div>

      <div class="params-grid">
        <section class="card">
          <div class="card-title">${t.system.trayTitle}</div>
          <div class="card-sub">${t.system.trayDesc}</div>
          <span class="pill pill-ok">${t.system.trayActive}</span>
        </section>

        <section class="card">
          <div class="card-title">${t.system.deviceTitle}</div>
          <div class="card-sub">${escHtml(s.device_name)} (${escHtml(s.vid_pid)}) · fw v${escHtml(s.firmware)}</div>
          <button id="sys-factory" class="btn-danger">${t.restoreDefault}</button>
        </section>
      </div>

      <section class="card">
        <div class="card-title">${t.system.modelsTitle}</div>
        <div style="margin-top:8px;">${modelsHtml}</div>
      </section>
    `;

    document.getElementById("sys-export").onclick = async () => {
      try {
        const res = await rpc("export_backup_dialog");
        if (res && !res.cancelled && res.path) showToast(res.path);
      } catch (err) {
        showToast(tr().errorPrefix + (err?.message || err), true);
      }
    };

    document.getElementById("sys-import").onclick = async () => {
      try {
        const res = await rpc("import_backup_dialog");
        if (res && res.state) {
          store.state = res.state;
          renderAll();
          showToast(tr().saved);
        }
      } catch (err) {
        showToast(tr().errorPrefix + (err?.message || err), true);
      }
    };

    stage.querySelectorAll("[data-set-theme]").forEach((b) => {
      b.onclick = () => setUiPrefs({ theme: b.dataset.setTheme });
    });
    stage.querySelectorAll("[data-set-lang]").forEach((b) => {
      b.onclick = () => setUiPrefs({ lang: b.dataset.setLang });
    });
    const sysWpBtn = document.getElementById("sys-wallpaper");
    if (sysWpBtn) {
      sysWpBtn.onclick = (ev) => {
        ev.stopPropagation();
        store.wallpaperOpen = true;
        renderChrome();
        renderWallpaperPopover();
      };
    }

    document.getElementById("sys-factory").onclick = () => {
      openConfirm(t.restoreConfirmTitle, t.restoreConfirmBody, () => mutate("restore_factory"));
    };
  }

  function renderStage() {
    const stage = document.getElementById("main-stage");
    if (!store.connected || !store.state) {
      stage.classList.remove("stage-split");
      renderDisconnected();
      return;
    }
    const isSplit = ["keys", "dpi", "performance"].includes(store.page);
    stage.classList.toggle("stage-split", isSplit);
    const views = {
      keys: renderKeysPage,
      dpi: renderDpiPage,
      performance: renderPerformancePage,
      macros: renderMacrosPage,
      params: renderParamsPage,
      system: renderSystemPage,
    };
    (views[store.page] || renderKeysPage)();
  }

  function renderAll() {
    renderChrome();
    if (store.view === "lobby") {
      renderLobby();
    } else {
      renderStage();
    }
    if (store.wallpaperOpen) {
      renderWallpaperPopover();
    }
  }

  async function setUiPrefs(prefs) {
    Object.assign(store.config, prefs);
    renderAll();
    try {
      await rpc("set_ui_prefs", prefs);
    } catch (_) {}
  }

  function applyBundle(bundle) {
    store.connected = Boolean(bundle.connected);
    store.error = bundle.error || "";
    store.state = bundle.state || null;
    if (Array.isArray(bundle.devices)) store.devices = bundle.devices;
    if (bundle.config) store.config = bundle.config;
    if (bundle.catalog) store.catalog = bundle.catalog;
    renderAll();
  }

  async function boot() {
    try {
      const bundle = await rpc("init");
      applyBundle(bundle);
    } catch (err) {
      store.connected = false;
      store.error = err?.message || String(err);
      renderAll();
    }
  }

  const returnToLobby = () => {
    if (store.view === "lobby") return;
    store.isRecording = false;
    store.view = "lobby";
    renderAll();
  };

  document.getElementById("btn-back-lobby").onclick = returnToLobby;

  const brandHome = document.getElementById("brand-home");
  brandHome.onclick = () => {
    if (store.view === "editor") returnToLobby();
  };
  brandHome.onkeydown = (ev) => {
    if (store.view === "editor" && (ev.key === "Enter" || ev.key === " ")) {
      ev.preventDefault();
      returnToLobby();
    }
  };

  document.getElementById("btn-wallpaper").onclick = (ev) => {
    ev.stopPropagation();
    store.wallpaperOpen = !store.wallpaperOpen;
    renderChrome();
    renderWallpaperPopover();
  };

  document.getElementById("wallpaper-popover").onclick = (ev) => {
    ev.stopPropagation();
  };

  document.getElementById("add-device-backdrop").onclick = (ev) => {
    if (ev.target.id === "add-device-backdrop") {
      store.addDeviceOpen = false;
      renderAddDeviceModal();
    }
  };

  document.addEventListener("click", (ev) => {
    if (!store.wallpaperOpen) return;
    const pop = document.getElementById("wallpaper-popover");
    const trigger = document.getElementById("btn-wallpaper");
    if (!pop.contains(ev.target) && !trigger.contains(ev.target)) {
      store.wallpaperOpen = false;
      renderChrome();
      renderWallpaperPopover();
    }
  });

  document.addEventListener("keydown", (ev) => {
    if (ev.key !== "Escape" || store.isRecording) return;
    let handled = false;
    if (store.wallpaperOpen) {
      store.wallpaperOpen = false;
      renderChrome();
      renderWallpaperPopover();
      handled = true;
    }
    if (store.addDeviceOpen) {
      store.addDeviceOpen = false;
      renderAddDeviceModal();
      handled = true;
    }
    if (handled) ev.preventDefault();
  });

  document.getElementById("btn-refresh").onclick = async () => {
    if (!store.connected) {
      await boot();
      return;
    }
    try {
      const bundle = await rpc("refresh");
      applyBundle(bundle);
    } catch (err) {
      showToast(tr().errorPrefix + (err?.message || err), true);
    }
  };

  document.getElementById("btn-theme").onclick = () => {
    setUiPrefs({ theme: store.config.theme === "glass" ? "solid" : "glass" });
  };

  document.getElementById("btn-lang").onclick = () => {
    setUiPrefs({ lang: store.config.lang === "vi" ? "en" : "vi" });
  };

  document.getElementById("btn-demo-toggle").onclick = async () => {
    const action = store.connected && store.state?.is_demo ? "connect_real" : "enter_demo";
    try {
      const bundle = await rpc(action);
      applyBundle(bundle);
    } catch (err) {
      showToast(tr().errorPrefix + (err?.message || err), true);
    }
  };

  window.addEventListener("DOMContentLoaded", boot);
})();
