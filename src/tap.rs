use crate::desktop::wide;
use crate::lang::Lang;
use crate::text::Text;
use std::{
    mem::size_of,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
    time::Duration,
};
use windows_sys::{
    core::GUID,
    Win32::{
        Foundation::*,
        System::{
            Diagnostics::ToolHelp::*,
            LibraryLoader::*,
            Registry::*,
            Threading::*,
        },
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

// {7F4B2C91-3E8A-4D15-9C62-8A1F5E3B9D42}
const CLSID_PUWBAR_TAP: GUID = GUID {
    data1: 0x7f4b_2c91,
    data2: 0x3e8a,
    data3: 0x4d15,
    data4: [0x9c, 0x62, 0x8a, 0x1f, 0x5e, 0x3b, 0x9d, 0x42],
};

// Emergency exit when the tray menu is unreachable (hung shell). Four keys so it rarely collides with other apps.
const EXIT_HOTKEY: i32 = 1;
const TRAY_CALLBACK: u32 = WM_APP + 10;
pub(crate) const WIDGET_CLICK: u32 = WM_APP + 20;
pub(crate) const WIDGET_CLOSE: u32 = WM_APP + 21;
static HOST_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

unsafe extern "system" fn widget_mouse_hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        if (w == WM_LBUTTONDOWN as usize || w == WM_RBUTTONDOWN as usize) && crate::widget_popup::is_open() {
            let pt = (*(l as *const MSLLHOOKSTRUCT)).pt;
            if !crate::widget_popup::contains_point(pt.x, pt.y) && crate::widget::hit_test(pt.x, pt.y).is_none() {
                let host = HOST_HWND.load(std::sync::atomic::Ordering::Relaxed) as HWND;
                if !host.is_null() {
                    PostMessageW(host, WIDGET_CLOSE, 0, 0);
                }
            }
        } else if w == WM_LBUTTONUP as usize && crate::widget::has_clickable() {
            let pt = (*(l as *const MSLLHOOKSTRUCT)).pt;
            if let Some((kind, cx, ty)) = crate::widget::hit_test(pt.x, pt.y) {
                let host = HOST_HWND.load(std::sync::atomic::Ordering::Relaxed) as HWND;
                if !host.is_null() {
                    let lp = ((ty & 0xffff) << 16) | (cx & 0xffff);
                    PostMessageW(host, WIDGET_CLICK, kind as usize, lp as LPARAM);
                }
            }
        }
    }
    CallNextHookEx(null_mut(), code, w, l)
}
const TRAY_UID: u32 = 1;
const CMD_ABOUT: u32 = 1005;
const CMD_EXIT: u32 = 1006;
const CMD_SETTINGS: u32 = 1007;
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "PuwBar";
const APP_KEY: &str = "Software\\PuwBar";
const SURFACES_VALUE: &str = "Surfaces";
const STYLE_VALUE: &str = "Style";
const THEME_VALUE: &str = "GlassTheme";
const POPUP_THEME_VALUE: &str = "PopupTheme";
const TASKBAR_TINT_VALUE: &str = "TaskbarTint";
const POPUP_TINT_VALUE: &str = "PopupTint";
const TASKBAR_BLUR_VALUE: &str = "TaskbarBlur";
const POPUP_BLUR_VALUE: &str = "PopupBlur";
const TRAY_LAYOUT_VALUE: &str = "TrayLayout";
const MERGE_TRAY_VALUE: &str = "MergeTray";
const WIDGETS_VALUE: &str = "Widgets";
const INTERACTIVE_GLASS_VALUE: &str = "InteractiveGlass";
const DEFAULT_TASKBAR_TINT: u32 = 20;
const DEFAULT_POPUP_TINT: u32 = 35;
const DEFAULT_TASKBAR_BLUR: u32 = 6;
const DEFAULT_POPUP_BLUR: u32 = 12;

pub(crate) const SURF_START_MENU: u32 = 1 << 0;
pub(crate) const SURF_CONTROL_CENTER: u32 = 1 << 1;
const SURF_NOTIFICATIONS: u32 = 1 << 2;
const SURF_CALENDAR: u32 = 1 << 3;
const SURF_JUMP_LIST: u32 = 1 << 4;
const SURF_TOOLTIP: u32 = 1 << 5;
const SURF_THUMBNAIL: u32 = 1 << 6;
const SURF_SEARCH: u32 = 1 << 7;
const SURF_ALL: u32 = 0xFF;
/// Marks registry masks written by v1.0.19+, so pre-existing masks inherit `SURF_SEARCH` from `SURF_START_MENU` once.
const SURF_HAS_SEARCH: u32 = 1 << 8;
const TASK_NAME: &str = "PuwBar";
pub(crate) const SESSION_MUTEX_NAME: &str = "Local\\PuwBar.Session";

pub(crate) enum SessionLock {
    Acquired(HANDLE),
    AlreadyRunning,
    Failed,
}

pub(crate) unsafe fn acquire_session_lock(name: &str) -> SessionLock {
    let mutex = CreateMutexW(null(), 0, wide(name).as_ptr());
    if mutex.is_null() {
        return if GetLastError() == ERROR_ACCESS_DENIED {
            SessionLock::AlreadyRunning
        } else {
            SessionLock::Failed
        };
    }
    if GetLastError() == ERROR_ALREADY_EXISTS {
        CloseHandle(mutex);
        return SessionLock::AlreadyRunning;
    }
    SessionLock::Acquired(mutex)
}
const STOP_EVENT_NAME: &str = "Local\\PuwBar.StopEvent";
const READY_EVENT_NAME: &str = "Local\\PuwBar.TapReady";
const RELOAD_EVENT_NAME: &str = "Local\\PuwBar.ReloadEvent";
const RESTORED_EVENT_NAME: &str = "Local\\PuwBar.RestoredEvent";
/// How long exit waits for Explorer's tap to finish putting the native taskbar back.
const RESTORE_WAIT_MS: u32 = 2000;
/// How long the tap gets to report the taskbar before `nudge_taskbar` helps it.
const TAP_READY_WAIT_MS: u32 = 2000;
/// Windows numbers the XAML threads of a process from 1 up and never reuses a number, so in an Explorer that has opened
/// and closed many of them the taskbar can have a high one. A number nobody has costs about 0.1 ms.
const EXPLORER_XAML_THREADS: u32 = 1000;
/// The other hosts have few XAML threads, and one that refuses the tap is asked again every two seconds.
const HOST_XAML_THREADS: u32 = 32;
/// HRESULT of ERROR_NOT_FOUND: no XAML thread has that number.
const NOT_FOUND: i32 = 0x8007_0490u32 as i32;
/// PuwBar comes back after a crash only if it ran at least this long, so a crash at startup cannot loop.
const RELAUNCH_MIN_UPTIME: Duration = Duration::from_secs(60);
/// Checks for a new Explorer: Windows does not deliver `TaskbarCreated` to an elevated PuwBar.
const EXPLORER_TIMER: usize = 10;
const EXPLORER_CHECK_MS: u32 = 3000;
/// UWP flyout hosts that get the tap (Start, Search, Quick Settings, Notifications/Calendar, Jump Lists).
const AUXILIARY_HOSTS: [&str; 4] = [
    "ShellExperienceHost.exe",
    "ShellHost.exe",
    "StartMenuExperienceHost.exe",
    "SearchHost.exe",
];

