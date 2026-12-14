<p align="center">
  <img src="assets/puwbar.png" width="112" alt="Biểu tượng PuwBar">
</p>

<h1 align="center">PuwBar</h1>

<p align="center"><b>Taskbar kính mờ nổi cho Windows 11, giữ nguyên mọi tính năng gốc.</b></p>

<p align="center">
  Tách thanh taskbar gốc thành các cụm kính nổi bo góc cho ứng dụng, System Tray và Widgets.<br>
  Viết bằng Rust + C++/WinRT, bộ cài đặt Windows ~750 KB, không cần Windhawk, không cần cài Visual C++ Redistributable.
</p>

<p align="center"><b>Tiếng Việt</b> · <a href="README.en.md">English</a> · <a href="https://github.com/erikpuw/puwbar/releases/latest"><img src="https://img.shields.io/github/v/release/erikpuw/puwbar?label=B%E1%BA%A3n%20m%E1%BB%9Bi%20nh%E1%BA%A5t" alt="Bản mới nhất" valign="middle"></a></p>

> **Chỉ tải từ nguồn của tác giả.** PuwBar do tác giả (erikpuw) phát hành duy nhất tại [github.com/erikpuw/puwbar](https://github.com/erikpuw/puwbar). Bản tải từ nơi khác (trang chia sẻ, kho khác, bản đóng gói lại, tệp gửi qua mạng) không do tác giả kiểm soát và không được đảm bảo: có thể đã bị sửa đổi hoặc chèn thêm mã. Hãy chỉ dùng bản ở mục [Releases](https://github.com/erikpuw/puwbar/releases) của kho này.

## Tính năng

| Tính năng | Làm gì |
|---|---|
| **Kính mờ thật** | Làm mờ nền phía sau theo thời gian thực, viền kính bắt sáng, bóng đổ nhẹ và bo góc. Có bảy kiểu giao diện để chọn, chỉnh trực tiếp độ tối kính, độ mờ kính và chế độ màu (Hệ thống, Sáng, Tối). |
| **Tương tác kính** | Khung hover kính trượt mượt theo từng icon trên taskbar và System Tray, bắt sáng viền theo con trỏ và gợn sáng khi bấm trên 4 kiểu kính (bật/tắt trong Cài đặt). |
| **Gộp & chia ô System Tray** | Tùy chọn gộp System Tray liền một khối với taskbar ở giữa màn hình hoặc chia System Tray thành từng ô riêng (có thể bật riêng hoặc kết hợp cả hai). |
| **Giữ nguyên bản gốc** | Không ẩn hay thay thế Explorer. Giữ đủ animation tray (RunCat 365, UniKey), menu chuột phải gốc, lưới icon overflow, Start menu và xem trước cửa sổ. |
| **Đủ 4 cạnh & Left/Center** | Tự xoay bố cục theo thời gian thực khi đổi vị trí taskbar (**Bottom / Top / Left / Right**) hoặc căn lề (**Left / Center**) trong Windows Settings. |
| **Sửa vạch cạnh phải** | Khóa đúng vạch đánh dấu ứng dụng đang chạy về cạnh phải khi đặt taskbar dọc bên phải màn hình. |
| **Bọc kính đồng bộ** | Áp cùng lớp kính cho cụm System Tray, Start Menu, Windows Search, menu chuột phải ở tray, Jump List ứng dụng, tooltip, khung xem trước cửa sổ, Quick Settings, Thông báo, Lịch, popup overflow (`^`, `...`) và nút Widgets. |
| **Trượt ngang mượt** | Nhịp trượt 300ms khớp với animation mở/đóng ứng dụng của Windows 11, khóa VSync theo tần số quét màn hình. |
| **Nhẹ & gọn** | Chạy nền khoảng 1,2 MB RAM và 0% CPU. Cài đặt cố định và gỡ sạch qua Windows Installed apps, thoát ra là trả taskbar về nguyên bản. |
| **Bảng cài đặt** | Bấm chuột trái vào icon PuwBar ở khay để mở. Đổi kiểu giao diện, bật tắt từng khu vực kính, khởi động cùng Windows và ngôn ngữ ngay trong một cửa sổ. |
| **Menu tray** | Chuột phải vào icon: Cài đặt, Giới thiệu, Thoát. Mọi tùy chọn khác nằm trong bảng cài đặt. Khi menu không bấm được (shell treo), nhấn `Ctrl+Alt+Shift+X` để thoát. |

**Khởi động cùng Windows** hỏi quyền quản trị một lần khi bật để tạo tác vụ Task Scheduler chạy ngay lúc đăng nhập (không trễ, tự chờ Explorer XAML sẵn sàng trong 30 giây). Nếu từ chối UAC, chương trình tự chuyển sang khóa `HKCU\...\Run`. Bỏ tick thì tắt.

## Ảnh chụp

| | |
|---|---|
| ![Start Menu và Taskbar kính mờ](assets/screenshots/start-menu.jpg)<br>**Start Menu & Taskbar**: kính mờ nổi bo góc 12px, viền trắng mảnh | ![Quick Settings và System Tray](assets/screenshots/control-center.jpg)<br>**Control Center & System Tray**: đồng bộ cùng một lớp kính mờ |
| ![Thông báo và Lịch](assets/screenshots/notifications-calendar.jpg)<br>**Thông báo & Lịch**: đọc rõ chữ trắng cả trên nền sáng | ![Jump List chuột phải ứng dụng](assets/screenshots/jump-list.jpg)<br>**Jump List**: menu chuột phải trên biểu tượng ứng dụng |
| ![Menu chuột phải nút Start](assets/screenshots/start-context-menu.jpg)<br>**Menu Win+X**: menu chuột phải nút Start | ![Menu chuột phải System Tray](assets/screenshots/tray-context-menu.png)<br>**Menu System Tray**: giữ nguyên bấm chọn chuột trái bình thường |
| ![Bảng cài đặt Tiếng Việt](assets/screenshots/settings-vi.jpg)<br>**Cài đặt PuwBar (Tiếng Việt)**: chọn kiểu giao diện, khu vực kính, khởi động và ngôn ngữ | ![Bảng cài đặt English](assets/screenshots/settings-en.jpg)<br>**Cài đặt PuwBar (English)**: đầy đủ giao diện song ngữ Việt và Anh |
| ![Menu tray Tiếng Việt](assets/screenshots/tray-vi.png)<br>**Menu chuột phải (Tiếng Việt)**: mở nhanh Cài đặt, Giới thiệu hoặc Thoát | ![Menu tray English](assets/screenshots/tray-en.png)<br>**Menu chuột phải (English)**: rút gọn còn 3 mục chính |

### Kiểu taskbar

Chọn trong bảng cài đặt (bấm chuột trái vào icon ở khay).

**Kính mờ** (mặc định): nền nhòe nhẹ, vẫn thấy hình khối phía sau, mặt kính có ánh bóng.

![Kiểu Kính mờ](assets/screenshots/style-frosted.png)

**Kính trong suốt**: nền giữ nguyên, chỉ có viền kính và ánh bóng.

![Kiểu Kính trong suốt](assets/screenshots/style-crystal-clear.png)

**Không viền (phản chiếu icon)**: không có khung, icon phản chiếu xuống dưới như đặt trên mặt bàn kính.

![Kiểu Không viền phản chiếu icon](assets/screenshots/style-borderless.png)

**Kính mờ phẳng**: giao diện của v1.0.7, viền mảnh, không bóng đổ.

![Kiểu Kính mờ phẳng](assets/screenshots/style-flat-frosted.png)

**Trong suốt hoàn toàn**: giữ nguyên thanh taskbar gốc của Windows 11, bỏ nền và đường viền cắt ngang.

![Kiểu Trong suốt hoàn toàn](assets/screenshots/style-clear.png)

**Windows 11**: nền màu Windows 11 gốc (tự theo chế độ Sáng/Tối của hệ thống), bo góc mềm 8px, không trong suốt.

**Liquid Glass**: kính lỏng. Gần viền, nền phía sau bị uốn cong như nhìn qua thấu kính, tách màu nhẹ kiểu lăng kính và rõ nét hơn phần giữa. Màu nền được tăng độ rực. Viền trên và dưới là một đường trắng mảnh ăn màu theo nền, hai cạnh bên có bóng mờ mỏng bám sát. Vẫn chỉnh được độ tối, độ mờ và chế độ màu. Kính do `puwbar.exe` vẽ trong một cửa sổ nằm ngay dưới taskbar, nên chỉ có trên taskbar của màn hình chính. Taskbar và lớp kính này không xuất hiện trong các phần mềm ghi màn hình bằng Desktop Duplication (như OBS ở chế độ Display Capture).

## Cài đặt và dùng

1. Nếu đang chạy bản PuwBar cũ, hãy thoát trước khi cài (chọn **Thoát PuwBar** ở System Tray).
2. Tải bộ cài `puwbar-setup-v<version>-x64.exe` (~750 KB) từ mục [Releases](https://github.com/erikpuw/puwbar/releases/latest) và chạy trực tiếp.
3. Trình cài đặt sẽ cài `puwbar.exe` vào `%LOCALAPPDATA%\Programs\PuwBar`, tạo shortcut Start Menu và đăng ký mục gỡ cài đặt trong **Installed apps**.
4. Nếu giữ tick **Chạy cùng Windows khi đăng nhập**, Windows sẽ hiện hộp thoại UAC xin quyền Quản trị viên để đăng ký tác vụ Task Scheduler không độ trễ (`HighestAvailable`). Từ chối UAC sẽ tự chuyển sang khởi động thường qua `HKCU\...\Run`.
5. Bấm vào icon PuwBar ở System Tray để chọn kiểu giao diện, bật/tắt từng khu vực hoặc đổi ngôn ngữ. Chọn **Thoát PuwBar** để trả lại taskbar gốc mà không cần khởi động lại Explorer.

Nếu máy đang bật mod chỉnh giao diện taskbar trong Windhawk (như `Windows 11 Taskbar Styler`), nên tắt mod đó để tránh hai bên cùng ghi đè thuộc tính XAML.

## Build từ mã nguồn

Cần Windows 11 (x64), Rust stable, MSVC Build Tools và Windows SDK (`10.0.26100.0` trở lên có `xamlom.h` và C++/WinRT).

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
powershell -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
```

Lệnh trên sẽ biên dịch `target\release\puwbar.exe`, đóng gói trình cài đặt và xuất ra `dist\puwbar-setup-v<version>-x64.exe`. `build.rs` tự biên dịch `tap/puwbar_tap.cpp` và nhúng kèm `assets/puwbar.ico`.

## Ủng hộ

Nếu PuwBar có ích, mời tôi một ly cà phê ☕ [paypal.me/erikpuw](https://paypal.me/erikpuw). Nút ủng hộ cũng nằm trong Cài đặt, mục Giới thiệu.

## Giấy phép

Phát hành theo giấy phép MIT, xem [LICENSE](LICENSE).
