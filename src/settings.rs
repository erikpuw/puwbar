//! Settings window: a dark, rounded, custom-drawn panel with a side navigation (GDI+), opened by a left click on
//! the tray icon. Every change goes through the same `tap::apply_*` functions the tray menu uses.

use crate::{
    desktop::wide,
    gfx::{color, Gfx},
    lang::Lang,
    tap,
    text::{self, Text},
    widget,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    ptr::{null, null_mut},
    time::Instant,
};
use windows::core::{w, PCWSTR};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows_numerics::{Matrix3x2, Vector2};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{
        Dwm::DwmSetWindowAttribute,
        Gdi::{
            CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetMonitorInfoW, InvalidateRect,
            MonitorFromPoint, ScreenToClient, ValidateRect, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS,
            MONITORINFO, MONITOR_DEFAULTTONEAREST,
        },
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::WM_MOUSELEAVE,
        HiDpi::{
            GetDpiForMonitor, GetDpiForWindow, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            MDT_EFFECTIVE_DPI,
        },
        Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE},
        Shell::ShellExecuteW,
        WindowsAndMessaging::*,
    },
};

const W: f32 = 760.0;
const H: f32 = 560.0;
const NAV_W: f32 = 212.0;
const DRAG_H: f32 = 44.0;
const RADIUS: f32 = 16.0;
/// Screen y where the scrolling body starts, just under the title block.
const BODY_TOP: f32 = 108.0;
/// Bottom edge (page coordinates) of each page's content, in page order; a page scrolls only when it reaches past the window.
const PAGE_BOTTOM: [f32; 6] = [422.0, 924.0, 761.0, 700.0, 340.0, 494.0];

fn max_scroll(page: u8) -> f32 {
    (PAGE_BOTTOM[(page as usize).min(PAGE_BOTTOM.len() - 1)] - (H - 12.0)).max(0.0)
}

/// Length of the scrollbar, which runs beside the scrolling body only, below the title and the close button.
const BAR_H: f32 = H - 12.0 - BODY_TOP;
/// Width of the strip along the window edge that takes the mouse for the thin scrollbar.
const BAR_HIT_W: f32 = 18.0;

/// Screen y and height of the scrollbar thumb, on a page that scrolls.
fn scroll_thumb(page: u8, scroll: f32) -> (f32, f32) {
    let (max, view) = (max_scroll(page), H - BODY_TOP);
    let height = BAR_H * view / (view + max);
    (BODY_TOP + scroll / max * (BAR_H - height), height)
}

/// The scroll offset that puts the top of the thumb at screen y `top`.
fn scroll_from_thumb(page: u8, top: f32) -> f32 {
    let (_, height) = scroll_thumb(page, 0.0);
    ((top - BODY_TOP) / (BAR_H - height)).clamp(0.0, 1.0) * max_scroll(page)
}
const PAD: f32 = 30.0;
const CX: f32 = NAV_W + PAD;
const CW: f32 = W - CX - PAD;
/// Left edge and width of the language button and its list.
const LANG_W: f32 = 160.0;
const LANG_X: f32 = CX + CW - 16.0 - LANG_W;

// The window sits on the DWM acrylic backdrop, so every fill is a translucent veil over it.
const BG: u32 = 0xC20E0E12;
const NAV: u32 = 0x0AFFFFFF;
const CARD: u32 = 0x0FFFFFFF;
const CARD_HOT: u32 = 0x1AFFFFFF;
const LINE: u32 = 0x14FFFFFF;
const TEXT: u32 = 0xFFF5F6F8;
const MUTED: u32 = 0x99FFFFFF;
const ACCENT: u32 = 0xFF33D649;
const ACCENT_SOFT: u32 = 0x2033D649;
const OFF: u32 = 0x66787880;
const DANGER: u32 = 0xFFFF6B6B;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Act {
    Nav(u8),
    Style(u32),
    Surface(u32),
    TaskbarTheme(u32),
    PopupTheme(u32),
    TaskbarTint,
    PopupTint,
    TaskbarBlur,
    PopupBlur,
    TrayLayout(u32),
    Widget(u32),
    WidgetStyle(u32),
    InteractiveGlass,
    Autostart,
    /// Opens or closes the language list.
    LangList,
    Lang(Lang),
    Scrollbar,
    Reapply,
    Exit,
    Close,
    Github,
    Donate,
}

type R = (f32, f32, f32, f32);

struct State {
    hwnd: HWND,
    owner: HWND,
    page: u8,
    hover: Option<Act>,
    hits: Vec<(R, Act)>,
    prefs: tap::Prefs,
    tracking: bool,
    lang_open: bool,
    scroll: f32,
    /// Animated values keyed by (element, channel): current and target, 0..1. Channel 0 hover, 1 selected/on.
    anims: HashMap<(Act, u8), (f32, f32)>,
    last_tick: Instant,
    /// When the current page was entered, for the fade and slide.
    page_start: Instant,
    /// Windows' "animation effects" setting is off: jump straight to the end state.
    reduce: bool,
    /// Active slider drag: (action, track_left, track_width).
    dragging: Option<(Act, f32, f32)>,
    /// Active scrollbar drag: how far below the top of the thumb the mouse holds it.
    thumb_grab: Option<f32>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static GFX: RefCell<Option<Gfx>> = const { RefCell::new(None) };
}

/// Closes the settings window if it is currently open.
pub fn close() {
    unsafe {
        let existing = STATE.with(|s| s.borrow().as_ref().map(|st| st.hwnd));
        if let Some(hwnd) = existing {
            DestroyWindow(hwnd);
        }
    }
}

/// Opens the window, or brings the existing one to the front.
pub fn open(owner: HWND) {
    unsafe {
        let existing = STATE.with(|s| s.borrow().as_ref().map(|st| st.hwnd));
        if let Some(hwnd) = existing {
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            return;
        }
        let hinst = GetModuleHandleW(null());
        let class = wide("PuwBarSettings");
        let mut wc: WNDCLASSEXW = std::mem::zeroed();
        wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        wc.style = CS_HREDRAW | CS_VREDRAW;
        wc.lpfnWndProc = Some(proc);
        wc.hInstance = hinst;
        wc.hIcon = LoadImageW(hinst, 1 as _, IMAGE_ICON, 0, 0, LR_DEFAULTSIZE | LR_SHARED);
        wc.hIconSm = LoadImageW(hinst, 1 as _, IMAGE_ICON, 16, 16, LR_SHARED);
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.lpszClassName = class.as_ptr();
        RegisterClassExW(&wc);

        // The window is per-monitor DPI aware even though the tray process is not, so it stays sharp.
        let old = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut cursor = POINT { x: 0, y: 0 };
        GetCursorPos(&mut cursor);
        let mon = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(mon, &mut mi);
        let (mut dx, mut dy) = (96u32, 96u32);
        if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) != 0 || dx < 96 {
            dx = 96;
        }
        let k = dx as f32 / 96.0;
        let (w, h) = ((W * k) as i32, (H * k) as i32);
        let x = mi.rcWork.left + (mi.rcWork.right - mi.rcWork.left - w) / 2;
        let y = mi.rcWork.top + (mi.rcWork.bottom - mi.rcWork.top - h) / 2;
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_NOREDIRECTIONBITMAP,
            class.as_ptr(),
            wide("PuwBar").as_ptr(),
            WS_POPUP | WS_MINIMIZEBOX,
            x,
            y,
            w,
            h,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        // Stay DPI aware until the window is fully set up: a region or size set from an unaware thread gets scaled again.
        if hwnd.is_null() {
            SetThreadDpiAwarenessContext(old);
            return;
        }
        // The window region below makes the corners; keep DWM from rounding them a second time (33, DWMWCP_DONOTROUND = 1).
        let round: i32 = 1;
        DwmSetWindowAttribute(hwnd, 33, (&round as *const i32).cast(), 4);
        // Dark frame (DWMWA_USE_IMMERSIVE_DARK_MODE = 20) on a transient acrylic backdrop (DWMWA_SYSTEMBACKDROP_TYPE = 38, 3).
        let on: i32 = 1;
        DwmSetWindowAttribute(hwnd, 20, (&on as *const i32).cast(), 4);
        let gfx = match Gfx::new(windows::Win32::Foundation::HWND(hwnd as _), w, h, RADIUS * k, icon_pixels()) {
            Ok(g) => g,
            Err(_) => {
                DestroyWindow(hwnd);
                SetThreadDpiAwarenessContext(old);
                return;
            }
        };
        GFX.with(|g| *g.borrow_mut() = Some(gfx));
        STATE.with(|s| {
            *s.borrow_mut() = Some(State {
                hwnd,
                owner,
                page: 0,
                hover: None,
                hits: Vec::new(),
                prefs: tap::prefs(),
                tracking: false,
                lang_open: false,
                scroll: 0.0,
                anims: HashMap::new(),
                last_tick: Instant::now(),
                page_start: Instant::now(),
                reduce: !animations_enabled(),
                dragging: None,
                thumb_grab: None,
            })
        });
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        frame(hwnd);
        SetThreadDpiAwarenessContext(old);
    }
}

