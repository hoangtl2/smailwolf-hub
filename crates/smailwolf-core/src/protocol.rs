//! YJX V348 HID protocol encoder/decoder and client for Smailwolf M3 / M3 Pro.

use std::fmt;

use crate::keycodes::{decode_binding_bytes, encode_binding, DEFAULT_BUTTON_RAW};
use crate::models::{
    hz_to_report_rate, lod_label, report_rate_to_hz, BackupButtonEntry, BackupDeviceMeta,
    BackupPayload, BatteryInfo, ButtonBinding, DpiStage, HidDeviceInfo, LodOption, MacroSlot,
    MouseState, RawMouseConfig, DEFAULT_DPI_COLORS, POLLING_RATES_HZ,
};
use crate::registry::resolve_model_name;
use crate::BACKUP_SCHEMA;

pub const REPORT_ID: u8 = 0xF0; // 240
pub const PACKET_SIZE: usize = 64;

pub const CMD_VERSION: u8 = 0x04;
pub const CMD_GET_KEYS: u8 = 0x08;
pub const CMD_SET_KEYS: u8 = 0x09;
pub const CMD_MACRO_WRITE: u8 = 0x0D;
pub const CMD_GET_CONFIG: u8 = 0x0E;
pub const CMD_SET_CONFIG: u8 = 0x0F;
pub const CMD_MACRO_COMMIT: u8 = 0x10;
pub const CMD_SET_LIGHT: u8 = 0x21;
pub const CMD_BATTERY: u8 = 0x30;
pub const CMD_MOUSE_INFO: u8 = 0x52;
pub const CMD_MOUSE_STATUS: u8 = 0xED;
pub const EVT_STATU: u8 = 0xFA; // 250

/// Errors produced by HID transport or protocol validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolError {
    NotConnected(String),
    Io(String),
    Timeout(String),
    InvalidResponse(String),
    InvalidParam(String),
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotConnected(s)
            | Self::Io(s)
            | Self::Timeout(s)
            | Self::InvalidResponse(s)
            | Self::InvalidParam(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for ProtocolError {}

/// Unsolicited notification parsed from an incoming HID input report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsyncMouseEvent {
    DpiReportRate { dpi_index: u8, report_rate: u8 },
    Battery { percent: u8, charging: bool },
    MouseStatus(u8),
}

/// Abstract 64-byte HID transport implemented by `hidapi` on host OSes and `MockTransport` in tests.
pub trait HidTransport: Send {
    fn info(&self) -> &HidDeviceInfo;
    fn send_and_recv(
        &mut self,
        packet: &[u8; PACKET_SIZE],
        expected_opcode: u8,
        timeout_ms: i32,
    ) -> Result<Vec<u8>, ProtocolError>;
    fn send_only(&mut self, packet: &[u8; PACKET_SIZE]) -> Result<(), ProtocolError>;
    fn poll_async_event(&mut self, _timeout_ms: i32) -> Result<Option<AsyncMouseEvent>, ProtocolError> {
        Ok(None)
    }
}

/// Strip leading Report ID `0xF0` if the OS HID driver includes it in the read buffer.
pub fn strip_report_id(buf: &[u8]) -> &[u8] {
    if !buf.is_empty() && buf[0] == REPORT_ID {
        &buf[1..]
    } else {
        buf
    }
}

/// Parse an unsolicited HID report payload (after stripping Report ID `0xF0` if present).
pub fn parse_async_event(raw: &[u8]) -> Option<AsyncMouseEvent> {
    let p = strip_report_id(raw);
    if p.is_empty() {
        return None;
    }
    if p[0] == EVT_STATU && p.len() > 9 && p[8] != 208 {
        return Some(AsyncMouseEvent::DpiReportRate {
            dpi_index: p[8].saturating_sub(1),
            report_rate: p[9].saturating_sub(1),
        });
    }
    if p[0] == CMD_BATTERY && p.len() > 8 {
        return Some(AsyncMouseEvent::Battery {
            percent: p[7].min(100),
            charging: p[8] != 0,
        });
    }
    if p[0] == CMD_MOUSE_STATUS && p.len() > 7 {
        return Some(AsyncMouseEvent::MouseStatus(p[7]));
    }
    None
}

