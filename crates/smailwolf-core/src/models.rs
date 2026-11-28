//! Shared serializable state models, backup payloads, and configuration types.

use serde::{Deserialize, Serialize};

pub const DEFAULT_DPI_COLORS: [&str; 6] = [
    "#ff0000", "#00ff00", "#0000ff", "#800080", "#ffff00", "#00ffff",
];
pub const DEFAULT_DPI_VALUES: [u16; 6] = [800, 1600, 2400, 3200, 6400, 12000];
pub const POLLING_RATES_HZ: [u16; 4] = [125, 250, 500, 1000];

/// Single DPI stage with LED indicator color.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DpiStage {
    pub x: u16,
    pub y: u16,
    pub color: String,
}

/// Decoded binding for one physical mouse button slot (0..=5).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ButtonBinding {
    pub slot: usize,
    pub name: String,
    pub label_en: String,
    pub label_vi: String,
    pub kind: String,
    pub action_id: String,
    pub action_label_en: String,
    pub action_label_vi: String,
    #[serde(default)]
    pub keys: Vec<u8>,
    #[serde(default)]
    pub macro_id: Option<u8>,
    #[serde(default)]
    pub macro_loop: Option<u8>,
    pub raw: [u8; 4],
}

/// Single press/release action + delay inside a macro sequence.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MacroEvent {
    pub device: String, // "keyboard" | "mouse"
    pub code: u8,       // USB HID key usage ID or mouse bitmask (1,2,4,8,16)
    pub down: bool,
    pub delay_ms: u16,
}

/// Stored macro slot (0..=15) with loop mode, repeat count, and events.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MacroSlot {
    pub slot: usize,
    pub name: String,
    #[serde(default = "default_repeat")]
    pub repeat: u16,
    /// YJX macro type (`0` = repeat once / count, `1` = repeat while held, `2` = toggle/repeat).
    #[serde(default)]
    pub loop_mode: u8,
    #[serde(default)]
    pub events: Vec<MacroEvent>,
}

fn default_repeat() -> u16 {
    1
}

/// Mouse battery & connection summary.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BatteryInfo {
    pub percent: u8,
    pub charging: bool,
    pub is_wireless: bool,
    pub is_sleep: bool,
    pub connected: bool,
    pub device_name: String,
    pub vid_pid: String,
    pub firmware: String,
}

/// Discovered USB HID control interface entry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HidDeviceInfo {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub vid_pid: String,
    pub name: String,
    pub model_name: String,
    pub sensor: String,
    pub is_wireless: bool,
    pub usage_page: u16,
    pub usage: u16,
    pub accessible: bool,
    pub error: String,
}

/// Raw YJX V348 device configuration block (command 0x0E / 0x0F).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RawMouseConfig {
    pub light_mode: u8,
    pub report_rate: u8, // 0=125Hz, 1=250Hz, 2=500Hz, 3=1000Hz
    pub dpi_index: u8,   // 0..=5
    pub dpi_count: u8,   // 1..=6
    pub dpi_values: [u16; 6],
    pub scroll_flag: u8,     // 0=normal, 1=reverse
    pub lod_value: u8,       // 0 or 1
    pub sensor_flag: u8,     // bit 0 = line correction / angle snap
    pub key_respond: u8,     // debounce ms
    pub sleep_light: u8,     // sleep minutes (0 = never sleep, 1..=100)
    pub highspeed_mode: u8,  // reserved
    pub wakeup_flag: u8,     // 0=click wake up
    pub move_light_flag: u8, // 0..=1
}

impl Default for RawMouseConfig {
    fn default() -> Self {
        Self {
            light_mode: 0,
            report_rate: 3, // 1000Hz
            dpi_index: 1,   // stage 2 (1600 DPI)
            dpi_count: 6,
            dpi_values: DEFAULT_DPI_VALUES,
            scroll_flag: 0,
            lod_value: 1,
            sensor_flag: 0,
            key_respond: 8,
            sleep_light: 10,
            highspeed_mode: 0,
            wakeup_flag: 0,
            move_light_flag: 0,
        }
    }
}

/// Lift-Off Distance discrete option.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LodOption {
    pub code: u8,
    pub label: String,
}

