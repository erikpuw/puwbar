#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod d2d;
mod install;
mod shortcut;

use autostart::{wide, AutostartOutcome};
use d2d::D2d;
use install::{
    current_install_dir, launch_installed_app, perform_install, perform_uninstall, remove_files,
    write_files, InstallOptions, APP_NAME, APP_VERSION, REMOVE_FILES_ARG, WRITE_FILES_ARG,
};
use std::{
    mem::size_of,
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND as WinHwnd;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName, FOS_FORCEFILESYSTEM,
    FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{
        Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE},
        Gdi::*,
    },
    System::{
        LibraryLoader::GetModuleHandleW,
        Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD},
    },
    UI::{
        Controls::{
            InitCommonControlsEx, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, WM_MOUSELEAVE,
        },
        HiDpi::{
            GetDpiForWindow, SetProcessDpiAwarenessContext,
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        },
        Input::KeyboardAndMouse::{
            EnableWindow, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
        },
        WindowsAndMessaging::*,
    },
};

const ID_EDIT_DIR: isize = 101;

const WIN_W: f32 = 540.0;
const WIN_H: f32 = 455.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Install,
    Uninstall,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Ready,
    Done,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Lang,
    Browse,
    Primary,
    Cancel,
    Check(usize),
}

type RectF = (f32, f32, f32, f32);

#[derive(Clone, Copy)]
struct Theme {
    dark: bool,
    bg: u32,
    card: u32,
    border: u32,
    border_hover: u32,
    text: u32,
    muted: u32,
    accent: u32,
    accent_hover: u32,
    accent_press: u32,
    ok: u32,
    err: u32,
    uac_bg: u32,
    uac_border: u32,
    uac_text: u32,
    btn_bg: u32,
    btn_hover: u32,
    btn_press: u32,
    btn_border: u32,
    edit_bg: u32,
}

/// Converts `0x00RRGGBB` to Win32 `COLORREF` (`0x00BBGGRR`) for the native EDIT control.
const fn to_colorref(hex: u32) -> u32 {
    let r = (hex >> 16) & 0xFF;
    let g = (hex >> 8) & 0xFF;
    let b = hex & 0xFF;
    r | (g << 8) | (b << 16)
}

fn theme_for(dark: bool) -> Theme {
    if dark {
        Theme {
            dark: true,
            bg: 0x18181B,
            card: 0x232328,
            border: 0x3F3F46,
            border_hover: 0x5A5A66,
            text: 0xF4F4F5,
            muted: 0xA1A1AA,
            accent: 0x3B82F6,
            accent_hover: 0x2563EB,
            accent_press: 0x1D4ED8,
            ok: 0x22C55E,
            err: 0xF87171,
            uac_bg: 0x1E293B,
            uac_border: 0x3B82F6,
            uac_text: 0xBFDBFE,
            btn_bg: 0x2E2E34,
            btn_hover: 0x3A3A42,
            btn_press: 0x45454F,
            btn_border: 0x4A4A52,
            edit_bg: 0x202025,
        }
    } else {
        Theme {
            dark: false,
            bg: 0xF5F5F7,
            card: 0xFFFFFF,
            border: 0xD4D4D8,
            border_hover: 0xA1A1AA,
            text: 0x18181B,
            muted: 0x64646E,
            accent: 0x2563EB,
            accent_hover: 0x1D4ED8,
            accent_press: 0x1E40AF,
            ok: 0x16A34A,
            err: 0xDC2626,
            uac_bg: 0xEFF6FF,
            uac_border: 0x93C5FD,
            uac_text: 0x1E3A8A,
            btn_bg: 0xFFFFFF,
            btn_hover: 0xF4F4F6,
            btn_press: 0xE4E4E8,
            btn_border: 0xC8C8D0,
            edit_bg: 0xFFFFFF,
        }
    }
}

struct AppState {
    mode: Mode,
    is_vi: bool,
    theme: Theme,
    dpi: i32,
    install_dir: String,
    create_start_menu: bool,
    create_desktop: bool,
    enable_startup_task: bool,
    launch_after_install: bool,
    status: Status,
    message: String,
    installed_exe: Option<PathBuf>,
    hwnd_edit: HWND,
    font_edit: HFONT,
    brush_edit: HBRUSH,
    d2d: D2d,
    hits: Vec<(RectF, Hit)>,
    hover: Option<Hit>,
    pressed: Option<Hit>,
    tracking: bool,
}

