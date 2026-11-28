//! Cross-platform `hidapi` discovery and 64-byte HID transport for Windows & Linux.

use std::collections::{HashSet, VecDeque};
use std::ffi::CString;
use std::time::{Duration, Instant};

use hidapi::{HidApi, HidDevice};
use smailwolf_core::models::HidDeviceInfo;
use smailwolf_core::protocol::{
    parse_async_event, strip_report_id, AsyncMouseEvent, HidTransport, ProtocolError, PACKET_SIZE,
    REPORT_ID,
};
use smailwolf_core::registry::{
    infer_is_wireless, is_supported_hid_interface, normalize_product_name, resolve_model_name,
    VID_YJX_WIRED,
};

#[cfg(target_os = "linux")]
fn linux_sysfs_matches_control(path: &str) -> bool {
    use smailwolf_core::registry::{descriptor_has_usage, CONTROL_USAGE, CONTROL_USAGE_PAGE};

    let Some(node) = std::path::Path::new(path).file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if !node.starts_with("hidraw") {
        return false;
    }
    let desc_path = format!("/sys/class/hidraw/{node}/device/report_descriptor");
    match std::fs::read(desc_path) {
        Ok(bytes) => descriptor_has_usage(&bytes, CONTROL_USAGE_PAGE, CONTROL_USAGE),
        Err(_) => false,
    }
}

/// Enumerate all connected Smailwolf M3 / M3 Pro control HID interfaces (`usage_page=0xFF01`, `usage=0x0010`).
pub fn discover_hid_devices() -> Result<Vec<HidDeviceInfo>, ProtocolError> {
    let api = HidApi::new().map_err(|e| ProtocolError::Io(format!("HID init failed: {e}")))?;
    let mut devices = Vec::new();
    let mut seen_paths = HashSet::new();

    for dev in api.device_list() {
        let vid = dev.vendor_id();
        let pid = dev.product_id();
        let usage_page = dev.usage_page();
        let usage = dev.usage();
        let path_str = dev.path().to_string_lossy().into_owned();

        let mut matched = is_supported_hid_interface(vid, usage_page, usage);
        #[cfg(target_os = "linux")]
        if !matched && smailwolf_core::registry::SUPPORTED_VIDS.contains(&vid) {
            matched = linux_sysfs_matches_control(&path_str);
        }

        if !matched || !seen_paths.insert(path_str.clone()) {
            continue;
        }

        let raw_name = dev.product_string().unwrap_or("").to_string();
        let norm_name = normalize_product_name(&raw_name);
        let model_name = resolve_model_name(&raw_name, vid, pid);
        let is_wireless = infer_is_wireless(vid, pid, &raw_name);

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
            usage_page: if usage_page == 0xFF01 { usage_page } else { 0xFF01 },
            usage: if usage == 0x0010 { usage } else { 0x0010 },
            accessible,
            error,
        });
    }

    // Prefer wired USB interface first when both USB cable and dongle are plugged in
    devices.sort_by_key(|d| if d.vid == VID_YJX_WIRED { 0 } else { 1 });
    Ok(devices)
}

/// Filter out unrelated reports (e.g. Report ID 0x05 mouse movement) on shared Linux hidraw nodes.
fn is_control_report(slice: &[u8]) -> bool {
    !slice.is_empty() && (slice[0] == REPORT_ID || slice.len() >= PACKET_SIZE - 1)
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
        } else if let Some(accessible_dev) = devices.iter().find(|d| d.accessible).cloned() {
            accessible_dev
        } else if let Some(blocked) = devices.first() {
            #[cfg(target_os = "linux")]
            let hint = "Cài udev rule 99-smailwolf-hub.rules vào /etc/udev/rules.d/, chạy udevadm reload rồi rút đầu thu cắm lại.";
            #[cfg(not(target_os = "linux"))]
            let hint = "Hãy đóng app hãng hoặc tab Web Driver đang chiếm cổng HID rồi thử lại.";
            return Err(ProtocolError::Io(format!(
                "Đã thấy {} ({}) tại {} nhưng bị từ chối quyền mở ({}). {}",
                blocked.model_name, blocked.vid_pid, blocked.path, blocked.error, hint
            )));
        } else {
            return Err(ProtocolError::NotConnected(
                "No Smailwolf M3 / M3 Pro device detected on USB or 2.4GHz dongle".to_string(),
            ));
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
        // Drain stale buffered packets (especially 1000Hz Report ID 0x05 mouse motion on Linux)
        let mut buf = [0u8; PACKET_SIZE + 1];
        for _ in 0..128 {
            match self.device.read_timeout(&mut buf, 0) {
                Ok(n) if n > 0 => {
                    let slice = &buf[..n];
                    if is_control_report(slice) {
                        if let Some(evt) = parse_async_event(slice) {
                            self.pending_async.push_back(evt);
                        }
                    }
                }
                _ => break,
            }
        }

        self.device
            .write(packet)
            .map_err(|e| ProtocolError::Io(format!("HID write failed: {e}")))?;

        let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(100) as u64);
        while Instant::now() < deadline {
            let rem_ms = deadline
                .saturating_duration_since(Instant::now())
                .as_millis()
                .clamp(1, 50) as i32;
            let n = self
                .device
                .read_timeout(&mut buf, rem_ms)
                .map_err(|e| ProtocolError::Io(format!("HID read failed: {e}")))?;
            if n == 0 {
                continue;
            }
            let slice = &buf[..n];
            if !is_control_report(slice) {
                continue;
            }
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
            "Timed out waiting for response 0x{expected_opcode:02X}"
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
        for i in 0..64 {
            let wait = if i == 0 { timeout_ms } else { 0 };
            let n = self
                .device
                .read_timeout(&mut buf, wait)
                .map_err(|e| ProtocolError::Io(format!("HID poll failed: {e}")))?;
            if n == 0 {
                return Ok(None);
            }
            let slice = &buf[..n];
            if !is_control_report(slice) {
                continue;
            }
            if let Some(evt) = parse_async_event(slice) {
                return Ok(Some(evt));
            }
        }
        Ok(None)
    }
}