fn xy(l: LPARAM, k: f32) -> (f32, f32) {
    ((l & 0xffff) as i16 as f32 / k, ((l >> 16) & 0xffff) as i16 as f32 / k)
}

fn hit_rect_at(x: f32, y: f32) -> Option<(R, Act)> {
    STATE.with(|s| {
        s.borrow()
            .as_ref()
            .and_then(|st| st.hits.iter().rev().find(|(r, _)| inside(*r, x, y)).copied())
    })
}

fn hit_at(x: f32, y: f32) -> Option<Act> {
    hit_rect_at(x, y).map(|(_, a)| a)
}

unsafe fn update_slider_drag(hwnd: HWND, x: f32, commit: bool) -> bool {
    let mut active = None;
    with_state(|st| active = st.dragging);
    let Some((act, left, width)) = active else {
        return false;
    };
    let frac = ((x - left) / width.max(1.0)).clamp(0.0, 1.0);
    let max_val = match act {
        Act::TaskbarBlur | Act::PopupBlur => 30.0,
        _ => 100.0,
    };
    let val = (frac * max_val).round() as u32;
    let mut changed = false;
    with_state(|st| match act {
        Act::TaskbarTint if st.prefs.taskbar_tint != val => {
            st.prefs.taskbar_tint = val;
            changed = true;
        }
        Act::PopupTint if st.prefs.popup_tint != val => {
            st.prefs.popup_tint = val;
            changed = true;
        }
        Act::TaskbarBlur if st.prefs.taskbar_blur != val => {
            st.prefs.taskbar_blur = val;
            changed = true;
        }
        Act::PopupBlur if st.prefs.popup_blur != val => {
            st.prefs.popup_blur = val;
            changed = true;
        }
        _ => {}
    });
    if changed || commit {
        match act {
            Act::TaskbarTint => tap::apply_taskbar_tint(val),
            Act::PopupTint => tap::apply_popup_tint(val),
            Act::TaskbarBlur => tap::apply_taskbar_blur(val),
            Act::PopupBlur => tap::apply_popup_blur(val),
            _ => {}
        }
        InvalidateRect(hwnd, null(), 0);
    }
    true
}

/// Scrolls the page with the mouse while the scrollbar is held.
unsafe fn update_scroll_drag(hwnd: HWND, y: f32) -> bool {
    let mut held = false;
    with_state(|st| {
        if let Some(grab) = st.thumb_grab {
            held = true;
            st.scroll = scroll_from_thumb(st.page, y - grab);
        }
    });
    if held {
        InvalidateRect(hwnd, null(), 0);
    }
    held
}

fn with_state(f: impl FnOnce(&mut State)) {
    STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            f(st);
        }
    });
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            frame(hwnd);
            return 0;
        }
        WM_TIMER if w == FRAME_TIMER => {
            frame(hwnd);
            return 0;
        }
        WM_NCHITTEST => {
            let mut pt = POINT { x: (l & 0xffff) as i16 as i32, y: ((l >> 16) & 0xffff) as i16 as i32 };
            ScreenToClient(hwnd, &mut pt);
            let k = GetDpiForWindow(hwnd) as f32 / 96.0;
            let (x, y) = (pt.x as f32 / k, pt.y as f32 / k);
            // Top strip drags the window, except where the close button sits.
            if y < DRAG_H && x < W - 56.0 {
                return HTCAPTION as LRESULT;
            }
            return HTCLIENT as LRESULT;
        }
        WM_MOUSEMOVE => {
            let k = GetDpiForWindow(hwnd) as f32 / 96.0;
            let (x, y) = xy(l, k);
            if update_slider_drag(hwnd, x, false) || update_scroll_drag(hwnd, y) {
                return 0;
            }
            let hot = hit_at(x, y);
            let mut changed = false;
            with_state(|st| {
                if !st.tracking {
                    st.tracking = true;
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut t);
                }
                if st.hover != hot {
                    st.hover = hot;
                    changed = true;
                }
            });
            if changed {
                InvalidateRect(hwnd, null(), 0);
            }
            return 0;
        }
        WM_MOUSELEAVE => {
            with_state(|st| {
                st.tracking = false;
                st.hover = None;
            });
            InvalidateRect(hwnd, null(), 0);
            return 0;
        }
        WM_LBUTTONDOWN => {
            let k = GetDpiForWindow(hwnd) as f32 / 96.0;
            let (x, y) = xy(l, k);
            if let Some((r, act)) = hit_rect_at(x, y) {
                if matches!(act, Act::TaskbarTint | Act::PopupTint | Act::TaskbarBlur | Act::PopupBlur) {
                    SetCapture(hwnd);
                    with_state(|st| st.dragging = Some((act, r.0 + 8.0, (r.2 - 16.0).max(1.0))));
                    update_slider_drag(hwnd, x, true);
                    return 0;
                }
                if act == Act::Scrollbar {
                    SetCapture(hwnd);
                    with_state(|st| {
                        let (top, height) = scroll_thumb(st.page, st.scroll);
                        // A press beside the thumb brings its middle under the mouse.
                        let on_thumb = y >= top && y < top + height;
                        st.thumb_grab = Some(if on_thumb { y - top } else { height / 2.0 });
                    });
                    update_scroll_drag(hwnd, y);
                    return 0;
                }
                ReleaseCapture();
                run(hwnd, act);
            }
            return 0;
        }
        WM_LBUTTONUP => {
            let k = GetDpiForWindow(hwnd) as f32 / 96.0;
            let (x, _) = xy(l, k);
            update_slider_drag(hwnd, x, true);
            ReleaseCapture();
            return 0;
        }
        // The button came up, or another window took the mouse mid-drag.
        WM_CAPTURECHANGED => {
            with_state(|st| {
                st.dragging = None;
                st.thumb_grab = None;
            });
            return 0;
        }
        WM_MOUSEWHEEL => {
            let notches = ((w >> 16) & 0xffff) as i16 as f32 / 120.0;
            with_state(|st| {
                let max = max_scroll(st.page);
                st.scroll = (st.scroll - notches * 48.0).clamp(0.0, max);
            });
            InvalidateRect(hwnd, null(), 0);
            return 0;
        }
        WM_KEYDOWN if w == VK_ESCAPE as usize => {
            let mut list_was_open = false;
            with_state(|st| list_was_open = std::mem::take(&mut st.lang_open));
            if list_was_open {
                InvalidateRect(hwnd, null(), 0);
            } else {
                DestroyWindow(hwnd);
            }
            return 0;
        }
        WM_ACTIVATE if (w & 0xffff) != 0 => {
            // Autostart is changed through an elevated task, so re-read everything when the window is reached again.
            with_state(|st| st.prefs = tap::prefs());
            InvalidateRect(hwnd, null(), 0);
        }
        WM_ACTIVATE => {
            with_state(|st| st.lang_open = false);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_DESTROY => {
            STATE.with(|s| *s.borrow_mut() = None);
            GFX.with(|g| *g.borrow_mut() = None);
            tap::trim_memory();
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, w, l)
}

fn inside(r: R, x: f32, y: f32) -> bool {
    x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
}