fn new_packet(cmd: u8) -> [u8; PACKET_SIZE] {
    let mut pkt = [0u8; PACKET_SIZE];
    pkt[0] = REPORT_ID;
    pkt[1] = cmd;
    pkt
}

pub fn build_get_version_packet() -> [u8; PACKET_SIZE] {
    new_packet(CMD_VERSION)
}

pub fn build_get_mouse_info_packet() -> [u8; PACKET_SIZE] {
    new_packet(CMD_MOUSE_INFO)
}

pub fn build_get_battery_packet() -> [u8; PACKET_SIZE] {
    let mut pkt = new_packet(CMD_BATTERY);
    pkt[2] = 0xA5;
    pkt[3] = 0x0B;
    pkt[4] = 0x2E;
    pkt[5] = 0x01;
    pkt[6] = 0x01;
    pkt[7] = 0x01;
    pkt
}

pub fn build_get_config_packet() -> [u8; PACKET_SIZE] {
    let mut pkt = new_packet(CMD_GET_CONFIG);
    pkt[2] = 0xA5;
    pkt[3] = 0x0B;
    pkt[4] = 0x2E;
    pkt[5] = 0x01;
    pkt[6] = 0x01;
    pkt[7] = 0x01;
    pkt
}

pub fn build_set_config_packet(cfg: &RawMouseConfig) -> [u8; PACKET_SIZE] {
    let mut pkt = new_packet(CMD_SET_CONFIG);
    let dpi_count = cfg.dpi_count.clamp(1, 6);
    let dpi_index = cfg.dpi_index.min(dpi_count - 1);

    pkt[2] = 0xAE;
    pkt[3] = 0x0A;
    pkt[4] = 0x2F;
    pkt[5] = 0x01;
    pkt[6] = 0x01;
    pkt[7] = 0x01;
    pkt[8] = 0x00;
    pkt[9] = 0x00;
    pkt[10] = cfg.report_rate.min(3) + 1;
    pkt[11] = dpi_count;
    pkt[12] = dpi_index + 1;
    for (i, &val) in cfg.dpi_values.iter().enumerate() {
        let clamped = val.clamp(200, 12000);
        let bytes = clamped.to_le_bytes();
        pkt[13 + 2 * i] = bytes[0];
        pkt[14 + 2 * i] = bytes[1];
    }
    pkt[48] = cfg.scroll_flag;
    pkt[49] = cfg.lod_value;
    pkt[50] = cfg.sensor_flag;
    pkt[51] = cfg.key_respond;
    pkt[52] = cfg.sleep_light.min(100);
    pkt[53] = cfg.highspeed_mode;
    pkt[54] = ((cfg.wakeup_flag & 0x0F) << 4) | (cfg.move_light_flag & 0x0F);
    pkt
}

pub fn build_get_keys_packet() -> [u8; PACKET_SIZE] {
    let mut pkt = new_packet(CMD_GET_KEYS);
    pkt[2] = 0xA5;
    pkt[3] = 0x0B;
    pkt[4] = 0x2C;
    pkt
}

pub fn build_set_keys_packet(buttons: &[[u8; 4]; 6]) -> [u8; PACKET_SIZE] {
    let mut pkt = new_packet(CMD_SET_KEYS);
    pkt[2] = 0xA5;
    pkt[3] = 0x22;
    pkt[4] = 0x2C;
    for (i, raw) in buttons.iter().enumerate() {
        pkt[8 + 4 * i..12 + 4 * i].copy_from_slice(raw);
    }
    // Fixed scroll-up and scroll-down tail expected by YJX V348 firmware
    pkt[32..36].copy_from_slice(&[33, 56, 1, 0]);
    pkt[36..40].copy_from_slice(&[33, 56, 255, 0]);
    pkt
}

pub fn build_set_light_mode_packet(mode: u8) -> [u8; PACKET_SIZE] {
    let mut pkt = new_packet(CMD_SET_LIGHT);
    pkt[4] = 0x03;
    pkt[10] = mode.min(6);
    pkt
}

