//! In-memory simulated Smailwolf M3 Pro mouse session for Demo Mode and offline preview.

use crate::keycodes::{encode_binding, DEFAULT_BUTTON_RAW};
use crate::models::{
    hz_to_report_rate, BackupPayload, HidDeviceInfo, MacroSlot, MouseState, ProfileSnapshot,
    RawMouseConfig, DEFAULT_DPI_COLORS,
};
use crate::protocol::{build_mouse_state, state_to_backup};
use crate::BACKUP_SCHEMA;

/// Simulated Smailwolf M3 Pro session operating purely in memory.
#[derive(Debug, Clone)]
pub struct DemoMouseSession {
    info: HidDeviceInfo,
    firmware: String,
    battery: u8,
    charging: bool,
    active_profile: usize,
    profiles: Vec<ProfileSnapshot>,
    macros: Vec<MacroSlot>,
}

impl Default for DemoMouseSession {
    fn default() -> Self {
        Self::new()
    }
}

impl DemoMouseSession {
    pub fn new() -> Self {
        let profiles = (0..4)
            .map(|idx| ProfileSnapshot {
                name: format!("Profile {}", idx + 1),
                raw_config: RawMouseConfig::default(),
                dpi_colors: DEFAULT_DPI_COLORS.map(str::to_string),
                buttons_raw: DEFAULT_BUTTON_RAW,
            })
            .collect();

        Self {
            info: HidDeviceInfo {
                path: "demo://smailwolf-m3-pro".to_string(),
                vid: 0xA8A5,
                pid: 0x2255,
                vid_pid: "a8a5:2255".to_string(),
                name: "Smailwolf M3 Pro (Demo)".to_string(),
                model_name: "Smailwolf M3 Pro".to_string(),
                sensor: "PAW3311".to_string(),
                is_wireless: true,
                usage_page: 0xFF01,
                usage: 0x0010,
                accessible: true,
                error: String::new(),
            },
            firmware: "2.0.4".to_string(),
            battery: 86,
            charging: false,
            active_profile: 0,
            profiles,
            macros: Vec::new(),
        }
    }

    pub fn read_state(&self) -> MouseState {
        let p = &self.profiles[self.active_profile];
        build_mouse_state(
            &self.info,
            &self.firmware,
            self.battery,
            self.charging,
            false,
            self.active_profile,
            &p.raw_config,
            &p.dpi_colors,
            &p.buttons_raw,
            true,
        )
    }

    fn current_mut(&mut self) -> &mut ProfileSnapshot {
        &mut self.profiles[self.active_profile]
    }

    pub fn set_profile(&mut self, profile: usize) -> Result<(), String> {
        if profile >= self.profiles.len() {
            return Err(format!("Profile {profile} out of range (0..3)"));
        }
        self.active_profile = profile;
        Ok(())
    }

    pub fn set_current_dpi(&mut self, stage: usize) -> Result<(), String> {
        let p = self.current_mut();
        let count = usize::from(p.raw_config.dpi_count.clamp(1, 6));
        if stage >= count {
            return Err(format!("DPI stage {stage} out of bounds"));
        }
        p.raw_config.dpi_index = stage as u8;
        Ok(())
    }

    pub fn set_dpi_stage(&mut self, stage: usize, x: u16, color: Option<String>) -> Result<(), String> {
        if stage >= 6 {
            return Err(format!("DPI stage {stage} out of bounds"));
        }
        let p = self.current_mut();
        p.raw_config.dpi_values[stage] = x.clamp(200, 12000);
        if let Some(c) = color {
            p.dpi_colors[stage] = c;
        }
        Ok(())
    }

    pub fn set_dpi_color(&mut self, stage: usize, color: String) -> Result<(), String> {
        if stage >= 6 {
            return Err(format!("DPI stage {stage} out of bounds"));
        }
        self.current_mut().dpi_colors[stage] = color;
        Ok(())
    }

