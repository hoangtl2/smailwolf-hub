//! YJX V348 4-byte mouse button codec, action catalog, and USB HID key labels.

use serde::Serialize;

use crate::models::ButtonBinding;

/// Static metadata for a single physical mouse button slot.
#[derive(Debug, Clone, Copy)]
pub struct ButtonSlotDef {
    pub slot: usize,
    pub name: &'static str,
    pub label_en: &'static str,
    pub label_vi: &'static str,
    pub default_raw: [u8; 4],
}

pub const DEFAULT_BUTTON_RAW: [[u8; 4]; 6] = [
    [32, 1, 0, 0],
    [32, 2, 0, 0],
    [32, 4, 0, 0],
    [32, 8, 0, 0],
    [32, 16, 0, 0],
    [33, 85, 0, 0],
];

pub const DEFAULT_BUTTON_SLOTS: [ButtonSlotDef; 6] = [
    ButtonSlotDef {
        slot: 0,
        name: "left",
        label_en: "Left Click",
        label_vi: "Chuột trái",
        default_raw: DEFAULT_BUTTON_RAW[0],
    },
    ButtonSlotDef {
        slot: 1,
        name: "right",
        label_en: "Right Click",
        label_vi: "Chuột phải",
        default_raw: DEFAULT_BUTTON_RAW[1],
    },
    ButtonSlotDef {
        slot: 2,
        name: "middle",
        label_en: "Middle Click",
        label_vi: "Chuột giữa",
        default_raw: DEFAULT_BUTTON_RAW[2],
    },
    ButtonSlotDef {
        slot: 3,
        name: "backward",
        label_en: "Back",
        label_vi: "Quay lại (Back)",
        default_raw: DEFAULT_BUTTON_RAW[3],
    },
    ButtonSlotDef {
        slot: 4,
        name: "forward",
        label_en: "Forward",
        label_vi: "Tiến tới (Forward)",
        default_raw: DEFAULT_BUTTON_RAW[4],
    },
    ButtonSlotDef {
        slot: 5,
        name: "dpi",
        label_en: "DPI Button",
        label_vi: "Nút DPI",
        default_raw: DEFAULT_BUTTON_RAW[5],
    },
];

/// Predefined action entry mapped to a 4-byte YJX key payload `(type, code1, code2, code3)`.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct ActionDef {
    pub id: &'static str,
    pub category: &'static str,
    pub label_en: &'static str,
    pub label_vi: &'static str,
    #[serde(skip)]
    pub raw: [u8; 4],
}

