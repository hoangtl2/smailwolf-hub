#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod hid_transport;

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};
use smailwolf_core::config::{
    clear_custom_wallpaper_files, install_custom_wallpaper, load_config, normalize_config,
    normalize_wallpaper, save_config, store_profile_snapshot, WALLPAPER_PRESET_IDS,
};
use smailwolf_core::demo::DemoMouseSession;
use smailwolf_core::keycodes::{all_hid_key_labels, PREDEFINED_ACTIONS};
use smailwolf_core::models::{
    AppConfig, BackupPayload, HidDeviceInfo, MacroEvent, MacroSlot, MouseState,
    DEFAULT_DPI_COLORS,
};
use smailwolf_core::protocol::{state_to_backup, AsyncMouseEvent, YjxMouseClient};
use smailwolf_core::registry::supported_models;
use smailwolf_core::APP_VERSION;
use tauri::menu::{MenuBuilder, MenuItem, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_dialog::DialogExt;

use hid_transport::{discover_hid_devices, HidApiTransport};

#[derive(Clone, Serialize)]
struct UiEventPayload {
    name: String,
    data: Value,
}

struct SessionInner {
    config_dir: PathBuf,
    config: AppConfig,
    demo: DemoMouseSession,
    client: Option<YjxMouseClient<HidApiTransport>>,
    selected_device_path: Option<String>,
    demo_mode: bool,
    last_state: Option<MouseState>,
}

struct AppState {
    session: Arc<Mutex<SessionInner>>,
    tray_battery_item: Mutex<Option<MenuItem<Wry>>>,
}

fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn update_tray_status(app: &AppHandle, state_opt: Option<&MouseState>) {
    let (tooltip, menu_text) = match state_opt {
        Some(s) if s.is_demo => (
            format!("Smailwolf Hub — {} (Demo {}%)", s.device_name, s.battery),
            format!("Pin: {}% (Demo)", s.battery),
        ),
        Some(s) if s.is_sleep => (
            format!("Smailwolf Hub — {} (Ngủ · {}%)", s.device_name, s.battery),
            format!("Pin: {}% (Đang ngủ)", s.battery),
        ),
        Some(s) => {
            let suffix = if s.charging { " · Đang sạc" } else { "" };
            (
                format!("Smailwolf Hub — {} ({}%{})", s.device_name, s.battery, suffix),
                format!("Pin: {}%{}", s.battery, suffix),
            )
        }
        None => (
            "Smailwolf Hub — M3 Pro (Chưa kết nối)".to_string(),
            "Pin: Chưa kết nối".to_string(),
        ),
    };

    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_tooltip(Some(tooltip));
    }
    if let Some(state) = app.try_state::<AppState>() {
        if let Ok(guard) = state.tray_battery_item.lock() {
            if let Some(item) = guard.as_ref() {
                let _ = item.set_text(menu_text);
            }
        }
    }
}

fn emit_ui_event(app: &AppHandle, name: &str, data: Value) {
    let _ = app.emit(
        "smailwolf-event",
        UiEventPayload {
            name: name.to_string(),
            data,
        },
    );
}

fn is_udev_rule_installed() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::path::Path::new("/etc/udev/rules.d/99-smailwolf-hub.rules").is_file()
    }
    #[cfg(not(target_os = "linux"))]
    {
        true
    }
}

fn catalog_payload() -> Value {
    json!({
        "app_version": APP_VERSION,
        "actions": PREDEFINED_ACTIONS,
        "hid_keys": all_hid_key_labels(),
        "supported_models": supported_models(),
        "platform": std::env::consts::OS,
        "udev_rule_installed": is_udev_rule_installed(),
    })
}

fn safe_discover_devices() -> Vec<HidDeviceInfo> {
    discover_hid_devices().unwrap_or_default()
}

fn ensure_hardware(inner: &mut SessionInner) -> Result<&mut YjxMouseClient<HidApiTransport>, String> {
    if inner.client.is_none() {
        let transport = HidApiTransport::open(inner.selected_device_path.as_deref())
            .map_err(|e| e.to_string())?;
        inner.client = Some(YjxMouseClient::new(transport));
    }
    Ok(inner.client.as_mut().expect("client initialized"))
}