    pub fn set_dpi_stages(
        &mut self,
        stages: &[(u16, String)],
        active_dpi: Option<usize>,
    ) -> Result<(), String> {
        if stages.is_empty() || stages.len() > 6 {
            return Err("DPI stage count must be 1..=6".to_string());
        }
        let p = self.current_mut();
        p.raw_config.dpi_count = stages.len() as u8;
        for (i, (val, color)) in stages.iter().enumerate() {
            p.raw_config.dpi_values[i] = (*val).clamp(200, 12000);
            if !color.is_empty() {
                p.dpi_colors[i] = color.clone();
            }
        }
        if let Some(idx) = active_dpi {
            p.raw_config.dpi_index = idx.min(stages.len() - 1) as u8;
        } else {
            p.raw_config.dpi_index = p.raw_config.dpi_index.min((stages.len() - 1) as u8);
        }
        Ok(())
    }

    pub fn set_polling_rate(&mut self, hz: u16) -> Result<(), String> {
        let code = hz_to_report_rate(hz)?;
        self.current_mut().raw_config.report_rate = code;
        Ok(())
    }

    pub fn set_sleep_minutes(&mut self, minutes: u8) {
        self.current_mut().raw_config.sleep_light = minutes.min(100);
    }

    pub fn set_scroll_direction(&mut self, reverse: bool) {
        self.current_mut().raw_config.scroll_flag = u8::from(reverse);
    }

    pub fn set_angle_snap(&mut self, enabled: bool) {
        let cfg = &mut self.current_mut().raw_config;
        if enabled {
            cfg.sensor_flag |= 0x01;
        } else {
            cfg.sensor_flag &= !0x01;
        }
    }

    pub fn set_debounce(&mut self, ms: u8) {
        self.current_mut().raw_config.key_respond = ms.clamp(1, 30);
    }

    pub fn set_lod(&mut self, code: u8) {
        self.current_mut().raw_config.lod_value = code.min(1);
    }

    pub fn set_light_mode(&mut self, mode: u8) {
        self.current_mut().raw_config.light_mode = mode.min(6);
    }

    pub fn set_button_binding(
        &mut self,
        slot: usize,
        action_id: Option<&str>,
        keys: Option<&[u8]>,
        macro_id: Option<u8>,
        macro_loop: Option<u8>,
    ) -> Result<[u8; 4], String> {
        if slot >= 6 {
            return Err(format!("Button slot {slot} out of range (0..5)"));
        }
        let raw = encode_binding(action_id, keys, macro_id, macro_loop)?;
        self.current_mut().buttons_raw[slot] = raw;
        Ok(raw)
    }

    pub fn set_macros(&mut self, macros: Vec<MacroSlot>) {
        self.macros = macros;
    }

    pub fn restore_factory(&mut self) {
        let p = self.current_mut();
        p.raw_config = RawMouseConfig::default();
        p.dpi_colors = DEFAULT_DPI_COLORS.map(str::to_string);
        p.buttons_raw = DEFAULT_BUTTON_RAW;
    }

    pub fn export_backup(&self) -> BackupPayload {
        state_to_backup(&self.read_state())
    }

    pub fn import_backup(&mut self, backup: &BackupPayload) -> Result<(), String> {
        if backup.schema != BACKUP_SCHEMA {
            return Err(format!("Unsupported backup schema '{}'", backup.schema));
        }
        let rate_code = hz_to_report_rate(backup.polling_hz)?;
        let p = self.current_mut();
        p.raw_config.report_rate = rate_code;
        p.raw_config.lod_value = backup.lod_code.min(1);
        p.raw_config.key_respond = backup.debounce_ms.clamp(1, 30);
        p.raw_config.sleep_light = backup.sleep_minutes.min(100);
        p.raw_config.scroll_flag = u8::from(backup.scroll_reverse);
        if backup.angle_snap {
            p.raw_config.sensor_flag |= 0x01;
        } else {
            p.raw_config.sensor_flag &= !0x01;
        }
        p.raw_config.light_mode = backup.light_mode.min(6);

        if !backup.dpi_stages.is_empty() {
            let count = backup.dpi_stages.len().min(6);
            p.raw_config.dpi_count = count as u8;
            p.raw_config.dpi_index = backup.active_dpi.min(count - 1) as u8;
            for (i, st) in backup.dpi_stages.iter().take(6).enumerate() {
                p.raw_config.dpi_values[i] = st.x.clamp(200, 12000);
                if !st.color.is_empty() {
                    p.dpi_colors[i] = st.color.clone();
                }
            }
        }
        for b in &backup.buttons {
            if b.slot < 6 {
                p.buttons_raw[b.slot] = b.raw;
            }
        }
        Ok(())
    }
}