/// Build the sequence of 64-byte macro write packets (`0x0D`) plus final commit packet (`0x10`).
pub fn build_macro_packets(macros: &[MacroSlot], bank: u16) -> Vec<[u8; PACKET_SIZE]> {
    let mut table = [0u8; 64];
    let mut body_offset: usize = 0;
    let mut event_bytes: Vec<u8> = Vec::new();

    for slot_idx in 0..32 {
        let events = macros.get(slot_idx).map(|m| m.events.as_slice()).unwrap_or(&[]);
        if events.is_empty() {
            let off = 64u16.to_le_bytes();
            table[2 * slot_idx] = off[0];
            table[2 * slot_idx + 1] = off[1];
        } else {
            let off = ((68 + body_offset) as u16).to_le_bytes();
            table[2 * slot_idx] = off[0];
            table[2 * slot_idx + 1] = off[1];
            body_offset += 4 * events.len();

            for (ev_idx, ev) in events.iter().enumerate() {
                let delay = ev.delay_ms.max(2).to_le_bytes();
                let is_last = u8::from(ev_idx + 1 == events.len());
                let is_down = u8::from(ev.down);
                let is_mouse = ev.device == "mouse";
                let kind: u8 = if is_mouse {
                    3
                } else if ev.code >= 224 {
                    1
                } else {
                    2
                };
                let flags = kind | (is_down << 6) | (is_last << 7);
                let key_code = if !is_mouse && ev.code >= 224 {
                    1u8 << (ev.code & 0x0F)
                } else {
                    ev.code
                };
                event_bytes.extend_from_slice(&[delay[0], delay[1], flags, key_code]);
            }
        }
    }

    let mut full = Vec::with_capacity(68 + event_bytes.len());
    full.extend_from_slice(&table);
    full.extend_from_slice(&[0x00, 0x00, 0x80, 0x00]);
    full.extend_from_slice(&event_bytes);

    let mut packets = Vec::new();
    for (idx, chunk) in full.chunks(56).enumerate() {
        let addr = bank.saturating_mul(2048).saturating_add((56 * idx) as u16);
        let addr_le = addr.to_le_bytes();
        let mut body = Vec::with_capacity(4 + chunk.len());
        body.push(chunk.len() as u8);
        body.push(addr_le[0]);
        body.push(addr_le[1]);
        body.push(0x00);
        body.extend_from_slice(chunk);

        let checksum = body.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
        let mut pkt = new_packet(CMD_MACRO_WRITE);
        pkt[2] = 0x00;
        pkt[3] = checksum;
        pkt[4..4 + body.len()].copy_from_slice(&body);
        packets.push(pkt);
    }

    let mut commit = new_packet(CMD_MACRO_COMMIT);
    commit[2] = 0xA5;
    commit[3] = 0x22;
    commit[7] = 0x05;
    packets.push(commit);
    packets
}

pub fn parse_version_response(raw: &[u8]) -> String {
    let p = strip_report_id(raw);
    let non_zero: Vec<u8> = p.iter().copied().filter(|&b| b != 0).collect();
    let start = non_zero.len().saturating_sub(5);
    let slice = &non_zero[start..];
    let text: String = slice
        .iter()
        .filter(|&&b| (0x20..=0x7E).contains(&b))
        .map(|&b| b as char)
        .collect();
    if text.is_empty() {
        "1.0.1".to_string()
    } else {
        text
    }
}