fn sync_active_profile_snapshot(inner: &mut SessionInner) {
    if let Some(client) = inner.client.as_ref() {
        let raw_cfg = client.raw_config().clone();
        let buttons = *client.buttons_raw();
        let profile = inner.config.active_profile;
        store_profile_snapshot(&mut inner.config, profile, &raw_cfg, &buttons);
        let _ = save_config(&inner.config_dir, &inner.config);
    }
}

fn build_state_bundle(inner: &mut SessionInner) -> Result<Value, String> {
    normalize_wallpaper(&mut inner.config.wallpaper);

    if inner.demo_mode {
        inner.client = None;
        let state = inner.demo.read_state();
        inner.last_state = Some(state.clone());
        return Ok(json!({
            "connected": true,
            "state": state,
            "devices": Vec::<HidDeviceInfo>::new(),
            "config": inner.config,
            "catalog": catalog_payload(),
        }));
    }

    let profile = inner.config.active_profile;
    let dpi_colors = inner.config.dpi_colors.clone();
    let read_res = {
        let client = ensure_hardware(inner)?;
        client.read_all_state(&dpi_colors, profile)
    };
    let state = match read_res {
        Ok(st) => st,
        Err(err) => {
            inner.client = None;
            return Err(err.to_string());
        }
    };
    inner.last_state = Some(state.clone());
    sync_active_profile_snapshot(inner);

    Ok(json!({
        "connected": true,
        "state": state,
        "devices": safe_discover_devices(),
        "config": inner.config,
        "catalog": catalog_payload(),
    }))
}

fn disconnected_bundle(inner: &mut SessionInner, err: String) -> Value {
    inner.last_state = None;
    normalize_wallpaper(&mut inner.config.wallpaper);
    json!({
        "connected": false,
        "error": err,
        "devices": safe_discover_devices(),
        "config": inner.config,
        "catalog": catalog_payload(),
    })
}

fn refresh_snapshot_value(inner: &mut SessionInner) -> Result<Value, String> {
    if inner.demo_mode {
        let st = inner.demo.read_state();
        inner.last_state = Some(st.clone());
        return Ok(json!({ "state": st }));
    }
    let profile = inner.config.active_profile;
    let colors = inner.config.dpi_colors.clone();
    let st = inner
        .client
        .as_ref()
        .ok_or_else(|| "Mouse is not connected".to_string())?
        .snapshot_state(&colors, profile);
    inner.last_state = Some(st.clone());
    sync_active_profile_snapshot(inner);
    Ok(json!({ "state": st }))
}

fn parse_macro_from_params(params: &Value) -> Result<MacroSlot, String> {
    let slot = params
        .get("slot")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| "Missing macro slot".to_string())? as usize;
    if slot >= 16 {
        return Err(format!("Macro slot {slot} out of range (0..15)"));
    }
    let name = params
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("Macro {}", slot + 1));
    let repeat = params
        .get("repeat")
        .and_then(|v| v.as_u64())
        .unwrap_or(1)
        .clamp(1, 65535) as u16;
    let loop_mode = params
        .get("loop_mode")
        .and_then(|v| v.as_u64())
        .unwrap_or(0)
        .min(255) as u8;
    let mut events = Vec::new();
    if let Some(arr) = params.get("events").and_then(|v| v.as_array()) {
        for ev in arr.iter().take(63) {
            let device = ev
                .get("device")
                .and_then(|v| v.as_str())
                .unwrap_or("keyboard")
                .to_string();
            let code = ev
                .get("code")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Missing macro event code".to_string())? as u8;
            let down = ev.get("down").and_then(|v| v.as_bool()).unwrap_or(true);
            let delay_ms = ev
                .get("delay_ms")
                .and_then(|v| v.as_u64())
                .unwrap_or(20)
                .min(65535) as u16;
            events.push(MacroEvent {
                device,
                code,
                down,
                delay_ms,
            });
        }
    }
    Ok(MacroSlot {
        slot,
        name,
        repeat,
        loop_mode,
        events,
    })
}

