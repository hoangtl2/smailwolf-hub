use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use smailwolf_core::config::{
    clear_custom_wallpaper_files, install_custom_wallpaper, load_config, normalize_wallpaper,
    save_config,
};
use smailwolf_core::demo::DemoMouseSession;
use smailwolf_core::keycodes::{decode_binding_bytes, encode_binding, DEFAULT_BUTTON_RAW};
use smailwolf_core::models::{
    MacroEvent, MacroSlot, RawMouseConfig, WallpaperConfig, DEFAULT_DPI_COLORS,
};
use smailwolf_core::protocol::{
    build_get_battery_packet, build_get_config_packet, build_get_keys_packet,
    build_get_mouse_info_packet, build_get_version_packet, build_macro_packets,
    build_set_config_packet, build_set_keys_packet, build_set_light_mode_packet,
    parse_async_event, parse_battery_response, parse_config_response, parse_keys_response,
    parse_mouse_info_response, parse_version_response, state_to_backup, strip_report_id,
    AsyncMouseEvent, MockTransport, YjxMouseClient,
};
use smailwolf_core::registry::{
    descriptor_has_usage, infer_is_wireless, is_supported_hid_interface, resolve_model_name,
    CONTROL_USAGE, CONTROL_USAGE_PAGE,
};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("smailwolf_test_{name}_{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn registry_matching_and_mode_inference() {
    assert!(is_supported_hid_interface(0xA8A4, 0xFF01, 0x0010));
    assert!(is_supported_hid_interface(0xA8A5, 0xFF01, 0x0010));
    assert!(is_supported_hid_interface(0x3837, 0xFF01, 0x0010));
    assert!(!is_supported_hid_interface(0x391D, 0xFF01, 0x0010));
    assert!(!is_supported_hid_interface(0xA8A5, 0x0001, 0x0002));
    assert!(!is_supported_hid_interface(0xA8A5, 0xFF01, 0x0001));

    assert!(!infer_is_wireless(0xA8A4, 0x2255, "Smailwolf M3 Pro"));
    assert!(infer_is_wireless(0xA8A5, 0x2255, "USB DONGLE"));
    assert!(!infer_is_wireless(0x3837, 16780, "Smailwolf M3"));
    assert!(infer_is_wireless(0x3837, 16780, "USB DONGLE"));
    assert!(infer_is_wireless(0x3837, 9999, "Smailwolf M3"));

    assert_eq!(resolve_model_name("V348", 0xA8A5, 0x2255), "Smailwolf M3 Pro");
    assert_eq!(resolve_model_name("SMAILWOLF M3", 0xA8A4, 1), "Smailwolf M3");
    assert_eq!(
        resolve_model_name("Smailwolf M3 Pro", 0xA8A4, 1),
        "Smailwolf M3 Pro"
    );
}

#[test]
fn report_id_stripping_handles_both_os_variants() {
    let with_id = [0xF0, 0x0E, 0x01, 0x02];
    let without_id = [0x0E, 0x01, 0x02];
    assert_eq!(strip_report_id(&with_id), &[0x0E, 0x01, 0x02]);
    assert_eq!(strip_report_id(&without_id), &[0x0E, 0x01, 0x02]);
}