/// The saved UI language; Vietnamese until one is chosen.
fn read_lang() -> Lang {
    Lang::saved().unwrap_or(Lang::Vi)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TaskbarStyle {
    FrostedGlass = 0,
    CrystalClear = 1,
    IconReflect = 2,
    FlatFrosted = 3,
    Clear = 4,
    Windows11 = 5,
    LiquidGlass = 6,
}

impl TaskbarStyle {
    fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::CrystalClear,
            2 => Self::IconReflect,
            3 => Self::FlatFrosted,
            4 => Self::Clear,
            5 => Self::Windows11,
            6 => Self::LiquidGlass,
            _ => Self::FrostedGlass,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn format_glass_cfg(
    surfaces: u32,
    style: TaskbarStyle,
    theme: u32,
    taskbar_tint: u32,
    popup_tint: u32,
    taskbar_blur: u32,
    popup_blur: u32,
    tray_layout: u32,
    popup_theme: u32,
    widgets: u32,
) -> String {
    format!(
        "{:02x}:{}:{}:{}:{}:{}:{}:{}:{}:{}",
        surfaces & SURF_ALL,
        style as u32,
        theme.min(2),
        taskbar_tint.min(100),
        popup_tint.min(100),
        taskbar_blur.min(30),
        popup_blur.min(30),
        tray_layout.min(3),
        popup_theme.min(2),
        widgets & crate::widget::ALL,
    )
}

#[allow(clippy::too_many_arguments)]
fn sync_glass_cfg_file(
    surfaces: u32,
    style: TaskbarStyle,
    theme: u32,
    taskbar_tint: u32,
    popup_tint: u32,
    taskbar_blur: u32,
    popup_blur: u32,
    tray_layout: u32,
    popup_theme: u32,
    widgets: u32,
) {
    static ACL_GRANTED: std::sync::Once = std::sync::Once::new();
    let cfg = std::env::temp_dir().join("puwbar_dark_tint.cfg");
    if std::fs::write(
        &cfg,
        format_glass_cfg(
            surfaces,
            style,
            theme,
            taskbar_tint,
            popup_tint,
            taskbar_blur,
            popup_blur,
            tray_layout,
            popup_theme,
            widgets,
        ),
    )
    .is_ok()
    {
        ACL_GRANTED.call_once(|| grant_appcontainer_read(&cfg));
    }
}

unsafe fn read_reg_dword(value_name: &str, default: u32) -> u32 {
    let mut val = default;
    let mut bytes = size_of::<u32>() as u32;
    let ok = RegGetValueW(
        HKEY_CURRENT_USER,
        wide(APP_KEY).as_ptr(),
        wide(value_name).as_ptr(),
        RRF_RT_REG_DWORD,
        null_mut(),
        (&raw mut val).cast(),
        &mut bytes,
    ) == 0;
    if ok { val } else { default }
}

unsafe fn save_reg_dword(value_name: &str, val: u32) {
    let mut hkey = null_mut();
    if RegCreateKeyExW(
        HKEY_CURRENT_USER,
        wide(APP_KEY).as_ptr(),
        0,
        null(),
        0,
        KEY_SET_VALUE,
        null(),
        &mut hkey,
        null_mut(),
    ) == 0
    {
        RegSetValueExW(
            hkey,
            wide(value_name).as_ptr(),
            0,
            REG_DWORD,
            (&raw const val).cast(),
            size_of::<u32>() as u32,
        );
        RegCloseKey(hkey);
    }
}

unsafe fn read_surfaces_mask() -> u32 {
    let raw = read_reg_dword(SURFACES_VALUE, SURF_ALL | SURF_HAS_SEARCH);
    if raw & SURF_HAS_SEARCH == 0 {
        let search = if raw & SURF_START_MENU != 0 { SURF_SEARCH } else { 0 };
        (raw & 0x7F) | search
    } else {
        raw & SURF_ALL
    }
}

unsafe fn read_taskbar_style() -> TaskbarStyle {
    TaskbarStyle::from_u32(read_reg_dword(STYLE_VALUE, TaskbarStyle::FrostedGlass as u32))
}

unsafe fn read_glass_theme() -> u32 {
    read_reg_dword(THEME_VALUE, 0).min(2)
}

unsafe fn read_popup_theme() -> u32 {
    read_reg_dword(POPUP_THEME_VALUE, read_glass_theme()).min(2)
}

unsafe fn read_taskbar_tint() -> u32 {
    read_reg_dword(TASKBAR_TINT_VALUE, DEFAULT_TASKBAR_TINT).min(100)
}

unsafe fn read_popup_tint() -> u32 {
    read_reg_dword(POPUP_TINT_VALUE, DEFAULT_POPUP_TINT).min(100)
}

unsafe fn read_taskbar_blur() -> u32 {
    read_reg_dword(TASKBAR_BLUR_VALUE, DEFAULT_TASKBAR_BLUR).min(30)
}

unsafe fn read_popup_blur() -> u32 {
    read_reg_dword(POPUP_BLUR_VALUE, DEFAULT_POPUP_BLUR).min(30)
}

unsafe fn read_tray_layout() -> u32 {
    let legacy = u32::from(read_reg_dword(MERGE_TRAY_VALUE, 0) != 0);
    read_reg_dword(TRAY_LAYOUT_VALUE, legacy).min(3)
}

unsafe fn sync_current_glass_cfg() {
    sync_glass_cfg_file(
        read_surfaces_mask(),
        read_taskbar_style(),
        read_glass_theme(),
        read_taskbar_tint(),
        read_popup_tint(),
        read_taskbar_blur(),
        read_popup_blur(),
        read_tray_layout(),
        read_popup_theme(),
        read_widgets(),
    );
}

unsafe fn save_surfaces_mask(mask: u32) {
    let clean = mask & SURF_ALL;
    save_reg_dword(SURFACES_VALUE, clean | SURF_HAS_SEARCH);
    sync_current_glass_cfg();
}

unsafe fn save_taskbar_style(style: TaskbarStyle) {
    save_reg_dword(STYLE_VALUE, style as u32);
    sync_current_glass_cfg();
}

unsafe fn save_glass_theme(theme: u32) {
    save_reg_dword(THEME_VALUE, theme.min(2));
    sync_current_glass_cfg();
}

unsafe fn save_popup_theme(theme: u32) {
    save_reg_dword(POPUP_THEME_VALUE, theme.min(2));
    sync_current_glass_cfg();
}

unsafe fn save_taskbar_tint(pct: u32) {
    save_reg_dword(TASKBAR_TINT_VALUE, pct.min(100));
    sync_current_glass_cfg();
}

unsafe fn save_popup_tint(pct: u32) {
    save_reg_dword(POPUP_TINT_VALUE, pct.min(100));
    sync_current_glass_cfg();
}

unsafe fn save_taskbar_blur(px: u32) {
    save_reg_dword(TASKBAR_BLUR_VALUE, px.min(30));
    sync_current_glass_cfg();
}

unsafe fn save_popup_blur(px: u32) {
    save_reg_dword(POPUP_BLUR_VALUE, px.min(30));
    sync_current_glass_cfg();
}

unsafe fn read_interactive_glass() -> bool {
    read_reg_dword(INTERACTIVE_GLASS_VALUE, 1) != 0
}

unsafe fn save_interactive_glass(on: bool) {
    save_reg_dword(INTERACTIVE_GLASS_VALUE, u32::from(on));
}

unsafe fn save_tray_layout(layout: u32) {
    save_reg_dword(TRAY_LAYOUT_VALUE, layout.min(3));
    sync_current_glass_cfg();
}

unsafe fn read_widgets() -> u32 {
    read_reg_dword(WIDGETS_VALUE, crate::widget::COMPACT) & crate::widget::ALL
}

unsafe fn save_widgets(widgets: u32) {
    save_reg_dword(WIDGETS_VALUE, widgets & crate::widget::ALL);
    sync_current_glass_cfg();
}

/// Snapshot of every user preference the settings window shows.
pub(crate) struct Prefs {
    pub style: u32,
    pub surfaces: u32,
    pub theme: u32,
    pub popup_theme: u32,
    pub taskbar_tint: u32,
    pub popup_tint: u32,
    pub taskbar_blur: u32,
    pub popup_blur: u32,
    pub tray_layout: u32,
    pub widgets: u32,
    pub interactive_glass: bool,
    pub autostart: bool,
    pub lang: Lang,
}

pub(crate) const SURFACE_BITS: [u32; 8] = [
    SURF_START_MENU,
    SURF_SEARCH,
    SURF_CONTROL_CENTER,
    SURF_NOTIFICATIONS,
    SURF_CALENDAR,
    SURF_JUMP_LIST,
    SURF_TOOLTIP,
    SURF_THUMBNAIL,
];

pub(crate) fn prefs() -> Prefs {
    unsafe {
        Prefs {
            style: read_taskbar_style() as u32,
            surfaces: read_surfaces_mask(),
            theme: read_glass_theme(),
            popup_theme: read_popup_theme(),
            taskbar_tint: read_taskbar_tint(),
            popup_tint: read_popup_tint(),
            taskbar_blur: read_taskbar_blur(),
            popup_blur: read_popup_blur(),
            tray_layout: read_tray_layout(),
            widgets: read_widgets(),
            interactive_glass: read_interactive_glass(),
            autostart: is_autostart_enabled(),
            lang: read_lang(),
        }
    }
}

unsafe fn signal_reload() {
    let reload = RELOAD_HANDLE.with(|r| r.get()) as HANDLE;
    if !reload.is_null() {
        SetEvent(reload);
    }
}

pub(crate) fn apply_style(style: u32) {
    unsafe {
        save_taskbar_style(TaskbarStyle::from_u32(style));
        signal_reload();
    }
}

pub(crate) fn apply_theme(theme: u32) {
    unsafe {
        save_glass_theme(theme);
        signal_reload();
    }
}

pub(crate) fn apply_popup_theme(theme: u32) {
    unsafe {
        save_popup_theme(theme);
        signal_reload();
    }
}

pub(crate) fn apply_taskbar_tint(pct: u32) {
    unsafe {
        save_taskbar_tint(pct);
        signal_reload();
    }
}

pub(crate) fn apply_popup_tint(pct: u32) {
    unsafe {
        save_popup_tint(pct);
        signal_reload();
    }
}

pub(crate) fn apply_taskbar_blur(px: u32) {
    unsafe {
        save_taskbar_blur(px);
        signal_reload();
    }
}

pub(crate) fn apply_popup_blur(px: u32) {
    unsafe {
        save_popup_blur(px);
        signal_reload();
    }
}

pub(crate) fn apply_tray_layout(layout: u32) {
    unsafe {
        save_tray_layout(layout);
        signal_reload();
    }
}

pub(crate) fn apply_widgets(widgets: u32) {
    crate::widget::set(widgets);
    unsafe {
        save_widgets(widgets);
        signal_reload();
    }
}

pub(crate) fn apply_interactive_glass(on: bool) {
    unsafe {
        save_interactive_glass(on);
    }
    crate::liquid::set_interactive(on);
}

pub(crate) fn toggle_surface(bit: u32) {
    unsafe {
        save_surfaces_mask(read_surfaces_mask() ^ bit);
        signal_reload();
    }
}

pub(crate) fn apply_autostart(enable: bool) {
    unsafe { set_autostart(enable) }
}

pub(crate) fn apply_language(hwnd: HWND, lang: Lang) {
    unsafe {
        lang.save();
        let icon = TRAY_ICON_HANDLE.with(|h| h.get()) as HICON;
        if !icon.is_null() {
            update_tray_icon(hwnd, icon, lang, NIM_MODIFY);
        }
    }
}

pub(crate) fn reapply() {
    unsafe { signal_reload() }
}

pub(crate) fn quit() {
    unsafe { PostQuitMessage(0) }
}

type InitXamlDiagExFn = unsafe extern "system" fn(
    end_point_name: *const u16,
    pid: u32,
    wsz_dll_xaml_diagnostics: *const u16,
    wsz_tap_dll_name: *const u16,
    tap_clsid: GUID,
    wsz_initialization_data: *const u16,
) -> i32;

const EMBEDDED_TAP_DLL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/puwbar_tap.dll"));

fn grant_appcontainer_read(path: &Path) {
    // Allow UWP AppContainer hosts (ShellExperienceHost / StartMenuExperienceHost) to load the staged TAP DLL.
    let _ = Command::new("icacls.exe")
        .arg(path)
        .args(["/grant", "*S-1-15-2-1:(RX)", "/Q"])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

pub fn tap_dll_path() -> Result<PathBuf, String> {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &b in EMBEDDED_TAP_DLL {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let staged = std::env::temp_dir().join(format!("puwbar_tap_{hash:016x}.dll"));
    if !staged.exists() {
        std::fs::write(&staged, EMBEDDED_TAP_DLL)
            .map_err(|e| format!("cannot write {}: {e}", staged.display()))?;
        grant_appcontainer_read(&staged);
    }
    staged
        .canonicalize()
        .map(|p| {
            let s = p.to_string_lossy();
            PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s))
        })
        .map_err(|e| format!("cannot resolve {}: {e}", staged.display()))
}

unsafe fn find_process_pids(target_exe: &str) -> Vec<u32> {
    let mut found = Vec::new();
    let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if snap.is_null() || snap == INVALID_HANDLE_VALUE {
        return found;
    }
    let mut entry: PROCESSENTRY32W = std::mem::zeroed();
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    if Process32FirstW(snap, &mut entry) != 0 {
        loop {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
            if name.eq_ignore_ascii_case(target_exe) {
                found.push(entry.th32ProcessID);
            }
            if Process32NextW(snap, &mut entry) == 0 {
                break;
            }
        }
    }
    CloseHandle(snap);
    found
}

pub(crate) fn trim_memory() {
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

unsafe fn find_auxiliary_host_pids() -> [u32; AUXILIARY_HOSTS.len()] {
    let mut found = [0u32; AUXILIARY_HOSTS.len()];
    let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if snap.is_null() || snap == INVALID_HANDLE_VALUE {
        return found;
    }
    let mut entry: PROCESSENTRY32W = std::mem::zeroed();
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    if Process32FirstW(snap, &mut entry) != 0 {
        loop {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
            for (slot, &exe) in found.iter_mut().zip(AUXILIARY_HOSTS.iter()) {
                if *slot == 0 && name.eq_ignore_ascii_case(exe) {
                    *slot = entry.th32ProcessID;
                    break;
                }
            }
            if Process32NextW(snap, &mut entry) == 0 {
                break;
            }
        }
    }
    CloseHandle(snap);
    found
}

unsafe fn explorer_pid() -> Option<u32> {
    let tray = FindWindowW(wide("Shell_TrayWnd").as_ptr(), null());
    let mut pid = 0u32;
    GetWindowThreadProcessId(tray, &mut pid);
    (pid != 0).then_some(pid)
}

/// The last Windows error as a failed HRESULT.
unsafe fn last_error() -> i32 {
    (GetLastError() & 0xFFFF | 0x8007_0000) as i32
}

/// Calls `open` with the name of each XAML thread's connection, from 1 to `limit`, until one is accepted. When none is,
/// returns the first answer other than "no such thread", which says more.
fn open_first_connection(limit: u32, mut open: impl FnMut(&str) -> i32) -> Result<(), i32> {
    let mut error = NOT_FOUND;
    for number in 1..=limit {
        let hr = open(&format!("VisualDiagConnection{number}"));
        if hr >= 0 {
            return Ok(());
        }
        if error == NOT_FOUND {
            error = hr;
        }
    }
    Err(error)
}

/// Success only means Windows accepted the request: the tap sets `ready_event` once it holds the taskbar. An error is the
/// HRESULT.
unsafe fn attach_tap_pid(
    pid: u32,
    dll_path: &Path,
    ready_event: Option<HANDLE>,
    xaml_threads: u32,
) -> Result<(), i32> {
    let xaml = LoadLibraryExW(
        wide("Windows.UI.Xaml.dll").as_ptr(),
        null_mut(),
        LOAD_LIBRARY_SEARCH_SYSTEM32,
    );
    if xaml.is_null() {
        return Err(last_error());
    }
    let proc = GetProcAddress(xaml, c"InitializeXamlDiagnosticsEx".as_ptr().cast());
    let Some(proc) = proc else {
        let error = last_error();
        FreeLibrary(xaml);
        return Err(error);
    };
    let init: InitXamlDiagExFn = std::mem::transmute(proc);
    let dll_w = wide(&dll_path.to_string_lossy());
    if let Some(ev) = ready_event {
        ResetEvent(ev);
    }

    let opened = open_first_connection(xaml_threads, |name| {
        init(wide(name).as_ptr(), pid, null(), dll_w.as_ptr(), CLSID_PUWBAR_TAP, null())
    });
    if let (Ok(()), Some(ev)) = (opened, ready_event) {
        let mut attempts = 0;
        while WaitForSingleObject(ev, TAP_READY_WAIT_MS) == WAIT_TIMEOUT && attempts < 3 {
            nudge_taskbar();
            attempts += 1;
        }
    }
    FreeLibrary(xaml);
    opened
}

/// Shows a window outside the screen for a moment, so Explorer adds a button to the taskbar. A tap that Windows did not
/// list the taskbar to finds it through that new element.
unsafe fn nudge_taskbar() {
    let hwnd = CreateWindowExW(
        WS_EX_APPWINDOW | WS_EX_NOACTIVATE,
        wide("STATIC").as_ptr(),
        wide("PuwBar").as_ptr(),
        WS_POPUP,
        -32000,
        -32000,
        1,
        1,
        null_mut(),
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    );
    if hwnd.is_null() {
        return;
    }
    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    let until = std::time::Instant::now() + Duration::from_millis(500);
    let mut msg: MSG = std::mem::zeroed();
    while std::time::Instant::now() < until {
        while PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) != 0 {
            DispatchMessageW(&msg);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    DestroyWindow(hwnd);
}

unsafe fn attach_tap(dll_path: &Path, ready_event: HANDLE) -> Result<(), i32> {
    let pid = explorer_pid().ok_or(NOT_FOUND)?;
    attach_tap_pid(pid, dll_path, Some(ready_event), EXPLORER_XAML_THREADS)
}

/// The strings of the error box: in the chosen language, or in English when none was chosen.
fn error_text() -> &'static Text {
    Lang::saved().unwrap_or(Lang::En).text()
}

/// The error box for a failed start. `reason` is in English in every language, so that reports can be compared.
fn start_error(reason: &str) -> String {
    error_text().start_failed.replace("{reason}", reason)
}

/// What to tell the user when the tap could not be attached. `other_taskbar`: there is a taskbar, but without the XAML of
/// Windows 11's own, as when a tool has brought the older one back.
fn attach_error_text(t: &Text, error: i32, other_taskbar: bool) -> String {
    if other_taskbar {
        t.other_taskbar.to_string()
    } else {
        t.attach_failed.replace("{code}", &format!("0x{error:08X}"))
    }
}

fn spawn_auxiliary_hosts_watcher(dll_path: PathBuf, stop_event: HANDLE) -> std::thread::JoinHandle<()> {
    let stop_raw = stop_event as usize;
    std::thread::spawn(move || unsafe {
        let stop = stop_raw as HANDLE;
        let mut attached = [0u32; AUXILIARY_HOSTS.len()];
        loop {
            let pids = find_auxiliary_host_pids();
            for (i, pid) in pids.into_iter().enumerate() {
                if pid != 0 {
                    if pid != attached[i] && attach_tap_pid(pid, &dll_path, None, HOST_XAML_THREADS).is_ok() {
                        attached[i] = pid;
                    }
                } else {
                    attached[i] = 0;
                }
            }
            // Anything but a timeout (signaled, abandoned or failed) means shutdown: never keep attaching.
            if WaitForSingleObject(stop, 2000) != WAIT_TIMEOUT {
                break;
            }
        }
    })
}

/// The installer stops PuwBar through the stop event. The tap reacts by restoring the native taskbar, so this process
/// must quit too: left running it would keep the session lock and every new launch would exit without styling anything.
fn spawn_stop_listener(stop_event: HANDLE, hwnd: HWND) -> std::thread::JoinHandle<()> {
    let (stop, hwnd) = (stop_event as usize, hwnd as usize);
    std::thread::spawn(move || unsafe {
        WaitForSingleObject(stop as HANDLE, INFINITE);
        PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0);
    })
}

/// At sign-in the tray groups can finish loading after the tap styled the split tray, which then stays unwrapped until a
/// manual reapply. With several equal monitors the tap also needs the loaded tray to tell the main taskbar. One reload a
/// few seconds after attaching does what that reapply does.
fn spawn_settle_reload(reload_event: HANDLE) {
    let (split, several) = unsafe {
        (read_tray_layout() & 2 != 0, !FindWindowW(wide("Shell_SecondaryTrayWnd").as_ptr(), null()).is_null())
    };
    if !split && !several {
        return;
    }
    let raw = reload_event as usize;
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(5));
        unsafe { SetEvent(raw as HANDLE) };
    });
}