unsafe fn run(hwnd: HWND, act: Act) {
    match act {
        Act::Close => {
            DestroyWindow(hwnd);
            return;
        }
        Act::Exit => {
            DestroyWindow(hwnd);
            tap::quit();
            return;
        }
        Act::Nav(p) => with_state(|st| {
            st.page = p;
            st.scroll = 0.0;
            st.page_start = Instant::now();
        }),
        Act::Style(v) => {
            tap::apply_style(v);
            with_state(|st| st.prefs.style = v);
        }
        Act::Surface(bit) => {
            tap::toggle_surface(bit);
            with_state(|st| st.prefs.surfaces ^= bit);
        }
        Act::TaskbarTheme(t) => {
            tap::apply_theme(t);
            with_state(|st| st.prefs.theme = t);
        }
        Act::PopupTheme(t) => {
            tap::apply_popup_theme(t);
            with_state(|st| st.prefs.popup_theme = t);
        }
        Act::TaskbarTint | Act::PopupTint | Act::TaskbarBlur | Act::PopupBlur | Act::Scrollbar => {}
        Act::TrayLayout(bit) => {
            let mut next = None;
            with_state(|st| next = Some(st.prefs.tray_layout ^ bit));
            if let Some(next) = next {
                tap::apply_tray_layout(next);
                with_state(|st| st.prefs.tray_layout = next);
            }
        }
        Act::Widget(bit) => {
            let mut next = None;
            with_state(|st| next = Some(st.prefs.widgets ^ bit));
            if let Some(next) = next {
                tap::apply_widgets(next);
                with_state(|st| st.prefs.widgets = next);
            }
        }
        Act::WidgetStyle(mode) => {
            let mut next = None;
            with_state(|st| {
                next = Some((st.prefs.widgets & !widget::STYLE_MASK) | ((mode.min(3)) << 6));
            });
            if let Some(next) = next {
                tap::apply_widgets(next);
                with_state(|st| st.prefs.widgets = next);
            }
        }
        Act::InteractiveGlass => {
            let mut next = None;
            with_state(|st| next = Some(!st.prefs.interactive_glass));
            if let Some(next) = next {
                tap::apply_interactive_glass(next);
                with_state(|st| st.prefs.interactive_glass = next);
            }
        }
        Act::Autostart => {
            let mut next = None;
            with_state(|st| next = Some(!st.prefs.autostart));
            if let Some(next) = next {
                tap::apply_autostart(next);
                with_state(|st| st.prefs.autostart = next);
            }
        }
        Act::LangList => with_state(|st| st.lang_open = !st.lang_open),
        Act::Lang(lang) => {
            let mut owner = null_mut();
            with_state(|st| {
                st.lang_open = false;
                st.prefs.lang = lang;
                owner = st.owner;
            });
            tap::apply_language(owner, lang);
        }
        Act::Reapply => tap::reapply(),
        Act::Github => {
            ShellExecuteW(null_mut(), wide("open").as_ptr(), wide("https://github.com/erikpuw/puwbar").as_ptr(), null(), null(), SW_SHOWNORMAL);
        }
        Act::Donate => {
            ShellExecuteW(null_mut(), wide("open").as_ptr(), wide("https://paypal.me/erikpuw").as_ptr(), null(), null(), SW_SHOWNORMAL);
        }
    }
    InvalidateRect(hwnd, null(), 0);
}

// ---------------------------------------------------------------- painting

struct Pen<'a> {
    g: &'a Gfx,
    k: f32,
    hits: Vec<(R, Act)>,
    hover: Option<Act>,
    lang: Lang,
    lang_open: bool,
    s: &'static Text,
    /// Vertical shift of everything drawn from now on (page scroll and the title offset), so hit areas follow.
    dy: f32,
    /// Hit areas above this screen y are cut off (scrolled out from under the fixed title).
    clip_top: f32,
    /// Current animated values (read) and the targets this frame asks for (written).
    vals: HashMap<(Act, u8), f32>,
    targets: RefCell<HashMap<(Act, u8), f32>>,
    /// Page entrance: opacity 0..1 and a short upward slide in px.
    fade: f32,
    slide: f32,
}

/// Linear blend of two `0xAARRGGBB` colours.
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |sh: u32| {
        let (x, y) = (((a >> sh) & 0xff) as f32, ((b >> sh) & 0xff) as f32);
        (x + (y - x) * t).round() as u32
    };
    (ch(24) << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// False when Windows has client-area animation effects turned off (the reduced-motion preference).
unsafe fn animations_enabled() -> bool {
    let mut on: i32 = 1;
    SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut on as *mut i32).cast(), 0);
    on != 0
}

fn rc(r: R) -> D2D_RECT_F {
    D2D_RECT_F { left: r.0, top: r.1, right: r.0 + r.2, bottom: r.1 + r.3 }
}

fn pt(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

impl Pen<'_> {
    unsafe fn fill(&self, r: R, rad: f32, c: u32) {
        self.g.set_color(c);
        if rad <= 0.0 {
            self.g.rt.FillRectangle(&rc(r), &self.g.brush);
        } else {
            let rr = D2D1_ROUNDED_RECT { rect: rc(r), radiusX: rad.min(r.2 / 2.0), radiusY: rad.min(r.3 / 2.0) };
            self.g.rt.FillRoundedRectangle(&rr, &self.g.brush);
        }
    }

    unsafe fn stroke(&self, r: R, rad: f32, c: u32, width: f32) {
        self.g.set_color(c);
        let half = width / 2.0;
        let inner = (r.0 + half, r.1 + half, r.2 - width, r.3 - width);
        let rad = (rad - half).max(0.0);
        let rr = D2D1_ROUNDED_RECT { rect: rc(inner), radiusX: rad.min(inner.2 / 2.0), radiusY: rad.min(inner.3 / 2.0) };
        self.g.rt.DrawRoundedRectangle(&rr, &self.g.brush, width, None);
    }

    unsafe fn circle(&self, cx: f32, cy: f32, rad: f32, c: u32) {
        self.g.set_color(c);
        self.g.rt.FillEllipse(&D2D1_ELLIPSE { point: pt(cx, cy), radiusX: rad, radiusY: rad }, &self.g.brush);
    }

    unsafe fn line(&self, a: (f32, f32), b: (f32, f32), c: u32, width: f32) {
        self.g.set_color(c);
        self.g.rt.DrawLine(pt(a.0, a.1), pt(b.0, b.1), &self.g.brush, width, None);
    }

    /// Diagonal two-colour gradient inside a rounded rect (a stand-in wallpaper for the style previews).
    unsafe fn gradient(&self, r: R, rad: f32, c1: u32, c2: u32) {
        let fade = |c: u32| {
            let mut x = color(c);
            x.a *= self.g.alpha.get();
            x
        };
        let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: fade(c1) }, D2D1_GRADIENT_STOP { position: 1.0, color: fade(c2) }];
        let Ok(coll) = self.g.rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: pt(r.0, r.1), endPoint: pt(r.0 + r.2, r.1 + r.3) };
        let Ok(brush) = self.g.rt.CreateLinearGradientBrush(&props, None, &coll) else { return };
        let rr = D2D1_ROUNDED_RECT { rect: rc(r), radiusX: rad, radiusY: rad };
        self.g.rt.FillRoundedRectangle(&rr, &brush);
    }

    unsafe fn text_in(&self, font: (PCWSTR, f32, bool), r: R, s: &str, c: u32, align: usize) {
        let (family, size, bold) = font;
        let weight = if bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
        let Ok(fmt) = self.g.dw.CreateTextFormat(family, None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, self.lang.locale()) else {
            return;
        };
        let (horizontal, wrap) = match align {
            0 => (DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_WORD_WRAPPING_NO_WRAP),
            1 => (DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_WORD_WRAPPING_NO_WRAP),
            2 => (DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_WORD_WRAPPING_NO_WRAP),
            4 => (DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_WORD_WRAPPING_WRAP),
            _ => (DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_WORD_WRAPPING_WRAP),
        };
        let _ = fmt.SetTextAlignment(horizontal);
        let _ = fmt.SetParagraphAlignment(if align < 3 { DWRITE_PARAGRAPH_ALIGNMENT_CENTER } else { DWRITE_PARAGRAPH_ALIGNMENT_NEAR });
        let _ = fmt.SetWordWrapping(wrap);
        self.g.set_color(c);
        let text: Vec<u16> = s.encode_utf16().collect();
        self.g.rt.DrawText(&text, &fmt, &rc(r), &self.g.brush, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
    }

    /// `align`: 0 left, 1 center, 2 right (single line, vertically centred); 3 wrapping paragraph, top-left.
    unsafe fn text(&self, r: R, s: &str, size: f32, bold: bool, c: u32, align: usize) {
        self.text_in((w!("Segoe UI"), size, bold), r, s, c, align);
    }

    unsafe fn title(&self, r: R, s: &str) {
        self.text_in((self.g.title_family, 24.0, true), r, s, TEXT, 0);
    }

    /// One glyph of the Segoe Fluent Icons font, centred in `r`.
    unsafe fn icon(&self, r: R, glyph: &str, size: f32, c: u32) {
        if let Some(family) = self.g.icon_family {
            self.text_in((family, size, false), r, glyph, c, 1);
        }
    }

    fn hot(&self, a: Act) -> bool {
        self.hover == Some(a)
    }

    /// The animated value for `key`, easing towards `target`; it starts at the target so nothing animates on first sight.
    fn anim(&self, key: (Act, u8), target: f32) -> f32 {
        self.targets.borrow_mut().insert(key, target);
        self.vals.get(&key).copied().unwrap_or(target)
    }

    /// Eased 0..1 hover amount for an element.
    fn hov(&self, a: Act) -> f32 {
        self.anim((a, 0), if self.hot(a) { 1.0 } else { 0.0 })
    }

    fn hit(&mut self, r: R, a: Act) {
        let top = (r.1 + self.dy).max(self.clip_top);
        let bottom = r.1 + self.dy + r.3;
        if bottom > top {
            self.hits.push(((r.0, top, r.2, bottom - top), a));
        }
    }

    unsafe fn switch(&mut self, x: f32, y: f32, on: bool, act: Act) {
        let t = self.anim((act, 1), if on { 1.0 } else { 0.0 });
        self.fill((x, y, 42.0, 22.0), 11.0, mix(OFF, ACCENT, t));
        self.circle(x + 11.0 + 20.0 * t, y + 11.0, 8.0, 0xFFFFFFFF);
    }

    unsafe fn slider(&mut self, r: R, val: u32, max_val: u32, act: Act, enabled: bool) {
        let frac = (val.min(max_val) as f32) / (max_val.max(1) as f32);
        let track_x = r.0 + 8.0;
        let track_w = (r.2 - 16.0).max(1.0);
        let cy = r.1 + r.3 * 0.5;
        let track_col = if enabled { OFF } else { 0x33787880 };
        let fill_col = if enabled { ACCENT } else { 0x55787880 };
        self.fill((track_x, cy - 3.0, track_w, 6.0), 3.0, track_col);
        if frac > 0.005 {
            self.fill((track_x, cy - 3.0, (track_w * frac).max(6.0), 6.0), 3.0, fill_col);
        }
        let kx = track_x + track_w * frac;
        self.circle(kx, cy, if enabled && self.hot(act) { 8.0 } else { 7.0 }, if enabled { 0xFFFFFFFF } else { 0x99FFFFFF });
        if enabled {
            self.hit(r, act);
        }
    }

    unsafe fn button(&mut self, r: R, label: &str, a: Act, danger: bool) {
        let hot = self.hov(a);
        let base = if danger { 0x26FF6B6B } else { CARD };
        let over = if danger { 0x4DFF6B6B } else { CARD_HOT };
        self.fill(r, 9.0, mix(base, over, hot));
        self.stroke(r, 9.0, if danger { 0x66FF6B6B } else { LINE }, 1.0);
        self.text(r, label, 13.0, false, if danger { DANGER } else { TEXT }, 1);
        self.hit(r, a);
    }
}