#[test]
fn command_packets_match_yjx_v348_spec() {
    let v_pkt = build_get_version_packet();
    assert_eq!(&v_pkt[0..4], &[0xF0, 0x04, 0x00, 0x00]);

    let info_pkt = build_get_mouse_info_packet();
    assert_eq!(&info_pkt[0..4], &[0xF0, 0x52, 0x00, 0x00]);

    let bat_pkt = build_get_battery_packet();
    assert_eq!(
        &bat_pkt[0..10],
        &[0xF0, 0x30, 0xA5, 0x0B, 0x2E, 0x01, 0x01, 0x01, 0x00, 0x00]
    );

    let cfg_get = build_get_config_packet();
    assert_eq!(
        &cfg_get[0..10],
        &[0xF0, 0x0E, 0xA5, 0x0B, 0x2E, 0x01, 0x01, 0x01, 0x00, 0x00]
    );

    let keys_get = build_get_keys_packet();
    assert_eq!(
        &keys_get[0..10],
        &[0xF0, 0x08, 0xA5, 0x0B, 0x2C, 0x00, 0x00, 0x00, 0x00, 0x00]
    );

    let light_pkt = build_set_light_mode_packet(4);
    assert_eq!(
        &light_pkt[0..11],
        &[0xF0, 0x21, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 4]
    );

    let cfg = RawMouseConfig {
        light_mode: 2,
        report_rate: 3, // 1000Hz -> byte 10 = 4
        dpi_index: 2,   // stage 3 -> byte 12 = 3
        dpi_count: 5,
        dpi_values: [400, 800, 1600, 3200, 6400, 12000],
        scroll_flag: 1,
        lod_value: 0,
        sensor_flag: 1,
        key_respond: 4,
        sleep_light: 15,
        highspeed_mode: 0,
        wakeup_flag: 1,
        move_light_flag: 1,
    };
    let cfg_set = build_set_config_packet(&cfg);
    assert_eq!(
        &cfg_set[0..15],
        &[
            0xF0, 0x0F, 0xAE, 0x0A, 0x2F, 0x01, 0x01, 0x01, 0x00, 0x00, 4, 5, 3, 0x90, 0x01
        ]
    );
    assert_eq!(&cfg_set[15..17], &800u16.to_le_bytes());
    assert_eq!(&cfg_set[17..19], &1600u16.to_le_bytes());
    assert_eq!(cfg_set[48], 1); // scroll_flag
    assert_eq!(cfg_set[49], 0); // lod_value
    assert_eq!(cfg_set[50], 1); // sensor_flag
    assert_eq!(cfg_set[51], 4); // key_respond
    assert_eq!(cfg_set[52], 15); // sleep_light
    assert_eq!(cfg_set[54], 0x11); // wakeup=1, move_light=1

    let keys_set = build_set_keys_packet(&DEFAULT_BUTTON_RAW);
    assert_eq!(&keys_set[0..8], &[0xF0, 0x09, 0xA5, 0x22, 0x2C, 0, 0, 0]);
    assert_eq!(&keys_set[8..12], &[32, 1, 0, 0]);
    assert_eq!(&keys_set[28..32], &[33, 85, 0, 0]);
    assert_eq!(&keys_set[32..40], &[33, 56, 1, 0, 33, 56, 255, 0]);
}

#[test]
fn config_response_parses_values_and_blank_eeprom_fallbacks() {
    // Sentinel (0,0,0) -> defaults
    let mut blank0 = vec![0u8; 64];
    blank0[0] = 0x0E;
    let parsed0 = parse_config_response(&blank0).unwrap();
    assert_eq!(parsed0, RawMouseConfig::default());

    // Sentinel (255,255,255) with leading report ID 0xF0 -> defaults
    let mut blank_ff = vec![0u8; 65];
    blank_ff[0] = 0xF0;
    blank_ff[1] = 0x0E;
    blank_ff[14] = 255;
    blank_ff[15] = 255;
    blank_ff[16] = 255;
    let parsed_ff = parse_config_response(&blank_ff).unwrap();
    assert_eq!(parsed_ff, RawMouseConfig::default());

    // Populated config with leading 0xF0 report ID
    let mut resp = vec![0u8; 65];
    resp[0] = 0xF0;
    let p = &mut resp[1..];
    p[0] = 0x0E;
    p[8] = 5; // light_mode
    p[9] = 3; // report_rate+1 -> 2 (500Hz)
    p[10] = 4; // dpi_count
    p[11] = 2; // dpi_index+1 -> 1
    let dpis = [400u16, 1200, 2400, 4800, 6400, 12000];
    for (i, &dpi) in dpis.iter().enumerate() {
        let le = dpi.to_le_bytes();
        p[12 + 2 * i] = le[0];
        p[13 + 2 * i] = le[1];
    }
    p[47] = 1; // scroll_flag
    p[48] = 0; // lod_value
    p[49] = 1; // sensor_flag (angle snap on)
    p[50] = 6; // debounce
    p[51] = 20; // sleep 20m
    p[53] = 0x21; // wakeup=2, move_light=1

    let parsed = parse_config_response(&resp).unwrap();
    assert_eq!(parsed.light_mode, 5);
    assert_eq!(parsed.report_rate, 2);
    assert_eq!(parsed.dpi_count, 4);
    assert_eq!(parsed.dpi_index, 1);
    assert_eq!(parsed.dpi_values, dpis);
    assert_eq!(parsed.scroll_flag, 1);
    assert_eq!(parsed.lod_value, 0);
    assert_eq!(parsed.sensor_flag, 1);
    assert_eq!(parsed.key_respond, 6);
    assert_eq!(parsed.sleep_light, 20);
    assert_eq!(parsed.wakeup_flag, 2);
    assert_eq!(parsed.move_light_flag, 1);
}