pub const PREDEFINED_ACTIONS: &[ActionDef] = &[
    // Mouse & Disable
    ActionDef {
        id: "disable",
        category: "disable",
        label_en: "Disable",
        label_vi: "Vô hiệu hóa",
        raw: [32, 0, 0, 0],
    },
    ActionDef {
        id: "left_click",
        category: "mouse",
        label_en: "Left Click",
        label_vi: "Chuột trái",
        raw: [32, 1, 0, 0],
    },
    ActionDef {
        id: "right_click",
        category: "mouse",
        label_en: "Right Click",
        label_vi: "Chuột phải",
        raw: [32, 2, 0, 0],
    },
    ActionDef {
        id: "middle_click",
        category: "mouse",
        label_en: "Middle Click",
        label_vi: "Chuột giữa",
        raw: [32, 4, 0, 0],
    },
    ActionDef {
        id: "back",
        category: "mouse",
        label_en: "Back",
        label_vi: "Quay lại (Back)",
        raw: [32, 8, 0, 0],
    },
    ActionDef {
        id: "forward",
        category: "mouse",
        label_en: "Forward",
        label_vi: "Tiến tới (Forward)",
        raw: [32, 16, 0, 0],
    },
    ActionDef {
        id: "fire_key",
        category: "mouse",
        label_en: "Rapid Fire",
        label_vi: "Bắn liên thanh (Fire)",
        raw: [33, 97, 0, 0],
    },
    // DPI
    ActionDef {
        id: "dpi_cycle",
        category: "dpi",
        label_en: "DPI Loop",
        label_vi: "Chuyển vòng DPI",
        raw: [33, 85, 0, 0],
    },
    ActionDef {
        id: "dpi_up",
        category: "dpi",
        label_en: "DPI +",
        label_vi: "Tăng DPI (+)",
        raw: [240, 1, 1, 0],
    },
    ActionDef {
        id: "dpi_down",
        category: "dpi",
        label_en: "DPI -",
        label_vi: "Giảm DPI (-)",
        raw: [240, 1, 2, 0],
    },
    // Scroll
    ActionDef {
        id: "scroll_up",
        category: "scroll",
        label_en: "Scroll Up",
        label_vi: "Cuộn lên",
        raw: [33, 56, 1, 0],
    },
    ActionDef {
        id: "scroll_down",
        category: "scroll",
        label_en: "Scroll Down",
        label_vi: "Cuộn xuống",
        raw: [33, 56, 255, 0],
    },
    // Media (Consumer Control type = 48)
    ActionDef {
        id: "vol_up",
        category: "media",
        label_en: "Volume +",
        label_vi: "Tăng âm lượng",
        raw: [48, 233, 0, 0],
    },
    ActionDef {
        id: "vol_down",
        category: "media",
        label_en: "Volume -",
        label_vi: "Giảm âm lượng",
        raw: [48, 234, 0, 0],
    },
    ActionDef {
        id: "mute",
        category: "media",
        label_en: "Mute",
        label_vi: "Tắt tiếng",
        raw: [48, 226, 0, 0],
    },
    ActionDef {
        id: "play_pause",
        category: "media",
        label_en: "Play / Pause",
        label_vi: "Phát / Tạm dừng",
        raw: [48, 205, 0, 0],
    },
    ActionDef {
        id: "stop",
        category: "media",
        label_en: "Stop Media",
        label_vi: "Dừng phát",
        raw: [48, 183, 0, 0],
    },
    ActionDef {
        id: "prev_track",
        category: "media",
        label_en: "Previous Track",
        label_vi: "Bài trước",
        raw: [48, 182, 0, 0],
    },
    ActionDef {
        id: "next_track",
        category: "media",
        label_en: "Next Track",
        label_vi: "Bài tiếp theo",
        raw: [48, 181, 0, 0],
    },
    ActionDef {
        id: "media_player",
        category: "media",
        label_en: "Media Player",
        label_vi: "Trình phát nhạc",
        raw: [48, 131, 1, 0],
    },
    // Office & Windows Shortcuts
    ActionDef {
        id: "copy",
        category: "system",
        label_en: "Copy (Ctrl+C)",
        label_vi: "Sao chép (Ctrl+C)",
        raw: [16, 1, 6, 0],
    },
    ActionDef {
        id: "paste",
        category: "system",
        label_en: "Paste (Ctrl+V)",
        label_vi: "Dán (Ctrl+V)",
        raw: [16, 1, 25, 0],
    },
    ActionDef {
        id: "cut",
        category: "system",
        label_en: "Cut (Ctrl+X)",
        label_vi: "Cắt (Ctrl+X)",
        raw: [16, 1, 27, 0],
    },
    ActionDef {
        id: "undo",
        category: "system",
        label_en: "Undo (Ctrl+Z)",
        label_vi: "Hoàn tác (Ctrl+Z)",
        raw: [16, 1, 29, 0],
    },
    ActionDef {
        id: "redo",
        category: "system",
        label_en: "Redo (Ctrl+Y)",
        label_vi: "Làm lại (Ctrl+Y)",
        raw: [16, 1, 28, 0],
    },
    ActionDef {
        id: "select_all",
        category: "system",
        label_en: "Select All (Ctrl+A)",
        label_vi: "Chọn tất cả (Ctrl+A)",
        raw: [16, 1, 4, 0],
    },
    ActionDef {
        id: "save",
        category: "system",
        label_en: "Save (Ctrl+S)",
        label_vi: "Lưu (Ctrl+S)",
        raw: [16, 1, 22, 0],
    },
    ActionDef {
        id: "calc",
        category: "system",
        label_en: "Calculator",
        label_vi: "Máy tính",
        raw: [48, 146, 1, 0],
    },
    ActionDef {
        id: "my_computer",
        category: "system",
        label_en: "This PC / Explorer",
        label_vi: "My Computer",
        raw: [48, 148, 1, 0],
    },
    ActionDef {
        id: "mail",
        category: "system",
        label_en: "Email",
        label_vi: "Mở Mail",
        raw: [48, 138, 1, 0],
    },
    ActionDef {
        id: "browser_home",
        category: "system",
        label_en: "Browser Home",
        label_vi: "Trang chủ trình duyệt",
        raw: [48, 35, 2, 0],
    },
    ActionDef {
        id: "browser_refresh",
        category: "system",
        label_en: "Browser Refresh",
        label_vi: "Tải lại trang",
        raw: [48, 39, 2, 0],
    },
    ActionDef {
        id: "browser_back",
        category: "system",
        label_en: "Browser Back",
        label_vi: "Trình duyệt lùi",
        raw: [48, 36, 2, 0],
    },
    ActionDef {
        id: "browser_fwd",
        category: "system",
        label_en: "Browser Forward",
        label_vi: "Trình duyệt tiến",
        raw: [48, 37, 2, 0],
    },
    ActionDef {
        id: "browser_search",
        category: "system",
        label_en: "Browser Search",
        label_vi: "Tìm kiếm web",
        raw: [48, 33, 2, 0],
    },
    ActionDef {
        id: "show_desktop",
        category: "system",
        label_en: "Show Desktop (Win+D)",
        label_vi: "Hiện Desktop (Win+D)",
        raw: [16, 8, 7, 0],
    },
    ActionDef {
        id: "file_explorer",
        category: "system",
        label_en: "File Explorer (Win+E)",
        label_vi: "File Explorer (Win+E)",
        raw: [16, 8, 8, 0],
    },
    ActionDef {
        id: "lock_screen",
        category: "system",
        label_en: "Lock PC (Win+L)",
        label_vi: "Khóa màn hình (Win+L)",
        raw: [16, 8, 15, 0],
    },
    ActionDef {
        id: "task_view",
        category: "system",
        label_en: "Task View (Win+Tab)",
        label_vi: "Chuyển cửa sổ (Win+Tab)",
        raw: [16, 8, 43, 0],
    },
    ActionDef {
        id: "task_manager",
        category: "system",
        label_en: "Task Manager",
        label_vi: "Task Manager",
        raw: [16, 3, 41, 0],
    },
    ActionDef {
        id: "alt_tab",
        category: "system",
        label_en: "Alt + Tab",
        label_vi: "Chuyển app (Alt+Tab)",
        raw: [16, 4, 43, 0],
    },
    ActionDef {
        id: "alt_f4",
        category: "system",
        label_en: "Close App (Alt+F4)",
        label_vi: "Đóng cửa sổ (Alt+F4)",
        raw: [16, 4, 61, 0],
    },
    ActionDef {
        id: "brightness_up",
        category: "system",
        label_en: "Brightness +",
        label_vi: "Tăng độ sáng",
        raw: [48, 111, 0, 0],
    },
    ActionDef {
        id: "brightness_down",
        category: "system",
        label_en: "Brightness -",
        label_vi: "Giảm độ sáng",
        raw: [48, 112, 0, 0],
    },
];