const FRAME_TIMER: usize = 1;

/// Draws a frame and keeps a 60 Hz timer running only while something is still moving.
unsafe fn frame(hwnd: HWND) {
    if render(hwnd) {
        SetTimer(hwnd, FRAME_TIMER, 16, None);
    } else {
        KillTimer(hwnd, FRAME_TIMER);
    }
}

/// One frame: advance the animations, Direct2D into the swap chain, present. Returns true while more frames are needed.
/// Redraws replace the whole frame, so nothing flashes.
unsafe fn render(hwnd: HWND) -> bool {
    ValidateRect(hwnd, null());
    let k = GetDpiForWindow(hwnd) as f32 / 96.0;
    let mut snap = None;
    with_state(|st| {
        let now = Instant::now();
        let dt = now.duration_since(st.last_tick).as_secs_f32().min(0.05);
        st.last_tick = now;
        let reduce = st.reduce;
        // Exponential approach: interruptible (a new target just bends the motion) and never overshoots.
        let ease = 1.0 - (-dt * 16.0).exp();
        for (cur, target) in st.anims.values_mut() {
            *cur = if reduce || (*target - *cur).abs() < 0.003 { *target } else { *cur + (*target - *cur) * ease };
        }
        let t = if reduce { 1.0 } else { (now.duration_since(st.page_start).as_secs_f32() / 0.3).min(1.0) };
        let vals: HashMap<(Act, u8), f32> = st.anims.iter().map(|(key, v)| (*key, v.0)).collect();
        snap = Some((
            st.page,
            st.hover,
            st.prefs.style,
            st.prefs.surfaces,
            st.prefs.theme,
            st.prefs.popup_theme,
            st.prefs.taskbar_tint,
            st.prefs.popup_tint,
            st.prefs.taskbar_blur,
            st.prefs.popup_blur,
            st.prefs.tray_layout,
            st.prefs.widgets,
            st.prefs.interactive_glass,
            st.prefs.autostart,
            st.prefs.lang,
            st.lang_open,
            st.scroll,
            vals,
            t,
        ));
    });
    let Some((page, hover, style, surfaces, theme, popup_theme, taskbar_tint, popup_tint, taskbar_blur, popup_blur, tray_layout, widgets, interactive_glass, autostart, lang, lang_open, scroll, vals, t)) = snap else {
        return false;
    };
    let entering = t < 1.0;
    let eased = 1.0 - (1.0 - t).powi(3);
    let mut hits = Vec::new();
    let mut targets = HashMap::new();
    GFX.with(|cell| {
        let cell = cell.borrow();
        let Some(g) = cell.as_ref() else { return };
        g.rt.BeginDraw();
        g.rt.Clear(Some(&color(0x00000000)));
        g.rt.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: 0.0, M32: 0.0 });
        let mut p = Pen { g, k, hits: Vec::new(), hover, lang, lang_open, s: lang.text(), dy: 0.0, clip_top: f32::MIN, vals, targets: RefCell::new(HashMap::new()), fade: eased, slide: (1.0 - eased) * 8.0 };
        draw(&mut p, page, scroll, style, surfaces, theme, popup_theme, taskbar_tint, popup_tint, taskbar_blur, popup_blur, tray_layout, widgets, interactive_glass, autostart);
        hits = std::mem::take(&mut p.hits);
        targets = p.targets.take();
        let _ = g.rt.EndDraw(None, None);
        let _ = g.present();
    });
    let mut moving = entering;
    with_state(|st| {
        st.hits = hits;
        for (key, target) in targets {
            st.anims.entry(key).and_modify(|a| a.1 = target).or_insert((target, target));
        }
        moving |= st.anims.values().any(|(cur, target)| (cur - target).abs() >= 0.003);
    });
    moving
}

/// The exe's own ICON resource as premultiplied BGRA pixels, for the logo.
unsafe fn icon_pixels() -> Option<(Vec<u8>, u32, u32)> {
    const SIZE: i32 = 256;
    let icon = LoadImageW(GetModuleHandleW(null()), 1 as _, IMAGE_ICON, SIZE, SIZE, 0);
    if icon.is_null() {
        return None;
    }
    let mut info: ICONINFO = std::mem::zeroed();
    if GetIconInfo(icon, &mut info) == 0 {
        DestroyIcon(icon);
        return None;
    }
    let dc = CreateCompatibleDC(null_mut());
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = SIZE;
    bi.bmiHeader.biHeight = -SIZE;
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    let mut px = vec![0u8; (SIZE * SIZE * 4) as usize];
    let lines = GetDIBits(dc, info.hbmColor, 0, SIZE as u32, px.as_mut_ptr().cast(), &mut bi, DIB_RGB_COLORS);
    DeleteDC(dc);
    DeleteObject(info.hbmColor);
    DeleteObject(info.hbmMask);
    DestroyIcon(icon);
    if lines == 0 {
        return None;
    }
    let pixels = px.as_chunks_mut::<4>().0;
    if pixels.iter().all(|c| c[3] == 0) {
        pixels.iter_mut().for_each(|c| c[3] = 255);
    }
    for c in pixels.iter_mut() {
        let a = c[3] as u32;
        for v in &mut c[..3] {
            *v = (*v as u32 * a / 255) as u8;
        }
    }
    Some((px, SIZE as u32, SIZE as u32))
}

