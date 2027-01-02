<p align="center">
  <img src="assets/puwbar.png" width="96" alt="PuwBar icon">
</p>

<h1 align="center">PuwBar</h1>

<p align="center"><b>A glass taskbar for Windows 11.</b></p>

<p align="center">
  Turns the Windows taskbar into floating glass, with Start, Quick Settings and menus to match.<br>
  Free and open source. The installer is under 1 MB.
</p>

<p align="center"><b>English</b> · <a href="README.vi.md">Tiếng Việt</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.th.md">ไทย</a> · <a href="README.es.md">Español</a> · <a href="README.pt.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.ru.md">Русский</a> · <a href="README.fr.md">Français</a> · <a href="https://github.com/erikpuw/puwbar/releases/latest"><img src="https://img.shields.io/github/v/release/erikpuw/puwbar?label=Latest" alt="Latest release" valign="middle"></a></p>

<p align="center"><img src="assets/readme/tour.webp" width="100%" alt="Two desktops side by side, Liquid Glass on the left and glass off on the right: a page scrolls behind the taskbar, then Quick Settings and Calendar open"></p>

<p align="center"><sub>Same taskbar, two looks: <b>Liquid Glass</b> on the left, glass off (the <b>Windows 11</b> style) on the right. Switch in <b>Settings → Look</b>.</sub></p>

> **Download only from the author's source.** PuwBar is published only at [github.com/erikpuw/puwbar](https://github.com/erikpuw/puwbar). Copies from other sites may have been modified.