impl AppState {
    fn s(&self, px: i32) -> i32 {
        (px * self.dpi + 48) / 96
    }

    fn read_dir_from_edit(&mut self) {
        if self.hwnd_edit.is_null() {
            return;
        }
        unsafe {
            let mut buf = [0u16; 1024];
            let len = GetWindowTextW(self.hwnd_edit, buf.as_mut_ptr(), buf.len() as i32) as usize;
            let text = String::from_utf16_lossy(&buf[..len]).trim().to_owned();
            if !text.is_empty() {
                self.install_dir = text;
            }
        }
    }

    fn hit_at(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits
            .iter()
            .rev()
            .find(|((rx, ry, rw, rh), _)| x >= *rx && x < rx + rw && y >= *ry && y < ry + rh)
            .map(|(_, h)| *h)
    }

    fn run_primary(&mut self, hwnd: HWND) {
        if self.status == Status::Done {
            if self.mode == Mode::Install && self.launch_after_install {
                if let Some(ref exe) = self.installed_exe {
                    launch_installed_app(exe);
                }
            }
            unsafe {
                DestroyWindow(hwnd);
            }
            return;
        }

        self.read_dir_from_edit();
        match self.mode {
            Mode::Install => {
                let opts = InstallOptions {
                    install_dir: PathBuf::from(&self.install_dir),
                    create_start_menu: self.create_start_menu,
                    create_desktop: self.create_desktop,
                    enable_startup_task: self.enable_startup_task,
                };
                match perform_install(&opts) {
                    Ok(res) => {
                        self.installed_exe = Some(res.exe_path);
                        self.status = Status::Done;
                        self.message = match (res.autostart, self.is_vi) {
                            (AutostartOutcome::TaskSchedulerElevated, true) => format!(
                                "Đã cài đặt {APP_NAME} v{APP_VERSION}! Đã bật khởi động tức thì (Task Scheduler + UAC)."
                            ),
                            (AutostartOutcome::TaskSchedulerElevated, false) => format!(
                                "{APP_NAME} v{APP_VERSION} installed! Zero-delay Task Scheduler startup enabled."
                            ),
                            (AutostartOutcome::RegistryRunFallback, true) => format!(
                                "Đã cài đặt {APP_NAME} v{APP_VERSION}! (Từ chối UAC, đã dùng khởi động thường Registry Run.)"
                            ),
                            (AutostartOutcome::RegistryRunFallback, false) => format!(
                                "{APP_NAME} v{APP_VERSION} installed! (UAC declined, fell back to Registry Run.)"
                            ),
                            (AutostartOutcome::Disabled, true) => {
                                format!("Đã cài đặt thành công {APP_NAME} v{APP_VERSION}!")
                            }
                            (AutostartOutcome::Disabled, false) => {
                                format!("{APP_NAME} v{APP_VERSION} installed successfully!")
                            }
                        };
                    }
                    Err(err) => {
                        self.status = Status::Failed;
                        self.message = err;
                    }
                }
            }
            Mode::Uninstall => match perform_uninstall(&PathBuf::from(&self.install_dir)) {
                Ok(()) => {
                    self.status = Status::Done;
                    self.message = if self.is_vi {
                        "Đã gỡ cài đặt PuwBar và khôi phục taskbar gốc.".into()
                    } else {
                        "PuwBar has been uninstalled and the native taskbar restored.".into()
                    };
                }
                Err(err) => {
                    self.status = Status::Failed;
                    self.message = err;
                }
            },
        }
        unsafe {
            if !self.hwnd_edit.is_null() {
                EnableWindow(self.hwnd_edit, i32::from(self.status != Status::Done));
            }
            InvalidateRect(hwnd, null(), 0);
        }
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        unsafe {
            if !self.font_edit.is_null() {
                DeleteObject(self.font_edit);
            }
            if !self.brush_edit.is_null() {
                DeleteObject(self.brush_edit);
            }
        }
    }
}