fn apply_ui_prefs(inner: &mut SessionInner, params: &Value) -> Result<(), String> {
    if let Some(lang) = params.get("lang").and_then(|v| v.as_str()) {
        if lang == "vi" || lang == "en" {
            inner.config.lang = lang.to_string();
        }
    }
    if let Some(theme) = params.get("theme").and_then(|v| v.as_str()) {
        if theme == "glass" || theme == "solid" {
            inner.config.theme = theme.to_string();
        }
    }
    if let Some(finish) = params.get("mouse_finish").and_then(|v| v.as_str()) {
        if matches!(finish, "obsidian" | "frost" | "sakura" | "sunset") {
            inner.config.mouse_finish = finish.to_string();
        }
    }
    if let Some(wp) = params.get("wallpaper").and_then(|v| v.as_object()) {
        if let Some(mode) = wp.get("mode").and_then(|v| v.as_str()) {
            if mode == "preset" || mode == "custom" {
                inner.config.wallpaper.mode = mode.to_string();
            }
        }
        if let Some(preset) = wp.get("preset").and_then(|v| v.as_str()) {
            if WALLPAPER_PRESET_IDS.contains(&preset) {
                inner.config.wallpaper.preset = preset.to_string();
            }
        }
        if let Some(path) = wp.get("custom_path").and_then(|v| v.as_str()) {
            inner.config.wallpaper.custom_path = path.to_string();
        }
        if let Some(blur) = wp.get("blur").and_then(|v| v.as_u64()) {
            inner.config.wallpaper.blur = blur.min(24) as u8;
        }
        if let Some(dim) = wp.get("dim").and_then(|v| v.as_u64()) {
            inner.config.wallpaper.dim = dim.min(85) as u8;
        }
        if let Some(opacity) = wp.get("opacity").and_then(|v| v.as_u64()) {
            inner.config.wallpaper.opacity = opacity.clamp(25, 100) as u8;
        }
        normalize_wallpaper(&mut inner.config.wallpaper);
    }
    normalize_config(&mut inner.config);
    save_config(&inner.config_dir, &inner.config)
}