unsafe fn explorer_xaml_ready() -> bool {
    let tray = FindWindowW(wide("Shell_TrayWnd").as_ptr(), null());
    if tray.is_null() {
        return false;
    }
    !FindWindowExW(
        tray,
        null_mut(),
        wide("Windows.UI.Composition.DesktopWindowContentBridge").as_ptr(),
        null(),
    )
    .is_null()
}

/// Calls `f` with every native taskbar window (the primary one and those on secondary monitors).
unsafe fn for_each_taskbar(mut f: impl FnMut(HWND)) {
    for class in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
        let class_w = wide(class);
        let mut prev: HWND = null_mut();
        loop {
            let hwnd = FindWindowExW(null_mut(), prev, class_w.as_ptr(), null());
            if hwnd.is_null() {
                break;
            }
            f(hwnd);
            prev = hwnd;
        }
    }
}

/// Makes sure no native taskbar is left hidden by a previous run.
unsafe fn show_hidden_taskbars() {
    for_each_taskbar(|hwnd| {
        if IsWindowVisible(hwnd) == 0 {
            ShowWindow(hwnd, SW_SHOWNA);
        }
    });
}

unsafe fn attach_tap_with_retry(
    dll_path: &Path,
    ready_event: HANDLE,
    max_wait: Duration,
) -> Result<(), i32> {
    let deadline = std::time::Instant::now() + max_wait;
    // Wait tightly for Explorer's XAML taskbar bridge before probing COM endpoints.
    while !explorer_xaml_ready() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(25));
    }
    loop {
        match attach_tap(dll_path, ready_event) {
            Ok(()) => return Ok(()),
            Err(err) => {
                if std::time::Instant::now() >= deadline {
                    return Err(err);
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

struct SessionGuard {
    stop_event: HANDLE,
    ready_event: HANDLE,
    reload_event: HANDLE,
    restored_event: HANDLE,
    mutex: HANDLE,
    hosts_watcher: Option<std::thread::JoinHandle<()>>,
    stop_listener: Option<std::thread::JoinHandle<()>>,
}

unsafe fn terminate_processes_by_name(target_exe: &str) {
    for pid in find_process_pids(target_exe) {
        let proc = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if !proc.is_null() {
            let _ = TerminateProcess(proc, 0);
            CloseHandle(proc);
        }
    }
}

/// Signals Explorer's tap to restore the native taskbar and tray cleanly, without restarting Explorer.
unsafe fn signal_restore(stop_event: HANDLE) {
    show_hidden_taskbars();
    let _ = std::fs::write(std::env::temp_dir().join("puwbar_dark_tint.cfg"), b"stop");
    SetEvent(stop_event);
}

unsafe fn finish_restore(restored_event: HANDLE) {
    // Explorer's tap signals this once every saved property is back; the old fixed sleep raced it.
    WaitForSingleObject(restored_event, RESTORE_WAIT_MS);
    // Restart stateless UWP flyout hosts so suspended hosts (Start Menu, Quick Settings,
    // Notifications/Calendar, Jump Lists) immediately revert to 100% native UI and unload the DLL.
    for host in AUXILIARY_HOSTS {
        terminate_processes_by_name(host);
    }
}

fn spawn_self(args: &[&str]) {
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe).args(args).creation_flags(DETACHED_PROCESS).spawn();
    }
}

/// Starts the watcher from a process that ends at once, so ending PuwBar's process tree does not take it along.
pub fn detach_watcher(pid: &str) {
    spawn_self(&["--watch", pid]);
}

/// A crash ends with an NTSTATUS error code (a panic aborts, which gives one too). "End task" does not.
fn should_relaunch(exit_code: u32, uptime: Duration) -> bool {
    exit_code >= 0xC000_0000 && uptime >= RELAUNCH_MIN_UPTIME
}

/// The watcher process: waits for PuwBar to end. If it ended without restoring the taskbar, does that in its place, and
/// starts PuwBar again after a crash.
pub fn watch(pid: u32) {
    unsafe {
        let started = std::time::Instant::now();
        let process = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        let stop_event = OpenEventW(SYNCHRONIZATION_SYNCHRONIZE | EVENT_MODIFY_STATE, 0, wide(STOP_EVENT_NAME).as_ptr());
        let restored_event = OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(RESTORED_EVENT_NAME).as_ptr());
        if process.is_null() || stop_event.is_null() || restored_event.is_null() {
            return;
        }
        WaitForSingleObject(process, INFINITE);
        let mut code = 0;
        GetExitCodeProcess(process, &mut code);
        // The stop event is set by every regular exit, which restores the taskbar itself.
        if WaitForSingleObject(stop_event, 0) == WAIT_OBJECT_0 {
            return;
        }
        // Held while restoring, so a new PuwBar cannot start in the middle of it.
        let mutex = match acquire_session_lock(SESSION_MUTEX_NAME) {
            SessionLock::Acquired(h) => h,
            SessionLock::AlreadyRunning | SessionLock::Failed => {
                for handle in [process, stop_event, restored_event] {
                    CloseHandle(handle);
                }
                return;
            }
        };
        signal_restore(stop_event);
        finish_restore(restored_event);
        for handle in [process, stop_event, restored_event, mutex] {
            CloseHandle(handle);
        }
        if should_relaunch(code, started.elapsed()) {
            spawn_self(&[]);
        }
    }
}

impl Drop for SessionGuard {
    fn drop(&mut self) {
        unsafe {
            signal_restore(self.stop_event);
            // The host watcher must be gone before hosts are killed, otherwise it re-attaches the tap to the
            // freshly restarted host while the config still says "stop" and glass lingers there.
            if let Some(watcher) = self.hosts_watcher.take() {
                let _ = watcher.join();
            }
            if let Some(listener) = self.stop_listener.take() {
                let _ = listener.join();
            }
            finish_restore(self.restored_event);
            for handle in [
                self.stop_event,
                self.ready_event,
                self.reload_event,
                self.restored_event,
                self.mutex,
            ] {
                if !handle.is_null() {
                    CloseHandle(handle);
                }
            }
        }
    }
}

fn autostart_command(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

fn task_file() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()))
        .join(r"System32\Tasks")
        .join(TASK_NAME)
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn task_xml(exe: &Path, user: &str) -> String {
    let user = xml_escape(user);
    let command = xml_escape(&exe.display().to_string());
    let dir = xml_escape(
        &exe.parent()
            .map_or(String::new(), |d| d.display().to_string()),
    );
    // Launch directly at logon with zero delay and above-normal priority so PuwBar styles the taskbar before other startup apps.
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n\
<Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\r\n\
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>\r\n\
  <Principals><Principal id=\"Author\"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>\r\n\
  <Settings>\r\n\
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\r\n\
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\r\n\
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\r\n\
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>\r\n\
    <Priority>4</Priority>\r\n\
    <Enabled>true</Enabled>\r\n\
  </Settings>\r\n\
  <Actions Context=\"Author\"><Exec><Command>{command}</Command><WorkingDirectory>{dir}</WorkingDirectory></Exec></Actions>\r\n\
</Task>\r\n"
    )
}