fn detect_windows_dark_theme() -> bool {
    let subkey = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value = wide("AppsUseLightTheme");
    let mut light = 0u32;
    let mut bytes = size_of::<u32>() as u32;
    let ok = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut light).cast(),
            &mut bytes,
        ) == 0
    };
    if ok {
        light == 0
    } else {
        true
    }
}

unsafe fn pick_install_folder(owner: HWND, current: &str) -> Option<String> {
    let co_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
    let result = (|| -> Option<String> {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        let opts = dialog.GetOptions().ok()?;
        dialog
            .SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
            .ok()?;

        // Start in the current path (or its parent if PuwBar isn't created yet).
        let mut seed = PathBuf::from(current);
        if !seed.exists() {
            if let Some(p) = seed.parent() {
                seed = p.to_path_buf();
            }
        }
        if seed.exists() {
            let w = wide(&seed.display().to_string());
            if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(w.as_ptr()), None) {
                let _ = dialog.SetFolder(&item);
            }
        }

        dialog.Show(Some(WinHwnd(owner))).ok()?;
        let item = dialog.GetResult().ok()?;
        let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let picked = pwstr.to_string().ok();
        CoTaskMemFree(Some(pwstr.0.cast()));

        picked.map(|dir| {
            let mut pb = PathBuf::from(dir);
            let is_puwbar = pb
                .file_name()
                .map(|n| n.to_string_lossy().eq_ignore_ascii_case(APP_NAME))
                .unwrap_or(false);
            if !is_puwbar {
                pb.push(APP_NAME);
            }
            pb.display().to_string()
        })
    })();
    if co_ok {
        CoUninitialize();
    }
    result
}

unsafe fn make_edit_font(dpi: i32) -> HFONT {
    let height = -((10 * dpi + 36) / 72);
    let face = wide("Segoe UI");
    CreateFontW(
        height,
        0,
        0,
        0,
        FW_NORMAL as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        (DEFAULT_PITCH | FF_DONTCARE) as u32,
        face.as_ptr(),
    )
}

