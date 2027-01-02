<p align="center">
  <img src="assets/puwbar.png" width="96" alt="Biểu tượng PuwBar">
</p>

<h1 align="center">PuwBar</h1>

<p align="center"><b>Taskbar kính cho Windows 11.</b></p>

<p align="center">
  Biến taskbar Windows thành thanh kính nổi, Start, Quick Settings và các menu cũng đổi theo.<br>
  Miễn phí, mã nguồn mở. Bộ cài dưới 1 MB.
</p>

<p align="center"><a href="README.md">English</a> · <b>Tiếng Việt</b> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.th.md">ไทย</a> · <a href="README.es.md">Español</a> · <a href="README.pt.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.ru.md">Русский</a> · <a href="README.fr.md">Français</a> · <a href="https://github.com/erikpuw/puwbar/releases/latest"><img src="https://img.shields.io/github/v/release/erikpuw/puwbar?label=B%E1%BA%A3n%20m%E1%BB%9Bi%20nh%E1%BA%A5t" alt="Bản mới nhất" valign="middle"></a></p>

<p align="center"><img src="assets/readme/tour.webp" width="100%" alt="Hai màn hình cạnh nhau, bên trái bật Liquid Glass, bên phải tắt kính: trang web cuộn sau taskbar, rồi Quick Settings và Lịch mở ra"></p>

<p align="center"><sub>Cùng một taskbar với hai kiểu: bên trái là <b>Liquid Glass</b>, bên phải tắt kính (kiểu <b>Windows 11</b>). Đổi trong <b>Cài đặt → Giao diện</b>.</sub></p>