pub fn parse_mouse_info_response(raw: &[u8]) -> String {
    let p = strip_report_id(raw);
    if p.len() < 32 || p[0] != CMD_MOUSE_INFO || p[8] == 0 {
        return String::new();
    }
    p[8..32]
        .iter()
        .take_while(|&&b| b != 0)
        .filter(|&&b| (0x20..=0x7E).contains(&b))
        .map(|&b| b as char)
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn parse_battery_response(raw: &[u8]) -> Result<(u8, bool), ProtocolError> {
    let p = strip_report_id(raw);
    if p.len() <= 8 || p[0] != CMD_BATTERY {
        return Err(ProtocolError::InvalidResponse(
            "Invalid battery response".to_string(),
        ));
    }
    Ok((p[7].min(100), p[8] != 0))
}

pub fn parse_config_response(raw: &[u8]) -> Result<RawMouseConfig, ProtocolError> {
    let p = strip_report_id(raw);
    if p.len() < 16 || p[0] != CMD_GET_CONFIG {
        return Err(ProtocolError::InvalidResponse(
            "Invalid config response".to_string(),
        ));
    }

    let sentinel = (p[13], p[14], p[15]);
    if sentinel == (0, 0, 0) || sentinel == (255, 255, 255) {
        return Ok(RawMouseConfig::default());
    }

    let get_byte = |idx: usize| -> u8 { p.get(idx).copied().unwrap_or(0) };
    let dpi_count = get_byte(10).clamp(1, 6);
    let dpi_index = get_byte(11).saturating_sub(1).min(dpi_count - 1);
    let mut dpi_values = [800u16; 6];
    for (i, slot) in dpi_values.iter_mut().enumerate() {
        let lo = get_byte(12 + 2 * i);
        let hi = get_byte(13 + 2 * i);
        let val = u16::from_le_bytes([lo, hi]);
        *slot = val.clamp(50, 50000);
    }

    let flags53 = get_byte(53);
    Ok(RawMouseConfig {
        light_mode: get_byte(8),
        report_rate: get_byte(9).saturating_sub(1).min(3),
        dpi_index,
        dpi_count,
        dpi_values,
        scroll_flag: get_byte(47),
        lod_value: get_byte(48),
        sensor_flag: get_byte(49),
        key_respond: get_byte(50),
        sleep_light: get_byte(51),
        highspeed_mode: get_byte(52),
        wakeup_flag: (flags53 >> 4) & 0x0F,
        move_light_flag: flags53 & 0x0F,
    })
}

pub fn parse_keys_response(raw: &[u8]) -> Result<[[u8; 4]; 6], ProtocolError> {
    let p = strip_report_id(raw);
    if p.len() < 31 || p[0] != CMD_GET_KEYS {
        return Err(ProtocolError::InvalidResponse(
            "Invalid button mapping response".to_string(),
        ));
    }
    let mut keys = DEFAULT_BUTTON_RAW;
    for (i, slot) in keys.iter_mut().enumerate() {
        let base = 7 + 4 * i;
        *slot = [p[base], p[base + 1], p[base + 2], p[base + 3]];
    }
    Ok(keys)
}

/// Convert raw hardware state + local metadata into a full `MouseState` snapshot.
#[allow(clippy::too_many_arguments)]
pub fn build_mouse_state(
    info: &HidDeviceInfo,
    firmware: &str,
    battery: u8,
    charging: bool,
    is_sleep: bool,
    profile: usize,
    raw_cfg: &RawMouseConfig,
    dpi_colors: &[String; 6],
    buttons_raw: &[[u8; 4]; 6],
    is_demo: bool,
) -> MouseState {
    let count = usize::from(raw_cfg.dpi_count.clamp(1, 6));
    let active_dpi = usize::from(raw_cfg.dpi_index).min(count - 1);
    let dpi_stages: Vec<DpiStage> = (0..count)
        .map(|i| {
            let val = raw_cfg.dpi_values[i].clamp(200, 12000);
            let color = dpi_colors
                .get(i)
                .filter(|c| !c.is_empty())
                .cloned()
                .unwrap_or_else(|| DEFAULT_DPI_COLORS[i].to_string());
            DpiStage {
                x: val,
                y: val,
                color,
            }
        })
        .collect();

    let buttons: Vec<ButtonBinding> = buttons_raw
        .iter()
        .enumerate()
        .map(|(slot, &raw)| decode_binding_bytes(slot, raw))
        .collect();

    let sleep_minutes = raw_cfg.sleep_light.min(100);
    let device_name = if info.model_name.is_empty() {
        resolve_model_name(&info.name, info.vid, info.pid)
    } else {
        info.model_name.clone()
    };

    MouseState {
        device_name,
        slug: "smailwolf-m3-pro".to_string(),
        vid_pid: info.vid_pid.clone(),
        hidraw_path: info.path.clone(),
        is_wireless: info.is_wireless,
        is_sleep,
        charging,
        firmware: firmware.to_string(),
        dongle_firmware: String::new(),
        battery,
        profile: profile.min(3),
        profile_count: 4,
        sensor: "PAW3311".to_string(),
        dpi_min: 200,
        dpi_max: 12000,
        dpi_step: 100,
        max_dpi_stages: 6,
        active_dpi,
        dpi_stages,
        polling_hz: report_rate_to_hz(raw_cfg.report_rate),
        lod_mm: lod_label(raw_cfg.lod_value),
        lod_code: raw_cfg.lod_value,
        debounce_ms: raw_cfg.key_respond,
        sleep_seconds: u16::from(sleep_minutes) * 60,
        sleep_minutes,
        motion_sync: false,
        angle_snap: (raw_cfg.sensor_flag & 0x01) != 0,
        ripple_control: false,
        latency_mode: 0,
        fps_mode: 0,
        sensor_rotation: 0,
        scroll_reverse: raw_cfg.scroll_flag != 0,
        light_mode: raw_cfg.light_mode,
        wakeup_flag: raw_cfg.wakeup_flag,
        move_light_flag: raw_cfg.move_light_flag,
        buttons,
        supports_sensor_rotation: false,
        supports_fps_20k: false,
        supports_latency_mode: false,
        supports_xy_split: false,
        supports_scroll_direction: true,
        supports_light_mode: true,
        max_polling_hz: 1000,
        lod_options: vec![
            LodOption {
                code: 0,
                label: "1mm".to_string(),
            },
            LodOption {
                code: 1,
                label: "2mm".to_string(),
            },
        ],
        polling_options: POLLING_RATES_HZ.to_vec(),
        is_demo,
    }
}

/// Export a `MouseState` into a portable JSON backup payload.
pub fn state_to_backup(state: &MouseState) -> BackupPayload {
    BackupPayload {
        schema: BACKUP_SCHEMA.to_string(),
        device: BackupDeviceMeta {
            name: state.device_name.clone(),
            slug: state.slug.clone(),
            vid_pid: state.vid_pid.clone(),
            firmware: state.firmware.clone(),
            sensor: state.sensor.clone(),
        },
        profile: state.profile,
        active_dpi: state.active_dpi,
        dpi_stages: state.dpi_stages.clone(),
        polling_hz: state.polling_hz,
        lod_code: state.lod_code,
        debounce_ms: state.debounce_ms,
        sleep_minutes: state.sleep_minutes,
        scroll_reverse: state.scroll_reverse,
        angle_snap: state.angle_snap,
        light_mode: state.light_mode,
        buttons: state
            .buttons
            .iter()
            .map(|b| BackupButtonEntry {
                slot: b.slot,
                name: b.name.clone(),
                action_id: b.action_id.clone(),
                keys: b.keys.clone(),
                macro_id: b.macro_id,
                macro_loop: b.macro_loop,
                raw: b.raw,
            })
            .collect(),
    }
}

/// Stateful client managing YJX V348 commands over an open `HidTransport`.
pub struct YjxMouseClient<T: HidTransport> {
    transport: T,
    raw_config: RawMouseConfig,
    buttons_raw: [[u8; 4]; 6],
    firmware: String,
    battery: u8,
    charging: bool,
    is_sleep: bool,
}

impl<T: HidTransport> YjxMouseClient<T> {
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            raw_config: RawMouseConfig::default(),
            buttons_raw: DEFAULT_BUTTON_RAW,
            firmware: "1.0.1".to_string(),
            battery: 100,
            charging: false,
            is_sleep: false,
        }
    }

    pub fn info(&self) -> &HidDeviceInfo {
        self.transport.info()
    }

    pub fn raw_config(&self) -> &RawMouseConfig {
        &self.raw_config
    }

    pub fn buttons_raw(&self) -> &[[u8; 4]; 6] {
        &self.buttons_raw
    }

    pub fn poll_async_event(&mut self, timeout_ms: i32) -> Result<Option<AsyncMouseEvent>, ProtocolError> {
        self.transport.poll_async_event(timeout_ms)
    }

    /// Update cached active DPI index when hardware DPI button pushes an async event.
    pub fn apply_async_event(&mut self, evt: &AsyncMouseEvent) {
        match *evt {
            AsyncMouseEvent::DpiReportRate {
                dpi_index,
                report_rate,
            } => {
                let count = self.raw_config.dpi_count.clamp(1, 6);
                self.raw_config.dpi_index = dpi_index.min(count - 1);
                if report_rate <= 3 {
                    self.raw_config.report_rate = report_rate;
                }
            }
            AsyncMouseEvent::Battery { percent, charging } => {
                self.battery = percent.min(100);
                self.charging = charging;
                self.is_sleep = false;
            }
            AsyncMouseEvent::MouseStatus(_) => {}
        }
    }

    pub fn get_version(&mut self) -> Result<String, ProtocolError> {
        let pkt = build_get_version_packet();
        let resp = self.transport.send_and_recv(&pkt, CMD_VERSION, 600)?;
        let ver = parse_version_response(&resp);
        self.firmware = ver.clone();
        Ok(ver)
    }

    pub fn get_mouse_info(&mut self) -> Result<String, ProtocolError> {
        let pkt = build_get_mouse_info_packet();
        let resp = self.transport.send_and_recv(&pkt, CMD_MOUSE_INFO, 600)?;
        Ok(parse_mouse_info_response(&resp))
    }

    pub fn get_battery(&mut self) -> Result<BatteryInfo, ProtocolError> {
        let pkt = build_get_battery_packet();
        let resp = self.transport.send_and_recv(&pkt, CMD_BATTERY, 600)?;
        let (percent, charging) = parse_battery_response(&resp)?;
        self.battery = percent;
        self.charging = charging;
        self.is_sleep = false;
        let info = self.transport.info();
        Ok(BatteryInfo {
            percent,
            charging,
            is_wireless: info.is_wireless,
            is_sleep: false,
            connected: true,
            device_name: info.model_name.clone(),
            vid_pid: info.vid_pid.clone(),
            firmware: self.firmware.clone(),
        })
    }

    pub fn get_config(&mut self) -> Result<RawMouseConfig, ProtocolError> {
        let pkt = build_get_config_packet();
        let resp = self.transport.send_and_recv(&pkt, CMD_GET_CONFIG, 800)?;
        let cfg = parse_config_response(&resp)?;
        self.raw_config = cfg.clone();
        Ok(cfg)
    }

    pub fn get_keys(&mut self) -> Result<[[u8; 4]; 6], ProtocolError> {
        let pkt = build_get_keys_packet();
        let resp = self.transport.send_and_recv(&pkt, CMD_GET_KEYS, 800)?;
        let keys = parse_keys_response(&resp)?;
        self.buttons_raw = keys;
        Ok(keys)
    }

    /// Fetch initial hardware telemetry and configuration into a UI-ready `MouseState`.
    pub fn read_all_state(
        &mut self,
        dpi_colors: &[String; 6],
        profile: usize,
    ) -> Result<MouseState, ProtocolError> {
        let ver = match self.get_version() {
            Ok(v) => v,
            Err(_) => self.firmware.clone(),
        };
        let cfg = self.get_config()?;
        let keys = self.get_keys()?;
        if let Err(err) = self.get_battery() {
            if matches!(err, ProtocolError::Timeout(_)) {
                self.is_sleep = self.transport.info().is_wireless;
                if !self.transport.info().is_wireless {
                    self.battery = 100;
                }
            }
        }
        Ok(build_mouse_state(
            self.transport.info(),
            &ver,
            self.battery,
            self.charging,
            self.is_sleep,
            profile,
            &cfg,
            dpi_colors,
            &keys,
            false,
        ))
    }

    /// Snapshot current cached state without re-reading every register.
    pub fn snapshot_state(&self, dpi_colors: &[String; 6], profile: usize) -> MouseState {
        build_mouse_state(
            self.transport.info(),
            &self.firmware,
            self.battery,
            self.charging,
            self.is_sleep,
            profile,
            &self.raw_config,
            dpi_colors,
            &self.buttons_raw,
            false,
        )
    }

    pub fn write_config(&mut self, cfg: RawMouseConfig) -> Result<(), ProtocolError> {
        let pkt = build_set_config_packet(&cfg);
        self.transport.send_only(&pkt)?;
        self.raw_config = cfg;
        Ok(())
    }

    pub fn set_current_dpi(&mut self, stage: usize) -> Result<(), ProtocolError> {
        let count = usize::from(self.raw_config.dpi_count.clamp(1, 6));
        if stage >= count {
            return Err(ProtocolError::InvalidParam(format!(
                "DPI stage {stage} out of bounds (count={count})"
            )));
        }
        let mut next = self.raw_config.clone();
        next.dpi_index = stage as u8;
        self.write_config(next)
    }

    pub fn set_dpi_stage(&mut self, stage: usize, dpi: u16) -> Result<(), ProtocolError> {
        if stage >= 6 {
            return Err(ProtocolError::InvalidParam(format!(
                "DPI stage {stage} out of range (0..5)"
            )));
        }
        let mut next = self.raw_config.clone();
        next.dpi_values[stage] = dpi.clamp(200, 12000);
        self.write_config(next)
    }

    pub fn set_dpi_stages(&mut self, values: &[u16], active: Option<usize>) -> Result<(), ProtocolError> {
        if values.is_empty() || values.len() > 6 {
            return Err(ProtocolError::InvalidParam(
                "DPI stage count must be 1..=6".to_string(),
            ));
        }
        let mut next = self.raw_config.clone();
        next.dpi_count = values.len() as u8;
        for (i, &val) in values.iter().enumerate() {
            next.dpi_values[i] = val.clamp(200, 12000);
        }
        if let Some(idx) = active {
            next.dpi_index = idx.min(values.len() - 1) as u8;
        } else {
            next.dpi_index = next.dpi_index.min((values.len() - 1) as u8);
        }
        self.write_config(next)
    }

    pub fn set_polling_rate(&mut self, hz: u16) -> Result<(), ProtocolError> {
        let code = hz_to_report_rate(hz).map_err(ProtocolError::InvalidParam)?;
        let mut next = self.raw_config.clone();
        next.report_rate = code;
        self.write_config(next)
    }

    pub fn set_sleep_minutes(&mut self, minutes: u8) -> Result<(), ProtocolError> {
        let mut next = self.raw_config.clone();
        next.sleep_light = minutes.min(100);
        self.write_config(next)
    }

    pub fn set_scroll_reverse(&mut self, reverse: bool) -> Result<(), ProtocolError> {
        let mut next = self.raw_config.clone();
        next.scroll_flag = u8::from(reverse);
        self.write_config(next)
    }

    pub fn set_angle_snap(&mut self, enabled: bool) -> Result<(), ProtocolError> {
        let mut next = self.raw_config.clone();
        if enabled {
            next.sensor_flag |= 0x01;
        } else {
            next.sensor_flag &= !0x01;
        }
        self.write_config(next)
    }

    pub fn set_debounce(&mut self, ms: u8) -> Result<(), ProtocolError> {
        let mut next = self.raw_config.clone();
        next.key_respond = ms.clamp(1, 30);
        self.write_config(next)
    }

    pub fn set_lod(&mut self, code: u8) -> Result<(), ProtocolError> {
        let mut next = self.raw_config.clone();
        next.lod_value = code.min(1);
        self.write_config(next)
    }

    pub fn set_light_mode(&mut self, mode: u8) -> Result<(), ProtocolError> {
        let clamped = mode.min(6);
        let pkt = build_set_light_mode_packet(clamped);
        self.transport.send_only(&pkt)?;
        let mut next = self.raw_config.clone();
        next.light_mode = clamped;
        self.write_config(next)
    }

    pub fn write_keys(&mut self, buttons: [[u8; 4]; 6]) -> Result<(), ProtocolError> {
        let pkt = build_set_keys_packet(&buttons);
        self.transport.send_only(&pkt)?;
        self.buttons_raw = buttons;
        Ok(())
    }

    pub fn set_button_binding(
        &mut self,
        slot: usize,
        action_id: Option<&str>,
        keys: Option<&[u8]>,
        macro_id: Option<u8>,
        macro_loop: Option<u8>,
    ) -> Result<[u8; 4], ProtocolError> {
        if slot >= 6 {
            return Err(ProtocolError::InvalidParam(format!(
                "Button slot {slot} out of range (0..5)"
            )));
        }
        let encoded = encode_binding(action_id, keys, macro_id, macro_loop)
            .map_err(ProtocolError::InvalidParam)?;
        let mut next = self.buttons_raw;
        next[slot] = encoded;
        self.write_keys(next)?;
        Ok(encoded)
    }

    pub fn set_macros(&mut self, macros: &[MacroSlot]) -> Result<(), ProtocolError> {
        for pkt in build_macro_packets(macros, 0) {
            self.transport.send_only(&pkt)?;
        }
        Ok(())
    }

    pub fn restore_factory(&mut self) -> Result<(), ProtocolError> {
        let defaults = RawMouseConfig::default();
        self.write_config(defaults)?;
        self.write_keys(DEFAULT_BUTTON_RAW)?;
        let pkt = build_set_light_mode_packet(0);
        self.transport.send_only(&pkt)?;
        Ok(())
    }

    pub fn import_backup(&mut self, backup: &BackupPayload) -> Result<[String; 6], ProtocolError> {
        if backup.schema != BACKUP_SCHEMA {
            return Err(ProtocolError::InvalidParam(format!(
                "Unsupported backup schema '{}'",
                backup.schema
            )));
        }
        let mut next_cfg = self.raw_config.clone();
        next_cfg.report_rate = hz_to_report_rate(backup.polling_hz).map_err(ProtocolError::InvalidParam)?;
        next_cfg.lod_value = backup.lod_code.min(1);
        next_cfg.key_respond = backup.debounce_ms.clamp(1, 30);
        next_cfg.sleep_light = backup.sleep_minutes.min(100);
        next_cfg.scroll_flag = u8::from(backup.scroll_reverse);
        if backup.angle_snap {
            next_cfg.sensor_flag |= 0x01;
        } else {
            next_cfg.sensor_flag &= !0x01;
        }
        next_cfg.light_mode = backup.light_mode.min(6);

        let mut colors = DEFAULT_DPI_COLORS.map(str::to_string);
        if !backup.dpi_stages.is_empty() {
            let count = backup.dpi_stages.len().min(6);
            next_cfg.dpi_count = count as u8;
            next_cfg.dpi_index = backup.active_dpi.min(count - 1) as u8;
            for (i, st) in backup.dpi_stages.iter().take(6).enumerate() {
                next_cfg.dpi_values[i] = st.x.clamp(200, 12000);
                if !st.color.is_empty() {
                    colors[i] = st.color.clone();
                }
            }
        }

        self.write_config(next_cfg)?;
        let light_pkt = build_set_light_mode_packet(backup.light_mode.min(6));
        self.transport.send_only(&light_pkt)?;

        let mut keys = self.buttons_raw;
        for b in &backup.buttons {
            if b.slot < 6 {
                keys[b.slot] = b.raw;
            }
        }
        self.write_keys(keys)?;
        Ok(colors)
    }
}