#[test]
fn version_info_battery_and_keys_parsing() {
    let ver = parse_version_response(&[0xF0, 0x04, 0x00, 0x00, b'2', b'.', b'1', b'.', b'3', 0]);
    assert_eq!(ver, "2.1.3");

    let mut info_resp = vec![0u8; 64];
    info_resp[0] = 0x52;
    info_resp[8..18].copy_from_slice(b"M3PRO-3311");
    assert_eq!(parse_mouse_info_response(&info_resp), "M3PRO-3311");

    let mut bat_resp = vec![0u8; 65];
    bat_resp[0] = 0xF0;
    bat_resp[1] = 0x30;
    bat_resp[8] = 77;
    bat_resp[9] = 1;
    assert_eq!(parse_battery_response(&bat_resp).unwrap(), (77, true));

    let mut keys_resp = vec![0u8; 64];
    keys_resp[0] = 0x08;
    keys_resp[7..11].copy_from_slice(&[32, 1, 0, 0]);
    keys_resp[11..15].copy_from_slice(&[16, 3, 6, 0]);
    keys_resp[27..31].copy_from_slice(&[112, 2, 0, 1]);
    let parsed_keys = parse_keys_response(&keys_resp).unwrap();
    assert_eq!(parsed_keys[0], [32, 1, 0, 0]);
    assert_eq!(parsed_keys[1], [16, 3, 6, 0]);
    assert_eq!(parsed_keys[5], [112, 2, 0, 1]);
}

#[test]
fn keycode_codec_covers_all_action_kinds() {
    // Predefined mouse/DPI/scroll/media/system
    let mute = encode_binding(Some("mute"), None, None, None).unwrap();
    assert_eq!(mute, [48, 226, 0, 0]);
    assert_eq!(decode_binding_bytes(3, mute).action_id, "mute");

    let dpi_loop = encode_binding(Some("dpi_cycle"), None, None, None).unwrap();
    assert_eq!(dpi_loop, [33, 85, 0, 0]);
    assert_eq!(decode_binding_bytes(5, dpi_loop).action_id, "dpi_cycle");
    // Alias [240, 1, 3, 0]
    assert_eq!(
        decode_binding_bytes(5, [240, 1, 3, 0]).action_id,
        "dpi_cycle"
    );

    // Keyboard combo Ctrl + Shift + C (224, 225, 6)
    let combo = encode_binding(None, Some(&[224, 225, 6]), None, None).unwrap();
    assert_eq!(combo, [16, 3, 6, 0]);
    let dec_combo = decode_binding_bytes(4, combo);
    assert_eq!(dec_combo.kind, "keyboard");
    assert_eq!(dec_combo.keys, vec![224, 225, 6]);
    assert_eq!(dec_combo.action_label_en, "Ctrl + Shift + C");

    // Macro slot 2, loop_mode 1
    let macro_raw = encode_binding(None, None, Some(2), Some(1)).unwrap();
    assert_eq!(macro_raw, [112, 2, 0, 1]);
    let dec_macro = decode_binding_bytes(3, macro_raw);
    assert_eq!(dec_macro.kind, "macro");
    assert_eq!(dec_macro.macro_id, Some(2));
    assert_eq!(dec_macro.macro_loop, Some(1));
    assert_eq!(dec_macro.action_label_en, "Macro 3");

    // Disable
    let dis = encode_binding(Some("disable"), None, None, None).unwrap();
    assert_eq!(dis, [32, 0, 0, 0]);
    assert_eq!(decode_binding_bytes(0, dis).action_id, "disable");
}