[Install](#install) · [Glass](#glass) · [Seven styles](#seven-styles) · [Matching glass](#matching-glass) · [System Tray](#system-tray) · [Widgets](#widgets) · [Good to know](#good-to-know) · [Build](#build)

## Install

1. Get `puwbar-setup-v*-x64.exe` from [Latest Release](https://github.com/erikpuw/puwbar/releases/latest) and run it.
2. Click the PuwBar icon in the System Tray to open **Settings**.

Needs Windows 11 (x64). If you use a Windhawk mod that styles the taskbar, turn it off first or the two will clash.

## Glass

The default style, **Floating frosted**, blurs whatever is behind the taskbar. **Liquid Glass** also bends it along the edge, like a lens, and its rim lights up near the pointer and ripples when you click. Wider pieces of glass look thicker, and the highlight on the rim shifts with the background and with movement. Turn off transparency effects in Windows and Liquid Glass becomes a solid color.

<p align="center"><img src="assets/readme/glass.webp" width="100%" alt="Close-up of the bar: a dark green band turns soft under frosted glass on the left and bends at the edge of Liquid Glass on the right"></p>

You can set darkness, blur and tone (System, Light or Dark) separately for the taskbar and the menus.

## Seven styles

Pick one in **Settings → Look**. It changes right away.

<table>
<tr>
<td colspan="2" valign="top"><img src="assets/readme/style-liquid-glass.webp" width="100%" alt="Liquid Glass style"><br><b>Liquid Glass</b><br>The edges bend the background and pick up its colors. Shows on the main monitor only, and some screen recorders cannot capture it.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-frosted.webp" alt="Floating frosted style"><br><b>Floating frosted (default)</b><br>Light blur with a soft shadow and a slight shine.</td>
<td width="50%" valign="top"><img src="assets/readme/style-clear.webp" alt="Crystal clear style"><br><b>Crystal clear</b><br>The background stays sharp under a glass rim.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-flat.webp" alt="Flat frosted style"><br><b>Flat frosted</b><br>Blur with a thin rim and a thin shadow.</td>
<td width="50%" valign="top"><img src="assets/readme/style-reflection.webp" alt="Reflection style"><br><b>Reflection</b><br>No background or rim. Icons are mirrored below.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-transparent.webp" alt="Fully transparent style"><br><b>Fully transparent</b><br>The native taskbar without its background and divider.</td>
<td width="50%" valign="top"><img src="assets/readme/style-windows-11.webp" alt="Windows 11 style"><br><b>Windows 11</b><br>No glass. The Windows color with rounded corners.</td>
</tr>
</table>

## Matching glass

Menus and panels can use frosted glass too. Turn each one on or off in **Settings → Glass surfaces**.

<table>
<tr>
<td width="50%" valign="top"><img src="assets/readme/glass-start.webp" alt="Start Menu in glass"><br><b>Start Menu</b> and Search</td>
<td width="50%" valign="top"><img src="assets/readme/glass-quick-settings.webp" alt="Quick Settings in glass"><br><b>Quick Settings</b></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/glass-calendar.webp" alt="Calendar in glass"><br><b>Notifications</b> and <b>Calendar</b></td>
<td width="50%" valign="top"><img src="assets/readme/glass-jump-list.webp" alt="Jump List in glass"><br><b>Jump Lists</b>, right-click menus, tooltips and window previews</td>
</tr>
</table>

## System Tray

Merge the tray with the taskbar, split it into groups, or do both.

<p align="center"><img src="assets/readme/tray.webp" width="100%" alt="Top: apps and tray merged into one bar. Bottom: the same bar split into groups"></p>

<p align="center"><sub>Top: merged. Bottom: merged and split.</sub></p>

## Widgets

Keep an eye on CPU, memory, network, graphics and free disk space beside the taskbar. Click CPU, RAM, network or graphics to see what is using them, and PuwBar clears that memory when you close the popup.

<p align="center"><img src="assets/readme/widgets.webp" width="100%" alt="Taskbar widgets with the Liquid Glass CPU detail popup open above them"></p>

<p align="center"><sub>Compact round rings with the Liquid Glass CPU detail popup open.</sub></p>

<p align="center"><img src="assets/readme/widgets-styles.webp" width="100%" alt="Four compact widget styles stacked: round rings, square rings, square numbers, and round numbers"></p>

<p align="center"><sub>From top to bottom: round rings, square rings, square numbers, and round numbers. Turn off the compact layout switch in <b>Settings → Widgets</b> to return to the classic text row.</sub></p>

## Good to know

| | |
|---|---|
| **Lightweight** | Uses very little memory and almost no CPU when idle. |
| **Windows features** | Tray icons, hidden icons, right-click menus, Start and window previews work as usual. |
| **Position** | Follows your Windows settings, on any screen edge, aligned left or center. |
| **Widgets** | Show processor, memory, network and graphics use, plus the free space on each drive, on glass pills beside the taskbar. Each one gets its own pill. Click CPU, RAM, network, or graphics to view top apps or live speeds, and PuwBar frees that memory when you close it. Off by default. Turn each one on in **Settings → Widgets**. The pills hide one by one when the taskbar runs out of room. They also hide when it sits on the left or right edge of the screen. |
| **Languages** | Vietnamese, English, Simplified Chinese, Japanese, Korean, Thai, Spanish, Portuguese, German, Russian and French. A new install starts in your Windows display language. Switch in **Settings → System**. |
| **Start with Windows** | Asks for administrator permission once so it can start right at sign-in. If you decline, it still starts, just a little later. |
| **Exit** | Right-click the tray icon and choose **Exit PuwBar** to get the default taskbar back. If you cannot reach the icon, press `Ctrl+Alt+Shift+X`. |
| **Recovery** | If PuwBar crashes, the default taskbar comes back and PuwBar starts again by itself. If it crashes within its first minute, it stays closed. |
| **Uninstall** | Open **Installed apps** in Windows Settings and remove PuwBar. |

PuwBar works inside Windows Explorer while it is running. It does not replace any Windows files.

## Build

Needs Windows 11 (x64), Rust stable, MSVC Build Tools and Windows SDK `10.0.26100.0` or newer.

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
powershell -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
```

The installer is written to `dist\puwbar-setup-v<version>-x64.exe`.

## Contributors

Thanks to everyone who has helped improve PuwBar.

<a href="https://github.com/erikpuw/puwbar/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=erikpuw/puwbar" alt="Contributors" />
</a>

## Support

If you like PuwBar, you can buy me a coffee: [paypal.me/erikpuw](https://paypal.me/erikpuw).

## License

[MIT](LICENSE)

<sub>The pictures are illustrations with sample icons. Your apps keep their own icons.</sub>