unsafe fn schtasks_as_admin(args: &str) -> bool {
    let verb = wide("runas");
    let file = wide("schtasks.exe");
    let params = wide(args);
    let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = SW_HIDE;
    if ShellExecuteExW(&mut info) == 0 || info.hProcess.is_null() {
        return false;
    }
    WaitForSingleObject(info.hProcess, 30_000);
    let mut code = 1u32;
    GetExitCodeProcess(info.hProcess, &mut code);
    CloseHandle(info.hProcess);
    code == 0
}

unsafe fn run_entry_value() -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut bytes = (buf.len() * size_of::<u16>()) as u32;
    let ok = RegGetValueW(
        HKEY_CURRENT_USER,
        wide(RUN_KEY).as_ptr(),
        wide(RUN_VALUE).as_ptr(),
        RRF_RT_REG_SZ,
        null_mut(),
        buf.as_mut_ptr().cast(),
        &mut bytes,
    ) == 0;
    if !ok || bytes <= 2 {
        return None;
    }
    Some(String::from_utf16_lossy(
        &buf[..(bytes as usize / 2).saturating_sub(1)],
    ))
}

unsafe fn set_run_entry(enable: bool) {
    let mut hkey = null_mut();
    if RegOpenKeyExW(
        HKEY_CURRENT_USER,
        wide(RUN_KEY).as_ptr(),
        0,
        KEY_SET_VALUE,
        &mut hkey,
    ) != 0
    {
        return;
    }
    if enable {
        if let Ok(exe) = std::env::current_exe() {
            let cmd = wide(&autostart_command(&exe));
            RegSetValueExW(
                hkey,
                wide(RUN_VALUE).as_ptr(),
                0,
                REG_SZ,
                cmd.as_ptr().cast(),
                (cmd.len() * size_of::<u16>()) as u32,
            );
        }
    } else {
        RegDeleteValueW(hkey, wide(RUN_VALUE).as_ptr());
    }
    RegCloseKey(hkey);
}