/// In-memory mock HID transport for deterministic unit testing without physical hardware.
#[derive(Debug, Default)]
pub struct MockTransport {
    pub info: HidDeviceInfo,
    pub sent_packets: Vec<[u8; PACKET_SIZE]>,
    pub replies: Vec<Vec<u8>>,
    pub async_queue: Vec<Vec<u8>>,
}

impl MockTransport {
    pub fn with_info(info: HidDeviceInfo) -> Self {
        Self {
            info,
            sent_packets: Vec::new(),
            replies: Vec::new(),
            async_queue: Vec::new(),
        }
    }

    pub fn push_reply(&mut self, pkt: Vec<u8>) {
        self.replies.push(pkt);
    }
}

impl Default for HidDeviceInfo {
    fn default() -> Self {
        Self {
            path: "mock://0".to_string(),
            vid: 0xA8A5,
            pid: 0x2255,
            vid_pid: "a8a5:2255".to_string(),
            name: "Smailwolf M3 Pro".to_string(),
            model_name: "Smailwolf M3 Pro".to_string(),
            sensor: "PAW3311".to_string(),
            is_wireless: true,
            usage_page: 0xFF01,
            usage: 0x0010,
            accessible: true,
            error: String::new(),
        }
    }
}

impl HidTransport for MockTransport {
    fn info(&self) -> &HidDeviceInfo {
        &self.info
    }

    fn send_and_recv(
        &mut self,
        packet: &[u8; PACKET_SIZE],
        expected_opcode: u8,
        _timeout_ms: i32,
    ) -> Result<Vec<u8>, ProtocolError> {
        self.sent_packets.push(*packet);
        while !self.replies.is_empty() {
            let reply = self.replies.remove(0);
            let payload = strip_report_id(&reply);
            if !payload.is_empty() && payload[0] == expected_opcode {
                return Ok(reply);
            }
        }
        Err(ProtocolError::Timeout(format!(
            "Mock timeout waiting for opcode 0x{expected_opcode:02X}"
        )))
    }

    fn send_only(&mut self, packet: &[u8; PACKET_SIZE]) -> Result<(), ProtocolError> {
        self.sent_packets.push(*packet);
        Ok(())
    }

    fn poll_async_event(&mut self, _timeout_ms: i32) -> Result<Option<AsyncMouseEvent>, ProtocolError> {
        if self.async_queue.is_empty() {
            Ok(None)
        } else {
            let raw = self.async_queue.remove(0);
            Ok(parse_async_event(&raw))
        }
    }
}
