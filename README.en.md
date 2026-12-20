<p align="center">
  <img src="assets/puwbar.png" width="112" alt="PuwBar icon">
</p>

<h1 align="center">PuwBar</h1>

<p align="center"><b>Floating frosted glass taskbar for Windows 11, with native features intact.</b></p>

<p align="center">
  Turns the taskbar into rounded floating glass pills for apps, the System Tray, and Widgets.<br>
  Windows installer under 1 MB, no Windhawk or extra runtimes needed.
</p>

<p align="center"><a href="README.md">Tiếng Việt</a> · <b>English</b> · <a href="https://github.com/erikpuw/puwbar/releases/latest"><img src="https://img.shields.io/github/v/release/erikpuw/puwbar?label=Latest" alt="Latest release" valign="middle"></a></p>

> **Download only from the author's source.** PuwBar is published by its author (erikpuw) only at [github.com/erikpuw/puwbar](https://github.com/erikpuw/puwbar). Copies from other sites are not controlled by the author and may have been modified. Use only the builds in this repository's [Releases](https://github.com/erikpuw/puwbar/releases).

## Features

| Feature | What it does |
|---|---|
| **Real-time frosted glass** | Blurs the backdrop live with a light-catching rim and soft rounded corners. Includes 7 styles and direct controls for darkness, blur, and tone (System, Light, Dark). |
| **Interactive glass** | Gliding glass hover frame across taskbar and System Tray icons, a subtle rim highlight near the pointer, and a light ripple on click for the 4 glass styles (toggleable in Settings). |
| **Taskbar position** | Put the taskbar at the bottom, top, left or right from PuwBar Settings. It moves right away, without restarting Explorer. |
| **Merge & split System Tray** | Merge the System Tray with the taskbar into one continuous bar, or split System Tray groups into separate pills. Both options work alone or together. |
| **Native behavior intact** | Keeps Windows Explorer untouched. Live tray icons (RunCat 365, UniKey), right-click menus, the overflow flyout, Start Menu, and window previews all work normally. |
| **All 4 edges & alignment** | Adapts right away when you move the taskbar (Bottom, Top, Left, Right) or change alignment (Left, Center) in Windows Settings. |
| **Matching glass everywhere** | Applies the same glass style to the System Tray, Start Menu, Search, right-click menus, Jump Lists, tooltips, window previews, Quick Settings, Notifications, Calendar, overflow flyouts (`^`, `...`), and Widgets. |
| **Lightweight & clean** | Uses about 1.2 MB of RAM and nearly 0% CPU at idle. Installs per-user, uninstalls cleanly from Windows Installed apps, and restores the native taskbar on exit. |
| **Settings & tray menu** | Left-click the PuwBar tray icon to open Settings; right-click for Settings, About, or Exit. Press `Ctrl+Alt+Shift+X` if the tray menu is unreachable. |

**Start with Windows** asks for administrator permission once when enabled so it starts immediately at sign-in. If declined, it falls back to standard Windows startup.

## Screenshots

| | |
|---|---|
| ![Start Menu and Taskbar glass](assets/screenshots/start-menu.jpg)<br>**Start Menu & Taskbar**: floating rounded glass with a thin rim | ![Control Center and System Tray](assets/screenshots/control-center.jpg)<br>**Control Center & System Tray**: matching glass layer on both surfaces |
| ![Notifications and Calendar](assets/screenshots/notifications-calendar.jpg)<br>**Notifications & Calendar**: white text stays easy to read over bright areas | ![Taskbar Jump List](assets/screenshots/jump-list.jpg)<br>**Jump List**: right-click menu on taskbar app icons |
| ![Start button Win+X menu](assets/screenshots/start-context-menu.jpg)<br>**Win+X Menu**: Start button context menu | ![System Tray context menu](assets/screenshots/tray-context-menu.png)<br>**System Tray Menu**: native left-click selection preserved |
| ![PuwBar Settings English](assets/screenshots/settings-en.jpg)<br>**Settings (English)**: choose styles, glass surfaces, startup, and language | ![PuwBar Settings Vietnamese](assets/screenshots/settings-vi.jpg)<br>**Settings (Vietnamese)**: full bilingual Vietnamese and English UI |
| ![PuwBar tray menu English](assets/screenshots/tray-en.png)<br>**Tray menu (English)**: quick access to Settings, About, and Exit | ![PuwBar tray menu Vietnamese](assets/screenshots/tray-vi.png)<br>**Tray menu (Vietnamese)**: compact 3-item menu |

### Taskbar styles

Pick a style in Settings (left-click the tray icon).

**Floating frosted** (default): a light blur that still lets background shapes show through, with soft shadows and surface sheen.

![Floating frosted style](assets/screenshots/style-frosted.png)

**Crystal clear**: keeps the background sharp, adding a glass rim and surface sheen.

![Crystal clear style](assets/screenshots/style-crystal-clear.png)

**Reflection**: no fill and no border; icons reflect downward as if standing on a glass surface.

![Reflection style](assets/screenshots/style-borderless.png)

**Flat frosted**: clean frosted glass with a thin rim and no drop shadow.

![Flat frosted style](assets/screenshots/style-flat-frosted.png)

**Fully transparent**: keeps the native Windows 11 taskbar layout while removing its background and divider line.

![Fully transparent style](assets/screenshots/style-clear.png)

**Windows 11**: uses the native Windows 11 color following your Light/Dark mode, with soft rounded corners and no transparency.

**Liquid Glass**: curved glass edges that bend the background slightly like a lens, with a rim that picks up colors from behind it. Darkness, blur, and tone sliders still apply. This style renders on the main monitor and may not appear in some screen recorders such as OBS Display Capture.

## Install & usage

1. If an older copy of PuwBar is running, exit it first (right-click the tray icon and choose **Exit PuwBar**).
2. Download `puwbar-setup-v<version>-x64.exe` from [Releases](https://github.com/erikpuw/puwbar/releases/latest) and run it.
3. The installer copies `puwbar.exe` to `%LOCALAPPDATA%\Programs\PuwBar`, adds a Start Menu shortcut, and registers an entry in Windows **Installed apps**.
4. With **Start with Windows at logon** checked, Windows asks for admin permission once for instant startup; declining still uses normal startup.
5. Click the PuwBar tray icon to switch styles, toggle glass surfaces, or change language. Pick **Exit PuwBar** to restore the default taskbar without restarting Explorer.

If you use a Windhawk taskbar styling mod (such as `Windows 11 Taskbar Styler`), disable it before running PuwBar to avoid conflicts.

## Building from source

Requires Windows 11 (x64), Rust stable, MSVC Build Tools, and Windows SDK (`10.0.26100.0` or newer).

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
powershell -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
```

This builds `target\release\puwbar.exe`, packages the installer, and writes `dist\puwbar-setup-v<version>-x64.exe`.

## Support

If PuwBar helps, buy me a coffee ☕ [paypal.me/erikpuw](https://paypal.me/erikpuw). The same button is in Settings, About.

## License

MIT, see [LICENSE](LICENSE).
