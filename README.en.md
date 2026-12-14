<p align="center">
  <img src="assets/puwbar.png" width="112" alt="PuwBar icon">
</p>

<h1 align="center">PuwBar</h1>

<p align="center"><b>Floating frosted glass taskbar for Windows 11, with every native feature intact.</b></p>

<p align="center">
  Splits the native taskbar into separate rounded glass pills for apps, the System Tray, and Widgets.<br>
  Written in Rust + C++/WinRT, ~750 KB Windows installer, no Windhawk, no Visual C++ Redistributable required.
</p>

<p align="center"><a href="README.md">Tiếng Việt</a> · <b>English</b> · <a href="https://github.com/erikpuw/puwbar/releases/latest"><img src="https://img.shields.io/github/v/release/erikpuw/puwbar?label=Latest" alt="Latest release" valign="middle"></a></p>

> **Download only from the author's source.** PuwBar is published by its author (erikpuw) only at [github.com/erikpuw/puwbar](https://github.com/erikpuw/puwbar). A copy from anywhere else (file-sharing sites, other repositories, repackaged builds, files sent over the internet) is not controlled by the author and comes with no guarantee: it may have been modified or had code added. Use only the build in this repository's [Releases](https://github.com/erikpuw/puwbar/releases).

## Features

| Feature | What it does |
|---|---|
| **Real frosted glass** | Real-time blur of whatever is behind the bar, a glass rim that catches the light, soft shadows, and rounded corners. Seven styles to choose from, with direct sliders for glass darkness, blur, and tone (System, Light, Dark). |
| **Interactive glass** | Gliding glass hover frame across taskbar and System Tray icons, cursor-lit rim highlight, and click ripple on the four glass styles (toggleable in Settings). |
| **Merge & split System Tray** | Optionally merge the System Tray into one continuous bar with the taskbar, or split System Tray groups into separate tiles (either toggle works alone or together). |
| **Native behavior intact** | Never hides or replaces Explorer. Keeps live tray animations (RunCat 365, UniKey), native right-click menus, the overflow icon grid, Start menu, and window previews. |
| **All 4 edges & Left/Center** | Adapts live when switching taskbar position (**Bottom / Top / Left / Right**) or alignment (**Left / Center**) in Windows Settings. |
| **Right-edge indicator fix** | Keeps the running-app indicator locked to the right edge on vertical right-docked taskbars. |
| **Matching glass everywhere** | Styles the System Tray pill, Start Menu, Windows Search, tray right-click menus, taskbar Jump Lists, hover tooltips, window thumbnail previews, Quick Settings, Notification Center, Calendar, overflow flyouts (`^`, `...`), and Widgets button. |
| **Smooth horizontal slide** | 300ms ease-in-out slide timed with Windows 11's app launch animation, VSync-locked to the monitor refresh rate. |
| **Lightweight & clean** | About 1.2 MB of RAM and 0% CPU at idle. Installs per-user with a standard entry in Windows Installed apps; exiting restores every XAML property cleanly. |
| **Settings window** | Left-click the PuwBar tray icon to open it. Change the style, toggle each glass surface, start with Windows and the language in one window. |
| **Tray menu** | Right-click the icon: Settings, About, Exit. Every other option lives in the settings window. If the menu is unreachable (hung shell), press `Ctrl+Alt+Shift+X` to exit. |

**Start with Windows** asks for administrator permission once to create an immediate-logon Task Scheduler task (no startup delay, retries up to 30 seconds while Explorer XAML initializes). If UAC is declined, it falls back to `HKCU\...\Run`. Untick it to turn it off.

## Screenshots

| | |
|---|---|
| ![Start Menu and Taskbar glass](assets/screenshots/start-menu.jpg)<br>**Start Menu & Taskbar**: 12px rounded frosted glass with subtle hairline border | ![Control Center and System Tray](assets/screenshots/control-center.jpg)<br>**Control Center & System Tray**: matching glass layer across both surfaces |
| ![Notifications and Calendar](assets/screenshots/notifications-calendar.jpg)<br>**Notifications & Calendar**: white text stays readable over bright areas | ![Taskbar Jump List](assets/screenshots/jump-list.jpg)<br>**Jump List**: right-click menu on taskbar app icons |
| ![Start button Win+X menu](assets/screenshots/start-context-menu.jpg)<br>**Win+X Menu**: Start button context menu | ![System Tray context menu](assets/screenshots/tray-context-menu.png)<br>**System Tray Menu**: native left-click selection preserved |
| ![PuwBar Settings English](assets/screenshots/settings-en.jpg)<br>**PuwBar Settings (English)**: pick styles, glass surfaces, startup, and language | ![PuwBar Settings Vietnamese](assets/screenshots/settings-vi.jpg)<br>**PuwBar Settings (Vietnamese)**: full bilingual Vietnamese and English UI |
| ![PuwBar tray menu English](assets/screenshots/tray-en.png)<br>**Tray right-click menu (English)**: quick access to Settings, About, and Exit | ![PuwBar tray menu Vietnamese](assets/screenshots/tray-vi.png)<br>**Tray right-click menu (Vietnamese)**: compact 3-item menu |

### Taskbar styles

Pick one in the settings window (left-click the tray icon).

**Frosted Glass** (default): a light blur that still lets shapes show through, with a sheen on the glass.

![Frosted Glass style](assets/screenshots/style-frosted.png)

**Crystal Clear**: no blur, just a glass rim and a sheen.

![Crystal Clear style](assets/screenshots/style-crystal-clear.png)

**Borderless (icon reflection)**: no frame; icons reflect downward as if standing on a glass table.

![Borderless icon reflection style](assets/screenshots/style-borderless.png)

**Flat Frosted**: the v1.0.7 look, with a thin rim and no shadow.

![Flat Frosted style](assets/screenshots/style-flat-frosted.png)

**Fully transparent**: keeps the native Windows 11 taskbar layout while removing its background and top divider line.

![Fully transparent style](assets/screenshots/style-clear.png)

**Windows 11**: uses the native Windows 11 color (following your Windows Light/Dark mode), soft 8px corners, and no see-through glass.

**Liquid Glass**: liquid glass. Near the rim the backdrop bends as if seen through a lens, splits slightly into colours like a prism and turns sharper than the middle. The backdrop gets a saturation lift, a thin white line on the top and bottom edges takes on the colours behind it, and a thin soft shadow clings to the left and right sides. Darkness, blur and tone sliders still apply. `puwbar.exe` draws this glass in a window right under the taskbar, so it only shows on the main monitor's taskbar. The taskbar and this glass are left out of recorders that use Desktop Duplication (such as OBS Display Capture).

## Install & usage

1. If an older copy of PuwBar is currently running, exit it first (**Exit PuwBar** in the System Tray).
2. Download `puwbar-setup-v<version>-x64.exe` (~750 KB) from [Releases](https://github.com/erikpuw/puwbar/releases/latest) and run it.
3. The installer installs `puwbar.exe` into `%LOCALAPPDATA%\Programs\PuwBar`, creates the Start Menu shortcut, and registers an entry in Windows **Installed apps** for clean removal.
4. With **Start with Windows at logon** checked, Windows prompts for Administrator UAC to register a zero-delay Task Scheduler logon task (`HighestAvailable`). Declining UAC falls back to standard `HKCU\...\Run`.
5. Click the PuwBar icon in the System Tray to pick a taskbar style, toggle individual surfaces, or switch language. Pick **Exit PuwBar** to restore the default taskbar without restarting Explorer.

If a taskbar styling mod is active in Windhawk (such as `Windows 11 Taskbar Styler`), disable it before running PuwBar so both do not overwrite the same XAML elements.

## Building from source

Requires Windows 11 (x64), Rust stable, MSVC Build Tools, and Windows SDK (`10.0.26100.0` or newer with `xamlom.h` and C++/WinRT).

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
powershell -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
```

This builds `target\release\puwbar.exe`, embeds it into the native setup binary, and writes `dist\puwbar-setup-v<version>-x64.exe`. `build.rs` compiles `tap/puwbar_tap.cpp` and embeds `assets/puwbar.ico` automatically.

## Support

If PuwBar helps, buy me a coffee ☕ [paypal.me/erikpuw](https://paypal.me/erikpuw). The same button is in Settings, About.

## License

MIT — see [LICENSE](LICENSE).
