use crate::autostart::{
    configure_autostart, remove_autostart, run_as_admin, stop_running_puwbar, wide,
    AutostartOutcome,
};
use crate::shortcut::create_shortcut;
use flate2::read::GzDecoder;
use std::fs;
use std::io::{self, Read};
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegGetValueW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
    },
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

pub const APP_NAME: &str = "PuwBar";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_PUBLISHER: &str = "erikpuw";
pub const APP_URL: &str = "https://github.com/erikpuw/puwbar";

const PAYLOAD_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/puwbar_payload.gz"));
const APP_ICON_ICO: &[u8] = include_bytes!("../../../assets/puwbar.ico");
const LICENSE_TXT: &str = include_str!("../../../LICENSE");

const UNINSTALL_REG_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PuwBar";

const EXE_NAME: &str = "puwbar.exe";
const ICON_NAME: &str = "puwbar.ico";
const LICENSE_NAME: &str = "LICENSE.txt";
const UNINSTALLER_NAME: &str = "puwbar-uninstall.exe";

/// Arguments of the elevated helper process, each followed by the install directory.
pub const WRITE_FILES_ARG: &str = "--write-files";
pub const REMOVE_FILES_ARG: &str = "--remove-files";

pub struct InstallOptions {
    pub install_dir: PathBuf,
    pub create_start_menu: bool,
    pub create_desktop: bool,
    pub enable_startup_task: bool,
}

pub struct InstallResult {
    pub exe_path: PathBuf,
    pub autostart: AutostartOutcome,
}

pub fn default_install_dir() -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local_app_data)
            .join("Programs")
            .join("PuwBar")
    } else {
        PathBuf::from(r"C:\Program Files\PuwBar")
    }
}

/// The directory to act on: where this uninstaller sits, else where PuwBar is already installed, else the default.
pub fn current_install_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| uninstaller_dir(&exe))
        .or_else(registered_install_dir)
        .unwrap_or_else(default_install_dir)
}

fn uninstaller_dir(exe: &Path) -> Option<PathBuf> {
    let is_uninstaller = exe.file_name()?.eq_ignore_ascii_case(UNINSTALLER_NAME);
    is_uninstaller.then(|| exe.parent().map(Path::to_path_buf))?
}

fn registered_install_dir() -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    let mut bytes = size_of_val(&buf) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(UNINSTALL_REG_SUBKEY).as_ptr(),
            wide("InstallLocation").as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0)?;
    let dir = PathBuf::from(String::from_utf16_lossy(&buf[..len]));
    dir.join(EXE_NAME).exists().then_some(dir)
}

pub fn start_menu_shortcut_path() -> Option<PathBuf> {
    std::env::var("APPDATA").ok().map(|appdata| {
        PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("PuwBar.lnk")
    })
}

pub fn desktop_shortcut_path() -> Option<PathBuf> {
    std::env::var("USERPROFILE")
        .ok()
        .map(|home| PathBuf::from(home).join("Desktop").join("PuwBar.lnk"))
}

pub fn decompress_payload() -> Result<Vec<u8>, String> {
    let mut decoder = GzDecoder::new(PAYLOAD_GZ);
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|e| format!("Giải nén gói cài đặt thất bại: {e}"))?;
    if out.is_empty() {
        return Err("Gói cài đặt đang trống. Hãy build `puwbar` ở chế độ release trước.".into());
    }
    Ok(out)
}

