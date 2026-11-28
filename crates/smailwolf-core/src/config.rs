//! Persistent application configuration, 4-profile snapshots, macro defaults, and wallpaper helpers.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::keycodes::DEFAULT_BUTTON_RAW;
use crate::models::{
    AppConfig, MacroSlot, ProfileSnapshot, RawMouseConfig, WallpaperConfig, DEFAULT_DPI_COLORS,
};

pub const WALLPAPER_PRESET_IDS: [&str; 6] = [
    "m3-crimson",
    "obsidian-aurora",
    "cyber-indigo",
    "wolf-gold",
    "emerald-pulse",
    "pure-minimal",
];

pub const ALLOWED_WALLPAPER_SUFFIXES: [&str; 7] =
    [".png", ".jpg", ".jpeg", ".webp", ".bmp", ".avif", ".gif"];

pub const MAX_WALLPAPER_BYTES: u64 = 30 * 1024 * 1024;
pub const MOUSE_FINISHES: [&str; 4] = ["obsidian", "frost", "sakura", "sunset"];

pub fn default_macros() -> Vec<MacroSlot> {
    (0..16)
        .map(|slot| MacroSlot {
            slot,
            name: format!("Macro {}", slot + 1),
            repeat: 1,
            loop_mode: 0,
            events: Vec::new(),
        })
        .collect()
}

pub fn default_profiles() -> Vec<ProfileSnapshot> {
    (0..4)
        .map(|idx| ProfileSnapshot {
            name: format!("Profile {}", idx + 1),
            raw_config: RawMouseConfig::default(),
            dpi_colors: DEFAULT_DPI_COLORS.map(str::to_string),
            buttons_raw: DEFAULT_BUTTON_RAW,
        })
        .collect()
}

pub fn default_config() -> AppConfig {
    AppConfig {
        lang: "vi".to_string(),
        theme: "glass".to_string(),
        mouse_finish: "obsidian".to_string(),
        active_profile: 0,
        dpi_colors: DEFAULT_DPI_COLORS.map(str::to_string),
        profiles: default_profiles(),
        wallpaper: WallpaperConfig::default(),
        macros: default_macros(),
    }
}

/// Normalize wallpaper settings and drop stale custom image paths that no longer exist.
pub fn normalize_wallpaper(wp: &mut WallpaperConfig) {
    if !WALLPAPER_PRESET_IDS.contains(&wp.preset.as_str()) {
        wp.preset = "m3-crimson".to_string();
    }
    if wp.mode != "preset" && wp.mode != "custom" {
        wp.mode = "preset".to_string();
    }
    wp.blur = wp.blur.min(24);
    wp.dim = wp.dim.min(85);
    wp.opacity = wp.opacity.clamp(25, 100);

    let trimmed = wp.custom_path.trim().to_string();
    if trimmed.is_empty() || !Path::new(&trimmed).is_file() {
        wp.custom_path.clear();
        wp.custom_url.clear();
        if wp.mode == "custom" {
            wp.mode = "preset".to_string();
        }
    } else {
        wp.custom_path = trimmed;
    }
}

/// Normalize a full `AppConfig` after loading or mutating fields.
pub fn normalize_config(cfg: &mut AppConfig) {
    if cfg.lang != "vi" && cfg.lang != "en" {
        cfg.lang = "vi".to_string();
    }
    if cfg.theme != "glass" && cfg.theme != "solid" {
        cfg.theme = "glass".to_string();
    }
    if !MOUSE_FINISHES.contains(&cfg.mouse_finish.as_str()) {
        cfg.mouse_finish = "obsidian".to_string();
    }
    cfg.active_profile = cfg.active_profile.min(3);

    for (i, c) in cfg.dpi_colors.iter_mut().enumerate() {
        if c.trim().is_empty() {
            *c = DEFAULT_DPI_COLORS[i].to_string();
        }
    }

    if cfg.profiles.len() < 4 {
        let defaults = default_profiles();
        for p in defaults.into_iter().skip(cfg.profiles.len()) {
            cfg.profiles.push(p);
        }
    } else if cfg.profiles.len() > 4 {
        cfg.profiles.truncate(4);
    }

    if cfg.macros.len() < 16 {
        let mut defaults = default_macros();
        for (i, slot) in cfg.macros.iter().enumerate() {
            if i < 16 {
                defaults[i] = slot.clone();
                defaults[i].slot = i;
            }
        }
        cfg.macros = defaults;
    } else {
        cfg.macros.truncate(16);
        for (i, slot) in cfg.macros.iter_mut().enumerate() {
            slot.slot = i;
            if slot.name.trim().is_empty() {
                slot.name = format!("Macro {}", i + 1);
            }
            slot.repeat = slot.repeat.max(1);
        }
    }

    normalize_wallpaper(&mut cfg.wallpaper);
}

