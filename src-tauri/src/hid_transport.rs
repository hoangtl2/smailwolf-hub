//! Cross-platform `hidapi` discovery and 64-byte HID transport for Windows & Linux.

use std::collections::VecDeque;
use std::ffi::CString;

use hidapi::{HidApi, HidDevice};
use smailwolf_core::models::HidDeviceInfo;
use smailwolf_core::protocol::{
    parse_async_event, strip_report_id, AsyncMouseEvent, HidTransport, ProtocolError, PACKET_SIZE,
};
use smailwolf_core::registry::{
    infer_is_wireless, is_supported_hid_interface, normalize_product_name, resolve_model_name,
    VID_YJX_WIRED,
};

/// Enumerate all connected Smailwolf M3 / M3 Pro control HID interfaces (`usage_page=0xFF01`, `usage=0x0010`).
pub fn discover_hid_devices() -> Result<Vec<HidDeviceInfo>, ProtocolError> {
    let api = HidApi::new().map_err(|e| ProtocolError::Io(format!("HID init failed: {e}")))?;
    let mut devices = Vec::new();

    for dev in api.device_list() {
        let vid = dev.vendor_id();
        let pid = dev.product_id();
        let usage_page = dev.usage_page();
        let usage = dev.usage();
        if !is_supported_hid_interface(vid, usage_page, usage) {
            continue;
        }

        let raw_name = dev.product_string().unwrap_or("").to_string();
        let norm_name = normalize_product_name(&raw_name);
        let model_name = resolve_model_name(&raw_name, vid, pid);
        let is_wireless = infer_is_wireless(vid, pid, &raw_name);
        let path_str = dev.path().to_string_lossy().into_owned();

        let (accessible, error) = match api.open_path(dev.path()) {
            Ok(_) => (true, String::new()),
            Err(err) => (false, err.to_string()),
        };

        devices.push(HidDeviceInfo {
            path: path_str,
            vid,
            pid,
            vid_pid: format!("{vid:04x}:{pid:04x}"),
            name: norm_name,
            model_name,
            sensor: "PAW3311".to_string(),
            is_wireless,
            usage_page,
            usage,
            accessible,
            error,
        });
    }

    // Prefer wired USB interface first when both USB cable and dongle are plugged in
    devices.sort_by_key(|d| if d.vid == VID_YJX_WIRED { 0 } else { 1 });
    Ok(devices)
}

/// Live `hidapi` transport wrapping an opened HID control device.
pub struct HidApiTransport {
    device: HidDevice,
    info: HidDeviceInfo,
    pending_async: VecDeque<AsyncMouseEvent>,
}

impl HidApiTransport {
    /// Open a matching HID interface by path, or the first accessible Smailwolf interface if `None`.
    pub fn open(preferred_path: Option<&str>) -> Result<Self, ProtocolError> {
        let devices = discover_hid_devices()?;
        let target = if let Some(path) = preferred_path {
            devices
                .into_iter()
                .find(|d| d.path == path)
                .ok_or_else(|| ProtocolError::NotConnected(format!("Device not found: {path}")))?
        } else {
            devices
                .into_iter()
                .find(|d| d.accessible)
                .ok_or_else(|| {
                    ProtocolError::NotConnected(
                        "No Smailwolf M3 / M3 Pro device detected on USB or 2.4GHz dongle"
                            .to_string(),
                    )
                })?
        };

        if !target.accessible {
            return Err(ProtocolError::Io(if target.error.is_empty() {
                "Cannot open Smailwolf HID device".to_string()
            } else {
                target.error.clone()
            }));
        }

        let api =
            HidApi::new().map_err(|e| ProtocolError::Io(format!("HID init failed: {e}")))?;
        let cpath = CString::new(target.path.clone())
            .map_err(|_| ProtocolError::Io("Invalid HID device path".to_string()))?;
        let device = api
            .open_path(&cpath)
            .map_err(|e| ProtocolError::Io(format!("Failed to open HID device: {e}")))?;

        Ok(Self {
            device,
            info: target,
            pending_async: VecDeque::new(),
        })
    }
}

impl HidTransport for HidApiTransport {
    fn info(&self) -> &HidDeviceInfo {
        &self.info
    }

    fn send_and_recv(
        &mut self,
        packet: &[u8; PACKET_SIZE],
        expected_opcode: u8,
        timeout_ms: i32,
    ) -> Result<Vec<u8>, ProtocolError> {
        self.device
            .write(packet)
            .map_err(|e| ProtocolError::Io(format!("HID write failed: {e}")))?;

        let mut buf = [0u8; PACKET_SIZE + 1];
        for _ in 0..8 {
            let n = self
                .device
                .read_timeout(&mut buf, timeout_ms)
                .map_err(|e| ProtocolError::Io(format!("HID read failed: {e}")))?;
            if n == 0 {
                return Err(ProtocolError::Timeout(format!(
                    "Timed out waiting for response 0x{expected_opcode:02X}"
                )));
            }
            let slice = &buf[..n];
            let payload = strip_report_id(slice);
            if payload.is_empty() {
                continue;
            }
            if payload[0] == expected_opcode {
                return Ok(slice.to_vec());
            }
            if let Some(evt) = parse_async_event(slice) {
                self.pending_async.push_back(evt);
            }
        }

        Err(ProtocolError::Timeout(format!(
            "No matching response for opcode 0x{expected_opcode:02X}"
        )))
    }

    fn send_only(&mut self, packet: &[u8; PACKET_SIZE]) -> Result<(), ProtocolError> {
        self.device
            .write(packet)
            .map_err(|e| ProtocolError::Io(format!("HID write failed: {e}")))?;
        Ok(())
    }

    fn poll_async_event(
        &mut self,
        timeout_ms: i32,
    ) -> Result<Option<AsyncMouseEvent>, ProtocolError> {
        if let Some(evt) = self.pending_async.pop_front() {
            return Ok(Some(evt));
        }
        let mut buf = [0u8; PACKET_SIZE + 1];
        let n = self
            .device
            .read_timeout(&mut buf, timeout_ms)
            .map_err(|e| ProtocolError::Io(format!("HID poll failed: {e}")))?;
        if n == 0 {
            return Ok(None);
        }
        Ok(parse_async_event(&buf[..n]))
    }
}
