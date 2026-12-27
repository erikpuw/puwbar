# Contributing to PuwBar

Bug reports, translation fixes and small pull requests are welcome. New here? Look for issues labelled [good first issue](https://github.com/erikpuw/puwbar/labels/good%20first%20issue).

Please open an issue before you start on a new feature or a change to how the glass looks. PuwBar is kept small on purpose, and some ideas will be turned down.

For a security problem, follow [SECURITY.md](SECURITY.md) and do not open a public issue.

## Build

PuwBar only builds on Windows 11 (x64). You need:

- [Rust](https://rustup.rs) stable with the MSVC toolchain (`x86_64-pc-windows-msvc`)
- Visual Studio Build Tools with the "Desktop development with C++" workload
- Windows SDK `10.0.26100.0` or newer

```powershell
git clone https://github.com/erikpuw/puwbar.git
cd puwbar
cargo build --release --bin puwbar
```

To build the installer into `dist\`:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
```

## Try your build

Running PuwBar changes the taskbar you are using. Choose **Exit PuwBar** from the tray icon of any running copy first, then start `target\release\puwbar.exe`.

Exit from the tray icon to get the default taskbar back. If you cannot reach the icon, press `Ctrl+Alt+Shift+X`.

## Test

Run these before you open a pull request:

```powershell
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

`--workspace` matters: plain `cargo test` skips the installer's tests.

Some tests are marked `#[ignore]` because they need a real desktop, a graphics card or your own taskbar. Run one by name:

```powershell
cargo test live_tray -- --ignored
```

The tests cannot see the taskbar itself. If you change how it looks or moves, check it by eye with the taskbar centered and left aligned, and with the System Tray merged and split.

GitHub Actions runs the tests and builds the installer for every pull request.

## Where things are

- `src/` is the app: settings window, tray icon, widgets and the Liquid Glass overlay.
- `tap/puwbar_tap.cpp` is the part that runs inside Windows Explorer. A crash there takes the taskbar down with it, so keep changes small and say how you tested them.
- `crates/puwbar-installer/` is the installer and uninstaller.

## Code

- Add a test when you fix a bug in code that can be tested without a desktop. Tests sit at the bottom of the file they cover.
- Text shown to the user goes in `src/text.rs`, or `crates/puwbar-installer/src/text.rs` for the installer. Both need all six languages. Say in the pull request if you need help with one.
- Leaving PuwBar must always give the default taskbar back.
- Keep PuwBar close to 0% CPU when nothing on screen is changing.
- Remove code that your change leaves unused.

## Pull requests

1. Fork the repository and branch from `main`.
2. Keep each pull request to one change.
3. Write commit messages like the existing ones, for example `fix(tap): find the taskbar when Windows does not list it on attach`.
4. Say what changed and how you tested it. Add before and after pictures for a visual change.
5. Leave the version number alone. It is raised at release time.

Contributions are released under the [MIT License](LICENSE).