#[test]
fn macro_packets_build_offset_table_checksum_and_commit() {
    let macros = vec![MacroSlot {
        slot: 0,
        name: "Tap A".to_string(),
        repeat: 1,
        loop_mode: 0,
        events: vec![
            MacroEvent {
                device: "keyboard".to_string(),
                code: 224, // Ctrl -> modifier kind=1, key_code = 1 << 0 = 1
                down: true,
                delay_ms: 15,
            },
            MacroEvent {
                device: "keyboard".to_string(),
                code: 4, // A -> normal kind=2
                down: true,
                delay_ms: 10,
            },
            MacroEvent {
                device: "mouse".to_string(),
                code: 1, // Left click -> mouse kind=3
                down: false,
                delay_ms: 1, // clamped to 2
            },
        ],
    }];

    let packets = build_macro_packets(&macros, 0);
    // Payload length = 64 table + 4 marker + 12 events = 80 bytes -> ceil(80/56)=2 data pkts + 1 commit pkt
    assert_eq!(packets.len(), 3);

    // Check first chunk header & checksum
    let p0 = packets[0];
    assert_eq!(p0[0], 0xF0);
    assert_eq!(p0[1], 0x0D);
    assert_eq!(p0[2], 0x00);
    assert_eq!(p0[4], 56); // chunk len
    assert_eq!(&p0[5..8], &[0x00, 0x00, 0x00]); // addr 0
    // Slot 0 offset = 68 (0x44, 0x00), Slot 1..31 = 64 (0x40, 0x00)
    assert_eq!(&p0[8..12], &[68, 0, 64, 0]);
    let expected_sum0 = p0[4..64].iter().fold(0u8, |a, &b| a.wrapping_add(b));
    assert_eq!(p0[3], expected_sum0);

    // Check second chunk header, marker, and encoded events
    let p1 = packets[1];
    assert_eq!(p1[4], 24); // remaining 80 - 56 = 24 bytes
    assert_eq!(&p1[5..7], &56u16.to_le_bytes()); // addr 56
    let expected_sum1 = p1[4..32].iter().fold(0u8, |a, &b| a.wrapping_add(b));
    assert_eq!(p1[3], expected_sum1);
    // Offset 56..64 is slots 28..31 (8 bytes), offset 64..68 is marker [0,0,128,0] -> in p1[16..20]
    assert_eq!(&p1[16..20], &[0x00, 0x00, 0x80, 0x00]);
    // Event 0 (Ctrl down, 15ms): delay=[15,0], flags=1|(1<<6)=65, key_code=1
    assert_eq!(&p1[20..24], &[15, 0, 65, 1]);
    // Event 1 (A down, 10ms): delay=[10,0], flags=2|(1<<6)=66, key_code=4
    assert_eq!(&p1[24..28], &[10, 0, 66, 4]);
    // Event 2 (Mouse L up, 1ms->2ms, last=1): delay=[2,0], flags=3|(1<<7)=131, key_code=1
    assert_eq!(&p1[28..32], &[2, 0, 131, 1]);

    // Check commit packet
    assert_eq!(
        &packets[2][0..8],
        &[0xF0, 0x10, 0xA5, 0x22, 0x00, 0x00, 0x00, 0x05]
    );
}

