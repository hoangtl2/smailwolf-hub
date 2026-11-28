//! USB HID device registry and detection helpers for Smailwolf M3 / M3 Pro.

use serde::{Deserialize, Serialize};

pub const VID_YJX_WIRED: u16 = 0xA8A4; // 43172
pub const VID_YJX_DONGLE: u16 = 0xA8A5; // 43173
pub const VID_OEM_ALT: u16 = 0x3837; // 14391

pub const SUPPORTED_VIDS: [u16; 3] = [VID_YJX_WIRED, VID_YJX_DONGLE, VID_OEM_ALT];

pub const CONTROL_USAGE_PAGE: u16 = 0xFF01; // 65281
pub const CONTROL_USAGE: u16 = 0x0010; // 16

pub const OEM_WIRED_PIDS: [u16; 3] = [16780, 16403, 16402];

/// Metadata describing a supported Smailwolf mouse model.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelInfo {
    pub name: String,
    pub slug: String,
    pub sensor: String,
    pub dpi_min: u16,
    pub dpi_max: u16,
    pub dpi_step: u16,
    pub max_polling_hz: u16,
    pub protocol_family: String,
    pub wired_vid: String,
    pub wireless_vid: String,
}

/// Return the catalog of supported Smailwolf mouse models.
pub fn supported_models() -> Vec<ModelInfo> {
    vec![
        ModelInfo {
            name: "Smailwolf M3 Pro".to_string(),
            slug: "smailwolf-m3-pro".to_string(),
            sensor: "PAW3311".to_string(),
            dpi_min: 200,
            dpi_max: 12000,
            dpi_step: 100,
            max_polling_hz: 1000,
            protocol_family: "YJX V348".to_string(),
            wired_vid: "a8a4 / 3837".to_string(),
            wireless_vid: "a8a5 / 3837".to_string(),
        },
        ModelInfo {
            name: "Smailwolf M3".to_string(),
            slug: "smailwolf-m3".to_string(),
            sensor: "PAW3311".to_string(),
            dpi_min: 200,
            dpi_max: 12000,
            dpi_step: 100,
            max_polling_hz: 1000,
            protocol_family: "YJX V348".to_string(),
            wired_vid: "a8a4 / 3837".to_string(),
            wireless_vid: "a8a5 / 3837".to_string(),
        },
    ]
}

/// Check whether a HID interface matches the Smailwolf YJX control endpoint.
pub fn is_supported_hid_interface(vid: u16, usage_page: u16, usage: u16) -> bool {
    SUPPORTED_VIDS.contains(&vid)
        && usage_page == CONTROL_USAGE_PAGE
        && usage == CONTROL_USAGE
}

/// Inspect a raw USB HID Report Descriptor and return true if any Collection
/// declares the target `(usage_page, usage)` pair.
pub fn descriptor_has_usage(desc: &[u8], target_page: u16, target_usage: u16) -> bool {
    let mut i = 0usize;
    let mut usage_page: u16 = 0;
    let mut local_usages: Vec<u16> = Vec::new();

    while i < desc.len() {
        let prefix = desc[i];
        if prefix == 0xFE {
            let Some(&data_len) = desc.get(i + 1) else {
                break;
            };
            i = i.saturating_add(3 + usize::from(data_len));
            continue;
        }

        let size_code = prefix & 0x03;
        let data_len = if size_code == 3 { 4 } else { usize::from(size_code) };
        let item_type = (prefix >> 2) & 0x03;
        let tag = (prefix >> 4) & 0x0F;

        if i + 1 + data_len > desc.len() {
            break;
        }

        let mut val: u32 = 0;
        for (shift_idx, &byte) in desc[i + 1..i + 1 + data_len].iter().enumerate() {
            val |= u32::from(byte) << (8 * shift_idx);
        }

        match (item_type, tag) {
            (1, 0) => usage_page = val as u16,              // Global Usage Page
            (2, 0) => local_usages.push(val as u16),        // Local Usage
            (0, 10) => {
                // Main Collection
                let matched = usage_page == target_page
                    && (local_usages.first().copied() == Some(target_usage)
                        || local_usages.contains(&target_usage));
                if matched {
                    return true;
                }
                local_usages.clear();
            }
            (0, 8 | 9 | 11) => local_usages.clear(), // Main Input / Output / Feature
            _ => {}
        }

        i += 1 + data_len;
    }

    false
}

/// Infer whether the connected HID interface is a 2.4GHz wireless receiver or wired USB.
pub fn infer_is_wireless(vid: u16, pid: u16, product_name: &str) -> bool {
    match vid {
        VID_YJX_WIRED => false,
        VID_YJX_DONGLE => true,
        VID_OEM_ALT => {
            let upper = product_name.to_ascii_uppercase();
            if !upper.contains("USB DONGLE") && OEM_WIRED_PIDS.contains(&pid) {
                false
            } else {
                true
            }
        }
        _ => product_name.to_ascii_uppercase().contains("DONGLE"),
    }
}

/// Resolve a clean user-facing model name from the USB product string.
pub fn resolve_model_name(product_name: &str, vid: u16, pid: u16) -> String {
    let trimmed = product_name.trim();
    let upper = trimmed.to_ascii_uppercase();
    if upper.contains("M3 PRO") || upper.contains("M3PRO") {
        return "Smailwolf M3 Pro".to_string();
    }
    if upper.contains("M3") {
        return "Smailwolf M3".to_string();
    }
    if trimmed.is_empty() || upper.contains("V348") || upper.contains("USB DONGLE") {
        return "Smailwolf M3 Pro".to_string();
    }
    let _ = (vid, pid);
    trimmed.to_string()
}

/// Normalize raw USB product strings like `"USB DONGLE ..."`.
pub fn normalize_product_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.to_ascii_uppercase().contains("USB DONGLE") {
        "USB DONGLE".to_string()
    } else if trimmed.is_empty() {
        "Smailwolf M3 Pro".to_string()
    } else {
        trimmed.to_string()
    }
}