/// Serializable USB HID key label entry for the frontend catalog.
#[derive(Debug, Clone, Serialize)]
pub struct HidKeyLabel {
    pub code: u8,
    pub label: String,
}

/// Look up a human-readable label for a USB HID keyboard usage code.
pub fn hid_key_label(code: u8) -> String {
    if (0x04..=0x1D).contains(&code) {
        let ch = (b'A' + (code - 0x04)) as char;
        return ch.to_string();
    }
    if (0x1E..=0x26).contains(&code) {
        let digit = (b'1' + (code - 0x1E)) as char;
        return digit.to_string();
    }
    if code == 0x27 {
        return "0".to_string();
    }
    if (0x3A..=0x45).contains(&code) {
        return format!("F{}", code - 0x3A + 1);
    }
    let static_lbl = match code {
        0x28 => "Enter",
        0x29 => "Esc",
        0x2A => "Backspace",
        0x2B => "Tab",
        0x2C => "Space",
        0x2D => "-",
        0x2E => "=",
        0x2F => "[",
        0x30 => "]",
        0x31 => "\\",
        0x33 => ";",
        0x34 => "'",
        0x35 => "`",
        0x36 => ",",
        0x37 => ".",
        0x38 => "/",
        0x39 => "Caps Lock",
        0x46 => "PrintScreen",
        0x47 => "ScrollLock",
        0x48 => "Pause",
        0x49 => "Insert",
        0x4A => "Home",
        0x4B => "PageUp",
        0x4C => "Delete",
        0x4D => "End",
        0x4E => "PageDown",
        0x4F => "Right",
        0x50 => "Left",
        0x51 => "Down",
        0x52 => "Up",
        0x53 => "NumLock",
        0x54 => "Num /",
        0x55 => "Num *",
        0x56 => "Num -",
        0x57 => "Num +",
        0x58 => "Num Enter",
        0x59 => "Num 1",
        0x5A => "Num 2",
        0x5B => "Num 3",
        0x5C => "Num 4",
        0x5D => "Num 5",
        0x5E => "Num 6",
        0x5F => "Num 7",
        0x60 => "Num 8",
        0x61 => "Num 9",
        0x62 => "Num 0",
        0x63 => "Num .",
        0x65 => "Menu",
        224 => "Ctrl",
        225 => "Shift",
        226 => "Alt",
        227 => "Win",
        228 => "R-Ctrl",
        229 => "R-Shift",
        230 => "R-Alt",
        231 => "R-Win",
        _ => "",
    };
    if !static_lbl.is_empty() {
        static_lbl.to_string()
    } else {
        format!("0x{code:02X}")
    }
}