#[test]
fn async_event_parsing() {
    let dpi_evt = parse_async_event(&[0xF0, 250, 0, 0, 0, 0, 0, 0, 0, 3, 4]).unwrap();
    assert_eq!(
        dpi_evt,
        AsyncMouseEvent::DpiReportRate {
            dpi_index: 2,
            report_rate: 3
        }
    );
    // 208 sentinel is ignored
    assert!(parse_async_event(&[250, 0, 0, 0, 0, 0, 0, 0, 208, 4]).is_none());

    let bat_evt = parse_async_event(&[48, 0, 0, 0, 0, 0, 0, 91, 1]).unwrap();
    assert_eq!(
        bat_evt,
        AsyncMouseEvent::Battery {
            percent: 91,
            charging: true
        }
    );

    let st_evt = parse_async_event(&[237, 0, 0, 0, 0, 0, 0, 5]).unwrap();
    assert_eq!(st_evt, AsyncMouseEvent::MouseStatus(5));
}

#[test]
fn mock_client_roundtrip_and_backup_import() {
    let mut transport = MockTransport::default();
    // 1. version
    transport.push_reply(vec![0xF0, 0x04, 0, b'1', b'.', b'0', b'.', b'7']);
    // 2. get_config (sentinel 0 -> defaults)
    let mut cfg_reply = vec![0u8; 64];
    cfg_reply[0] = 0x0E;
    transport.push_reply(cfg_reply);
    // 3. get_keys
    let mut keys_reply = vec![0u8; 64];
    keys_reply[0] = 0x08;
    for (i, raw) in DEFAULT_BUTTON_RAW.iter().enumerate() {
        keys_reply[7 + 4 * i..11 + 4 * i].copy_from_slice(raw);
    }
    transport.push_reply(keys_reply);
    // 4. get_battery
    let mut bat_reply = vec![0u8; 64];
    bat_reply[0] = 0x30;
    bat_reply[7] = 88;
    bat_reply[8] = 0;
    transport.push_reply(bat_reply);

    let mut client = YjxMouseClient::new(transport);
    let colors = DEFAULT_DPI_COLORS.map(str::to_string);
    let state = client.read_all_state(&colors, 0).unwrap();
    assert_eq!(state.firmware, "1.0.7");
    assert_eq!(state.battery, 88);
    assert_eq!(state.polling_hz, 1000);
    assert_eq!(state.dpi_stages.len(), 6);
    assert_eq!(state.buttons[5].action_id, "dpi_cycle");

    client.set_polling_rate(500).unwrap();
    client.set_sleep_minutes(0).unwrap();
    client.set_scroll_reverse(true).unwrap();
    client.set_angle_snap(true).unwrap();
    client.set_debounce(4).unwrap();
    client.set_lod(0).unwrap();
    client.set_light_mode(2).unwrap();
    client
        .set_button_binding(3, Some("mute"), None, None, None)
        .unwrap();

    let updated = client.snapshot_state(&colors, 0);
    assert_eq!(updated.polling_hz, 500);
    assert_eq!(updated.sleep_minutes, 0);
    assert!(updated.scroll_reverse);
    assert!(updated.angle_snap);
    assert_eq!(updated.debounce_ms, 4);
    assert_eq!(updated.lod_mm, "1mm");
    assert_eq!(updated.light_mode, 2);
    assert_eq!(updated.buttons[3].action_id, "mute");

    let backup = state_to_backup(&updated);
    client.restore_factory().unwrap();
    let restored_colors = client.import_backup(&backup).unwrap();
    assert_eq!(restored_colors, colors);
    assert_eq!(client.raw_config().report_rate, 2);
    assert_eq!(client.buttons_raw()[3], [48, 226, 0, 0]);
}

