<div align="center">

# 🐺 Smailwolf Hub

**Ứng dụng Desktop Windows (Tauri v2 + Rust + Dark Glass UI) cho chuột gaming Smailwolf M3 / M3 Pro** — giao tiếp trực tiếp USB HID (`YJX V348`), nhẹ ~5–10 MB, chạy không cần cài môi trường hay code.

</div>

---

## 📦 Cách tải về & sử dụng trên Windows (dành cho người dùng cuối)

Bạn **không cần cài Rust, Node hay biết lập trình** — chỉ tải file `.exe` dựng sẵn từ GitHub:

1. Mở trang **Releases** của repo này trên GitHub (cột bên phải màn hình GitHub).
2. Tải 1 trong 2 file ở bản phát hành mới nhất:
   - **`Smailwolf-Hub-Windows-Portable.exe`** *(Khuyên dùng)*: tải về nhấp đúp chuột chạy thẳng, không cần cài đặt.
   - **`Smailwolf Hub_x.x.x_x64-setup.exe`** (hoặc `.msi`): bộ cài Windows thông thường tạo shortcut trên Desktop / Start Menu.
3. **Lưu ý khi mở lần đầu:**
   - Windows 10 / 11 đã tích hợp sẵn **Microsoft Edge WebView2** nên không cần cài thêm runtime.
   - Vì ứng dụng mã nguồn mở chưa mua chứng chỉ ký số trả phí, Windows Defender SmartScreen có thể hiện cảnh báo *"Windows protected your PC"*. Hãy bấm **More info → Run anyway**.
   - Cắm chuột qua **dây USB-C** hoặc **đầu thu 2.4GHz** (chế độ Bluetooth không hỗ trợ ghi cấu hình firmware). Đóng tab Web Driver hoặc phần mềm hãng nếu đang mở để tránh xung đột HID.

---

## ✨ Tính năng

- 🏠 **Device Lobby & Quét USB/2.4GHz**: tự nhận diện chuột cắm dây hoặc dongle 2.4GHz; hỗ trợ **Chế độ Demo** trải nghiệm UI khi chưa cắm chuột; đổi 4 màu vỏ (*Obsidian / Frost / Sakura / Sunset*).
- 🖼️ **Dark Glass / Solid & Wallpaper Studio**: chọn 6 nền gradient tích hợp hoặc ảnh cá nhân (`PNG/JPG/WEBP/AVIF/GIF`), chỉnh Blur / Dim / Opacity, song ngữ **Tiếng Việt / English**.
- 🖱️ **Gán nút (6 nút)**: chọn nút trực tiếp trên sơ đồ chuột; gán nút chuột, DPI, cuộn trang, tổ hợp phím, Media/Windows shortcut, Macro hoặc vô hiệu hóa.
- 🎯 **DPI (1–6 nấc, `200–12,000 DPI`, bước 100)**: hỗ trợ cảm biến **PAW3311**, preset Esports, đồng bộ realtime khi bấm nút DPI vật lý trên chuột.
- ⚡ **Hiệu năng & Thông số**: Polling Rate (`125 / 250 / 500 / 1000Hz`), đảo chiều con lăn, LOD (`1mm / 2mm`), Debounce, Line Correction (`Angle Snap`), Sleep Timer (`1–100 phút` hoặc `Không bao giờ ngủ`), 7 hiệu ứng LED (`Wave / Neon / Touring / Yoyo / Unidirectional / Breathing / Off`).
- 🎹 **Macro (16 slot)**: ghi trực tiếp phím & nút chuột kèm độ trễ, chọn chế độ chạy (`1 lần / Giữ để lặp / Bật-tắt`), lưu vào bộ nhớ chuột.
- 💾 **4 Profile, Sao lưu JSON & Windows System Tray**: chuyển đổi nhanh 4 cấu hình, Export/Import JSON, khôi phục mặc định và hiển thị `% pin` trên **System Tray** góc Taskbar.

---

## 🔌 Thiết bị & Giao thức hỗ trợ (`YJX V348`)

| Thiết bị | Cảm biến | DPI | Polling Rate | Giao diện HID |
|---|---|---|---|---|
| **Smailwolf M3 Pro** | `PAW3311` | `200 – 12,000` | `125 – 1000 Hz` | `VID 0xA8A4 / 0xA8A5 / 0x3837`, `UsagePage 0xFF01`, `Usage 0x0010` |
| **Smailwolf M3** | `PAW3311` | `200 – 12,000` | `125 – 1000 Hz` | `VID 0xA8A4 / 0xA8A5 / 0x3837`, `UsagePage 0xFF01`, `Usage 0x0010` |

---

## 🛠️ Tự build file `.exe` trên GitHub Actions (không cần máy Windows)

Repo đã cấu hình sẵn workflow [`.github/workflows/release-windows.yml`](.github/workflows/release-windows.yml):

1. Đẩy source code lên repo GitHub của bạn.
2. **Cách 1 — Tạo GitHub Release tự động (dễ cho người khác tải link trực tiếp):**
   ```bash
   git tag v0.1.0
   git push origin v0.1.0
   ```
   Sau ~5–8 phút, GitHub Actions tự build xong và đính kèm `Smailwolf-Hub-Windows-Portable.exe`, `setup.exe` và `.msi` ngay trong mục **Releases**.
3. **Cách 2 — Build thử không cần tạo tag:**
   Vào tab **Actions → Build & Release Windows → Run workflow**, đợi xong rồi tải file `.exe` trong mục **Artifacts**.

---

## 🏗️ Kiến trúc & 🧪 Kiểm thử local

```text
smailwolf-hub/
├── Cargo.toml                     # Cargo workspace
├── crates/smailwolf-core/         # Core thuần Rust (protocol YJX V348, keycodes, config, demo)
├── src-tauri/                     # Host Tauri v2 + hidapi + Windows System Tray + Dialog
├── ui/                            # Frontend HTML/CSS/JS thuần (Dark Glass + Wallpaper Studio)
└── .github/workflows/             # CI kiểm thử & tự động build .exe trên windows-latest
```

Chạy toàn bộ unit test giao thức (thuần Rust, không cần cắm chuột hay WebKit):

```bash
cargo test -p smailwolf-core --verbose
```

Nếu chạy thử trên **Linux** với chuột thật (2.4GHz / USB-C), cần cấp quyền `udev` cho `/dev/hidraw*` để mở không cần `sudo`:

```bash
sudo cp packaging/99-smailwolf-hub.rules /etc/udev/rules.d/99-smailwolf-hub.rules
sudo udevadm control --reload-rules && sudo udevadm trigger
# Sau đó rút đầu thu 2.4GHz / cáp USB ra cắm lại 1 lần
```

---

## 📄 Giấy phép

[MIT License](LICENSE)