/// Build the full sorted list of HID key labels for UI catalog hydration.
pub fn all_hid_key_labels() -> Vec<HidKeyLabel> {
    let mut codes: Vec<u8> = Vec::new();
    codes.extend(0x04u8..=0x63u8);
    codes.push(0x65);
    codes.extend(224u8..=231u8);
    codes
        .into_iter()
        .filter(|&c| c != 0x32) // non-US hash unused in standard layouts
        .map(|code| HidKeyLabel {
            code,
            label: hid_key_label(code),
        })
        .collect()
}

/// Encode a requested button action, keyboard combo, or macro binding into 4 YJX bytes.
pub fn encode_binding(
    action_id: Option<&str>,
    keys: Option<&[u8]>,
    macro_id: Option<u8>,
    macro_loop: Option<u8>,
) -> Result<[u8; 4], String> {
    if let Some(m_id) = macro_id {
        if m_id >= 16 {
            return Err(format!("Macro slot {m_id} out of range (0..15)"));
        }
        let loop_mode = macro_loop.unwrap_or(0);
        return Ok([112, m_id, 0, loop_mode]);
    }

    if let Some(combo) = keys {
        if combo.is_empty() {
            return Err("Key combo cannot be empty".to_string());
        }
        let mut mod_mask: u8 = 0;
        let mut primary: u8 = 0;
        let mut secondary: u8 = 0;
        for &code in combo {
            if (224..=231).contains(&code) {
                mod_mask |= 1u8 << (code - 224);
            } else if primary == 0 {
                primary = code;
            } else if secondary == 0 {
                secondary = code;
            }
        }
        if mod_mask == 0 && primary == 0 {
            return Err("No valid HID keys supplied".to_string());
        }
        return Ok([16, mod_mask, primary, secondary]);
    }

    if let Some(id) = action_id {
        if let Some(found) = PREDEFINED_ACTIONS.iter().find(|a| a.id == id) {
            return Ok(found.raw);
        }
        return Err(format!("Unknown action_id '{id}'"));
    }

    Err("Specify action_id, keys, or macro_id".to_string())
}