#[test]
fn config_wallpaper_and_demo_session() {
    let dir = temp_dir("cfg");
    let wp_dir = dir.join("wallpapers");

    // Non-existent custom wallpaper falls back to preset
    let mut wp = WallpaperConfig {
        mode: "custom".to_string(),
        preset: "bad-preset".to_string(),
        custom_path: dir.join("missing.png").to_string_lossy().into_owned(),
        custom_url: "asset://missing".to_string(),
        blur: 99,
        dim: 200,
        opacity: 1,
    };
    normalize_wallpaper(&mut wp);
    assert_eq!(wp.mode, "preset");
    assert_eq!(wp.preset, "m3-crimson");
    assert_eq!(wp.blur, 24);
    assert_eq!(wp.dim, 85);
    assert_eq!(wp.opacity, 25);
    assert!(wp.custom_path.is_empty());

    // Valid custom image installation
    let src_img = dir.join("bg.png");
    fs::write(&src_img, b"\x89PNG\r\n\x1a\nfake").unwrap();
    let copied = install_custom_wallpaper(&src_img, &wp_dir).unwrap();
    assert!(copied.is_file());

    let mut cfg = load_config(&dir);
    cfg.lang = "en".to_string();
    cfg.wallpaper.mode = "custom".to_string();
    cfg.wallpaper.custom_path = copied.to_string_lossy().into_owned();
    save_config(&dir, &cfg).unwrap();

    let reloaded = load_config(&dir);
    assert_eq!(reloaded.lang, "en");
    assert_eq!(reloaded.wallpaper.mode, "custom");
    assert_eq!(reloaded.macros.len(), 16);
    assert_eq!(reloaded.profiles.len(), 4);

    clear_custom_wallpaper_files(&wp_dir);
    assert!(!copied.exists());

    // Demo session checks
    let mut demo = DemoMouseSession::new();
    demo.set_dpi_stage(1, 2000, Some("#112233".to_string()))
        .unwrap();
    demo.set_scroll_direction(true);
    demo.set_light_mode(3);
    demo.set_sleep_minutes(0);
    let st = demo.read_state();
    assert_eq!(st.dpi_stages[1].x, 2000);
    assert_eq!(st.dpi_stages[1].color, "#112233");
    assert!(st.scroll_reverse);
    assert_eq!(st.light_mode, 3);
    assert_eq!(st.sleep_minutes, 0);

    let bkp = demo.export_backup();
    demo.restore_factory();
    assert_eq!(demo.read_state().dpi_stages[1].x, 1600);
    demo.import_backup(&bkp).unwrap();
    assert_eq!(demo.read_state().dpi_stages[1].x, 2000);

    let _ = fs::remove_dir_all(&dir);
}

fn decode_hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn report_descriptor_detects_multi_collection_control_endpoint() {
    // Exact 215-byte hidraw5 report descriptor captured from Smailwolf 2.4GHz USB receiver (a8a5:2255)
    let hidraw5_desc = decode_hex(
        "05010902a1010901a10085050509190129101500250195107501810205010930093116018026ff7f95027510810609381581257f950175088106050c0a380295018106c0c0\
         05010906a10185029570750115002501050719002aff008102c0\
         050c0901a101850319012aff03150126ff03950175108100c0\
         05010980a1018504198129831500250195037501810295058101c0\
         06abff0900a10185ab150026ff0019002aff00953d7508810219002aff00953d75089102c0\
         0601ff0910a10185f0150026ff0019012908953f75088102190129089102c0",
    );
    assert!(descriptor_has_usage(
        &hidraw5_desc,
        CONTROL_USAGE_PAGE,
        CONTROL_USAGE
    ));

    // Exact hidraw4 descriptor (usage_page=0xFF03, usage=0x0000) -> must NOT match control endpoint
    let hidraw4_desc = decode_hex("0603ff0900a180850a150026ff00952075080900810209009102c0");
    assert!(!descriptor_has_usage(
        &hidraw4_desc,
        CONTROL_USAGE_PAGE,
        CONTROL_USAGE
    ));

    // Exact hidraw2 descriptor (keyboard usage_page=0x0001, usage=0x0006) -> must NOT match
    let hidraw2_desc = decode_hex(
        "05010906a101050719e029e71500250195087501810295017508810195057501050819012905910295017503910195067508150026ff00050719002aff008100c0",
    );
    assert!(!descriptor_has_usage(
        &hidraw2_desc,
        CONTROL_USAGE_PAGE,
        CONTROL_USAGE
    ));
}