pub fn perform_install(opts: &InstallOptions) -> Result<InstallResult, String> {
    let target_exe = opts.install_dir.join(EXE_NAME);
    let target_ico = opts.install_dir.join(ICON_NAME);
    let uninstaller_exe = opts.install_dir.join(UNINSTALLER_NAME);

    // Stop any existing PuwBar instance and wait for it: a leftover one locks `puwbar.exe` and blocks new launches.
    stop_running_puwbar(&target_exe)?;
    with_elevation(write_files(&opts.install_dir), WRITE_FILES_ARG, &opts.install_dir)?;

    if opts.create_start_menu {
        if let Some(lnk) = start_menu_shortcut_path() {
            create_shortcut(
                &lnk,
                &target_exe,
                &opts.install_dir,
                &target_ico,
                "PuwBar - Floating Frosted Glass Taskbar for Windows 11",
            )?;
        }
    }

    if opts.create_desktop {
        if let Some(lnk) = desktop_shortcut_path() {
            create_shortcut(
                &lnk,
                &target_exe,
                &opts.install_dir,
                &target_ico,
                "PuwBar - Floating Frosted Glass Taskbar for Windows 11",
            )?;
        }
    }

    let exe_size = fs::metadata(&target_exe).map_or(0, |m| m.len());
    let estimated_kb = (exe_size / 1024).max(1) as u32;
    register_uninstall_entry(&opts.install_dir, &target_ico, &uninstaller_exe, estimated_kb)?;

    let autostart = configure_autostart(opts.enable_startup_task, &target_exe);

    Ok(InstallResult {
        exe_path: target_exe,
        autostart,
    })
}

pub fn perform_uninstall(install_dir: &Path) -> Result<(), String> {
    stop_running_puwbar(&install_dir.join(EXE_NAME))?;
    with_elevation(remove_files(install_dir), REMOVE_FILES_ARG, install_dir)?;
    remove_autostart();

    if let Some(lnk) = start_menu_shortcut_path() {
        let _ = fs::remove_file(lnk);
    }
    if let Some(lnk) = desktop_shortcut_path() {
        let _ = fs::remove_file(lnk);
    }
    unregister_uninstall_entry();
    Ok(())
}

/// Puts the program files in `dir`. Also run by the elevated helper process, see `with_elevation`.
pub fn write_files(dir: &Path) -> io::Result<()> {
    let exe_bytes = decompress_payload().map_err(io::Error::other)?;
    fs::create_dir_all(dir)?;
    fs::write(dir.join(EXE_NAME), exe_bytes)?;
    fs::write(dir.join(ICON_NAME), APP_ICON_ICO)?;
    fs::write(dir.join(LICENSE_NAME), LICENSE_TXT)?;
    let self_exe = std::env::current_exe()?;
    let uninstaller = dir.join(UNINSTALLER_NAME);
    if self_exe != uninstaller {
        fs::copy(self_exe, uninstaller)?;
    }
    Ok(())
}

/// Removes the program files, then `dir` itself when nothing else is in it.
pub fn remove_files(dir: &Path) -> io::Result<()> {
    for name in [EXE_NAME, ICON_NAME, LICENSE_NAME] {
        ignore_missing(fs::remove_file(dir.join(name)))?;
    }
    // A running exe cannot be deleted but can be moved, and usually it is the uninstaller itself that runs this.
    let temp = std::env::temp_dir();
    let uninstaller = dir.join(UNINSTALLER_NAME);
    if fs::remove_file(&uninstaller).is_err() {
        let moved = temp.join(format!("puwbar-uninstall-{}.exe", std::process::id()));
        ignore_missing(fs::rename(&uninstaller, moved))?;
    }
    // The working directory is often `dir`, which would keep it from being removed.
    let _ = std::env::set_current_dir(temp);
    let _ = fs::remove_dir(dir);
    Ok(())
}

fn ignore_missing(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// When `result` was denied (Program Files and the like), redoes the same step in an elevated copy of this exe.
/// Only the file step is elevated: shortcuts and registry entries must stay with the user who runs the installer.
fn with_elevation(result: io::Result<()>, step_arg: &str, dir: &Path) -> Result<(), String> {
    match result {
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
            let elevated = std::env::current_exe().is_ok_and(|exe| {
                run_as_admin(&exe.to_string_lossy(), &format!("{step_arg} {}", quote_arg(dir)))
            });
            if elevated {
                Ok(())
            } else {
                Err(format!("Cần quyền quản trị viên để thay đổi thư mục {}.", dir.display()))
            }
        }
        other => other.map_err(|e| format!("Lỗi với thư mục {}: {e}", dir.display())),
    }
}

/// Quotes a path as one command-line argument; a trailing backslash would otherwise escape the closing quote.
fn quote_arg(path: &Path) -> String {
    let text = path.display().to_string();
    let extra = if text.ends_with('\\') { "\\" } else { "" };
    format!("\"{text}{extra}\"")
}