/// Complete snapshot of the active mouse state sent to the frontend UI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MouseState {
    pub device_name: String,
    pub slug: String,
    pub vid_pid: String,
    pub hidraw_path: String,
    pub is_wireless: bool,
    pub is_sleep: bool,
    pub charging: bool,
    pub firmware: String,
    pub dongle_firmware: String,
    pub battery: u8,
    pub profile: usize,
    pub profile_count: usize,
    pub sensor: String,
    pub dpi_min: u16,
    pub dpi_max: u16,
    pub dpi_step: u16,
    pub max_dpi_stages: usize,
    pub active_dpi: usize,
    pub dpi_stages: Vec<DpiStage>,
    pub polling_hz: u16,
    pub lod_mm: String,
    pub lod_code: u8,
    pub debounce_ms: u8,
    pub sleep_seconds: u16,
    pub sleep_minutes: u8,
    pub motion_sync: bool,
    pub angle_snap: bool,
    pub ripple_control: bool,
    pub latency_mode: u8,
    pub fps_mode: u8,
    pub sensor_rotation: i16,
    pub scroll_reverse: bool,
    pub light_mode: u8,
    pub wakeup_flag: u8,
    pub move_light_flag: u8,
    pub buttons: Vec<ButtonBinding>,
    pub supports_sensor_rotation: bool,
    pub supports_fps_20k: bool,
    pub supports_latency_mode: bool,
    pub supports_xy_split: bool,
    pub supports_scroll_direction: bool,
    pub supports_light_mode: bool,
    pub max_polling_hz: u16,
    pub lod_options: Vec<LodOption>,
    pub polling_options: Vec<u16>,
    pub is_demo: bool,
}

/// Map YJX report_rate code (`0..=3`) to Hz (`125..=1000`).
pub fn report_rate_to_hz(code: u8) -> u16 {
    match code {
        0 => 125,
        1 => 250,
        2 => 500,
        _ => 1000,
    }
}

/// Map Hz (`125 / 250 / 500 / 1000`) to YJX report_rate code (`0..=3`).
pub fn hz_to_report_rate(hz: u16) -> Result<u8, String> {
    match hz {
        125 => Ok(0),
        250 => Ok(1),
        500 => Ok(2),
        1000 => Ok(3),
        _ => Err(format!(
            "Unsupported polling rate {hz} Hz (expected 125, 250, 500, or 1000)"
        )),
    }
}

/// Human-readable LOD distance string.
pub fn lod_label(code: u8) -> String {
    if code == 0 {
        "1mm".to_string()
    } else {
        "2mm".to_string()
    }
}

/// Portable JSON backup format for saving/restoring a mouse configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupButtonEntry {
    pub slot: usize,
    pub name: String,
    pub action_id: String,
    #[serde(default)]
    pub keys: Vec<u8>,
    #[serde(default)]
    pub macro_id: Option<u8>,
    #[serde(default)]
    pub macro_loop: Option<u8>,
    pub raw: [u8; 4],
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupDeviceMeta {
    pub name: String,
    pub slug: String,
    pub vid_pid: String,
    pub firmware: String,
    pub sensor: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupPayload {
    pub schema: String,
    pub device: BackupDeviceMeta,
    pub profile: usize,
    pub active_dpi: usize,
    pub dpi_stages: Vec<DpiStage>,
    pub polling_hz: u16,
    pub lod_code: u8,
    pub debounce_ms: u8,
    pub sleep_minutes: u8,
    pub scroll_reverse: bool,
    pub angle_snap: bool,
    pub light_mode: u8,
    pub buttons: Vec<BackupButtonEntry>,
}

/// Software-backed profile snapshot (Profiles 1..4) applied onto the mouse on switch.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProfileSnapshot {
    pub name: String,
    pub raw_config: RawMouseConfig,
    pub dpi_colors: [String; 6],
    pub buttons_raw: [[u8; 4]; 6],
}

impl Default for ProfileSnapshot {
    fn default() -> Self {
        Self {
            name: "Profile 1".to_string(),
            raw_config: RawMouseConfig::default(),
            dpi_colors: DEFAULT_DPI_COLORS.map(str::to_string),
            buttons_raw: crate::keycodes::DEFAULT_BUTTON_RAW,
        }
    }
}

/// Wallpaper studio preferences persisted across launches.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WallpaperConfig {
    pub mode: String,   // "preset" | "custom"
    pub preset: String, // preset id
    pub custom_path: String,
    pub custom_url: String,
    pub blur: u8,    // 0..=24
    pub dim: u8,     // 0..=85
    pub opacity: u8, // 25..=100
}

impl Default for WallpaperConfig {
    fn default() -> Self {
        Self {
            mode: "preset".to_string(),
            preset: "m3-crimson".to_string(),
            custom_path: String::new(),
            custom_url: String::new(),
            blur: 0,
            dim: 28,
            opacity: 88,
        }
    }
}

/// Persisted application configuration (`config.json`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppConfig {
    pub lang: String,         // "vi" | "en"
    pub theme: String,        // "glass" | "solid"
    pub mouse_finish: String, // "obsidian" | "frost" | "sakura" | "sunset"
    pub active_profile: usize,
    pub dpi_colors: [String; 6],
    pub profiles: Vec<ProfileSnapshot>,
    pub wallpaper: WallpaperConfig,
    pub macros: Vec<MacroSlot>,
}