fn version_label(s: &Text) -> String {
    format!("{} {}", s.version, env!("CARGO_PKG_VERSION"))
}

/// Segoe Fluent Icons glyphs for the six pages.
const NAV_ICONS: [&str; 6] = ["\u{E80F}", "\u{E790}", "\u{E71D}", "\u{E9D9}", "\u{E713}", "\u{E946}"];

/// The app icon, drawn into a `s` x `s` tile.
unsafe fn logo(p: &Pen, x: f32, y: f32, s: f32) {
    if let Some(bitmap) = &p.g.icon {
        p.g.rt.DrawBitmap(bitmap, Some(&rc((x, y, s, s))), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw(
    p: &mut Pen,
    page: u8,
    scroll: f32,
    style: u32,
    surfaces: u32,
    theme: u32,
    popup_theme: u32,
    taskbar_tint: u32,
    popup_tint: u32,
    taskbar_blur: u32,
    popup_blur: u32,
    tray_layout: u32,
    widgets: u32,
    interactive_glass: bool,
    autostart: bool,
) {
    // Both fills follow the window's rounded shape; a square fill would stick out at the corners.
    p.fill((0.0, 0.0, W, H), RADIUS, BG);
    p.g.rt.PushAxisAlignedClip(&rc((0.0, 0.0, NAV_W, H)), D2D1_ANTIALIAS_MODE_ALIASED);
    p.fill((0.0, 0.0, NAV_W + RADIUS * 2.0, H), RADIUS, NAV);
    p.g.rt.PopAxisAlignedClip();
    p.line((NAV_W, 0.0), (NAV_W, H), LINE, 1.0);

    // Page content: shifted up a little (the title sits near y 44) and by the scroll offset, clipped to the content area.
    let k = p.k;
    let base = Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: 0.0, M32: 0.0 };
    p.g.alpha.set(p.fade);
    p.g.rt.SetTransform(&Matrix3x2 { M32: (-12.0 + p.slide) * k, ..base });
    let (title, hint) = match page {
        0 => (p.s.overview, p.s.overview_hint),
        1 => (p.s.look, p.s.look_hint),
        2 => (p.s.surfaces, p.s.surfaces_hint),
        3 => (p.s.widgets, p.s.widgets_hint),
        4 => (p.s.system, p.s.system_hint),
        _ => (p.s.about, ""),
    };
    p.title((CX, 58.0, CW, 32.0), title);
    p.text((CX, 90.0, CW, 22.0), hint, 12.0, false, MUTED, 0);
    // Only the body scrolls, under the fixed title, so nothing slides over the close button.
    p.g.rt.SetTransform(&base);
    p.g.rt.PushAxisAlignedClip(&rc((NAV_W + 1.0, BODY_TOP, W - NAV_W, H - BODY_TOP)), D2D1_ANTIALIAS_MODE_ALIASED);
    p.dy = -12.0 - scroll;
    p.clip_top = BODY_TOP;
    p.g.rt.SetTransform(&Matrix3x2 { M32: (p.dy + p.slide) * k, ..base });
    match page {
        0 => page_overview(p, style, surfaces, autostart, interactive_glass),
        1 => page_look(p, style, theme, taskbar_tint, taskbar_blur, tray_layout, interactive_glass),
        2 => page_surfaces(p, surfaces, popup_theme, popup_tint, popup_blur),
        3 => page_widgets(p, widgets),
        4 => page_system(p, autostart),
        _ => page_about(p),
    }
    p.g.rt.SetTransform(&base);
    p.g.rt.PopAxisAlignedClip();
    p.g.alpha.set(1.0);
    p.dy = 0.0;
    p.clip_top = f32::MIN;

    if max_scroll(page) > 0.0 {
        let (top, height) = scroll_thumb(page, scroll);
        p.fill((W - 8.0, top, 3.0, height), 1.5, 0x40FFFFFF);
        p.hit((W - BAR_HIT_W, BODY_TOP, BAR_HIT_W, H - BODY_TOP), Act::Scrollbar);
    }

    // Navigation
    logo(p, 18.0, 20.0, 30.0);
    p.text((58.0, 19.0, NAV_W - 70.0, 18.0), "PuwBar", 14.0, true, TEXT, 0);
    p.text((58.0, 36.0, NAV_W - 70.0, 16.0), &version_label(p.s), 11.0, false, MUTED, 0);
    let pages = [
        p.s.overview,
        p.s.look,
        p.s.surfaces,
        p.s.widgets,
        p.s.system,
        p.s.about,
    ];
    for (i, name) in pages.iter().enumerate() {
        let r = (12.0, 78.0 + i as f32 * 38.0, NAV_W - 24.0, 36.0);
        let act = Act::Nav(i as u8);
        let sel = p.anim((act, 1), if page as usize == i { 1.0 } else { 0.0 });
        let hov = p.hov(act);
        let alpha = (0x0F as f32 * hov).max(0x1A as f32 * sel) as u32;
        if alpha > 0 {
            p.fill(r, 8.0, (alpha << 24) | 0x00FFFFFF);
        }
        p.icon((r.0 + 8.0, r.1, 28.0, r.3), NAV_ICONS[i], 16.0, mix(MUTED, ACCENT, sel));
        p.text((r.0 + 42.0, r.1, r.2 - 42.0, r.3), name, 13.0, false, mix(MUTED, TEXT, sel), 0);
        p.hit(r, act);
    }

    if p.lang_open {
        lang_list(p);
    }

    let close = (W - 44.0, 8.0, 30.0, 30.0);
    let close_hot = p.hov(Act::Close);
    if close_hot > 0.01 {
        p.fill(close, 8.0, mix(0x00FFFFFF, CARD_HOT, close_hot));
    }
    p.line((close.0 + 10.0, close.1 + 10.0), (close.0 + 20.0, close.1 + 20.0), MUTED, 1.4);
    p.line((close.0 + 20.0, close.1 + 10.0), (close.0 + 10.0, close.1 + 20.0), MUTED, 1.4);
    p.hit(close, Act::Close);

    // Rim and the thin highlight along the top edge.
    p.stroke((0.5, 0.5, W - 1.0, H - 1.0), RADIUS, 0x21FFFFFF, 1.0);
    p.line((RADIUS, 1.0), (W - RADIUS, 1.0), 0x1AFFFFFF, 1.0);
}

/// A clickable card; registers its own hit area.
unsafe fn card(p: &mut Pen, r: R, act: Act) {
    let hov = p.hov(act);
    p.fill(r, 14.0, mix(CARD, CARD_HOT, hov));
    p.stroke(r, 14.0, LINE, 1.0);
    p.hit(r, act);
}

unsafe fn page_overview(p: &mut Pen, style: u32, surfaces: u32, autostart: bool, interactive_glass: bool) {
    let big_w = (CW - 12.0) * 0.6;
    let big = (CX, 128.0, big_w, 112.0);
    card(p, big, Act::Nav(1));
    let (style_name, _) = p.s.styles[(style as usize).min(p.s.styles.len() - 1)];
    let on_count = tap::SURFACE_BITS.iter().filter(|b| surfaces & **b != 0).count();
    let total = tap::SURFACE_BITS.len();
    p.text((big.0 + 18.0, big.1 + 12.0, big.2 - 36.0, 18.0), p.s.look, 12.0, false, MUTED, 0);
    p.text((big.0 + 18.0, big.1 + 34.0, big.2 - 36.0, 32.0), style_name, 20.0, true, TEXT, 0);
    let status = text::count(p.s.surfaces_on, on_count, total);
    p.text((big.0 + 18.0, big.1 + 74.0, big.2 - 36.0, 22.0), &status, 12.0, false, ACCENT, 0);

    let sx = CX + big_w + 12.0;
    let sw = CW - big_w - 12.0;
    let c1 = (sx, 128.0, sw, 50.0);
    card(p, c1, Act::Nav(2));
    p.text((c1.0 + 16.0, c1.1 + 5.0, sw - 24.0, 18.0), p.s.surfaces_card, 11.0, false, MUTED, 0);
    let val = text::count(p.s.surfaces_count, on_count, total);
    p.text((c1.0 + 16.0, c1.1 + 23.0, sw - 24.0, 22.0), &val, 13.5, true, TEXT, 0);
    let c2 = (sx, 190.0, sw, 50.0);
    card(p, c2, Act::Nav(4));
    p.text((c2.0 + 16.0, c2.1 + 5.0, sw - 24.0, 18.0), p.s.language, 11.0, false, MUTED, 0);
    p.text((c2.0 + 16.0, c2.1 + 23.0, sw - 24.0, 22.0), p.lang.name(), 13.5, true, TEXT, 0);

    p.text((CX + 4.0, 258.0, CW, 20.0), p.s.quick_toggles, 12.0, false, MUTED, 0);
    let group = (CX, 284.0, CW, 184.0);
    p.fill(group, 14.0, CARD);
    p.stroke(group, 14.0, LINE, 1.0);
    let interactive_enabled = style == 6;
    let rows = [
        (p.s.autostart, Act::Autostart, autostart, true),
        (p.s.glass_start, Act::Surface(tap::SURF_START_MENU), surfaces & tap::SURF_START_MENU != 0, true),
        (p.s.glass_control_center, Act::Surface(tap::SURF_CONTROL_CENTER), surfaces & tap::SURF_CONTROL_CENTER != 0, true),
        (p.s.interactive, Act::InteractiveGlass, interactive_glass && interactive_enabled, interactive_enabled),
    ];
    for (i, (label, act, on, enabled)) in rows.into_iter().enumerate() {
        let r = (group.0, group.1 + i as f32 * 46.0, group.2, 46.0);
        if enabled {
            let hov = p.hov(act);
            if hov > 0.01 {
                p.fill((r.0 + 4.0, r.1 + 4.0, r.2 - 8.0, r.3 - 8.0), 10.0, mix(0x00FFFFFF, 0x12FFFFFF, hov));
            }
        }
        p.text((r.0 + 18.0, r.1, r.2 - 90.0, r.3), label, 13.5, false, if enabled { TEXT } else { MUTED }, 0);
        p.switch(r.0 + r.2 - 60.0, r.1 + 12.0, on, act);
        if enabled {
            p.hit(r, act);
        }
        if i < 3 {
            p.line((r.0 + 16.0, r.1 + r.3), (r.0 + r.2 - 16.0, r.1 + r.3), LINE, 1.0);
        }
    }
}

/// Shared "Glass effects" card with two sliders: darkness (0-100%) and blur (0-30 px).
#[allow(clippy::too_many_arguments)]
unsafe fn glass_effects_section(
    p: &mut Pen,
    top_y: f32,
    theme: u32,
    theme_act: fn(u32) -> Act,
    theme_enabled: bool,
    tint: u32,
    blur: u32,
    tint_act: Act,
    blur_act: Act,
    tint_enabled: bool,
    blur_enabled: bool,
) {
    p.text((CX + 4.0, top_y, CW, 20.0), p.s.glass_effects, 12.0, false, MUTED, 0);
    let card = (CX, top_y + 24.0, CW, 168.0);
    p.fill(card, 12.0, CARD);
    p.stroke(card, 12.0, LINE, 1.0);

    // Row 1: Glass tone (System / Light / Dark)
    let tfg = if theme_enabled { TEXT } else { MUTED };
    p.text((card.0 + 16.0, card.1, 150.0, 48.0), p.s.tone, 13.0, false, tfg, 0);
    let modes = [
        (p.s.tone_system, 0u32),
        (p.s.tone_light, 1u32),
        (p.s.tone_dark, 2u32),
    ];
    for (i, (label, val)) in modes.into_iter().enumerate() {
        let r = (card.0 + card.2 - 270.0 + i as f32 * 86.0, card.1 + 9.0, 80.0, 30.0);
        let act = theme_act(val);
        let on = theme == val;
        let sel = p.anim((act, 1), if on && theme_enabled { 1.0 } else { 0.0 });
        let hov = if theme_enabled { p.hov(act) } else { 0.0 };
        p.fill(r, 8.0, mix(mix(CARD, CARD_HOT, hov), ACCENT_SOFT, sel));
        if sel > 0.01 {
            p.stroke(r, 8.0, mix(ACCENT & 0x00FFFFFF, ACCENT, sel), 1.2);
        }
        p.text(r, label, 12.5, on && theme_enabled, if on && theme_enabled { TEXT } else { MUTED }, 1);
        if theme_enabled {
            p.hit(r, act);
        }
    }

    p.line((card.0 + 16.0, card.1 + 48.0), (card.0 + CW - 16.0, card.1 + 48.0), LINE, 1.0);

    let tint_fg = if tint_enabled { TEXT } else { MUTED };
    let tint_val_col = if tint_enabled { ACCENT } else { MUTED };

    // Row 2: Glass darkness (0-100%)
    p.text((card.0 + 16.0, card.1 + 56.0, CW - 84.0, 20.0), p.s.darkness, 13.0, false, tint_fg, 0);
    let tint_lbl = format!("{tint}%");
    p.text((card.0 + CW - 68.0, card.1 + 56.0, 52.0, 20.0), &tint_lbl, 12.5, true, tint_val_col, 2);
    p.slider((card.0 + 10.0, card.1 + 78.0, CW - 20.0, 24.0), tint, 100, tint_act, tint_enabled);

    p.line((card.0 + 16.0, card.1 + 108.0), (card.0 + CW - 16.0, card.1 + 108.0), LINE, 1.0);

    let blur_fg = if blur_enabled { TEXT } else { MUTED };
    let blur_val_col = if blur_enabled { ACCENT } else { MUTED };

    // Row 3: Glass blur (0-30 px)
    p.text((card.0 + 16.0, card.1 + 116.0, CW - 84.0, 20.0), p.s.blur, 13.0, false, blur_fg, 0);
    let blur_lbl = format!("{blur} px");
    p.text((card.0 + CW - 68.0, card.1 + 116.0, 52.0, 20.0), &blur_lbl, 12.5, true, blur_val_col, 2);
    p.slider((card.0 + 10.0, card.1 + 138.0, CW - 20.0, 24.0), blur, 30, blur_act, blur_enabled);
}

unsafe fn page_look(p: &mut Pen, style: u32, theme: u32, taskbar_tint: u32, taskbar_blur: u32, tray_layout: u32, interactive_glass: bool) {
    let (cw, ch, gap) = ((CW - 12.0) / 2.0, 88.0, 12.0);
    for (i, (name, desc)) in p.s.styles.iter().enumerate() {
        let (col, row) = ((i % 2) as f32, (i / 2) as f32);
        let r = (CX + col * (cw + gap), 128.0 + row * (ch + gap), cw, ch);
        let act = Act::Style(i as u32);
        let on = style == i as u32;
        let sel = p.anim((act, 1), if on { 1.0 } else { 0.0 });
        let hov = p.hov(act);
        p.fill(r, 12.0, mix(mix(CARD, CARD_HOT, hov), ACCENT_SOFT, sel));
        p.stroke(r, 12.0, mix(LINE, ACCENT, sel), 1.0 + 0.5 * sel);
        let thumb = (r.0 + 12.0, r.1 + 12.0, 64.0, ch - 24.0);
        p.gradient(thumb, 8.0, 0xFF4A7BD6, 0xFF8A5BD0);
        pill_art(p, (thumb.0 + 5.0, thumb.1 + thumb.3 - 24.0, 54.0, 16.0), i, 3);
        p.text((r.0 + 84.0, r.1 + 13.0, cw - 92.0, 20.0), name, 13.0, true, TEXT, 0);
        p.text((r.0 + 84.0, r.1 + 37.0, cw - 92.0, 40.0), desc, 11.0, false, MUTED, 3);
        p.hit(r, act);
    }

    let theme_enabled = matches!(style, 0 | 1 | 3 | 5 | 6);
    let tint_enabled = matches!(style, 0 | 1 | 3 | 6);
    let blur_enabled = matches!(style, 0 | 3 | 6);
    glass_effects_section(
        p,
        534.0,
        theme,
        Act::TaskbarTheme,
        theme_enabled,
        taskbar_tint,
        taskbar_blur,
        Act::TaskbarTint,
        Act::TaskbarBlur,
        tint_enabled,
        blur_enabled,
    );

    p.text((CX + 4.0, 742.0, CW, 20.0), p.s.extras, 12.0, false, MUTED, 0);
    let tr = (CX, 766.0, CW, 144.0);
    p.fill(tr, 12.0, CARD);
    p.stroke(tr, 12.0, LINE, 1.0);
    let interactive_enabled = style == 6;
    let tray_rows = [
        (p.s.merge_tray, Act::TrayLayout(1), tray_layout & 1 != 0, true),
        (p.s.split_tray, Act::TrayLayout(2), tray_layout & 2 != 0, true),
        (p.s.interactive, Act::InteractiveGlass, interactive_glass && interactive_enabled, interactive_enabled),
    ];
    for (i, (label, act, on, enabled)) in tray_rows.into_iter().enumerate() {
        let ry = tr.1 + i as f32 * 48.0;
        let row = (tr.0, ry, tr.2, 48.0);
        if i > 0 {
            p.line((tr.0 + 16.0, ry), (tr.0 + tr.2 - 16.0, ry), LINE, 1.0);
        }
        if enabled {
            p.fill(row, 8.0, mix(0x00FFFFFF, CARD_HOT, p.hov(act)));
        }
        p.text((tr.0 + 16.0, ry, tr.2 - 84.0, 48.0), label, 13.5, false, if enabled { TEXT } else { MUTED }, 0);
        p.switch(tr.0 + tr.2 - 60.0, ry + 11.0, on, act);
        if enabled {
            p.hit(row, act);
        }
    }
}

/// A taskbar pill in a given style with `n` app icons, drawn over whatever is behind it.
unsafe fn pill_art(p: &Pen, pill: R, style: usize, n: usize) {
    match style {
        0 => {
            p.fill(pill, pill.3 * 0.36, 0x40FFFFFF);
            p.stroke(pill, pill.3 * 0.36, 0x77FFFFFF, 1.0);
        }
        1 => {
            p.fill(pill, pill.3 * 0.36, 0x1AFFFFFF);
            p.stroke(pill, pill.3 * 0.36, 0xB3FFFFFF, 1.0);
        }
        3 => {
            p.fill(pill, pill.3 * 0.36, 0x4D101018);
            p.stroke(pill, pill.3 * 0.36, 0x66FFFFFF, 0.7);
        }
        5 => {
            p.fill(pill, pill.3 * 0.44, 0xE6222226);
            p.stroke(pill, pill.3 * 0.44, 0x33FFFFFF, 0.9);
        }
        6 => {
            p.fill(pill, pill.3 * 0.5, 0x26FFFFFF);
            p.stroke(pill, pill.3 * 0.5, 0x8CFFFFFF, 0.8);
        }
        _ => {}
    }
    let s = pill.3 * 0.46;
    let pad = pill.3 * 0.5;
    let step = if n > 1 { (pill.2 - 2.0 * pad - s) / (n - 1) as f32 } else { 0.0 };
    for i in 0..n {
        let x = pill.0 + pad + i as f32 * step;
        p.fill((x, pill.1 + (pill.3 - s) / 2.0, s, s), s * 0.3, 0xE6FFFFFF);
        if style == 2 {
            p.fill((x, pill.1 + pill.3 + 2.0, s, s * 0.6), s * 0.3, 0x44FFFFFF);
        }
    }
}

unsafe fn page_surfaces(p: &mut Pen, surfaces: u32, popup_theme: u32, popup_tint: u32, popup_blur: u32) {
    glass_effects_section(
        p,
        124.0,
        popup_theme,
        Act::PopupTheme,
        true,
        popup_tint,
        popup_blur,
        Act::PopupTint,
        Act::PopupBlur,
        true,
        true,
    );

    p.text((CX + 4.0, 332.0, CW, 20.0), p.s.system_windows, 12.0, false, MUTED, 0);
    for (i, (name, bit)) in p.s.surface_names.iter().zip(tap::SURFACE_BITS).enumerate() {
        let r = (CX, 358.0 + i as f32 * 49.0, CW, 42.0);
        let act = Act::Surface(bit);
        let hov = p.hov(act);
        p.fill(r, 12.0, mix(CARD, CARD_HOT, hov));
        p.text((r.0 + 16.0, r.1, r.2 - 90.0, r.3), name, 13.5, false, TEXT, 0);
        p.switch(r.0 + r.2 - 58.0, r.1 + 10.0, surfaces & bit != 0, act);
        p.hit(r, act);
    }
}

unsafe fn widget_style_preview(p: &Pen, thumb: R, mode: u32) {
    p.gradient(thumb, 8.0, 0xFF1A3A4A, 0xFF11202A);
    let size = 38.0;
    let px = thumb.0 + (thumb.2 - size) * 0.5;
    let py = thumb.1 + (thumb.3 - size) * 0.5;
    let is_circle = mode == 0 || mode == 3;
    let has_arc = mode < 2;
    let rad = if is_circle { size * 0.5 } else { 7.0 };
    p.fill((px, py, size, size), rad, 0x66181C24);
    p.stroke((px, py, size, size), rad, 0x88FFFFFF, 1.0);

    let cx = px + size * 0.5;
    let cy = py + size * 0.5 - 1.0;
    if has_arc {
        let r = 13.0;
        let start_deg = -132.0f32;
        let end_deg = 132.0f32;
        let active_deg = start_deg + (end_deg - start_deg) * 0.62;
        let steps = 20;
        let pt_at = |deg: f32| {
            let a = (deg - 90.0).to_radians();
            (cx + r * a.cos(), cy + r * a.sin())
        };
        for i in 0..steps {
            let a0 = start_deg + (end_deg - start_deg) * (i as f32 / steps as f32);
            let a1 = start_deg + (end_deg - start_deg) * ((i + 1) as f32 / steps as f32);
            p.line(pt_at(a0), pt_at(a1), 0x33FFFFFF, 2.0);
        }
        let active_steps = 12;
        for i in 0..active_steps {
            let t = i as f32 / active_steps as f32;
            let a0 = start_deg + (active_deg - start_deg) * t;
            let a1 = start_deg + (active_deg - start_deg) * ((i + 1) as f32 / active_steps as f32);
            let col = if t < 0.55 {
                mix(0xFF3DDC84, 0xFFFFB020, t / 0.55)
            } else {
                mix(0xFFFFB020, 0xFFFF4D6D, (t - 0.55) / 0.45)
            };
            p.line(pt_at(a0), pt_at(a1), col, 2.2);
        }
        p.text((cx - 11.0, cy - 6.0, 22.0, 12.0), "48", 10.5, true, 0xFFFFFFFF, 1);
    } else {
        p.text((cx - 15.0, cy - 8.0, 30.0, 14.0), "48%", 10.5, true, 0xFFFFFFFF, 1);
    }
    p.fill((cx - 4.0, py + size - 7.0, 8.0, 2.2), 1.1, 0x99FFFFFF);
}

unsafe fn page_widgets(p: &mut Pen, widgets: u32) {
    let compact_on = widgets & widget::COMPACT != 0;
    let cur_mode = (widgets & widget::STYLE_MASK) >> 6;

    let style_row = (CX, 128.0, CW, 56.0);
    let act = Act::Widget(widget::COMPACT);
    let hov = p.hov(act);
    p.fill(style_row, 12.0, mix(CARD, CARD_HOT, hov));
    p.text((style_row.0 + 16.0, style_row.1 + 8.0, style_row.2 - 90.0, 20.0), p.s.widget_compact.0, 13.5, false, TEXT, 0);
    p.text((style_row.0 + 16.0, style_row.1 + 29.0, style_row.2 - 90.0, 18.0), p.s.widget_compact.1, 11.0, false, MUTED, 0);
    p.switch(style_row.0 + style_row.2 - 58.0, style_row.1 + 17.0, compact_on, act);
    p.hit(style_row, act);

    let (cw, ch, gap) = ((CW - 12.0) / 2.0, 80.0, 12.0);
    // Display round styles on the left column and square styles on the right column.
    const ORDER: [usize; 4] = [0, 1, 3, 2];
    for (slot, &idx) in ORDER.iter().enumerate() {
        let (name, desc) = p.s.widget_styles[idx];
        let mode = idx as u32;
        let (col, row) = ((slot % 2) as f32, (slot / 2) as f32);
        let r = (CX + col * (cw + gap), 196.0 + row * (ch + gap), cw, ch);
        let sact = Act::WidgetStyle(mode);
        let on = compact_on && (cur_mode == mode);
        let sel = p.anim((sact, 1), if on { 1.0 } else { 0.0 });
        let hov = if compact_on { p.hov(sact) } else { 0.0 };
        p.fill(r, 12.0, mix(mix(CARD, CARD_HOT, hov), ACCENT_SOFT, sel));
        p.stroke(r, 12.0, mix(LINE, ACCENT, sel), 1.0 + 0.5 * sel);
        widget_style_preview(p, (r.0 + 12.0, r.1 + 12.0, 60.0, ch - 24.0), mode);
        p.text((r.0 + 80.0, r.1 + 12.0, cw - 88.0, 20.0), name, 12.8, true, TEXT, 0);
        p.text((r.0 + 80.0, r.1 + 35.0, cw - 88.0, 36.0), desc, 10.8, false, MUTED, 3);
        if compact_on {
            p.hit(r, sact);
        } else {
            p.fill(r, 12.0, 0x990D0F14);
        }
    }

    let bits = [widget::CPU, widget::RAM, widget::NETWORK, widget::GPU, widget::DISK];
    for (i, ((name, desc), bit)) in p.s.widget_names.iter().zip(bits).enumerate() {
        let r = (CX, 380.0 + i as f32 * 66.0, CW, 56.0);
        let act = Act::Widget(bit);
        let hov = p.hov(act);
        p.fill(r, 12.0, mix(CARD, CARD_HOT, hov));
        p.text((r.0 + 16.0, r.1 + 8.0, r.2 - 90.0, 20.0), name, 13.5, false, TEXT, 0);
        p.text((r.0 + 16.0, r.1 + 29.0, r.2 - 90.0, 18.0), desc, 11.0, false, MUTED, 0);
        p.switch(r.0 + r.2 - 58.0, r.1 + 17.0, widgets & bit != 0, act);
        p.hit(r, act);
    }
}

unsafe fn page_system(p: &mut Pen, autostart: bool) {
    let row = (CX, 128.0, CW, 56.0);
    let row_hot = p.hov(Act::Autostart);
    p.fill(row, 12.0, mix(CARD, CARD_HOT, row_hot));
    p.text((row.0 + 16.0, row.1 + 8.0, row.2 - 90.0, 20.0), p.s.autostart, 13.5, false, TEXT, 0);
    p.text((row.0 + 16.0, row.1 + 29.0, row.2 - 90.0, 18.0), p.s.autostart_hint, 11.0, false, MUTED, 0);
    p.switch(row.0 + row.2 - 58.0, row.1 + 17.0, autostart, Act::Autostart);
    p.hit(row, Act::Autostart);

    let row = (CX, 194.0, CW, 56.0);
    p.fill(row, 12.0, CARD);
    p.text((row.0 + 16.0, row.1, 160.0, row.3), p.s.language, 13.5, false, TEXT, 0);
    let r = (LANG_X, row.1 + 12.0, LANG_W, 32.0);
    let hot = if p.lang_open { 1.0 } else { p.hov(Act::LangList) };
    p.fill(r, 8.0, mix(CARD, CARD_HOT, hot));
    p.stroke(r, 8.0, LINE, 1.0);
    p.icon((r.0 + 8.0, r.1, 20.0, r.3), "\u{E774}", 15.0, TEXT);
    p.text((r.0 + 36.0, r.1, r.2 - 66.0, r.3), p.lang.name(), 13.0, true, TEXT, 0);
    p.icon((r.0 + r.2 - 28.0, r.1, 20.0, r.3), "\u{E70D}", 10.0, MUTED);
    p.hit(r, Act::LangList);

    let label = p.s.reapply;
    p.button((CX, 272.0, 220.0, 38.0), label, Act::Reapply, false);
    let label = p.s.exit;
    p.button((CX + 232.0, 272.0, 170.0, 38.0), label, Act::Exit, true);
}

/// The open language list, in window coordinates. It goes over everything else: a click anywhere outside closes it.
unsafe fn lang_list(p: &mut Pen) {
    const ROW_H: f32 = 26.0;
    p.hit((0.0, 0.0, W, H), Act::LangList);
    let list = (LANG_X, 230.0, LANG_W, ROW_H * Lang::ALL.len() as f32 + 10.0);
    p.fill(list, 10.0, 0xFF242429);
    p.stroke(list, 10.0, 0x33FFFFFF, 1.0);
    for (i, lang) in Lang::ALL.into_iter().enumerate() {
        let r = (list.0 + 5.0, list.1 + 5.0 + i as f32 * ROW_H, list.2 - 10.0, ROW_H);
        let act = Act::Lang(lang);
        let on = p.lang == lang;
        let hot = if on { 1.0 } else { p.hov(act) };
        p.fill(r, 6.0, mix(0x00FFFFFF, CARD_HOT, hot));
        p.text((r.0 + 10.0, r.1, r.2 - 40.0, r.3), lang.name(), 13.0, false, TEXT, 0);
        if on {
            p.icon((r.0 + r.2 - 28.0, r.1, 20.0, r.3), "\u{E73E}", 12.0, TEXT);
        }
        p.hit(r, act);
    }
}

unsafe fn page_about(p: &mut Pen) {
    let mid = CX + CW / 2.0;
    logo(p, mid - 34.0, 124.0, 68.0);
    p.text((CX, 204.0, CW, 32.0), "PuwBar", 22.0, true, TEXT, 1);
    p.text((CX, 234.0, CW, 20.0), &version_label(p.s), 12.0, false, MUTED, 1);

    for (i, line) in p.s.bullets.iter().enumerate() {
        let y = 270.0 + i as f32 * 24.0;
        p.circle(CX + 44.0, y + 11.0, 2.5, ACCENT);
        p.text((CX + 58.0, y, CW - 80.0, 22.0), line, 12.5, false, 0xFFD9DBE2, 0);
    }
    p.text((CX, 424.0, CW, 20.0), p.s.coffee, 11.5, false, MUTED, 1);

    let gh = (mid - 235.0, 456.0, 130.0, 38.0);
    let gh_hot = p.hov(Act::Github);
    p.fill(gh, 19.0, mix(ACCENT, 0xFF4BE07A, gh_hot));
    p.text(gh, p.s.open_github, 13.0, true, 0xFF0B1A10, 1);
    p.hit(gh, Act::Github);
    let dn = (mid - 95.0, 456.0, 150.0, 38.0);
    let dn_hot = p.hov(Act::Donate);
    p.fill(dn, 19.0, mix(0x00FFFFFF, CARD_HOT, dn_hot));
    p.stroke(dn, 19.0, 0x66FFFFFF, 1.0);
    p.text(dn, p.s.donate, 13.0, false, TEXT, 1);
    p.hit(dn, Act::Donate);
    let ex = (mid + 65.0, 456.0, 170.0, 38.0);
    let ex_hot = p.hov(Act::Exit);
    p.fill(ex, 19.0, mix(0x00FFFFFF, CARD_HOT, ex_hot));
    p.stroke(ex, 19.0, 0x66FFFFFF, 1.0);
    p.text(ex, p.s.exit, 13.0, false, TEXT, 1);
    p.hit(ex, Act::Exit);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scrollbar_stays_beside_the_body_and_follows_the_mouse() {
        for page in (0..PAGE_BOTTOM.len() as u8).filter(|p| max_scroll(*p) > 0.0) {
            let max = max_scroll(page);
            for scroll in [0.0, max * 0.3, max] {
                let (top, height) = scroll_thumb(page, scroll);
                assert!(top >= BODY_TOP && top + height <= H - 11.9, "page {page} at {scroll}: {top}, {height}");
                assert!((scroll_from_thumb(page, top) - scroll).abs() < 0.01, "page {page} at {scroll}");
            }
            assert_eq!(scroll_from_thumb(page, 0.0), 0.0);
            assert_eq!(scroll_from_thumb(page, H), max);
        }
    }
}