fn handle_sync_rpc(app: &AppHandle, state: &AppState, action: &str, params: &Value) -> Result<Value, String> {
    let mut inner = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned".to_string())?;

    let result = match action {
        "init" => {
            if inner.demo_mode {
                let b = build_state_bundle(&mut inner)?;
                update_tray_status(app, inner.last_state.as_ref());
                return Ok(b);
            }
            match build_state_bundle(&mut inner) {
                Ok(b) => {
                    update_tray_status(app, inner.last_state.as_ref());
                    b
                }
                Err(err) => {
                    update_tray_status(app, None);
                    disconnected_bundle(&mut inner, err)
                }
            }
        }
        "scan_devices" => json!({
            "devices": safe_discover_devices(),
            "udev_rule_installed": is_udev_rule_installed(),
        }),
        "enter_demo" => {
            inner.selected_device_path = None;
            inner.client = None;
            inner.demo_mode = true;
            let b = build_state_bundle(&mut inner)?;
            update_tray_status(app, inner.last_state.as_ref());
            b
        }
        "connect_real" => {
            let dev_path = params
                .get("device_path")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            inner.selected_device_path = dev_path;
            inner.client = None;
            inner.demo_mode = false;
            let b = build_state_bundle(&mut inner)?;
            update_tray_status(app, inner.last_state.as_ref());
            b
        }
        "refresh" => {
            if !inner.demo_mode {
                inner.client = None;
            }
            let b = build_state_bundle(&mut inner)?;
            update_tray_status(app, inner.last_state.as_ref());
            b
        }
        "set_ui_prefs" => {
            apply_ui_prefs(&mut inner, params)?;
            json!({ "config": inner.config })
        }
        "clear_custom_wallpaper" => {
            let wp_dir = inner.config_dir.join("wallpapers");
            clear_custom_wallpaper_files(&wp_dir);
            inner.config.wallpaper.mode = "preset".to_string();
            inner.config.wallpaper.custom_path.clear();
            inner.config.wallpaper.custom_url.clear();
            save_config(&inner.config_dir, &inner.config)?;
            json!({ "config": inner.config })
        }
        "save_macro" => {
            let macro_slot = parse_macro_from_params(params)?;
            let idx = macro_slot.slot;
            inner.config.macros[idx] = macro_slot;
            let macros = inner.config.macros.clone();
            if inner.demo_mode {
                inner.demo.set_macros(macros);
            } else {
                let client = ensure_hardware(&mut inner)?;
                client.set_macros(&macros).map_err(|e| e.to_string())?;
            }
            save_config(&inner.config_dir, &inner.config)?;
            json!({ "macros": inner.config.macros })
        }
        "read_macro" => {
            let slot = params
                .get("slot")
                .and_then(|v| v.as_u64())
                .unwrap_or(0)
                .min(15) as usize;
            json!({ "macro": inner.config.macros[slot] })
        }
        "set_profile" => {
            let profile = params
                .get("profile")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Missing profile index".to_string())?
                as usize;
            if profile >= 4 {
                return Err("Profile must be 0..3".to_string());
            }
            inner.config.active_profile = profile;
            if inner.demo_mode {
                inner.demo.set_profile(profile)?;
            } else {
                let snap = inner.config.profiles[profile].clone();
                inner.config.dpi_colors = snap.dpi_colors.clone();
                let client = ensure_hardware(&mut inner)?;
                client
                    .write_config(snap.raw_config)
                    .map_err(|e| e.to_string())?;
                client
                    .write_keys(snap.buttons_raw)
                    .map_err(|e| e.to_string())?;
            }
            save_config(&inner.config_dir, &inner.config)?;
            refresh_snapshot_value(&mut inner)?
        }
        "set_current_dpi" => {
            let stage = params
                .get("stage")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Missing DPI stage".to_string())? as usize;
            if inner.demo_mode {
                inner.demo.set_current_dpi(stage)?;
            } else {
                let client = ensure_hardware(&mut inner)?;
                client.set_current_dpi(stage).map_err(|e| e.to_string())?;
            }
            refresh_snapshot_value(&mut inner)?
        }
        "set_dpi_stage" => {
            let stage = params
                .get("stage")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Missing DPI stage".to_string())? as usize;
            let x = params
                .get("x")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Missing DPI value".to_string())? as u16;
            let color = params
                .get("color")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            if stage < 6 {
                if let Some(c) = color.as_ref() {
                    inner.config.dpi_colors[stage] = c.clone();
                    let _ = save_config(&inner.config_dir, &inner.config);
                }
            }
            if inner.demo_mode {
                inner.demo.set_dpi_stage(stage, x, color)?;
            } else {
                let client = ensure_hardware(&mut inner)?;
                client.set_dpi_stage(stage, x).map_err(|e| e.to_string())?;
            }
            refresh_snapshot_value(&mut inner)?
        }
        "set_dpi_color" => {
            let stage = params
                .get("stage")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Missing DPI stage".to_string())? as usize;
            let color = params
                .get("color")
                .and_then(|v| v.as_str())
                .ok_or_else(|| "Missing color".to_string())?
                .to_string();
            if stage >= 6 {
                return Err("DPI stage out of range".to_string());
            }
            inner.config.dpi_colors[stage] = color.clone();
            if inner.demo_mode {
                inner.demo.set_dpi_color(stage, color)?;
            }
            save_config(&inner.config_dir, &inner.config)?;
            refresh_snapshot_value(&mut inner)?
        }
        "set_dpi_stages" => {
            let arr = params
                .get("stages")
                .and_then(|v| v.as_array())
                .ok_or_else(|| "Missing stages array".to_string())?;
            let active = params
                .get("active_dpi")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize);
            let mut parsed: Vec<(u16, String)> = Vec::new();
            for (i, item) in arr.iter().take(6).enumerate() {
                let x = item.get("x").and_then(|v| v.as_u64()).unwrap_or(800) as u16;
                let color = item
                    .get("color")
                    .and_then(|v| v.as_str())
                    .unwrap_or(DEFAULT_DPI_COLORS[i])
                    .to_string();
                inner.config.dpi_colors[i] = color.clone();
                parsed.push((x, color));
            }
            if inner.demo_mode {
                inner.demo.set_dpi_stages(&parsed, active)?;
            } else {
                let vals: Vec<u16> = parsed.iter().map(|(x, _)| *x).collect();
                let client = ensure_hardware(&mut inner)?;
                client
                    .set_dpi_stages(&vals, active)
                    .map_err(|e| e.to_string())?;
            }
            save_config(&inner.config_dir, &inner.config)?;
            refresh_snapshot_value(&mut inner)?
        }
        "set_polling_rate" => {
            let hz = params
                .get("hz")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Missing hz".to_string())? as u16;
            if inner.demo_mode {
                inner.demo.set_polling_rate(hz)?;
            } else {
                let client = ensure_hardware(&mut inner)?;
                client.set_polling_rate(hz).map_err(|e| e.to_string())?;
            }
            refresh_snapshot_value(&mut inner)?
        }
        "set_sleep_time" => {
            let minutes = if let Some(m) = params.get("minutes").and_then(|v| v.as_u64()) {
                m.min(100) as u8
            } else {
                let sec = params.get("seconds").and_then(|v| v.as_u64()).unwrap_or(600);
                (sec / 60).min(100) as u8
            };
            if inner.demo_mode {
                inner.demo.set_sleep_minutes(minutes);
            } else {
                let client = ensure_hardware(&mut inner)?;
                client.set_sleep_minutes(minutes).map_err(|e| e.to_string())?;
            }
            refresh_snapshot_value(&mut inner)?
        }
        "set_scroll_direction" => {
            let reverse = params
                .get("reverse")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if inner.demo_mode {
                inner.demo.set_scroll_direction(reverse);
            } else {
                let client = ensure_hardware(&mut inner)?;
                client
                    .set_scroll_reverse(reverse)
                    .map_err(|e| e.to_string())?;
            }
            refresh_snapshot_value(&mut inner)?
        }
        "set_angle_snap" => {
            let enabled = params
                .get("enabled")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if inner.demo_mode {
                inner.demo.set_angle_snap(enabled);
            } else {
                let client = ensure_hardware(&mut inner)?;
                client.set_angle_snap(enabled).map_err(|e| e.to_string())?;
            }
            refresh_snapshot_value(&mut inner)?
        }
        "set_debounce" => {
            let ms = params
                .get("ms")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Missing ms".to_string())? as u8;
            if inner.demo_mode {
                inner.demo.set_debounce(ms);
            } else {
                let client = ensure_hardware(&mut inner)?;
                client.set_debounce(ms).map_err(|e| e.to_string())?;
            }
            refresh_snapshot_value(&mut inner)?
        }
        "set_lod" => {
            let code = params
                .get("code")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Missing code".to_string())? as u8;
            if inner.demo_mode {
                inner.demo.set_lod(code);
            } else {
                let client = ensure_hardware(&mut inner)?;
                client.set_lod(code).map_err(|e| e.to_string())?;
            }
            refresh_snapshot_value(&mut inner)?
        }
        "set_light_mode" => {
            let mode = params
                .get("mode")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Missing light mode".to_string())? as u8;
            if inner.demo_mode {
                inner.demo.set_light_mode(mode);
            } else {
                let client = ensure_hardware(&mut inner)?;
                client.set_light_mode(mode).map_err(|e| e.to_string())?;
            }
            refresh_snapshot_value(&mut inner)?
        }
        "set_button_binding" => {
            let slot = params
                .get("slot")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Missing slot".to_string())? as usize;
            let action_id = params.get("action_id").and_then(|v| v.as_str());
            let keys_vec: Option<Vec<u8>> = params.get("keys").and_then(|v| v.as_array()).map(|a| {
                a.iter()
                    .filter_map(|x| x.as_u64().map(|n| n as u8))
                    .collect()
            });
            let macro_id = params
                .get("macro_id")
                .and_then(|v| v.as_u64())
                .map(|n| n as u8);
            let macro_loop = params
                .get("macro_loop")
                .and_then(|v| v.as_u64())
                .map(|n| n as u8);

            if inner.demo_mode {
                inner.demo.set_button_binding(
                    slot,
                    action_id,
                    keys_vec.as_deref(),
                    macro_id,
                    macro_loop,
                )?;
            } else {
                let client = ensure_hardware(&mut inner)?;
                client
                    .set_button_binding(
                        slot,
                        action_id,
                        keys_vec.as_deref(),
                        macro_id,
                        macro_loop,
                    )
                    .map_err(|e| e.to_string())?;
            }
            refresh_snapshot_value(&mut inner)?
        }
        "restore_factory" => {
            inner.config.dpi_colors = DEFAULT_DPI_COLORS.map(str::to_string);
            if inner.demo_mode {
                inner.demo.restore_factory();
            } else {
                let client = ensure_hardware(&mut inner)?;
                client.restore_factory().map_err(|e| e.to_string())?;
            }
            save_config(&inner.config_dir, &inner.config)?;
            refresh_snapshot_value(&mut inner)?
        }
        other => return Err(format!("Unknown RPC action '{other}'")),
    };

    Ok(result)
}