> **Chỉ tải từ nguồn của tác giả.** PuwBar chỉ được phát hành tại [github.com/erikpuw/puwbar](https://github.com/erikpuw/puwbar). Bản tải từ nơi khác có thể đã bị chỉnh sửa.

[Cài đặt](#cài-đặt) · [Kính](#kính) · [Bảy kiểu](#bảy-kiểu) · [Kính đồng bộ](#kính-đồng-bộ) · [System Tray](#system-tray) · [Widgets](#widgets) · [Cần biết](#cần-biết) · [Build](#build)

## Cài đặt

1. Tải `puwbar-setup-v*-x64.exe` ở [bản mới nhất](https://github.com/erikpuw/puwbar/releases/latest) rồi chạy.
2. Bấm vào icon PuwBar ở System Tray để mở **Cài đặt**.

Cần Windows 11 (x64). Nếu đang dùng mod Windhawk để đổi giao diện taskbar, bạn hãy tắt mod đó trước để tránh xung đột.

## Kính

Kiểu mặc định là **Kính mờ nổi**, làm mờ những gì nằm sau taskbar. **Liquid Glass** còn uốn cong hình nền ở mép như thấu kính, viền sáng lên khi chuột đến gần và gợn sóng khi bấm. Mảng kính càng rộng trông càng dày, vệt sáng trên viền đổi hướng theo hình nền và chuyển động. Tắt hiệu ứng trong suốt của Windows thì Liquid Glass chuyển sang màu đặc.

<p align="center"><img src="assets/readme/glass.webp" width="100%" alt="Cận cảnh thanh taskbar: dải xanh đậm mờ đi dưới kính mờ ở bên trái và uốn cong ở viền Liquid Glass bên phải"></p>

Bạn có thể chỉnh độ tối, độ mờ và chế độ màu (Hệ thống, Sáng, Tối) riêng cho taskbar và các menu.

## Bảy kiểu

Chọn trong **Cài đặt → Giao diện**, taskbar đổi ngay.

<table>
<tr>
<td colspan="2" valign="top"><img src="assets/readme/style-liquid-glass.webp" width="100%" alt="Kiểu Liquid Glass"><br><b>Liquid Glass</b><br>Mép kính uốn cong hình nền và ăn theo màu phía sau. Chỉ hiện trên màn hình chính, một số phần mềm quay màn hình không thu được.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-frosted.webp" alt="Kiểu Kính mờ nổi"><br><b>Kính mờ nổi (mặc định)</b><br>Mờ nhẹ, đổ bóng mềm, mặt kính hơi bóng.</td>
<td width="50%" valign="top"><img src="assets/readme/style-clear.webp" alt="Kiểu Kính trong suốt"><br><b>Kính trong suốt</b><br>Nền phía sau vẫn rõ nét, chỉ thêm viền kính.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-flat.webp" alt="Kiểu Kính mờ phẳng"><br><b>Kính mờ phẳng</b><br>Mờ, viền mảnh, bóng mỏng.</td>
<td width="50%" valign="top"><img src="assets/readme/style-reflection.webp" alt="Kiểu Phản chiếu"><br><b>Phản chiếu</b><br>Không nền, không viền. Icon phản chiếu xuống dưới.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-transparent.webp" alt="Kiểu Trong suốt hoàn toàn"><br><b>Trong suốt hoàn toàn</b><br>Taskbar gốc, bỏ nền và đường viền.</td>
<td width="50%" valign="top"><img src="assets/readme/style-windows-11.webp" alt="Kiểu Windows 11"><br><b>Windows 11</b><br>Không có kính. Dùng màu của Windows, bo góc.</td>
</tr>
</table>

## Kính đồng bộ

Các menu và bảng điều khiển cũng có thể dùng kính mờ. Bật tắt từng phần trong **Cài đặt → Bề mặt kính**.

<table>
<tr>
<td width="50%" valign="top"><img src="assets/readme/glass-start.webp" alt="Start Menu kính"><br><b>Start Menu</b> và Tìm kiếm</td>
<td width="50%" valign="top"><img src="assets/readme/glass-quick-settings.webp" alt="Quick Settings kính"><br><b>Quick Settings</b></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/glass-calendar.webp" alt="Lịch kính"><br><b>Thông báo</b> và <b>Lịch</b></td>
<td width="50%" valign="top"><img src="assets/readme/glass-jump-list.webp" alt="Jump List kính"><br><b>Jump List</b>, menu chuột phải, tooltip và khung xem trước cửa sổ</td>
</tr>
</table>

## System Tray

Gộp khay vào taskbar, chia khay thành từng nhóm, hoặc dùng cả hai.

<p align="center"><img src="assets/readme/tray.webp" width="100%" alt="Trên: ứng dụng và khay gộp thành một thanh. Dưới: thanh đó chia thành từng nhóm"></p>

<p align="center"><sub>Trên: gộp. Dưới: gộp và chia nhóm.</sub></p>

## Widgets

Xem nhanh CPU, RAM, mạng, GPU và dung lượng còn trống của từng ổ đĩa ngay cạnh taskbar. Bấm vào CPU, RAM, mạng hoặc GPU để mở bảng chi tiết; đóng lại là PuwBar tự dọn RAM.

<p align="center"><img src="assets/readme/widgets.webp" width="100%" alt="Các widget trên taskbar kèm bảng chi tiết CPU kiểu Liquid Glass mở phía trên"></p>

<p align="center"><sub>Kiểu vòng đo tròn kèm bảng chi tiết CPU kiểu Liquid Glass.</sub></p>

<p align="center"><img src="assets/readme/widgets-styles.webp" width="100%" alt="Bốn kiểu widget tinh gọn xếp chồng: vòng đo tròn, vòng đo vuông, không vòng đo vuông và không vòng đo tròn"></p>

<p align="center"><sub>Từ trên xuống: vòng đo tròn, vòng đo vuông, không vòng đo vuông và không vòng đo tròn. Tắt công tắc Giao diện tinh gọn trong <b>Cài đặt → Widgets</b> để quay về hàng chữ cũ.</sub></p>

## Cần biết

| | |
|---|---|
| **Nhẹ** | Tốn rất ít RAM, gần như không dùng CPU khi rảnh. |
| **Tính năng của Windows** | Icon ở khay, icon ẩn, menu chuột phải, Start và khung xem trước cửa sổ vẫn dùng như thường. |
| **Vị trí** | Theo cài đặt của Windows, ở cạnh nào của màn hình cũng được, căn trái hoặc căn giữa. |
| **Widget** | Hiện mức dùng CPU, RAM, mạng, GPU và dung lượng còn trống của từng ổ đĩa trên các viên kính cạnh taskbar. Mỗi thứ một viên riêng. Bấm vào CPU, RAM, mạng hoặc GPU để xem ứng dụng dùng nhiều nhất hay tốc độ trực tiếp; đóng lại là PuwBar tự dọn RAM. Mặc định tắt. Bật từng mục trong **Cài đặt → Widget**. Các viên ẩn dần khi taskbar hết chỗ. Chúng cũng ẩn khi taskbar nằm ở cạnh trái, cạnh phải màn hình. |
| **Ngôn ngữ** | Tiếng Việt, Anh, Trung (giản thể), Nhật, Hàn, Thái, Tây Ban Nha, Bồ Đào Nha, Đức, Nga và Pháp. Khi cài mới, app dùng ngôn ngữ của Windows. Đổi trong **Cài đặt → Hệ thống**. |
| **Khởi động cùng Windows** | Hỏi quyền quản trị một lần để chạy ngay khi đăng nhập. Nếu bạn từ chối, app vẫn tự chạy nhưng chậm hơn một chút. |
| **Thoát** | Chuột phải vào icon ở khay, chọn **Thoát PuwBar** để trở về taskbar mặc định. Nếu không bấm được icon, nhấn `Ctrl+Alt+Shift+X`. |
| **Tự phục hồi** | Nếu PuwBar bị sập, taskbar mặc định trở lại rồi PuwBar tự mở lại. Nếu sập ngay trong phút đầu, PuwBar sẽ không tự mở lại. |
| **Gỡ cài đặt** | Mở **Installed apps** trong Cài đặt Windows rồi gỡ PuwBar. |

PuwBar hoạt động bên trong Windows Explorer khi đang chạy và không thay file nào của Windows.

## Build

Cần Windows 11 (x64), Rust stable, MSVC Build Tools và Windows SDK `10.0.26100.0` trở lên.

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
powershell -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
```

Bộ cài nằm ở `dist\puwbar-setup-v<version>-x64.exe`.

## Đóng góp

Cảm ơn tất cả mọi người đã góp sức cho PuwBar.

<a href="https://github.com/erikpuw/puwbar/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=erikpuw/puwbar" alt="Contributors" />
</a>

## Ủng hộ

Nếu thích PuwBar, bạn có thể mời mình một ly cà phê: [paypal.me/erikpuw](https://paypal.me/erikpuw).

## Giấy phép

[MIT](LICENSE)

<sub>Hình minh họa dùng icon mẫu. App trên máy bạn vẫn giữ icon gốc.</sub>