/// Load `config.json` from `config_dir`, falling back gracefully to defaults if absent or invalid.
pub fn load_config(config_dir: &Path) -> AppConfig {
    let path = config_dir.join("config.json");
    let mut cfg = match fs::read_to_string(&path) {
        Ok(raw) => serde_json::from_str::<AppConfig>(&raw).unwrap_or_else(|_| default_config()),
        Err(_) => default_config(),
    };
    normalize_config(&mut cfg);
    cfg
}

/// Persist `AppConfig` atomically into `<config_dir>/config.json`.
pub fn save_config(config_dir: &Path, cfg: &AppConfig) -> Result<(), String> {
    fs::create_dir_all(config_dir)
        .map_err(|e| format!("Failed to create config dir: {e}"))?;
    let mut normalized = cfg.clone();
    normalize_config(&mut normalized);
    let json = serde_json::to_string_pretty(&normalized)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;
    let dest = config_dir.join("config.json");
    let tmp = config_dir.join("config.json.tmp");
    fs::write(&tmp, format!("{json}\n"))
        .map_err(|e| format!("Failed to write temp config: {e}"))?;
    fs::rename(&tmp, &dest).map_err(|e| format!("Failed to commit config file: {e}"))?;
    Ok(())
}

/// Remove previous custom wallpaper files from `wallpaper_dir`.
pub fn clear_custom_wallpaper_files(wallpaper_dir: &Path) {
    if let Ok(entries) = fs::read_dir(wallpaper_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if name.starts_with("custom_") {
                        let _ = fs::remove_file(p);
                    }
                }
            }
        }
    }
}

/// Validate a user-selected wallpaper image and copy it into `wallpaper_dir`.
pub fn install_custom_wallpaper(src_path: &Path, wallpaper_dir: &Path) -> Result<PathBuf, String> {
    if !src_path.is_file() {
        return Err(format!("Wallpaper image not found: {}", src_path.display()));
    }
    let ext = src_path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| format!(".{}", s.to_ascii_lowercase()))
        .unwrap_or_default();
    if !ALLOWED_WALLPAPER_SUFFIXES.contains(&ext.as_str()) {
        return Err(format!(
            "Unsupported wallpaper format '{ext}'. Allowed: {}",
            ALLOWED_WALLPAPER_SUFFIXES.join(", ")
        ));
    }
    let meta = fs::metadata(src_path)
        .map_err(|e| format!("Unable to inspect wallpaper file: {e}"))?;
    if meta.len() > MAX_WALLPAPER_BYTES {
        return Err("Wallpaper image exceeds 30 MiB size limit.".to_string());
    }

    fs::create_dir_all(wallpaper_dir)
        .map_err(|e| format!("Failed to create wallpaper dir: {e}"))?;
    clear_custom_wallpaper_files(wallpaper_dir);

    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let dest = wallpaper_dir.join(format!("custom_{millis}{ext}"));
    fs::copy(src_path, &dest)
        .map_err(|e| format!("Failed to copy wallpaper image: {e}"))?;
    Ok(dest)
}

/// Update one software-backed profile slot with the current device configuration.
pub fn store_profile_snapshot(
    cfg: &mut AppConfig,
    profile_idx: usize,
    raw_cfg: &RawMouseConfig,
    buttons_raw: &[[u8; 4]; 6],
) {
    let idx = profile_idx.min(3);
    cfg.active_profile = idx;
    if let Some(slot) = cfg.profiles.get_mut(idx) {
        slot.raw_config = raw_cfg.clone();
        slot.dpi_colors = cfg.dpi_colors.clone();
        slot.buttons_raw = *buttons_raw;
    }
}