unsafe fn paint_window(hwnd: HWND, st: &mut AppState) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    BeginPaint(hwnd, &mut ps);
    let mut client: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut client);
    let px_w = (client.right - client.left).max(1) as u32;
    let px_h = (client.bottom - client.top).max(1) as u32;
    let dpi = st.dpi as f32;
    let w = px_w as f32 * 96.0 / dpi;
    let h = px_h as f32 * 96.0 / dpi;

    let pad = 22.0f32;
    let right = w - pad;
    let theme = st.theme;
    let mode = st.mode;
    let is_vi = st.is_vi;
    let status = st.status;
    let hover = st.hover;
    let pressed = st.pressed;
    let create_start_menu = st.create_start_menu;
    let create_desktop = st.create_desktop;
    let enable_startup_task = st.enable_startup_task;
    let launch_after_install = st.launch_after_install;
    let install_dir = st.install_dir.clone();
    let message = st.message.clone();

    let mut hits: Vec<(RectF, Hit)> = Vec::with_capacity(8);

    st.d2d.draw(WinHwnd(hwnd), px_w, px_h, dpi, |c| {
        c.clear(theme.bg);

        // Header title + subtitle
        let title = match (mode, is_vi) {
            (Mode::Install, true) => format!("Cài đặt {APP_NAME} v{APP_VERSION}"),
            (Mode::Install, false) => format!("Install {APP_NAME} v{APP_VERSION}"),
            (Mode::Uninstall, true) => format!("Gỡ cài đặt {APP_NAME} v{APP_VERSION}"),
            (Mode::Uninstall, false) => format!("Uninstall {APP_NAME} v{APP_VERSION}"),
        };
        c.text(pad, 15.0, right - pad - 54.0, 28.0, &title, 20.0, true, theme.text, 0);

        let subtitle = if is_vi {
            "Thanh taskbar kính mờ nổi cho Windows 11, cài đặt cố định vào máy"
        } else {
            "Floating frosted glass taskbar for Windows 11, per-user installation"
        };
        c.text(pad, 45.0, right - pad - 54.0, 20.0, subtitle, 12.0, false, theme.muted, 0);

        // Top-right language toggle button
        let lang_r = (right - 44.0, 18.0, 44.0, 28.0);
        let lang_bg = if pressed == Some(Hit::Lang) {
            theme.btn_press
        } else if hover == Some(Hit::Lang) {
            theme.btn_hover
        } else {
            theme.btn_bg
        };
        c.round_box(lang_r.0, lang_r.1, lang_r.2, lang_r.3, 7.0, lang_bg, theme.btn_border);
        c.text(
            lang_r.0,
            lang_r.1,
            lang_r.2,
            lang_r.3,
            if is_vi { "EN" } else { "VI" },
            13.0,
            false,
            theme.text,
            1,
        );
        hits.push((lang_r, Hit::Lang));

        // Separator
        c.line(pad, 74.5, right, 74.5, theme.border, 1.0);

        let mut y = 86.0f32;
        match mode {
            Mode::Install => {
                let dir_label = if is_vi {
                    "Thư mục cài đặt:"
                } else {
                    "Install location:"
                };
                c.text(pad, y, right - pad, 20.0, dir_label, 13.0, true, theme.text, 0);

                // Smooth Direct2D rounded frame around the editable path box + Browse button
                let browse_w = 82.0f32;
                let gap = 8.0f32;
                let edit_w = right - pad - browse_w - gap;
                c.round_box(pad, y + 24.0, edit_w, 30.0, 6.0, theme.edit_bg, theme.border);

                let browse_r = (pad + edit_w + gap, y + 24.0, browse_w, 30.0);
                let disabled_browse = status == Status::Done;
                let b_bg = if disabled_browse {
                    theme.card
                } else if pressed == Some(Hit::Browse) {
                    theme.btn_press
                } else if hover == Some(Hit::Browse) {
                    theme.btn_hover
                } else {
                    theme.btn_bg
                };
                c.round_box(
                    browse_r.0,
                    browse_r.1,
                    browse_r.2,
                    browse_r.3,
                    6.0,
                    b_bg,
                    theme.btn_border,
                );
                c.text(
                    browse_r.0,
                    browse_r.1,
                    browse_r.2,
                    browse_r.3,
                    if is_vi { "Chọn..." } else { "Browse..." },
                    12.5,
                    false,
                    if disabled_browse { theme.muted } else { theme.text },
                    1,
                );
                if !disabled_browse {
                    hits.push((browse_r, Hit::Browse));
                }
                y += 66.0;

                let disabled = status == Status::Done;
                let labels = if is_vi {
                    [
                        "Tạo shortcut trong Start Menu",
                        "Tạo shortcut ngoài Desktop",
                        "Chạy cùng Windows khi đăng nhập (xin quyền Quản trị viên UAC)",
                        "Mở PuwBar ngay sau khi cài xong",
                    ]
                } else {
                    [
                        "Create Start Menu shortcut",
                        "Create Desktop shortcut",
                        "Start with Windows at logon (requests Administrator UAC)",
                        "Launch PuwBar after installation",
                    ]
                };
                let checked = [
                    create_start_menu,
                    create_desktop,
                    enable_startup_task,
                    launch_after_install,
                ];

                let mut draw_cb = |idx: usize, row_y: f32| {
                    let row = (pad, row_y, right - pad, 24.0);
                    let box_sz = 18.0f32;
                    let bx = row.0;
                    let by = row.1 + (row.3 - box_sz) * 0.5;
                    let is_hot = !disabled && hover == Some(Hit::Check(idx));
                    let (fill, border) = if checked[idx] {
                        (
                            if is_hot { theme.accent_hover } else { theme.accent },
                            if is_hot { theme.accent_hover } else { theme.accent },
                        )
                    } else {
                        (
                            theme.card,
                            if is_hot { theme.border_hover } else { theme.border },
                        )
                    };
                    c.round_box(bx, by, box_sz, box_sz, 5.0, fill, border);
                    if checked[idx] {
                        c.checkmark(bx, by, box_sz, 0xFFFFFF);
                    }
                    c.text(
                        bx + box_sz + 9.0,
                        row.1,
                        row.2 - box_sz - 9.0,
                        row.3,
                        labels[idx],
                        13.0,
                        false,
                        if disabled { theme.muted } else { theme.text },
                        0,
                    );
                    if !disabled {
                        hits.push((row, Hit::Check(idx)));
                    }
                };

                for i in 0..3 {
                    draw_cb(i, y);
                    y += 28.0;
                }

                if enable_startup_task {
                    y += 2.0;
                    let box_h = 60.0f32;
                    c.round_box(pad, y, right - pad, box_h, 8.0, theme.uac_bg, theme.uac_border);
                    let uac_note = if is_vi {
                        "Windows sẽ hiện hộp thoại UAC xin quyền Quản trị viên để đăng ký tác vụ khởi động tức thì (Task Scheduler, độ trễ 0 giây). Nếu từ chối UAC, PuwBar sẽ tự chuyển sang khởi động thường (Registry Run)."
                    } else {
                        "Windows will show a UAC prompt to register a zero-delay Task Scheduler logon task (HighestAvailable). If declined, PuwBar falls back to standard Registry Run."
                    };
                    c.text(pad + 10.0, y + 7.0, right - pad - 20.0, box_h - 12.0, uac_note, 11.5, false, theme.uac_text, 2);
                    y += box_h + 6.0;
                }

                draw_cb(3, y);
                y += 30.0;
            }
            Mode::Uninstall => {
                let desc = if is_vi {
                    format!(
                        "Gỡ cài đặt sẽ dừng PuwBar (khôi phục taskbar gốc Windows 11), xóa tác vụ khởi động cùng Windows (có thể hỏi UAC), xóa shortcut và thư mục:\n\n{install_dir}"
                    )
                } else {
                    format!(
                        "Uninstalling will stop PuwBar (restoring the native Windows 11 taskbar), remove startup tasks (may prompt UAC), shortcuts, and:\n\n{install_dir}"
                    )
                };
                c.text(pad, y + 4.0, right - pad, 110.0, &desc, 13.0, false, theme.text, 2);
                y += 120.0;
            }
        }

        // Official source notice
        let notice = if is_vi {
            "Bản cài đặt chưa có chữ ký số (Unsigned) · Chỉ tải từ github.com/erikpuw/puwbar"
        } else {
            "Unsigned installer build · Download only from github.com/erikpuw/puwbar"
        };
        c.text(pad, y, right - pad, 18.0, notice, 11.5, false, theme.muted, 0);
        y += 22.0;

        // Status message
        if !message.is_empty() {
            let color = match status {
                Status::Done => theme.ok,
                Status::Failed => theme.err,
                Status::Ready => theme.accent,
            };
            c.text(pad, y, right - pad, (h - 58.0 - y).max(20.0), &message, 12.5, true, color, 2);
        }

        // Bottom buttons
        let btn_h = 34.0f32;
        let btn_y = h - pad - btn_h;
        let cancel_w = 92.0f32;
        let primary_w = 138.0f32;

        if status != Status::Done {
            let cancel_r = (right - cancel_w, btn_y, cancel_w, btn_h);
            let c_bg = if pressed == Some(Hit::Cancel) {
                theme.btn_press
            } else if hover == Some(Hit::Cancel) {
                theme.btn_hover
            } else {
                theme.btn_bg
            };
            c.round_box(cancel_r.0, cancel_r.1, cancel_r.2, cancel_r.3, 7.0, c_bg, theme.btn_border);
            c.text(
                cancel_r.0,
                cancel_r.1,
                cancel_r.2,
                cancel_r.3,
                if is_vi { "Đóng" } else { "Cancel" },
                13.0,
                false,
                theme.text,
                1,
            );
            hits.push((cancel_r, Hit::Cancel));
        }

        let primary_x = if status == Status::Done {
            right - primary_w
        } else {
            right - cancel_w - 10.0 - primary_w
        };
        let primary_r = (primary_x, btn_y, primary_w, btn_h);
        let p_bg = if pressed == Some(Hit::Primary) {
            theme.accent_press
        } else if hover == Some(Hit::Primary) {
            theme.accent_hover
        } else {
            theme.accent
        };
        let primary_txt = if status == Status::Done {
            if is_vi { "Hoàn tất" } else { "Finish" }
        } else {
            match (mode, is_vi, enable_startup_task) {
                (Mode::Install, true, true) => "Cài đặt (UAC)",
                (Mode::Install, true, false) => "Cài đặt",
                (Mode::Install, false, true) => "Install (UAC)",
                (Mode::Install, false, false) => "Install",
                (Mode::Uninstall, true, _) => "Gỡ cài đặt",
                (Mode::Uninstall, false, _) => "Uninstall",
            }
        };
        c.round_box(primary_r.0, primary_r.1, primary_r.2, primary_r.3, 7.0, p_bg, p_bg);
        c.text(
            primary_r.0,
            primary_r.1,
            primary_r.2,
            primary_r.3,
            primary_txt,
            13.0,
            true,
            0xFFFFFF,
            1,
        );
        hits.push((primary_r, Hit::Primary));
    });

    st.hits = hits;
    EndPaint(hwnd, &ps);
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *ptr;

    match msg {
        WM_CREATE => {
            let dark_val: i32 = i32::from(st.theme.dark);
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                (&raw const dark_val).cast(),
                size_of::<i32>() as u32,
            );

            let inst = GetModuleHandleW(null());
            let pad = st.s(22);
            let mut client: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut client);
            let right = client.right - pad;

            if st.mode == Mode::Install {
                let inset_x = st.s(9);
                let inset_y = st.s(6);
                let browse_total = st.s(90);
                st.hwnd_edit = CreateWindowExW(
                    0,
                    wide("EDIT").as_ptr(),
                    wide(&st.install_dir).as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                    pad + inset_x,
                    st.s(110) + inset_y,
                    (right - pad - browse_total) - inset_x * 2,
                    st.s(30) - inset_y * 2,
                    hwnd,
                    ID_EDIT_DIR as HMENU,
                    inst,
                    null(),
                );
                SendMessageW(st.hwnd_edit, WM_SETFONT, st.font_edit as WPARAM, 1);
            }
            0
        }
        WM_PAINT => {
            paint_window(hwnd, st);
            0
        }
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT => {
            let hdc = wparam as HDC;
            SetTextColor(hdc, to_colorref(st.theme.text));
            SetBkColor(hdc, to_colorref(st.theme.edit_bg));
            st.brush_edit as isize
        }
        WM_MOUSEMOVE => {
            if !st.tracking {
                st.tracking = true;
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
            }
            let k = st.dpi as f32 / 96.0;
            let x = (lparam & 0xFFFF) as i16 as f32 / k;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as f32 / k;
            let next = st.hit_at(x, y);
            if next != st.hover {
                st.hover = next;
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_MOUSELEAVE => {
            st.tracking = false;
            if st.hover.is_some() || st.pressed.is_some() {
                st.hover = None;
                st.pressed = None;
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_SETCURSOR => {
            if (lparam & 0xFFFF) as u32 == HTCLIENT && st.hover.is_some() {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            let k = st.dpi as f32 / 96.0;
            let x = (lparam & 0xFFFF) as i16 as f32 / k;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as f32 / k;
            st.pressed = st.hit_at(x, y);
            if st.pressed.is_some() {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            let k = st.dpi as f32 / 96.0;
            let x = (lparam & 0xFFFF) as i16 as f32 / k;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as f32 / k;
            let target = st.hit_at(x, y);
            let was = st.pressed.take();
            if was.is_some() && was == target {
                match target {
                    Some(Hit::Lang) => {
                        st.is_vi = !st.is_vi;
                        InvalidateRect(hwnd, null(), 0);
                    }
                    Some(Hit::Browse) if st.mode == Mode::Install && st.status != Status::Done => {
                        st.read_dir_from_edit();
                        if let Some(new_dir) = pick_install_folder(hwnd, &st.install_dir) {
                            st.install_dir = new_dir;
                            if !st.hwnd_edit.is_null() {
                                let w = wide(&st.install_dir);
                                SetWindowTextW(st.hwnd_edit, w.as_ptr());
                            }
                        }
                        InvalidateRect(hwnd, null(), 0);
                    }
                    Some(Hit::Primary) => {
                        st.run_primary(hwnd);
                    }
                    Some(Hit::Cancel) => {
                        DestroyWindow(hwnd);
                    }
                    Some(Hit::Check(i)) if st.mode == Mode::Install && st.status != Status::Done => {
                        match i {
                            0 => st.create_start_menu = !st.create_start_menu,
                            1 => st.create_desktop = !st.create_desktop,
                            2 => st.enable_startup_task = !st.enable_startup_task,
                            3 => st.launch_after_install = !st.launch_after_install,
                            _ => {}
                        }
                        InvalidateRect(hwnd, null(), 0);
                    }
                    _ => {}
                }
            } else if was.is_some() {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let [_, step, dir] = args.as_slice() {
        let dir = PathBuf::from(dir);
        let result = match step.as_str() {
            WRITE_FILES_ARG => Some(write_files(&dir)),
            REMOVE_FILES_ARG => Some(remove_files(&dir)),
            _ => None,
        };
        if let Some(result) = result {
            std::process::exit(i32::from(result.is_err()));
        }
    }
    let self_is_uninstaller = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()))
        .map(|n| n.contains("uninstall"))
        .unwrap_or(false);

    if args.iter().any(|a| a == "--silent-install" || a == "/S") {
        let opts = InstallOptions {
            install_dir: current_install_dir(),
            create_start_menu: true,
            create_desktop: false,
            enable_startup_task: true,
        };
        let _ = perform_install(&opts);
        return;
    }
    if args.iter().any(|a| a == "--silent-uninstall") {
        let dir = current_install_dir();
        let _ = perform_uninstall(&dir);
        return;
    }

    let mode = if self_is_uninstaller || args.iter().any(|a| a == "--uninstall") {
        Mode::Uninstall
    } else {
        Mode::Install
    };

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let icc = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES,
        };
        InitCommonControlsEx(&icc);

        let Ok(d2d) = D2d::new() else {
            return;
        };

        let inst = GetModuleHandleW(null());
        let class_name = wide("PuwBarSetupWindow");
        let icon = LoadImageW(
            inst,
            std::ptr::without_provenance::<u16>(1),
            IMAGE_ICON,
            GetSystemMetrics(SM_CXICON),
            GetSystemMetrics(SM_CYICON),
            LR_SHARED,
        ) as HICON;
        let icon_sm = LoadImageW(
            inst,
            std::ptr::without_provenance::<u16>(1),
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_SHARED,
        ) as HICON;

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: inst,
            hIcon: icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: icon_sm,
        };
        RegisterClassExW(&wc);

        let theme = theme_for(detect_windows_dark_theme());
        let desktop_dpi = GetDpiForWindow(GetDesktopWindow()) as i32;
        let dpi = if desktop_dpi > 0 { desktop_dpi } else { 96 };

        let scale = |px: f32| ((px * dpi as f32) / 96.0).round() as i32;
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: scale(WIN_W),
            bottom: scale(WIN_H),
        };
        AdjustWindowRectEx(&mut rc, style, 0, 0);
        let full_w = rc.right - rc.left;
        let full_h = rc.bottom - rc.top;

        let mut work = RECT {
            left: 0,
            top: 0,
            right: GetSystemMetrics(SM_CXSCREEN),
            bottom: GetSystemMetrics(SM_CYSCREEN),
        };
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0);
        let x = work.left + ((work.right - work.left) - full_w) / 2;
        let y = work.top + ((work.bottom - work.top) - full_h) / 2;

        let mut state = Box::new(AppState {
            mode,
            is_vi: true,
            theme,
            dpi,
            install_dir: current_install_dir().display().to_string(),
            create_start_menu: true,
            create_desktop: false,
            enable_startup_task: true,
            launch_after_install: true,
            status: Status::Ready,
            message: String::new(),
            installed_exe: None,
            hwnd_edit: null_mut(),
            font_edit: make_edit_font(dpi),
            brush_edit: CreateSolidBrush(to_colorref(theme.edit_bg)),
            d2d,
            hits: Vec::new(),
            hover: None,
            pressed: None,
            tracking: false,
        });

        let title = wide(&format!("{APP_NAME} v{APP_VERSION} Setup"));
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            style,
            x,
            y,
            full_w,
            full_h,
            null_mut(),
            null_mut(),
            inst,
            (&raw mut *state).cast(),
        );

        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