/// Decode 4 raw YJX button bytes into a UI-friendly `ButtonBinding`.
pub fn decode_binding_bytes(slot: usize, raw: [u8; 4]) -> ButtonBinding {
    let slot_meta = DEFAULT_BUTTON_SLOTS
        .get(slot)
        .copied()
        .unwrap_or(ButtonSlotDef {
            slot,
            name: "extra",
            label_en: "Extra Button",
            label_vi: "Nút phụ",
            default_raw: [32, 0, 0, 0],
        });

    // Alias [240, 1, 3, 0] (Other -> dpiSwitch) to dpi_cycle
    if raw == [240, 1, 3, 0] {
        return ButtonBinding {
            slot,
            name: slot_meta.name.to_string(),
            label_en: slot_meta.label_en.to_string(),
            label_vi: slot_meta.label_vi.to_string(),
            kind: "dpi".to_string(),
            action_id: "dpi_cycle".to_string(),
            action_label_en: "DPI Loop".to_string(),
            action_label_vi: "Chuyển vòng DPI".to_string(),
            keys: Vec::new(),
            macro_id: None,
            macro_loop: None,
            raw,
        };
    }

    if let Some(act) = PREDEFINED_ACTIONS.iter().find(|a| a.raw == raw) {
        return ButtonBinding {
            slot,
            name: slot_meta.name.to_string(),
            label_en: slot_meta.label_en.to_string(),
            label_vi: slot_meta.label_vi.to_string(),
            kind: act.category.to_string(),
            action_id: act.id.to_string(),
            action_label_en: act.label_en.to_string(),
            action_label_vi: act.label_vi.to_string(),
            keys: Vec::new(),
            macro_id: None,
            macro_loop: None,
            raw,
        };
    }

    // Macro binding (type = 112)
    if raw[0] == 112 {
        let m_id = raw[1];
        let m_loop = raw[3];
        let label = format!("Macro {}", usize::from(m_id) + 1);
        return ButtonBinding {
            slot,
            name: slot_meta.name.to_string(),
            label_en: slot_meta.label_en.to_string(),
            label_vi: slot_meta.label_vi.to_string(),
            kind: "macro".to_string(),
            action_id: "macro".to_string(),
            action_label_en: label.clone(),
            action_label_vi: label,
            keys: Vec::new(),
            macro_id: Some(m_id),
            macro_loop: Some(m_loop),
            raw,
        };
    }

    // Keyboard / key combo binding (type = 16)
    if raw[0] == 16 {
        let mut keys = Vec::new();
        for bit in 0..8u8 {
            if (raw[1] & (1 << bit)) != 0 {
                keys.push(224 + bit);
            }
        }
        if raw[2] != 0 {
            keys.push(raw[2]);
        }
        if raw[3] != 0 {
            keys.push(raw[3]);
        }
        let label = if keys.is_empty() {
            "Key".to_string()
        } else {
            keys.iter()
                .map(|&k| hid_key_label(k))
                .collect::<Vec<_>>()
                .join(" + ")
        };
        return ButtonBinding {
            slot,
            name: slot_meta.name.to_string(),
            label_en: slot_meta.label_en.to_string(),
            label_vi: slot_meta.label_vi.to_string(),
            kind: "keyboard".to_string(),
            action_id: "combo".to_string(),
            action_label_en: label.clone(),
            action_label_vi: label,
            keys,
            macro_id: None,
            macro_loop: None,
            raw,
        };
    }

    // Blank / uninitialized EEPROM -> fallback to slot default visually or custom hex
    if raw == [0, 0, 0, 0] || raw == [255, 255, 255, 255] {
        return decode_binding_bytes(slot, slot_meta.default_raw);
    }

    let hex_label = format!(
        "Custom [{:02X} {:02X} {:02X} {:02X}]",
        raw[0], raw[1], raw[2], raw[3]
    );
    ButtonBinding {
        slot,
        name: slot_meta.name.to_string(),
        label_en: slot_meta.label_en.to_string(),
        label_vi: slot_meta.label_vi.to_string(),
        kind: "custom".to_string(),
        action_id: "custom".to_string(),
        action_label_en: hex_label.clone(),
        action_label_vi: hex_label,
        keys: Vec::new(),
        macro_id: None,
        macro_loop: None,
        raw,
    }
}