pub fn launch_installed_app(exe_path: &Path) {
    let op = wide("open");
    let file = wide(&exe_path.to_string_lossy());
    unsafe {
        ShellExecuteW(
            null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}

fn reg_set_sz(hkey: HKEY, name: &str, value: &str) -> Result<(), String> {
    let name_w = wide(name);
    let val_w = wide(value);
    let status = unsafe {
        RegSetValueExW(
            hkey,
            name_w.as_ptr(),
            0,
            REG_SZ,
            val_w.as_ptr().cast(),
            (val_w.len() * size_of::<u16>()) as u32,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(format!("RegSetValueExW({name}) failed: {status}"))
    }
}

fn reg_set_dword(hkey: HKEY, name: &str, value: u32) -> Result<(), String> {
    let name_w = wide(name);
    let bytes = value.to_le_bytes();
    let status = unsafe {
        RegSetValueExW(
            hkey,
            name_w.as_ptr(),
            0,
            REG_DWORD,
            bytes.as_ptr(),
            bytes.len() as u32,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(format!("RegSetValueExW({name}) failed: {status}"))
    }
}

fn register_uninstall_entry(
    install_dir: &Path,
    icon_path: &Path,
    uninstaller_exe: &Path,
    estimated_kb: u32,
) -> Result<(), String> {
    let subkey = wide(UNINSTALL_REG_SUBKEY);
    let mut hkey: HKEY = null_mut();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            null(),
            &mut hkey,
            null_mut(),
        )
    };
    if status != 0 {
        return Err(format!("RegCreateKeyExW failed: {status}"));
    }

    let uninstall_cmd = format!("\"{}\" --uninstall", uninstaller_exe.display());
    let res = (|| {
        reg_set_sz(hkey, "DisplayName", APP_NAME)?;
        reg_set_sz(hkey, "DisplayVersion", APP_VERSION)?;
        reg_set_sz(hkey, "Publisher", APP_PUBLISHER)?;
        reg_set_sz(hkey, "URLInfoAbout", APP_URL)?;
        reg_set_sz(hkey, "DisplayIcon", &icon_path.display().to_string())?;
        reg_set_sz(hkey, "InstallLocation", &install_dir.display().to_string())?;
        reg_set_sz(hkey, "UninstallString", &uninstall_cmd)?;
        reg_set_dword(hkey, "NoModify", 1)?;
        reg_set_dword(hkey, "NoRepair", 1)?;
        reg_set_dword(hkey, "EstimatedSize", estimated_kb)?;
        Ok(())
    })();

    unsafe {
        RegCloseKey(hkey);
    }
    res
}

fn unregister_uninstall_entry() {
    let subkey = wide(UNINSTALL_REG_SUBKEY);
    unsafe {
        RegDeleteTreeW(HKEY_CURRENT_USER, subkey.as_ptr());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_install_dir_ends_with_puwbar() {
        let dir = default_install_dir();
        assert_eq!(dir.file_name().and_then(|n| n.to_str()), Some("PuwBar"));
    }

    #[test]
    fn uninstaller_targets_its_own_directory() {
        let dir = Path::new(r"C:\Program Files\PuwBar");
        assert_eq!(uninstaller_dir(&dir.join("PuwBar-Uninstall.exe")).as_deref(), Some(dir));
        assert_eq!(uninstaller_dir(&dir.join("puwbar-setup-v1.0.27-x64.exe")), None);
    }

    #[test]
    fn directory_argument_survives_spaces_and_trailing_backslash() {
        assert_eq!(quote_arg(Path::new(r"C:\Program Files\PuwBar")), r#""C:\Program Files\PuwBar""#);
        assert_eq!(quote_arg(Path::new(r"D:\My Apps\")), r#""D:\My Apps\\""#);
    }

    #[test]
    fn embedded_icon_is_valid_ico_header() {
        assert!(APP_ICON_ICO.len() > 22);
        assert_eq!(&APP_ICON_ICO[0..4], &[0, 0, 1, 0]);
    }
}
