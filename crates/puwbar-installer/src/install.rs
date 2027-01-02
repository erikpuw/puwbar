use crate::autostart::{
    configure_autostart, remove_autostart, run_as_admin, stop_running_puwbar, wide,
    AutostartOutcome,
};
use crate::lang::Lang;
use crate::shortcut::create_shortcut;
use flate2::read::GzDecoder;
use std::fs;
use std::io::{self, Read};
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Globalization::GetUserDefaultUILanguage,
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

/// Why an install or uninstall failed. The window turns it into text in the chosen language.
pub enum InstallError {
    StillRunning,
    NeedsAdmin(PathBuf),
    Folder(PathBuf, String),
    /// Technical detail, shown as is.
    Other(String),
}

impl From<String> for InstallError {
    fn from(detail: String) -> Self {
        InstallError::Other(detail)
    }
}

pub struct InstallOptions {
    /// Saved as PuwBar's own language.
    pub lang: Lang,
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

/// The language to open in: the saved one, else Windows' display language.
pub fn initial_lang() -> Lang {
    Lang::saved().unwrap_or_else(|| lang_from_langid(unsafe { GetUserDefaultUILanguage() }))
}

/// English for display languages PuwBar is not translated to. The low 10 bits are the language, the rest the region.
fn lang_from_langid(langid: u16) -> Lang {
    match langid & 0x3FF {
        0x04 => Lang::Zh,
        0x07 => Lang::De,
        0x0A => Lang::Es,
        0x0C => Lang::Fr,
        0x11 => Lang::Ja,
        0x12 => Lang::Ko,
        0x16 => Lang::Pt,
        0x19 => Lang::Ru,
        0x1E => Lang::Th,
        0x2A => Lang::Vi,
        _ => Lang::En,
    }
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
        .map_err(|e| format!("cannot unpack the embedded files: {e}"))?;
    if out.is_empty() {
        return Err("the installer holds no program files (build `puwbar` in release mode first)".into());
    }
    Ok(out)
}

pub fn perform_install(opts: &InstallOptions) -> Result<InstallResult, InstallError> {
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

    opts.lang.save();
    let autostart = configure_autostart(opts.enable_startup_task, &target_exe);

    Ok(InstallResult {
        exe_path: target_exe,
        autostart,
    })
}

pub fn perform_uninstall(install_dir: &Path) -> Result<(), InstallError> {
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
fn with_elevation(result: io::Result<()>, step_arg: &str, dir: &Path) -> Result<(), InstallError> {
    match result {
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
            let elevated = std::env::current_exe().is_ok_and(|exe| {
                run_as_admin(&exe.to_string_lossy(), &format!("{step_arg} {}", quote_arg(dir)))
            });
            if elevated {
                Ok(())
            } else {
                Err(InstallError::NeedsAdmin(dir.to_path_buf()))
            }
        }
        other => other.map_err(|e| InstallError::Folder(dir.to_path_buf(), e.to_string())),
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
    fn windows_display_language_picks_the_installer_language() {
        for (langid, lang) in [
            (0x042A, Lang::Vi),
            (0x0409, Lang::En),
            (0x0809, Lang::En),
            (0x0804, Lang::Zh),
            (0x0404, Lang::Zh),
            (0x0411, Lang::Ja),
            (0x0412, Lang::Ko),
            (0x041E, Lang::Th),
            (0x040A, Lang::Es),
            (0x080A, Lang::Es),
            (0x0416, Lang::Pt),
            (0x0816, Lang::Pt),
            (0x0407, Lang::De),
            (0x0419, Lang::Ru),
            (0x040C, Lang::Fr),
            (0x0410, Lang::En),
        ] {
            assert_eq!(lang_from_langid(langid), lang, "{langid:#06x}");
        }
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