#[tauri::command]
async fn rpc(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    action: String,
    params: Option<Value>,
) -> Result<Value, String> {
    let params = params.unwrap_or_else(|| json!({}));
    match action.as_str() {
        "choose_wallpaper_dialog" => {
            let app_dlg = app.clone();
            let picked = tauri::async_runtime::spawn_blocking(move || {
                app_dlg
                    .dialog()
                    .file()
                    .set_title("Chọn ảnh nền / Choose Wallpaper")
                    .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp", "avif", "gif"])
                    .blocking_pick_file()
            })
            .await
            .map_err(|e| format!("Dialog task failed: {e}"))?;

            let Some(file_path) = picked else {
                return Ok(json!({ "cancelled": true }));
            };
            let src_path = file_path
                .into_path()
                .map_err(|e| format!("Invalid wallpaper path: {e}"))?;

            let mut inner = state
                .session
                .lock()
                .map_err(|_| "Session lock poisoned".to_string())?;
            let wp_dir = inner.config_dir.join("wallpapers");
            let dest = install_custom_wallpaper(&src_path, &wp_dir)?;
            inner.config.wallpaper.mode = "custom".to_string();
            inner.config.wallpaper.custom_path = dest.to_string_lossy().into_owned();
            inner.config.wallpaper.custom_url.clear();
            normalize_wallpaper(&mut inner.config.wallpaper);
            save_config(&inner.config_dir, &inner.config)?;
            Ok(json!({
                "cancelled": false,
                "config": inner.config,
            }))
        }
        "export_backup_dialog" => {
            let app_dlg = app.clone();
            let picked = tauri::async_runtime::spawn_blocking(move || {
                app_dlg
                    .dialog()
                    .file()
                    .set_title("Xuất sao lưu cấu hình / Export Backup")
                    .set_file_name("smailwolf-m3-pro-backup.json")
                    .add_filter("JSON", &["json"])
                    .blocking_save_file()
            })
            .await
            .map_err(|e| format!("Dialog task failed: {e}"))?;

            let Some(file_path) = picked else {
                return Ok(json!({ "cancelled": true }));
            };
            let dest_path = file_path
                .into_path()
                .map_err(|e| format!("Invalid save path: {e}"))?;

            let backup = {
                let mut inner = state
                    .session
                    .lock()
                    .map_err(|_| "Session lock poisoned".to_string())?;
                if inner.demo_mode {
                    inner.demo.export_backup()
                } else {
                    let profile = inner.config.active_profile;
                    let colors = inner.config.dpi_colors.clone();
                    let client = ensure_hardware(&mut inner)?;
                    let st = client.snapshot_state(&colors, profile);
                    state_to_backup(&st)
                }
            };
            let json_text = serde_json::to_string_pretty(&backup)
                .map_err(|e| format!("Failed to serialize backup: {e}"))?;
            fs::write(&dest_path, format!("{json_text}\n"))
                .map_err(|e| format!("Failed to write backup file: {e}"))?;
            Ok(json!({
                "cancelled": false,
                "path": dest_path.to_string_lossy(),
            }))
        }
        "import_backup_dialog" => {
            let app_dlg = app.clone();
            let picked = tauri::async_runtime::spawn_blocking(move || {
                app_dlg
                    .dialog()
                    .file()
                    .set_title("Khôi phục cấu hình / Import Backup")
                    .add_filter("JSON", &["json"])
                    .blocking_pick_file()
            })
            .await
            .map_err(|e| format!("Dialog task failed: {e}"))?;

            let Some(file_path) = picked else {
                return Ok(json!({ "cancelled": true }));
            };
            let src_path = file_path
                .into_path()
                .map_err(|e| format!("Invalid import path: {e}"))?;
            let raw = fs::read_to_string(&src_path)
                .map_err(|e| format!("Failed to read backup file: {e}"))?;
            let backup: BackupPayload = serde_json::from_str(&raw)
                .map_err(|e| format!("Invalid backup JSON: {e}"))?;

            let mut inner = state
                .session
                .lock()
                .map_err(|_| "Session lock poisoned".to_string())?;
            if inner.demo_mode {
                inner.demo.import_backup(&backup)?;
                for (i, st) in backup.dpi_stages.iter().take(6).enumerate() {
                    if !st.color.is_empty() {
                        inner.config.dpi_colors[i] = st.color.clone();
                    }
                }
            } else {
                let client = ensure_hardware(&mut inner)?;
                let colors = client.import_backup(&backup).map_err(|e| e.to_string())?;
                inner.config.dpi_colors = colors;
            }
            save_config(&inner.config_dir, &inner.config)?;
            refresh_snapshot_value(&mut inner)
        }
        _ => handle_sync_rpc(&app, &state, &action, &params),
    }
}