unsafe fn is_autostart_enabled() -> bool {
    if task_file().exists() {
        return true;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    run_entry_value().is_some_and(|v| v.eq_ignore_ascii_case(&autostart_command(&exe)))
}

unsafe fn refresh_autostart() {
    if run_entry_value().is_some() && !is_autostart_enabled() {
        set_run_entry(true);
    }
}

unsafe fn set_autostart(enable: bool) {
    if !enable {
        set_run_entry(false);
        if task_file().exists() {
            std::thread::spawn(|| {
                schtasks_as_admin(&format!("/delete /tn {TASK_NAME} /f"));
            });
        }
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    std::thread::spawn(move || {
        let user = format!(
            "{}\\{}",
            std::env::var("USERDOMAIN").unwrap_or_default(),
            std::env::var("USERNAME").unwrap_or_default()
        );
        let file = std::env::temp_dir().join("puwbar_task.xml");
        let utf16: Vec<u8> = [0xFEFFu16]
            .into_iter()
            .chain(task_xml(&exe, &user).encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect();
        let made = std::fs::write(&file, utf16).is_ok()
            && schtasks_as_admin(&format!(
                "/create /tn {TASK_NAME} /xml \"{}\" /f",
                file.display()
            ));
        let _ = std::fs::remove_file(&file);
        if made {
            set_run_entry(false);
        } else {
            // Fallback to HKCU Run if UAC was declined.
            set_run_entry(true);
        }
    });
}

unsafe fn load_app_icon(instance: HINSTANCE) -> HICON {
    let icon = LoadImageW(
        instance,
        std::ptr::without_provenance::<u16>(1),
        IMAGE_ICON,
        0,
        0,
        LR_DEFAULTSIZE | LR_SHARED,
    ) as HICON;
    if icon.is_null() {
        LoadIconW(null_mut(), IDI_APPLICATION)
    } else {
        icon
    }
}

unsafe fn update_tray_icon(hwnd: HWND, icon: HICON, lang: Lang, action: u32) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_UID;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = TRAY_CALLBACK;
    nid.hIcon = icon;
    let tip = wide(lang.text().tray_tip);
    let count = tip.len().min(nid.szTip.len());
    nid.szTip[..count].copy_from_slice(&tip[..count]);
    Shell_NotifyIconW(action, &nid);
}

unsafe fn add_tray_icon(hwnd: HWND, icon: HICON) {
    update_tray_icon(hwnd, icon, read_lang(), NIM_ADD);
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_UID;
    Shell_NotifyIconW(NIM_DELETE, &nid);
}

unsafe fn show_about_dialog(hwnd: HWND, lang: Lang) {
    let t = lang.text();
    let body = format!(
        "PuwBar v{}\n\n{}\n\n{}: erikpuw\nGitHub: https://github.com/erikpuw/puwbar",
        env!("CARGO_PKG_VERSION"),
        t.about_body,
        t.author
    );
    MessageBoxW(
        hwnd,
        wide(&body).as_ptr(),
        wide(t.about_title).as_ptr(),
        MB_OK | MB_ICONINFORMATION,
    );
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let lang = read_lang();
    let t = lang.text();
    AppendMenuW(menu, MF_STRING, CMD_SETTINGS as usize, wide(t.menu_settings).as_ptr());
    AppendMenuW(menu, MF_STRING, CMD_ABOUT as usize, wide(t.about_title).as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, CMD_EXIT as usize, wide(t.exit).as_ptr());

    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let choice = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        hwnd,
        null(),
    ) as u32;
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);

    match choice {
        CMD_SETTINGS => crate::settings::open(hwnd),
        CMD_ABOUT => show_about_dialog(hwnd, lang),
        CMD_EXIT => PostQuitMessage(0),
        _ => {}
    }
}

/// Explorer restarted: re-adds the tray icon and attaches the tap to the new process. Does nothing for the Explorer that
/// already has the tap, and is tried again by the timer when it fails.
unsafe fn follow_explorer(hwnd: HWND) {
    let Some(pid) = explorer_pid() else { return };
    if pid == EXPLORER_PID.with(|p| p.get()) {
        return;
    }
    let icon = TRAY_ICON_HANDLE.with(|h| h.get()) as HICON;
    if !icon.is_null() {
        add_tray_icon(hwnd, icon);
    }
    let Some(dll) = DLL_PATH.with(|p| p.borrow().clone()) else { return };
    let ready = READY_HANDLE.with(|r| r.get()) as HANDLE;
    if attach_tap_with_retry(&dll, ready, Duration::from_secs(10)).is_ok() {
        EXPLORER_PID.with(|p| p.set(pid));
        spawn_settle_reload(RELOAD_HANDLE.with(|r| r.get()) as HANDLE);
    }
}

thread_local! {
    static EXPLORER_PID: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static TASKBAR_CREATED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static DLL_PATH: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
    static READY_HANDLE: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
    static RELOAD_HANDLE: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
    static TRAY_ICON_HANDLE: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
}

unsafe extern "system" fn host_wnd_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        TRAY_CALLBACK => {
            let ev = (l as u32) & 0xffff;
            if ev == WM_LBUTTONUP {
                crate::settings::open(hwnd);
            } else if ev == WM_RBUTTONUP || ev == WM_CONTEXTMENU {
                show_tray_menu(hwnd);
            }
            return 0;
        }
        WIDGET_CLICK => {
            let x = (l & 0xffff) as i16 as i32;
            let y = ((l >> 16) & 0xffff) as i16 as i32;
            crate::widget_popup::toggle(hwnd, w as u32, x, y);
            return 0;
        }
        WIDGET_CLOSE => {
            crate::widget_popup::close_animated();
            return 0;
        }
        WM_HOTKEY if w == EXIT_HOTKEY as usize => {
            PostQuitMessage(0);
            return 0;
        }
        WM_TIMER if w == EXPLORER_TIMER => {
            follow_explorer(hwnd);
            return 0;
        }
        WM_TIMER if w == 9 => {
            PostQuitMessage(0);
            return 0;
        }
        WM_SETTINGCHANGE if l != 0 => {
            let ptr = l as *const u16;
            let mut len = 0usize;
            while len < 64 && *ptr.add(len) != 0 {
                len += 1;
            }
            if String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len)) == "ImmersiveColorSet" {
                signal_reload();
            }
            return 0;
        }
        WM_CLOSE | WM_ENDSESSION => {
            PostQuitMessage(0);
            return 0;
        }
        WM_QUERYENDSESSION => return 1,
        _ => {}
    }
    if msg != 0 && msg == TASKBAR_CREATED.with(|c| c.get()) {
        follow_explorer(hwnd);
        return 0;
    }
    DefWindowProcW(hwnd, msg, w, l)
}