fn spawn_hardware_monitor(app: AppHandle, session: Arc<Mutex<SessionInner>>) {
    std::thread::spawn(move || {
        let mut last_battery_poll = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(120));
            let mut events: Vec<AsyncMouseEvent> = Vec::new();
            let mut active_dpi_update: Option<usize> = None;
            let mut bat_update: Option<(u8, bool, bool)> = None;
            let mut tray_snapshot: Option<MouseState> = None;

            if let Ok(mut inner) = session.try_lock() {
                if !inner.demo_mode {
                    let poll_battery_due = last_battery_poll.elapsed() >= Duration::from_secs(30);
                    let active_profile = inner.config.active_profile;
                    let colors = inner.config.dpi_colors.clone();

                    if let Some(client) = inner.client.as_mut() {
                        for _ in 0..4 {
                            match client.poll_async_event(5) {
                                Ok(Some(evt)) => {
                                    client.apply_async_event(&evt);
                                    events.push(evt);
                                }
                                Ok(None) | Err(_) => break,
                            }
                        }

                        if poll_battery_due {
                            last_battery_poll = Instant::now();
                            if let Ok(bat) = client.get_battery() {
                                bat_update = Some((bat.percent, bat.is_sleep, bat.charging));
                            }
                        }

                        if !events.is_empty() || bat_update.is_some() {
                            let snap = client.snapshot_state(&colors, active_profile);
                            active_dpi_update = Some(snap.active_dpi);
                            tray_snapshot = Some(snap);
                        }
                    }
                    if let Some(snap) = tray_snapshot.as_ref() {
                        inner.last_state = Some(snap.clone());
                    }
                }
            }

            for evt in events {
                if let AsyncMouseEvent::DpiReportRate { dpi_index, .. } = evt {
                    let active = active_dpi_update.unwrap_or(usize::from(dpi_index));
                    emit_ui_event(&app, "dpi_changed", json!({ "active_dpi": active }));
                } else if let AsyncMouseEvent::Battery { percent, charging } = evt {
                    emit_ui_event(
                        &app,
                        "battery",
                        json!({ "battery": percent, "charging": charging, "is_sleep": false }),
                    );
                }
            }
            if let Some((percent, is_sleep, charging)) = bat_update {
                emit_ui_event(
                    &app,
                    "battery",
                    json!({ "battery": percent, "is_sleep": is_sleep, "charging": charging }),
                );
            }
            if let Some(snap) = tray_snapshot.as_ref() {
                update_tray_status(&app, Some(snap));
            }
        }
    });
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("smailwolf-hub"));
            let config = load_config(&config_dir);

            let session = Arc::new(Mutex::new(SessionInner {
                config_dir,
                config,
                demo: DemoMouseSession::new(),
                client: None,
                selected_device_path: None,
                demo_mode: false,
                last_state: None,
            }));

            let show_item = MenuItemBuilder::with_id("show", "Mở Smailwolf Hub").build(app)?;
            let bat_item = MenuItemBuilder::with_id("battery", "Pin: Chưa kết nối")
                .enabled(false)
                .build(app)?;
            let quit_item = MenuItemBuilder::with_id("quit", "Thoát").build(app)?;
            let menu = MenuBuilder::new(app)
                .items(&[&show_item, &bat_item, &quit_item])
                .build()?;

            let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                .menu(&menu)
                .tooltip("Smailwolf Hub — M3 Pro")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => show_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _tray = tray_builder.build(app)?;

            app.manage(AppState {
                session: Arc::clone(&session),
                tray_battery_item: Mutex::new(Some(bat_item)),
            });

            spawn_hardware_monitor(app.handle().clone(), session);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![rpc])
        .run(tauri::generate_context!())
        .expect("Failed to run Smailwolf Hub");
}