pub fn run(seconds: Option<u32>) -> Result<(), String> {
    let dll_path = tap_dll_path().map_err(|reason| start_error(&reason))?;
    unsafe {
        let mutex = match acquire_session_lock(SESSION_MUTEX_NAME) {
            SessionLock::Acquired(h) => h,
            SessionLock::AlreadyRunning => return Ok(()),
            SessionLock::Failed => return Err(start_error("cannot create the session lock")),
        };
        let stop_event = CreateEventW(null(), 1, 0, wide(STOP_EVENT_NAME).as_ptr());
        // Developer hook: setting this named event makes the tap write the taskbar's XAML tree to
        // %TEMP%\puwbar_diag_tap.txt. The tap opens it by name, so it must exist before the tap attaches.
        let _ = CreateEventW(null(), 0, 0, wide("Local\\PuwBar.DiagEvent").as_ptr());
        let ready_event = CreateEventW(null(), 1, 0, wide(READY_EVENT_NAME).as_ptr());
        let reload_event = CreateEventW(null(), 0, 0, wide(RELOAD_EVENT_NAME).as_ptr());
        // Created before the tap attaches: the tap opens it by name and sets it when exit restore is done.
        let restored_event = CreateEventW(null(), 1, 0, wide(RESTORED_EVENT_NAME).as_ptr());
        if stop_event.is_null()
            || ready_event.is_null()
            || reload_event.is_null()
            || restored_event.is_null()
        {
            if !stop_event.is_null() {
                CloseHandle(stop_event);
            }
            if !ready_event.is_null() {
                CloseHandle(ready_event);
            }
            if !reload_event.is_null() {
                CloseHandle(reload_event);
            }
            if !restored_event.is_null() {
                CloseHandle(restored_event);
            }
            CloseHandle(mutex);
            return Err(start_error("cannot create the control events"));
        }
        ResetEvent(stop_event);
        ResetEvent(restored_event);
        spawn_self(&["--guard-session", &std::process::id().to_string()]);
        let mut guard = SessionGuard {
            stop_event,
            ready_event,
            reload_event,
            restored_event,
            mutex,
            hosts_watcher: None,
            stop_listener: None,
        };

        // Ensure native taskbars are visible if a previous run left them hidden.
        show_hidden_taskbars();
        ResetEvent(ready_event);

        // Sync persisted enabled surfaces, taskbar style, theme & tint for Explorer and AppContainer hosts.
        sync_current_glass_cfg();
        // Liquid Glass shader: idle until the tap publishes pills, so it is started whatever the style. When it is the
        // saved style its window is built at once, to be ready when the taskbar is.
        crate::liquid::set_interactive(read_interactive_glass());
        crate::liquid::spawn(read_taskbar_style() == TaskbarStyle::LiquidGlass);

        crate::widget::set(read_widgets());

        // Boost priority during initial attach so PuwBar styles Explorer as soon as XAML initializes.
        let proc = GetCurrentProcess();
        SetPriorityClass(proc, ABOVE_NORMAL_PRIORITY_CLASS);
        let attach_res = attach_tap_with_retry(&dll_path, ready_event, Duration::from_secs(30));
        SetPriorityClass(proc, NORMAL_PRIORITY_CLASS);
        attach_res.map_err(|error| {
            let other_taskbar = explorer_pid().is_some() && !explorer_xaml_ready();
            attach_error_text(error_text(), error, other_taskbar)
        })?;
        EXPLORER_PID.with(|p| p.set(explorer_pid().unwrap_or(0)));

        refresh_autostart();
        spawn_settle_reload(reload_event);
        guard.hosts_watcher = Some(spawn_auxiliary_hosts_watcher(dll_path.clone(), stop_event));

        let class = wide("PuwBar.Host");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(host_wnd_proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        let _ = RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("PuwBar").as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err(start_error("cannot create the control window"));
        }
        HOST_HWND.store(hwnd as isize, std::sync::atomic::Ordering::Relaxed);
        let mouse_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(widget_mouse_hook), null_mut(), 0);
        guard.stop_listener = Some(spawn_stop_listener(stop_event, hwnd));

        let icon = load_app_icon(instance);
        TASKBAR_CREATED.with(|c| c.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr())));
        DLL_PATH.with(|p| *p.borrow_mut() = Some(dll_path));
        READY_HANDLE.with(|r| r.set(ready_event as isize));
        RELOAD_HANDLE.with(|r| r.set(reload_event as isize));
        TRAY_ICON_HANDLE.with(|h| h.set(icon as isize));
        add_tray_icon(hwnd, icon);
        SetTimer(hwnd, EXPLORER_TIMER, EXPLORER_CHECK_MS, None);

        // Never blocks startup: if another app already owns the combination, exit stays available from the tray menu.
        let hotkey_ok = RegisterHotKey(
            hwnd,
            EXIT_HOTKEY,
            MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
            u32::from(b'X'),
        ) != 0;
        if let Some(secs) = seconds {
            SetTimer(hwnd, 9, secs.clamp(1, 3600) * 1000, None);
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if !mouse_hook.is_null() {
            UnhookWindowsHookEx(mouse_hook);
        }
        HOST_HWND.store(0, std::sync::atomic::Ordering::Relaxed);
        crate::widget_popup::close();
        crate::settings::close();
        if hotkey_ok {
            UnregisterHotKey(hwnd, EXIT_HOTKEY);
        }
        remove_tray_icon(hwnd);
        DestroyWindow(hwnd);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_command_quotes_executable_path() {
        let cmd = autostart_command(Path::new(r"C:\Program Files\PuwBar\puwbar.exe"));
        assert_eq!(cmd, r#""C:\Program Files\PuwBar\puwbar.exe""#);
    }

    #[test]
    fn scheduled_task_starts_immediately_at_logon_without_delay() {
        let xml = task_xml(Path::new(r"C:\Tools\puwbar.exe"), r"PC\User");
        assert!(xml.contains("<LogonTrigger>"));
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(xml.contains("<Priority>4</Priority>"));
        assert!(xml.contains("<Command>C:\\Tools\\puwbar.exe</Command>"));
        assert!(
            !xml.contains("<Delay>"),
            "taskbar must start before delayed startup apps"
        );
    }

    #[test]
    fn a_taskbar_with_a_high_xaml_thread_number_is_found() {
        let taskbar = |name: &str| if name == "VisualDiagConnection41" { 0 } else { NOT_FOUND };
        assert_eq!(open_first_connection(EXPLORER_XAML_THREADS, taskbar), Ok(()));
        assert_eq!(open_first_connection(HOST_XAML_THREADS, taskbar), Err(NOT_FOUND));

        const DENIED: i32 = 0x8007_0005u32 as i32;
        let refused = |name: &str| if name == "VisualDiagConnection2" { DENIED } else { NOT_FOUND };
        assert_eq!(open_first_connection(EXPLORER_XAML_THREADS, refused), Err(DENIED), "the telling error is kept");
    }

    #[test]
    fn a_failed_start_is_explained_in_every_language() {
        for lang in Lang::ALL {
            let t = lang.text();
            let failed = attach_error_text(t, NOT_FOUND, false);
            assert!(failed.contains("0x80070490") && !failed.contains('{'), "{lang:?}: {failed}");
            let other = attach_error_text(t, NOT_FOUND, true);
            assert!(other.contains("StartAllBack") && other.contains("ExplorerPatcher"), "{lang:?}: {other}");
            assert!(t.start_failed.contains("{reason}"), "{lang:?}: {}", t.start_failed);
        }
    }

    #[test]
    fn only_a_crash_after_a_while_starts_puwbar_again() {
        let long = RELAUNCH_MIN_UPTIME;
        assert!(should_relaunch(0xC000_0005, long));
        assert!(should_relaunch(0xC000_0409, long));
        assert!(!should_relaunch(0xC000_0005, Duration::from_secs(5)), "a crash at startup must not loop");
        assert!(!should_relaunch(1, long), "End task is the user's choice");
        assert!(!should_relaunch(0, long));
    }

    #[test]
    fn stop_event_closes_the_host_window() {
        unsafe {
            let stop = CreateEventW(null(), 1, 0, null());
            let hwnd = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!stop.is_null() && !hwnd.is_null());
            let listener = spawn_stop_listener(stop, hwnd);
            let mut msg: MSG = std::mem::zeroed();
            std::thread::sleep(Duration::from_millis(50));
            assert_eq!(PeekMessageW(&mut msg, hwnd, WM_CLOSE, WM_CLOSE, PM_REMOVE), 0);
            SetEvent(stop);
            listener.join().unwrap();
            assert_ne!(PeekMessageW(&mut msg, hwnd, WM_CLOSE, WM_CLOSE, PM_REMOVE), 0);
            DestroyWindow(hwnd);
            CloseHandle(stop);
        }
    }

    #[test]
    fn taskbar_style_and_glass_cfg_encode_and_parse() {
        assert_eq!(TaskbarStyle::from_u32(0), TaskbarStyle::FrostedGlass);
        assert_eq!(TaskbarStyle::from_u32(1), TaskbarStyle::CrystalClear);
        assert_eq!(TaskbarStyle::from_u32(2), TaskbarStyle::IconReflect);
        assert_eq!(TaskbarStyle::from_u32(3), TaskbarStyle::FlatFrosted);
        assert_eq!(TaskbarStyle::from_u32(4), TaskbarStyle::Clear);
        assert_eq!(TaskbarStyle::from_u32(5), TaskbarStyle::Windows11);
        assert_eq!(TaskbarStyle::from_u32(6), TaskbarStyle::LiquidGlass);
        assert_eq!(TaskbarStyle::from_u32(99), TaskbarStyle::FrostedGlass);
        assert_eq!(format_glass_cfg(SURF_ALL, TaskbarStyle::FrostedGlass, 0, 20, 35, 6, 12, 0, 0, 0), "ff:0:0:20:35:6:12:0:0:0");
        assert_eq!(
            format_glass_cfg(SURF_START_MENU | SURF_CALENDAR, TaskbarStyle::CrystalClear, 1, 0, 50, 0, 20, 1, 2, 3),
            "09:1:1:0:50:0:20:1:2:3"
        );
        assert_eq!(format_glass_cfg(SURF_SEARCH, TaskbarStyle::FrostedGlass, 0, 20, 35, 6, 12, 0, 0, 0), "80:0:0:20:35:6:12:0:0:0");
        assert_eq!(format_glass_cfg(0, TaskbarStyle::IconReflect, 2, 100, 100, 30, 30, 2, 1, 2), "00:2:2:100:100:30:30:2:1:2");
        assert_eq!(format_glass_cfg(SURF_ALL, TaskbarStyle::FlatFrosted, 9, 120, 150, 99, 99, 9, 9, 265), "ff:3:2:100:100:30:30:3:2:9");
        assert_eq!(format_glass_cfg(SURF_ALL, TaskbarStyle::Windows11, 0, 20, 35, 6, 12, 0, 0, 161), "ff:5:0:20:35:6:12:0:0:161");
    }

    #[test]
    fn session_lock_blocks_second_acquire_until_released() {
        let name = format!("Local\\PuwBar.LockTest.{}", std::process::id());
        unsafe {
            let first = match acquire_session_lock(&name) {
                SessionLock::Acquired(h) => h,
                _ => panic!("expected first acquire to succeed"),
            };
            assert!(matches!(
                acquire_session_lock(&name),
                SessionLock::AlreadyRunning
            ));
            CloseHandle(first);
            let third = match acquire_session_lock(&name) {
                SessionLock::Acquired(h) => h,
                _ => panic!("expected acquire after release to succeed"),
            };
            CloseHandle(third);
        }
    }
}
