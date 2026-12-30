//! On-demand detail flyout for the CPU, RAM, Network, and GPU taskbar widgets.
//!
//! Zero idle footprint: no window, no D3D/D2D surface, no timer, and no process/history buffers exist while closed.
//! Closing destroys the window, drops all buffers, and trims only PuwBar's own working set via `K32EmptyWorkingSet`.

use crate::{
    desktop::wide,
    gfx::{color, Gfx},
    tap::{self, Prefs},
    text::Text,
};
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    ptr::{null, null_mut},
    sync::atomic::{AtomicI32, Ordering},
    time::Instant,
};
use windows::core::w;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows_numerics::Vector2;
use windows_sys::Wdk::Graphics::Direct3D::*;
use windows_sys::Win32::{
    Foundation::{CloseHandle, FILETIME, HANDLE, HWND, LPARAM, LRESULT, LUID, POINT, WPARAM},
    Graphics::{
        Dwm::DwmSetWindowAttribute,
        Gdi::{
            BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, GetDIBits, GetMonitorInfoW,
            GetObjectW, InvalidateRect, MonitorFromPoint, ReleaseDC, SelectObject, ValidateRect, BITMAP, BITMAPINFO,
            BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, MONITORINFO, MONITOR_DEFAULTTONEAREST, SRCCOPY,
        },
    },
    NetworkManagement::{
        IpHelper::{FreeMibTable, GetExtendedTcpTable, GetIfTable2, MIB_IF_TABLE2, MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL},
        Ndis::IfOperStatusUp,
    },
    Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW},
    System::{
        Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
        LibraryLoader::GetModuleHandleW,
        ProcessStatus::{K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Registry::{RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ},
        SystemInformation::{GetSystemInfo, GlobalMemoryStatusEx, MEMORYSTATUSEX, SYSTEM_INFO},
        Threading::{GetCurrentProcess, GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION},
    },
    UI::{
        HiDpi::{GetDpiForMonitor, GetDpiForWindow, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI},
        Input::KeyboardAndMouse::VK_ESCAPE,
        Shell::ExtractIconExW,
        WindowsAndMessaging::*,
    },
};

pub const KIND_CPU: u32 = 0;
pub const KIND_RAM: u32 = 1;
pub const KIND_NET: u32 = 2;
pub const KIND_GPU: u32 = 3;
pub const KIND_DISK: u32 = 4;

const POPUP_W: f32 = 320.0;
const RADIUS: f32 = 16.0;
const PAD: f32 = 14.0;
const TIMER_TICK: usize = 1;
const TIMER_CLOSE: usize = 2;
const FIRST_TICK_MS: u32 = 250;
const REFRESH_MS: u32 = 1000;
const OPEN_ANIM_MS: i64 = 150;
const CLOSE_ANIM_MS: u32 = 110;
const MAX_ROWS: usize = 6;
const NET_ROWS: usize = 4;
const NET_HIST_LEN: usize = 30;
const AF_INET_VAL: u32 = 2;

const ACCENT: u32 = 0xFF33D649;
const DISK_BLUE: u32 = 0xFF4CC2FF;
const AMBER: u32 = 0xFFFFB020;
const RED: u32 = 0xFFFF4D6D;
const DOWN_COL: u32 = 0xFF38BDF8;
const UP_COL: u32 = 0xFFA78BFA;
const BADGE_COLORS: [u32; 6] = [0xFF38BDF8, 0xFFA78BFA, 0xFF33D649, 0xFFFFB020, 0xFFFF6B6B, 0xFF2DD4BF];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Palette {
    bg: u32,
    border: u32,
    card: u32,
    card_hot: u32,
    line: u32,
    text: u32,
    muted: u32,
    track: u32,
    dark: bool,
}

/// Mirrors `ComputeGlassDarkAlpha` in `tap/puwbar_tap.cpp`:
/// glass styles always use a neutral dark veil over the live backdrop (never a milky white fill).
fn compute_glass_dark_alpha(tint: u32, dark: bool) -> f32 {
    let pct = tint.min(100) as f32 / 100.0;
    if dark {
        0.12 + pct * 0.64
    } else {
        pct * 0.38
    }
}

fn shader_params_for_style(style: u32, dark: bool, tint: u32, blur: u32) -> (u32, f32, f32) {
    match style {
        // Phản chiếu (2) / Trong suốt hoàn toàn (4): fixed legible dark frosted frame with crisp 1px rim.
        2 | 4 => (3, if dark { 0.80 } else { 0.72 }, 10.0),
        // Kính trong suốt (1): sharp backdrop + neutral dark veil.
        1 => (1, compute_glass_dark_alpha(tint, dark).max(0.22), 0.0),
        // Frosted (0), FlatFrosted (3), Windows 11 (5), Liquid Glass (6).
        _ => (
            style,
            compute_glass_dark_alpha(tint, dark).max(if style == 6 { 0.16 } else { 0.18 }),
            (blur as f32).clamp(0.0, 30.0),
        ),
    }
}

/// Captures a desktop rectangle into a top-down 32-bit BGRA buffer before the popup window is shown.
unsafe fn capture_screen_bgra(x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u8>> {
    if w <= 0 || h <= 0 {
        return None;
    }
    let screen_dc = GetDC(null_mut());
    if screen_dc.is_null() {
        return None;
    }
    let mem_dc = CreateCompatibleDC(screen_dc);
    if mem_dc.is_null() {
        ReleaseDC(null_mut(), screen_dc);
        return None;
    }
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        },
        bmiColors: std::mem::zeroed(),
    };
    let mut bits: *mut core::ffi::c_void = null_mut();
    let dib = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    let out = if !dib.is_null() && !bits.is_null() {
        let old = SelectObject(mem_dc, dib);
        let ok = BitBlt(mem_dc, 0, 0, w, h, screen_dc, x, y, SRCCOPY) != 0;
        let data = ok.then(|| {
            let len = (w as usize) * (h as usize) * 4;
            let mut v = vec![0u8; len];
            std::ptr::copy_nonoverlapping(bits.cast::<u8>(), v.as_mut_ptr(), len);
            v
        });
        SelectObject(mem_dc, old);
        DeleteObject(dib);
        data
    } else {
        None
    };
    DeleteDC(mem_dc);
    ReleaseDC(null_mut(), screen_dc);
    out
}

/// Picks the popup backdrop palette from PuwBar's active style, theme, and glass tint (0..=100).
/// Glass styles (0, 1, 3, 6) match the taskbar with a neutral dark veil and a single thin 1px rim.
/// Only Windows 11 (5) switches to a Light opaque-ish surface in Light mode.
fn resolve_palette(style: u32, dark: bool, tint: u32) -> Palette {
    if style == 5 && !dark {
        return Palette {
            bg: 0xD4F3F4F7,
            border: 0x180F172A,
            card: 0x0C0F172A,
            card_hot: 0x160F172A,
            line: 0x160F172A,
            text: 0xFF111827,
            muted: 0x99111827,
            track: 0x1C0F172A,
            dark: false,
        };
    }

    let (bg, border) = match style {
        // Transparent / Reflective styles (2, 4): force fixed legible semi-opaque dark frame.
        2 | 4 => (if dark { 0xD00D0F14 } else { 0xBA0E1016 }, 0x26FFFFFF),
        // Windows 11 dark surface.
        5 => (0xCC1E1F24, 0x1EFFFFFF),
        // Crystal Clear (1): sharp backdrop + neutral dark veil + single thin rim.
        1 => {
            let alpha = (compute_glass_dark_alpha(tint, dark) * 0.85).max(0.30);
            let bg = ((alpha * 255.0).round() as u32) << 24;
            let border = if dark { 0x30FFFFFF } else { 0x3EFFFFFF };
            (bg, border)
        }
        // FrostedGlass (0), FlatFrosted (3), LiquidGlass (6): neutral black veil matching the taskbar.
        _ => {
            let min_a = if style == 6 { 0.26 } else { 0.24 };
            let alpha = compute_glass_dark_alpha(tint, dark).max(min_a);
            let bg = ((alpha * 255.0).round() as u32) << 24;
            let border = match style {
                6 => 0x3AFFFFFF,
                0 if dark => 0x2AFFFFFF,
                0 => 0x36FFFFFF,
                _ if dark => 0x26FFFFFF,
                _ => 0x30FFFFFF,
            };
            (bg, border)
        }
    };

    Palette {
        bg,
        border,
        card: 0x14FFFFFF,
        card_hot: 0x20FFFFFF,
        line: 0x1AFFFFFF,
        text: 0xFFF5F6F8,
        muted: 0xB8FFFFFF,
        track: 0x26FFFFFF,
        dark: true,
    }
}

fn is_dark_theme(prefs: &Prefs) -> bool {
    match prefs.theme {
        1 => false,
        2 => true,
        _ => windows_prefers_dark(),
    }
}

fn windows_prefers_dark() -> bool {
    unsafe {
        let mut hkey: HKEY = null_mut();
        let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return true;
        }
        let mut val: u32 = 0;
        let mut sz: u32 = size_of::<u32>() as u32;
        let name = wide("AppsUseLightTheme");
        let ok = RegQueryValueExW(hkey, name.as_ptr(), null_mut(), null_mut(), (&raw mut val).cast(), &mut sz) == 0;
        RegCloseKey(hkey);
        if ok {
            val == 0
        } else {
            true
        }
    }
}

fn disk_bar_color(pct: u32) -> u32 {
    if pct >= 90 {
        RED
    } else if pct >= 75 {
        AMBER
    } else {
        DISK_BLUE
    }
}

fn popup_height(kind: u32, gpu_count: usize, disk_count: usize) -> f32 {
    match kind {
        KIND_CPU | KIND_RAM => 320.0,
        KIND_NET => 376.0,
        KIND_GPU if gpu_count >= 2 => 346.0,
        KIND_DISK => 96.0 + (disk_count.clamp(1, 6) as f32) * 58.0 + 10.0,
        _ => 320.0,
    }
}

fn clamp_popup_pos(anchor_x: i32, anchor_y: i32, w: i32, h: i32, gap: i32, work: (i32, i32, i32, i32)) -> (i32, i32) {
    let (wl, wt, wr, wb) = work;
    let max_x = (wr - w - 8).max(wl + 8);
    let x = (anchor_x - w / 2).clamp(wl + 8, max_x);
    let max_y = (wb - h - 8).max(wt + 8);
    let y = (anchor_y - h - gap).clamp(wt + 8, max_y);
    (x, y)
}

#[derive(Clone)]
struct RowItem {
    name: String,
    value: f64,
    disp: String,
    pid: u32,
}

#[derive(Clone)]
struct GpuAdapter {
    luid: LUID,
    is_integrated: bool,
    load: u32,
}

struct NetState {
    prev_at: Instant,
    prev_down: u64,
    prev_up: u64,
    sess_down: u64,
    sess_up: u64,
    cur_down: f64,
    cur_up: f64,
    hist: VecDeque<(f32, f32)>,
    conns: Vec<RowItem>,
}

struct GpuState {
    adapters: Vec<GpuAdapter>,
    selected: usize,
    prev_at: Instant,
    prev_node: HashMap<u32, u64>, // node -> 100ns running time
    pdh_query: isize,
    pdh_counter: isize,
}

impl Drop for GpuState {
    fn drop(&mut self) {
        if self.pdh_query != 0 {
            unsafe {
                let _ = PdhCloseQuery(self.pdh_query);
            }
            self.pdh_query = 0;
            self.pdh_counter = 0;
        }
    }
}

const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
const PDH_MORE_DATA: i32 = 0x8000_07D2u32 as i32;

#[repr(C)]
#[derive(Clone, Copy)]
struct PdhFmtCountervalue {
    c_status: u32,
    _pad: u32,
    double_value: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PdhFmtCountervalueItemW {
    sz_name: *const u16,
    fmt_value: PdhFmtCountervalue,
}

#[link(name = "pdh")]
extern "system" {
    fn PdhOpenQueryW(data_source: *const u16, user_data: usize, query: *mut isize) -> i32;
    fn PdhAddEnglishCounterW(query: isize, full_path: *const u16, user_data: usize, counter: *mut isize) -> i32;
    fn PdhCollectQueryData(query: isize) -> i32;
    fn PdhGetFormattedCounterArrayW(
        counter: isize,
        format: u32,
        buffer_size: *mut u32,
        item_count: *mut u32,
        item_buffer: *mut PdhFmtCountervalueItemW,
    ) -> i32;
    fn PdhCloseQuery(query: isize) -> i32;
}

/// Parses `pid_<PID>_luid_0x<HIGH>_0x<LOW>_...` from a Windows `\GPU Engine(*)` instance name.
fn parse_gpu_instance(name: &str) -> Option<(u32, i32, u32)> {
    let rest = name.strip_prefix("pid_")?;
    let (pid_str, rest) = rest.split_once("_luid_0x")?;
    let (high_str, rest) = rest.split_once("_0x")?;
    let low_str = rest.split('_').next()?;
    let pid = pid_str.parse::<u32>().ok()?;
    let high = u32::from_str_radix(high_str, 16).ok()? as i32;
    let low = u32::from_str_radix(low_str, 16).ok()?;
    Some((pid, high, low))
}

struct CpuState {
    prev_at: Instant,
    prev_proc: HashMap<u32, u64>,
    cpus: u32,
}

#[derive(Clone)]
struct DiskRow {
    letter: String,
    label: String,
    free_bytes: u64,
    total_bytes: u64,
    used_pct: u32,
}

struct State {
    hwnd: HWND,
    kind: u32,
    w: f32,
    h: f32,
    k: f32,
    closing: bool,
    pal: Palette,
    strings: &'static Text,
    total_pct: u32,
    subtitle: String,
    rows: Vec<RowItem>,
    disks: Vec<DiskRow>,
    max_row_val: f64,
    cpu: Option<CpuState>,
    net: Option<NetState>,
    gpu: Option<GpuState>,
    first_tick: bool,
    gpu_btn_rects: Vec<(f32, f32, f32, f32, usize)>,
}

static POPUP_RECT: [AtomicI32; 4] = [const { AtomicI32::new(0) }; 4];

pub(crate) fn is_open() -> bool {
    POPUP_RECT[2].load(Ordering::Relaxed) > POPUP_RECT[0].load(Ordering::Relaxed)
        && POPUP_RECT[3].load(Ordering::Relaxed) > POPUP_RECT[1].load(Ordering::Relaxed)
}

pub(crate) fn contains_point(x: i32, y: i32) -> bool {
    let l = POPUP_RECT[0].load(Ordering::Relaxed);
    let t = POPUP_RECT[1].load(Ordering::Relaxed);
    let r = POPUP_RECT[2].load(Ordering::Relaxed);
    let b = POPUP_RECT[3].load(Ordering::Relaxed);
    r > l && b > t && x >= l && x < r && y >= t && y < b
}

thread_local! {
    static GFX: RefCell<Option<Gfx>> = const { RefCell::new(None) };
    static GLASS_BMP: RefCell<Option<ID2D1Bitmap>> = const { RefCell::new(None) };
    static ICON_CACHE: RefCell<HashMap<String, Option<ID2D1Bitmap>>> = RefCell::new(HashMap::new());
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Extracts the primary icon of the executable for `pid` into an `ID2D1Bitmap`.
/// Returns `None` for system/console processes without an embedded icon so callers fall back to a letter badge.
unsafe fn extract_exe_icon_bitmap(rt: &ID2D1RenderTarget, pid: u32) -> Option<ID2D1Bitmap> {
    if pid == 0 {
        return None;
    }
    let h: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if h.is_null() {
        return None;
    }
    let mut path_buf = [0u16; 512];
    let mut len = path_buf.len() as u32;
    let got_path = QueryFullProcessImageNameW(h, 0, path_buf.as_mut_ptr(), &mut len) != 0;
    CloseHandle(h);
    if !got_path || len == 0 {
        return None;
    }
    let mut large: HICON = null_mut();
    let count = ExtractIconExW(path_buf.as_ptr(), 0, &mut large, null_mut(), 1);
    if count == 0 || large.is_null() {
        return None;
    }
    let mut info: ICONINFO = std::mem::zeroed();
    if GetIconInfo(large, &mut info) == 0 {
        DestroyIcon(large);
        return None;
    }
    if info.hbmColor.is_null() {
        if !info.hbmMask.is_null() {
            DeleteObject(info.hbmMask);
        }
        DestroyIcon(large);
        return None;
    }
    let mut bm: BITMAP = std::mem::zeroed();
    let got_bm = GetObjectW(info.hbmColor, size_of::<BITMAP>() as i32, (&raw mut bm).cast()) != 0;
    let (w, h_px) = (bm.bmWidth, bm.bmHeight);
    let out = if got_bm && w > 0 && h_px > 0 && w <= 256 && h_px <= 256 {
        let dc = CreateCompatibleDC(null_mut());
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h_px; // top-down
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        let mut px = vec![0u8; (w * h_px * 4) as usize];
        let lines = GetDIBits(dc, info.hbmColor, 0, h_px as u32, px.as_mut_ptr().cast(), &mut bi, DIB_RGB_COLORS);
        DeleteDC(dc);
        if lines > 0 {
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
            let props = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
            };
            rt.CreateBitmap(D2D_SIZE_U { width: w as u32, height: h_px as u32 }, Some(px.as_ptr().cast()), (w * 4) as u32, &props).ok()
        } else {
            None
        }
    } else {
        None
    };
    DeleteObject(info.hbmColor);
    if !info.hbmMask.is_null() {
        DeleteObject(info.hbmMask);
    }
    DestroyIcon(large);
    out
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        if b >= 100.0 * MB {
            format!("{:.0} MB", b / MB)
        } else {
            format!("{:.1} MB", b / MB)
        }
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn format_rate(bps: f64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let v = bps.max(0.0);
    if v >= GB {
        format!("{:.1} GB/s", v / GB)
    } else if v >= MB {
        format!("{:.1} MB/s", v / MB)
    } else if v >= KB {
        format!("{:.0} KB/s", v / KB)
    } else {
        format!("{:.0} B/s", v)
    }
}

fn aggregate_top(entries: impl IntoIterator<Item = (String, f64, u32)>, limit: usize, format_val: impl Fn(f64) -> String) -> Vec<RowItem> {
    let mut grouped: HashMap<String, (String, f64, u32)> = HashMap::new();
    for (name, val, pid) in entries {
        if name.is_empty() || val <= 0.0 {
            continue;
        }
        let key = name.to_ascii_lowercase();
        let entry = grouped.entry(key).or_insert((name, 0.0, pid));
        entry.1 += val;
        if entry.2 == 0 && pid != 0 {
            entry.2 = pid;
        }
    }
    let mut items: Vec<(String, f64, u32)> = grouped.into_values().collect();
    items.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    items
        .into_iter()
        .take(limit)
        .map(|(name, value, pid)| RowItem {
            disp: format_val(value),
            name,
            value,
            pid,
        })
        .collect()
}

fn bar_color(pct: f32) -> u32 {
    if pct >= 75.0 {
        RED
    } else if pct >= 45.0 {
        AMBER
    } else {
        ACCENT
    }
}

fn logical_cpu_count() -> u32 {
    unsafe {
        let mut info: SYSTEM_INFO = std::mem::zeroed();
        GetSystemInfo(&mut info);
        info.dwNumberOfProcessors.max(1)
    }
}

fn snapshot_processes() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap as isize == -1 {
            return out;
        }
        let mut pe: PROCESSENTRY32W = std::mem::zeroed();
        pe.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                let len = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
                let name = String::from_utf16_lossy(&pe.szExeFile[..len]);
                if pe.th32ProcessID != 0 {
                    out.push((pe.th32ProcessID, name));
                }
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    out
}

fn filetime_u64(t: FILETIME) -> u64 {
    u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime)
}

fn read_process_cpu_times(procs: &[(u32, String)]) -> HashMap<u32, u64> {
    let mut map = HashMap::with_capacity(procs.len());
    unsafe {
        for (pid, _) in procs {
            let h: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, *pid);
            if h.is_null() {
                continue;
            }
            let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
            let (mut c, mut e, mut k, mut u) = (z, z, z, z);
            if GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) != 0 {
                map.insert(*pid, filetime_u64(k).saturating_add(filetime_u64(u)));
            }
            CloseHandle(h);
        }
    }
    map
}

fn sample_cpu(st: &mut State) {
    let procs = snapshot_processes();
    let now_times = read_process_cpu_times(&procs);
    let now = Instant::now();
    let Some(cpu) = st.cpu.as_mut() else {
        st.cpu = Some(CpuState {
            prev_at: now,
            prev_proc: now_times,
            cpus: logical_cpu_count(),
        });
        st.total_pct = 0;
        st.subtitle = format!("{} cores", logical_cpu_count());
        st.rows.clear();
        return;
    };
    let elapsed_100ns = now.duration_since(cpu.prev_at).as_nanos() as f64 / 100.0;
    let denom = (elapsed_100ns * f64::from(cpu.cpus)).max(1.0);
    let mut per_app = Vec::new();
    let mut sum_pct = 0.0f64;
    for (pid, name) in &procs {
        if let (Some(&cur), Some(&prev)) = (now_times.get(pid), cpu.prev_proc.get(pid)) {
            if let Some(delta) = cur.checked_sub(prev) {
                let pct = (delta as f64 / denom) * 100.0;
                if pct >= 0.05 {
                    per_app.push((name.clone(), pct, *pid));
                    sum_pct += pct;
                }
            }
        }
    }
    cpu.prev_at = now;
    cpu.prev_proc = now_times;
    st.total_pct = sum_pct.round().clamp(0.0, 100.0) as u32;
    st.subtitle = format!("{} logical CPUs", cpu.cpus);
    st.rows = aggregate_top(per_app, MAX_ROWS, |v| format!("{v:.1}%"));
    st.max_row_val = st.rows.first().map(|r| r.value.max(10.0)).unwrap_or(10.0);
}

fn sample_ram(st: &mut State) {
    unsafe {
        let mut status: MEMORYSTATUSEX = std::mem::zeroed();
        status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut status) != 0 {
            let total = status.ullTotalPhys;
            let used = total.saturating_sub(status.ullAvailPhys);
            st.total_pct = status.dwMemoryLoad;
            st.subtitle = format!("{} / {} {}", format_bytes(used), format_bytes(total), st.strings.popup_mem_used);
        }
    }
    let procs = snapshot_processes();
    let mut entries = Vec::with_capacity(procs.len());
    unsafe {
        for (pid, name) in procs {
            let h: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                continue;
            }
            let mut pmc: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            pmc.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            if K32GetProcessMemoryInfo(h, &mut pmc, pmc.cb) != 0 {
                entries.push((name, pmc.WorkingSetSize as f64, pid));
            }
            CloseHandle(h);
        }
    }
    st.rows = aggregate_top(entries, MAX_ROWS, |v| format_bytes(v as u64));
    st.max_row_val = st.rows.first().map(|r| (r.value * 1.15).max(1.0)).unwrap_or(1.0);
}

fn read_net_totals() -> (u64, u64, String) {
    const HARDWARE: u8 = 1 << 0;
    const FILTER: u8 = 1 << 1;
    let (mut down, mut up) = (0u64, 0u64);
    let mut alias = String::new();
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = null_mut();
        if GetIfTable2(&mut table) != 0 {
            return (0, 0, alias);
        }
        let rows = std::slice::from_raw_parts((&raw const (*table).Table).cast::<windows_sys::Win32::NetworkManagement::IpHelper::MIB_IF_ROW2>(), (*table).NumEntries as usize);
        for row in rows {
            let flags = row.InterfaceAndOperStatusFlags._bitfield;
            if row.OperStatus == IfOperStatusUp && flags & (HARDWARE | FILTER) == HARDWARE {
                down = down.saturating_add(row.InOctets);
                up = up.saturating_add(row.OutOctets);
                if alias.is_empty() {
                    let len = row.Alias.iter().position(|&c| c == 0).unwrap_or(row.Alias.len());
                    alias = String::from_utf16_lossy(&row.Alias[..len]);
                }
            }
        }
        FreeMibTable(table.cast());
    }
    (down, up, alias)
}

fn read_tcp_connections() -> Vec<RowItem> {
    let name_map: HashMap<u32, String> = snapshot_processes().into_iter().collect();
    let mut counts: Vec<(String, f64, u32)> = Vec::new();
    unsafe {
        let mut size: u32 = 0;
        let _ = GetExtendedTcpTable(null_mut(), &mut size, 0, AF_INET_VAL, TCP_TABLE_OWNER_PID_ALL, 0);
        if size == 0 {
            return Vec::new();
        }
        let mut buf = vec![0u8; size as usize];
        if GetExtendedTcpTable(buf.as_mut_ptr().cast(), &mut size, 0, AF_INET_VAL, TCP_TABLE_OWNER_PID_ALL, 0) != 0 {
            return Vec::new();
        }
        let table = &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID);
        let rows: &[MIB_TCPROW_OWNER_PID] = std::slice::from_raw_parts(table.table.as_ptr(), table.dwNumEntries as usize);
        for row in rows {
            // Count ESTABLISHED (5) and SYN_SENT (3) connections.
            if row.dwState == 5 || row.dwState == 3 {
                if let Some(name) = name_map.get(&row.dwOwningPid) {
                    counts.push((name.clone(), 1.0, row.dwOwningPid));
                }
            }
        }
    }
    aggregate_top(counts, NET_ROWS, |v| format!("{:.0} TCP", v))
}

fn sample_net(st: &mut State) {
    let (down, up, alias) = read_net_totals();
    let now = Instant::now();
    let conns = read_tcp_connections();
    let sub = if alias.is_empty() { "30s".to_owned() } else { alias };
    let Some(net) = st.net.as_mut() else {
        let mut hist = VecDeque::with_capacity(NET_HIST_LEN);
        hist.push_back((0.0, 0.0));
        st.net = Some(NetState {
            prev_at: now,
            prev_down: down,
            prev_up: up,
            sess_down: 0,
            sess_up: 0,
            cur_down: 0.0,
            cur_up: 0.0,
            hist,
            conns,
        });
        st.subtitle = sub;
        return;
    };
    let secs = now.duration_since(net.prev_at).as_secs_f64().max(0.05);
    let d_delta = down.saturating_sub(net.prev_down);
    let u_delta = up.saturating_sub(net.prev_up);
    net.prev_at = now;
    net.prev_down = down;
    net.prev_up = up;
    net.sess_down = net.sess_down.saturating_add(d_delta);
    net.sess_up = net.sess_up.saturating_add(u_delta);
    net.cur_down = d_delta as f64 / secs;
    net.cur_up = u_delta as f64 / secs;
    net.hist.push_back((net.cur_down as f32, net.cur_up as f32));
    while net.hist.len() > NET_HIST_LEN {
        net.hist.pop_front();
    }
    net.conns = conns;
    st.subtitle = sub;
}

fn enum_gpu_adapters() -> Vec<GpuAdapter> {
    const RENDER_SUPPORTED: u32 = 1 << 0;
    const SOFTWARE_DEVICE: u32 = 1 << 2;
    const HYBRID_DISCRETE: u32 = 1 << 4;
    const HYBRID_INTEGRATED: u32 = 1 << 5;
    const INDIRECT_DISPLAY: u32 = 1 << 6;
    const DETACHABLE: u32 = 1 << 10;
    const INTEGRATED_VRAM_MAX: u64 = 512 * 1024 * 1024;

    let mut out = Vec::new();
    unsafe {
        let mut cards: [D3DKMT_ADAPTERINFO; 16] = std::mem::zeroed();
        let mut list = D3DKMT_ENUMADAPTERS2 { NumAdapters: cards.len() as u32, pAdapters: cards.as_mut_ptr() };
        if D3DKMTEnumAdapters2(&mut list) < 0 {
            return out;
        }
        for card in &cards[..list.NumAdapters as usize] {
            let mut adapter_type: D3DKMT_ADAPTERTYPE = std::mem::zeroed();
            let mut q_type = D3DKMT_QUERYADAPTERINFO {
                hAdapter: card.hAdapter,
                Type: KMTQAITYPE_ADAPTERTYPE,
                pPrivateDriverData: (&raw mut adapter_type).cast(),
                PrivateDriverDataSize: size_of::<D3DKMT_ADAPTERTYPE>() as u32,
            };
            let has_type = D3DKMTQueryAdapterInfo(&mut q_type) >= 0;
            let flags = adapter_type.Anonymous.Value;
            if has_type && (flags & RENDER_SUPPORTED == 0 || flags & (SOFTWARE_DEVICE | INDIRECT_DISPLAY) != 0) {
                D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: card.hAdapter });
                continue;
            }
            let is_integrated = if has_type && flags & HYBRID_INTEGRATED != 0 {
                true
            } else if has_type && flags & (HYBRID_DISCRETE | DETACHABLE) != 0 {
                false
            } else {
                let mut seg: D3DKMT_SEGMENTSIZEINFO = std::mem::zeroed();
                let mut q_seg = D3DKMT_QUERYADAPTERINFO {
                    hAdapter: card.hAdapter,
                    Type: KMTQAITYPE_GETSEGMENTSIZE,
                    pPrivateDriverData: (&raw mut seg).cast(),
                    PrivateDriverDataSize: size_of::<D3DKMT_SEGMENTSIZEINFO>() as u32,
                };
                D3DKMTQueryAdapterInfo(&mut q_seg) >= 0 && seg.DedicatedVideoMemorySize <= INTEGRATED_VRAM_MAX
            };
            D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: card.hAdapter });
            out.push(GpuAdapter {
                luid: card.AdapterLuid,
                is_integrated,
                load: 0,
            });
        }
    }
    // Sort iGPU first, dGPU second for consistent toggle order.
    out.sort_by_key(|a| !a.is_integrated);
    out
}

unsafe fn query_gpu_stat(luid: LUID, kind: D3DKMT_QUERYSTATISTICS_TYPE, node: u32) -> Option<D3DKMT_QUERYSTATISTICS_RESULT> {
    let mut query: D3DKMT_QUERYSTATISTICS = std::mem::zeroed();
    query.Type = kind;
    query.AdapterLuid = luid;
    query.Anonymous.QueryNode.NodeId = node;
    (D3DKMTQueryStatistics(&raw mut query) >= 0).then(|| std::ptr::read_volatile(&raw const query.QueryResult))
}

fn read_gpu_node_times(luid: LUID) -> HashMap<u32, u64> {
    let mut node_times = HashMap::new();
    unsafe {
        let Some(info) = query_gpu_stat(luid, D3DKMT_QUERYSTATISTICS_ADAPTER, 0) else {
            return node_times;
        };
        let nodes = info.AdapterInformation.NodeCount;
        for node in 0..nodes {
            if let Some(n) = query_gpu_stat(luid, D3DKMT_QUERYSTATISTICS_NODE, node) {
                node_times.insert(node, n.NodeInformation.GlobalInformation.RunningTime as u64);
            }
        }
    }
    node_times
}

fn open_gpu_pdh() -> (isize, isize) {
    unsafe {
        let mut query: isize = 0;
        if PdhOpenQueryW(null(), 0, &mut query) != 0 {
            return (0, 0);
        }
        let path = wide("\\GPU Engine(*)\\Utilization Percentage");
        let mut counter: isize = 0;
        if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 {
            let _ = PdhCloseQuery(query);
            return (0, 0);
        }
        let _ = PdhCollectQueryData(query);
        (query, counter)
    }
}

fn collect_gpu_per_pid(query: isize, counter: isize, luid: LUID) -> HashMap<u32, f64> {
    let mut by_pid: HashMap<u32, f64> = HashMap::new();
    if query == 0 || counter == 0 {
        return by_pid;
    }
    unsafe {
        if PdhCollectQueryData(query) != 0 {
            return by_pid;
        }
        let mut buf_size: u32 = 0;
        let mut count: u32 = 0;
        let st = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut buf_size, &mut count, null_mut());
        if st != PDH_MORE_DATA || buf_size == 0 {
            return by_pid;
        }
        let mut buf = vec![0u64; (buf_size as usize).div_ceil(8)];
        if PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut buf_size,
            &mut count,
            buf.as_mut_ptr().cast(),
        ) != 0
        {
            return by_pid;
        }
        let items = std::slice::from_raw_parts(buf.as_ptr().cast::<PdhFmtCountervalueItemW>(), count as usize);
        for it in items {
            if it.fmt_value.c_status > 1 || it.sz_name.is_null() {
                continue;
            }
            let val = it.fmt_value.double_value;
            if val < 0.05 || !val.is_finite() {
                continue;
            }
            let mut len = 0usize;
            while len < 260 && *it.sz_name.add(len) != 0 {
                len += 1;
            }
            let name = String::from_utf16_lossy(std::slice::from_raw_parts(it.sz_name, len));
            if let Some((pid, high, low)) = parse_gpu_instance(&name) {
                if high == luid.HighPart && low == luid.LowPart {
                    let entry = by_pid.entry(pid).or_insert(0.0);
                    *entry = (*entry + val).min(100.0);
                }
            }
        }
    }
    by_pid
}

fn sample_gpu(st: &mut State) {
    let now = Instant::now();
    if st.gpu.is_none() {
        let adapters = enum_gpu_adapters();
        let node_times = adapters.first().map(|ad| read_gpu_node_times(ad.luid)).unwrap_or_default();
        let (pdh_query, pdh_counter) = open_gpu_pdh();
        st.gpu = Some(GpuState {
            adapters,
            selected: 0,
            prev_at: now,
            prev_node: node_times,
            pdh_query,
            pdh_counter,
        });
        st.total_pct = 0;
        st.subtitle = "GPU".to_owned();
        st.rows.clear();
        return;
    }
    let Some(gpu) = st.gpu.as_mut() else { return };
    if gpu.adapters.is_empty() {
        st.total_pct = 0;
        st.rows.clear();
        return;
    }
    let sel = gpu.selected.min(gpu.adapters.len() - 1);
    let luid = gpu.adapters[sel].luid;
    let node_times = read_gpu_node_times(luid);
    let ticks = now.duration_since(gpu.prev_at).as_nanos() as f64 / 100.0;

    let mut max_node_pct = 0.0f64;
    if ticks > 0.0 {
        for (&node, &cur) in &node_times {
            if let Some(&prev) = gpu.prev_node.get(&node) {
                if let Some(d) = cur.checked_sub(prev) {
                    let pct = (d as f64 / ticks) * 100.0;
                    if pct > max_node_pct {
                        max_node_pct = pct;
                    }
                }
            }
        }
    }
    gpu.prev_at = now;
    gpu.prev_node = node_times;

    let procs: HashMap<u32, String> = snapshot_processes().into_iter().collect();
    let by_pid = collect_gpu_per_pid(gpu.pdh_query, gpu.pdh_counter, luid);
    let mut per_app = Vec::new();
    for (pid, pct) in by_pid {
        if let Some(name) = procs.get(&pid) {
            per_app.push((name.clone(), pct, pid));
        }
    }
    let total = max_node_pct.round().clamp(0.0, 100.0) as u32;
    gpu.adapters[sel].load = total;
    st.total_pct = total;
    st.subtitle = if gpu.adapters[sel].is_integrated { "iGPU".to_owned() } else { "dGPU".to_owned() };
    st.rows = aggregate_top(per_app, MAX_ROWS, |v| format!("{v:.1}%"));
    st.max_row_val = st.rows.first().map(|r| r.value.max(10.0)).unwrap_or(10.0);
}

fn enum_fixed_disks() -> Vec<DiskRow> {
    const DRIVE_FIXED: u32 = 3;
    let drives = unsafe { GetLogicalDrives() };
    let mut out = Vec::new();
    for i in 0..26 {
        if drives & (1 << i) == 0 {
            continue;
        }
        let ch = (b'A' + i as u8) as char;
        let root = [u16::from(b'A') + i as u16, u16::from(b':'), u16::from(b'\\'), 0];
        let mut free = 0u64;
        let mut total = 0u64;
        let ok = unsafe {
            GetDriveTypeW(root.as_ptr()) == DRIVE_FIXED
                && GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut total, null_mut()) != 0
        };
        if !ok || total == 0 {
            continue;
        }
        let mut vol = [0u16; 64];
        let has_name = unsafe {
            GetVolumeInformationW(
                root.as_ptr(),
                vol.as_mut_ptr(),
                vol.len() as u32,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
                0,
            ) != 0
        };
        let label = if has_name {
            let len = vol.iter().position(|&c| c == 0).unwrap_or(vol.len());
            let s = String::from_utf16_lossy(&vol[..len]).trim().to_owned();
            if s.is_empty() { format!("{ch}:") } else { s }
        } else {
            format!("{ch}:")
        };
        let used_pct = ((total.saturating_sub(free) as f64 / total as f64) * 100.0).round().clamp(0.0, 100.0) as u32;
        out.push(DiskRow {
            letter: format!("{ch}:"),
            label,
            free_bytes: free,
            total_bytes: total,
            used_pct,
        });
    }
    out
}

fn sample_disk(st: &mut State) {
    let disks = enum_fixed_disks();
    let (mut sum_free, mut sum_total) = (0u64, 0u64);
    for d in &disks {
        sum_free = sum_free.saturating_add(d.free_bytes);
        sum_total = sum_total.saturating_add(d.total_bytes);
    }
    st.total_pct = if sum_total > 0 {
        ((sum_total.saturating_sub(sum_free) as f64 / sum_total as f64) * 100.0).round().clamp(0.0, 100.0) as u32
    } else {
        0
    };
    st.subtitle = format!("{} {} / {}", format_bytes(sum_free), st.strings.popup_disk_free, format_bytes(sum_total));
    st.disks = disks;
}

fn sample_current(st: &mut State) {
    match st.kind {
        KIND_CPU => sample_cpu(st),
        KIND_RAM => sample_ram(st),
        KIND_NET => sample_net(st),
        KIND_GPU => sample_gpu(st),
        KIND_DISK => sample_disk(st),
        _ => {}
    }
}

fn animations_enabled() -> bool {
    let mut on = 1i32;
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    on != 0
}

/// Toggles the flyout for `kind` (`0=CPU, 1=RAM, 2=NET, 3=GPU, 4=DISK`) anchored above screen point `(anchor_x, anchor_y)`.
pub fn toggle(owner: HWND, kind: u32, anchor_x: i32, anchor_y: i32) {
    if kind > KIND_DISK {
        return;
    }
    let same = STATE.with(|s| s.borrow().as_ref().map(|st| !st.closing && st.kind == kind).unwrap_or(false));
    if same {
        close_animated();
        return;
    }
    close();
    unsafe {
        let hinst = GetModuleHandleW(null());
        let class = wide("PuwBarWidgetPopup");
        let mut wc: WNDCLASSEXW = std::mem::zeroed();
        wc.cbSize = size_of::<WNDCLASSEXW>() as u32;
        wc.style = CS_HREDRAW | CS_VREDRAW;
        wc.lpfnWndProc = Some(wnd_proc);
        wc.hInstance = hinst;
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.lpszClassName = class.as_ptr();
        RegisterClassExW(&wc);

        let old_dpi = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let pt = POINT { x: anchor_x, y: anchor_y };
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(mon, &mut mi);
        let (mut dx, mut dy) = (96u32, 96u32);
        if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) != 0 || dx < 96 {
            dx = 96;
        }
        let k = dx as f32 / 96.0;

        let prefs = tap::prefs();
        let dark = is_dark_theme(&prefs);
        let pal = resolve_palette(prefs.style, dark, prefs.taskbar_tint);
        let strings = prefs.lang.text();

        let gpu_count = if kind == KIND_GPU { enum_gpu_adapters().len() } else { 0 };
        let disk_count = if kind == KIND_DISK { enum_fixed_disks().len() } else { 0 };
        let h_dip = popup_height(kind, gpu_count, disk_count);
        let (w_px, h_px) = ((POPUP_W * k).round() as i32, (h_dip * k).round() as i32);
        let (x, y) = clamp_popup_pos(
            anchor_x,
            anchor_y,
            w_px,
            h_px,
            (8.0 * k).round() as i32,
            (mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom),
        );

        let captured = capture_screen_bgra(x, y, w_px, h_px);

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
            class.as_ptr(),
            wide("PuwBar").as_ptr(),
            WS_POPUP,
            x,
            y,
            w_px,
            h_px,
            owner,
            null_mut(),
            hinst,
            null(),
        );
        if hwnd.is_null() {
            SetThreadDpiAwarenessContext(old_dpi);
            return;
        }
        let no_round: i32 = 1;
        DwmSetWindowAttribute(hwnd, 33, (&no_round as *const i32).cast(), 4);
        let dark_val: i32 = i32::from(pal.dark);
        DwmSetWindowAttribute(hwnd, 20, (&dark_val as *const i32).cast(), 4);

        let win_h = windows::Win32::Foundation::HWND(hwnd as _);
        let gfx_res = if captured.is_some() {
            Gfx::new_plain(win_h, w_px, h_px)
        } else {
            Gfx::new(win_h, w_px, h_px, RADIUS * k, None)
        };
        let gfx = match gfx_res {
            Ok(g) => g,
            Err(_) => {
                DestroyWindow(hwnd);
                SetThreadDpiAwarenessContext(old_dpi);
                return;
            }
        };
        let glass_bmp = captured.and_then(|bgra| {
            let (s_style, s_tint, s_blur) =
                shader_params_for_style(prefs.style, dark, prefs.taskbar_tint, prefs.taskbar_blur);
            gfx.create_glass_bitmap(
                &bgra,
                w_px as u32,
                h_px as u32,
                RADIUS * k,
                k,
                s_style,
                dark,
                s_tint,
                s_blur,
            )
            .ok()
        });

        let mut st = State {
            hwnd,
            kind,
            w: POPUP_W,
            h: h_dip,
            k,
            closing: false,
            pal,
            strings,
            total_pct: 0,
            subtitle: String::new(),
            rows: Vec::new(),
            disks: Vec::new(),
            max_row_val: 10.0,
            cpu: None,
            net: None,
            gpu: None,
            first_tick: true,
            gpu_btn_rects: Vec::new(),
        };
        sample_current(&mut st);

        POPUP_RECT[0].store(x, Ordering::Relaxed);
        POPUP_RECT[1].store(y, Ordering::Relaxed);
        POPUP_RECT[2].store(x + w_px, Ordering::Relaxed);
        POPUP_RECT[3].store(y + h_px, Ordering::Relaxed);
        GFX.with(|g| *g.borrow_mut() = Some(gfx));
        GLASS_BMP.with(|b| *b.borrow_mut() = glass_bmp);
        STATE.with(|s| *s.borrow_mut() = Some(st));
        paint(hwnd);
        if animations_enabled() {
            GFX.with(|g| {
                if let Some(gfx) = g.borrow().as_ref() {
                    gfx.animate_open(w_px as f32, h_px as f32, 6.0 * k, OPEN_ANIM_MS);
                }
            });
        }
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetTimer(hwnd, TIMER_TICK, FIRST_TICK_MS, None);
        SetThreadDpiAwarenessContext(old_dpi);
    }
}

/// Plays a short close animation and then calls `close()` to free buffers and trim PuwBar's own working set.
pub fn close_animated() {
    for slot in &POPUP_RECT {
        slot.store(0, Ordering::Relaxed);
    }
    if !animations_enabled() {
        close();
        return;
    }
    let target = STATE.with(|s| {
        let mut br = s.borrow_mut();
        let st = br.as_mut()?;
        if st.closing {
            return None;
        }
        st.closing = true;
        Some((st.hwnd, st.w * st.k, st.h * st.k, st.k))
    });
    let Some((hwnd, w_px, h_px, k)) = target else {
        return;
    };
    unsafe {
        KillTimer(hwnd, TIMER_TICK);
        GFX.with(|g| {
            if let Some(gfx) = g.borrow().as_ref() {
                gfx.animate_close(w_px, h_px, 4.0 * k, i64::from(CLOSE_ANIM_MS));
            }
        });
        SetTimer(hwnd, TIMER_CLOSE, CLOSE_ANIM_MS + 10, None);
    }
}

/// Closes the flyout if open, frees every buffer/surface, and trims only PuwBar's own working set.
pub fn close() {
    for slot in &POPUP_RECT {
        slot.store(0, Ordering::Relaxed);
    }
    let hwnd = STATE.with(|s| s.borrow().as_ref().map(|st| st.hwnd));
    let Some(hwnd) = hwnd else {
        return;
    };
    unsafe {
        KillTimer(hwnd, TIMER_TICK);
        KillTimer(hwnd, TIMER_CLOSE);
        ICON_CACHE.with(|c| c.borrow_mut().clear());
        GLASS_BMP.with(|b| *b.borrow_mut() = None);
        GFX.with(|g| *g.borrow_mut() = None);
        STATE.with(|s| *s.borrow_mut() = None);
        DestroyWindow(hwnd);
        // Free only PuwBar's own working set pages back to Windows.
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER if w == TIMER_CLOSE => {
            close();
            0
        }
        WM_TIMER if w == TIMER_TICK => {
            let need_switch = STATE.with(|s| {
                let mut br = s.borrow_mut();
                let Some(st) = br.as_mut() else { return false };
                sample_current(st);
                let first = st.first_tick;
                st.first_tick = false;
                first
            });
            if need_switch {
                SetTimer(hwnd, TIMER_TICK, REFRESH_MS, None);
            }
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_PAINT => {
            paint(hwnd);
            ValidateRect(hwnd, null());
            0
        }
        WM_LBUTTONDOWN => {
            let k = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
            let x = (l & 0xffff) as i16 as f32 / k;
            let y = ((l >> 16) & 0xffff) as i16 as f32 / k;
            let clicked = STATE.with(|s| {
                let mut br = s.borrow_mut();
                let Some(st) = br.as_mut() else { return false };
                if let Some(&(_, _, _, _, idx)) = st.gpu_btn_rects.iter().find(|&&(rx, ry, rw, rh, _)| x >= rx && x <= rx + rw && y >= ry && y <= ry + rh) {
                    if let Some(gpu) = st.gpu.as_mut() {
                        if gpu.selected != idx {
                            gpu.selected = idx;
                            gpu.prev_node.clear();
                            gpu.prev_at = Instant::now();
                            st.rows.clear();
                            st.total_pct = gpu.adapters.get(idx).map(|a| a.load).unwrap_or(0);
                            st.first_tick = true;
                            return true;
                        }
                    }
                }
                false
            });
            if clicked {
                SetTimer(hwnd, TIMER_TICK, FIRST_TICK_MS, None);
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_KEYDOWN if w == VK_ESCAPE as usize => {
            close_animated();
            0
        }
        WM_ACTIVATE if (w & 0xffff) == WA_INACTIVE as usize => {
            close_animated();
            0
        }
        WM_CLOSE => {
            close_animated();
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

struct Pen<'a> {
    g: &'a Gfx,
    pal: Palette,
}

impl<'a> Pen<'a> {
    unsafe fn fill(&self, r: (f32, f32, f32, f32), rad: f32, col: u32) {
        self.g.set_color(col);
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F { left: r.0, top: r.1, right: r.0 + r.2, bottom: r.1 + r.3 },
            radiusX: rad,
            radiusY: rad,
        };
        self.g.rt.FillRoundedRectangle(&rr, &self.g.brush);
    }
    unsafe fn stroke(&self, r: (f32, f32, f32, f32), rad: f32, col: u32, w: f32) {
        self.g.set_color(col);
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F { left: r.0 + 0.5, top: r.1 + 0.5, right: r.0 + r.2 - 0.5, bottom: r.1 + r.3 - 0.5 },
            radiusX: rad,
            radiusY: rad,
        };
        self.g.rt.DrawRoundedRectangle(&rr, &self.g.brush, w, None);
    }
    unsafe fn text(&self, r: (f32, f32, f32, f32), s: &str, sz: f32, bold: bool, col: u32, align: u8) {
        let weight = if bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
        let Ok(fmt) = self.g.dw.CreateTextFormat(
            self.g.title_family,
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            sz,
            w!(""),
        ) else {
            return;
        };
        let _ = fmt.SetTextAlignment(match align {
            1 => DWRITE_TEXT_ALIGNMENT_CENTER,
            2 => DWRITE_TEXT_ALIGNMENT_TRAILING,
            _ => DWRITE_TEXT_ALIGNMENT_LEADING,
        });
        let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        if let Ok(trim) = self.g.dw.CreateEllipsisTrimmingSign(&fmt) {
            let _ = fmt.SetTrimming(
                &DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                },
                &trim,
            );
        }
        let u16s: Vec<u16> = s.encode_utf16().collect();
        self.g.set_color(col);
        self.g.rt.DrawText(
            &u16s,
            &fmt,
            &D2D_RECT_F { left: r.0, top: r.1, right: r.0 + r.2, bottom: r.1 + r.3 },
            &self.g.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
    unsafe fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, col: u32, w: f32) {
        self.g.set_color(col);
        self.g.rt.DrawLine(Vector2 { X: x0, Y: y0 }, Vector2 { X: x1, Y: y1 }, &self.g.brush, w, None);
    }
    unsafe fn draw_rows(&self, y0: f32, width: f32, rows: &[RowItem], max_val: f64, force_col: Option<u32>, empty_msg: &str) {
        if rows.is_empty() {
            self.fill((PAD, y0, width, 36.0), 10.0, self.pal.card);
            self.text((PAD + 12.0, y0, width - 24.0, 36.0), empty_msg, 12.0, false, self.pal.muted, 1);
            return;
        }
        for (i, row) in rows.iter().enumerate() {
            let ry = y0 + i as f32 * 36.0;
            let rh = 32.0;
            self.fill((PAD, ry, width, rh), 9.0, self.pal.card);
            let key = row.name.to_ascii_lowercase();
            let drew_icon = ICON_CACHE.with(|cache| {
                let mut map = cache.borrow_mut();
                let entry = map.entry(key).or_insert_with(|| extract_exe_icon_bitmap(&self.g.rt, row.pid));
                if let Some(bmp) = entry.as_ref() {
                    let dst = D2D_RECT_F { left: PAD + 7.0, top: ry + 6.0, right: PAD + 27.0, bottom: ry + 26.0 };
                    self.g.rt.DrawBitmap(bmp, Some(&dst), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                    true
                } else {
                    false
                }
            });
            if !drew_icon {
                let badge_col = BADGE_COLORS[i % BADGE_COLORS.len()];
                self.fill((PAD + 7.0, ry + 6.0, 20.0, 20.0), 6.0, badge_col);
                let ch = row.name.chars().next().unwrap_or('?').to_ascii_uppercase().to_string();
                self.text((PAD + 7.0, ry + 6.0, 20.0, 20.0), &ch, 10.5, true, 0xFFFFFFFF, 1);
            }

            let bar_w = width - 102.0;
            self.text((PAD + 34.0, ry + 2.0, bar_w, 18.0), &row.name, 12.0, true, self.pal.text, 0);
            let frac = (row.value / max_val.max(0.01)).clamp(0.03, 1.0) as f32;
            self.fill((PAD + 34.0, ry + 22.0, bar_w, 3.5), 1.75, self.pal.track);
            let fill_col = force_col.unwrap_or_else(|| bar_color(frac * 100.0));
            self.fill((PAD + 34.0, ry + 22.0, bar_w * frac, 3.5), 1.75, fill_col);
            self.text((PAD + width - 64.0, ry, 56.0, rh), &row.disp, 12.0, true, self.pal.text, 2);
        }
    }
}

unsafe fn paint(hwnd: HWND) {
    let k = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    GFX.with(|gb| {
        let g_ref = gb.borrow();
        let Some(g) = g_ref.as_ref() else { return };
        STATE.with(|sb| {
            let mut st_ref = sb.borrow_mut();
            let Some(st) = st_ref.as_mut() else { return };
            st.gpu_btn_rects.clear();
            let p = Pen { g, pal: st.pal };
            let cw = st.w - PAD * 2.0;

            g.rt.BeginDraw();
            g.rt.SetTransform(&windows_numerics::Matrix3x2::scale(k, k));
            g.rt.Clear(Some(&color(0x00000000)));

            // Draw actual `liquid.hlsl` shader backdrop when available; otherwise fallback to flat frame.
            let drew_shader = GLASS_BMP.with(|b| {
                let br = b.borrow();
                if let Some(bmp) = br.as_ref() {
                    let dst = D2D_RECT_F { left: 0.0, top: 0.0, right: st.w, bottom: st.h };
                    g.rt.DrawBitmap(bmp, Some(&dst), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                    true
                } else {
                    false
                }
            });
            if !drew_shader {
                p.fill((0.0, 0.0, st.w, st.h), RADIUS, p.pal.bg);
                p.stroke((0.0, 0.0, st.w, st.h), RADIUS, p.pal.border, 1.0);
            }

            let title = match st.kind {
                KIND_CPU => "CPU",
                KIND_RAM => "RAM",
                KIND_NET => "Mạng",
                KIND_DISK => st.strings.popup_disk_title,
                _ => "GPU",
            };
            let title_str = if st.kind == KIND_NET && st.strings.popup_net_down == "Download" {
                "Network"
            } else {
                title
            };
            p.text((PAD, 12.0, cw - 78.0, 22.0), title_str, 15.0, true, p.pal.text, 0);
            p.text((PAD, 33.0, cw - 78.0, 16.0), &st.subtitle, 11.0, false, p.pal.muted, 0);
            if st.kind != KIND_NET {
                p.text((PAD + cw - 76.0, 12.0, 76.0, 34.0), &format!("{}%", st.total_pct), 20.0, true, p.pal.text, 2);
            }
            p.line(PAD, 54.0, PAD + cw, 54.0, p.pal.line, 1.0);

            match st.kind {
                KIND_CPU | KIND_RAM => {
                    let frac = (st.total_pct as f32 / 100.0).clamp(0.0, 1.0);
                    p.fill((PAD, 63.0, cw, 6.0), 3.0, p.pal.track);
                    if frac > 0.0 {
                        p.fill((PAD, 63.0, (cw * frac).max(6.0), 6.0), 3.0, bar_color(st.total_pct as f32));
                    }
                    p.text((PAD, 74.0, cw, 16.0), st.strings.popup_top_apps, 10.5, true, p.pal.muted, 0);
                    p.draw_rows(93.0, cw, &st.rows, st.max_row_val, None, st.strings.popup_no_activity);
                }
                KIND_DISK => {
                    let frac = (st.total_pct as f32 / 100.0).clamp(0.0, 1.0);
                    p.fill((PAD, 63.0, cw, 6.0), 3.0, p.pal.track);
                    if frac > 0.0 {
                        p.fill((PAD, 63.0, (cw * frac).max(6.0), 6.0), 3.0, disk_bar_color(st.total_pct));
                    }
                    p.text((PAD, 74.0, cw, 16.0), st.strings.popup_disk_list, 10.5, true, p.pal.muted, 0);
                    for (i, d) in st.disks.iter().take(MAX_ROWS).enumerate() {
                        let ry = 95.0 + i as f32 * 58.0;
                        let rh = 52.0;
                        let col = disk_bar_color(d.used_pct);
                        p.fill((PAD, ry, cw, rh), 10.0, p.pal.card);
                        p.fill((PAD + 8.0, ry + 12.0, 28.0, 28.0), 7.0, col);
                        p.text((PAD + 8.0, ry + 12.0, 28.0, 28.0), &d.letter, 11.5, true, 0xFFFFFFFF, 1);

                        let tx = PAD + 44.0;
                        let tw = cw - 54.0;
                        p.text((tx, ry + 5.0, tw * 0.56, 16.0), &d.label, 12.0, true, p.pal.text, 0);
                        p.text(
                            (tx + tw * 0.56, ry + 5.0, tw * 0.44, 16.0),
                            &format!("{} {}", format_bytes(d.free_bytes), st.strings.popup_disk_free),
                            11.5,
                            true,
                            p.pal.text,
                            2,
                        );
                        let frac = (d.used_pct as f32 / 100.0).clamp(0.02, 1.0);
                        p.fill((tx, ry + 26.0, tw, 4.0), 2.0, p.pal.track);
                        p.fill((tx, ry + 26.0, tw * frac, 4.0), 2.0, col);
                        let used = d.total_bytes.saturating_sub(d.free_bytes);
                        p.text(
                            (tx, ry + 33.0, tw, 14.0),
                            &format!("{} / {} · {}%", format_bytes(used), format_bytes(d.total_bytes), d.used_pct),
                            10.0,
                            false,
                            p.pal.muted,
                            0,
                        );
                    }
                }
                KIND_GPU => {
                    let mut y = 62.0;
                    if let Some(gpu) = st.gpu.as_ref() {
                        if gpu.adapters.len() >= 2 {
                            p.fill((PAD, y, cw, 30.0), 9.0, p.pal.card);
                            p.stroke((PAD, y, cw, 30.0), 9.0, p.pal.line, 1.0);
                            let bw = (cw - 6.0) / 2.0;
                            for (i, ad) in gpu.adapters.iter().take(2).enumerate() {
                                let bx = PAD + 3.0 + i as f32 * bw;
                                let rect = (bx, y + 3.0, bw, 24.0);
                                if i == gpu.selected {
                                    p.fill(rect, 7.0, p.pal.card_hot);
                                    p.stroke(rect, 7.0, p.pal.border, 1.0);
                                }
                                let lbl = if ad.is_integrated {
                                    format!("iGPU · {}%", ad.load)
                                } else {
                                    format!("dGPU · {}%", ad.load)
                                };
                                let col = if i == gpu.selected { p.pal.text } else { p.pal.muted };
                                p.text(rect, &lbl, 11.5, true, col, 1);
                                st.gpu_btn_rects.push((rect.0, rect.1, rect.2, rect.3, i));
                            }
                            y += 38.0;
                        }
                    }
                    p.text((PAD, y, cw, 16.0), st.strings.popup_gpu_apps, 10.5, true, p.pal.muted, 0);
                    p.draw_rows(y + 19.0, cw, &st.rows, st.max_row_val, None, st.strings.popup_no_activity);
                }
                KIND_NET => {
                    if let Some(net) = st.net.as_ref() {
                        let kw = (cw - 8.0) / 2.0;
                        // Download KPI
                        p.fill((PAD, 63.0, kw, 56.0), 10.0, p.pal.card);
                        p.stroke((PAD, 63.0, kw, 56.0), 10.0, p.pal.line, 1.0);
                        p.text((PAD + 10.0, 67.0, kw - 18.0, 15.0), &format!("▼ {}", st.strings.popup_net_down), 10.5, true, DOWN_COL, 0);
                        p.text((PAD + 10.0, 82.0, kw - 18.0, 20.0), &format_rate(net.cur_down), 14.5, true, p.pal.text, 0);
                        p.text((PAD + 10.0, 101.0, kw - 18.0, 14.0), &format!("{}: {}", st.strings.popup_session, format_bytes(net.sess_down)), 10.0, false, p.pal.muted, 0);
                        // Upload KPI
                        let ux = PAD + kw + 8.0;
                        p.fill((ux, 63.0, kw, 56.0), 10.0, p.pal.card);
                        p.stroke((ux, 63.0, kw, 56.0), 10.0, p.pal.line, 1.0);
                        p.text((ux + 10.0, 67.0, kw - 18.0, 15.0), &format!("▲ {}", st.strings.popup_net_up), 10.5, true, UP_COL, 0);
                        p.text((ux + 10.0, 82.0, kw - 18.0, 20.0), &format_rate(net.cur_up), 14.5, true, p.pal.text, 0);
                        p.text((ux + 10.0, 101.0, kw - 18.0, 14.0), &format!("{}: {}", st.strings.popup_session, format_bytes(net.sess_up)), 10.0, false, p.pal.muted, 0);

                        // Sparkline card
                        let cy = 127.0;
                        let ch = 68.0;
                        p.fill((PAD, cy, cw, ch), 10.0, p.pal.card);
                        p.stroke((PAD, cy, cw, ch), 10.0, p.pal.line, 1.0);
                        let peak = net
                            .hist
                            .iter()
                            .fold(1024.0f32, |m, &(d, u)| m.max(d).max(u));
                        p.text((PAD + 10.0, cy + 4.0, 48.0, 14.0), "30s", 10.0, false, p.pal.muted, 0);
                        p.text((PAD + 10.0, cy + 4.0, cw - 20.0, 14.0), &format!("{}: {}", st.strings.popup_net_peak, format_rate(f64::from(peak))), 10.0, false, p.pal.muted, 2);
                        let gx0 = PAD + 10.0;
                        let gy0 = cy + 20.0;
                        let gw = cw - 20.0;
                        let gh = ch - 26.0;
                        p.line(gx0, gy0 + gh * 0.5, gx0 + gw, gy0 + gh * 0.5, p.pal.line, 1.0);
                        if net.hist.len() >= 2 {
                            let step = gw / (net.hist.len() - 1) as f32;
                            for i in 1..net.hist.len() {
                                let (d0, u0) = net.hist[i - 1];
                                let (d1, u1) = net.hist[i];
                                let x0 = gx0 + (i - 1) as f32 * step;
                                let x1 = gx0 + i as f32 * step;
                                let yd0 = gy0 + gh - (d0 / peak).clamp(0.0, 1.0) * (gh - 2.0) - 1.0;
                                let yd1 = gy0 + gh - (d1 / peak).clamp(0.0, 1.0) * (gh - 2.0) - 1.0;
                                let yu0 = gy0 + gh - (u0 / peak).clamp(0.0, 1.0) * (gh - 2.0) - 1.0;
                                let yu1 = gy0 + gh - (u1 / peak).clamp(0.0, 1.0) * (gh - 2.0) - 1.0;
                                p.line(x0, yd0, x1, yd1, DOWN_COL, 1.8);
                                p.line(x0, yu0, x1, yu1, UP_COL, 1.6);
                            }
                        }
                        p.text((PAD, 202.0, cw, 16.0), st.strings.popup_net_conns, 10.5, true, p.pal.muted, 0);
                        let max_c = net.conns.first().map(|r| r.value.max(4.0)).unwrap_or(4.0);
                        p.draw_rows(221.0, cw, &net.conns, max_c, Some(DOWN_COL), st.strings.popup_no_activity);
                    }
                }
                _ => {}
            }

            let _ = g.rt.EndDraw(None, None);
            let _ = g.present();
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_bytes_and_rates_stay_compact() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_bytes(256 * 1024 * 1024), "256 MB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.0 GB");
        assert_eq!(format_rate(1536.0), "2 KB/s");
        assert_eq!(format_rate(2.5 * 1024.0 * 1024.0), "2.5 MB/s");
    }

    #[test]
    fn aggregate_top_groups_case_insensitively_and_sorts_desc() {
        let rows = aggregate_top(
            vec![
                ("Chrome.exe".to_owned(), 2.0, 101),
                ("chrome.exe".to_owned(), 3.5, 102),
                ("Code.exe".to_owned(), 4.0, 200),
                ("Idle".to_owned(), 0.0, 0),
            ],
            2,
            |v| format!("{v:.1}%"),
        );
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name.to_ascii_lowercase(), "chrome.exe");
        assert_eq!(rows[0].disp, "5.5%");
        assert_eq!(rows[1].name, "Code.exe");
    }

    #[test]
    fn clamp_popup_pos_keeps_window_inside_work_area() {
        let (x, y) = clamp_popup_pos(10, 1000, 320, 340, 8, (0, 0, 1920, 1032));
        assert_eq!(x, 8);
        assert_eq!(y, 652);
        let (x2, _) = clamp_popup_pos(1910, 1000, 320, 340, 8, (0, 0, 1920, 1032));
        assert_eq!(x2, 1920 - 320 - 8);
    }

    #[test]
    fn transparent_and_reflective_styles_use_fixed_legible_backdrop() {
        for style in [2u32, 4] {
            let d = resolve_palette(style, true, 50);
            let l = resolve_palette(style, false, 50);
            assert!((d.bg >> 24) >= 0xB8, "dark style {style} must stay legible");
            assert!((l.bg >> 24) >= 0xB8, "light style {style} must stay legible");
            assert!((d.border >> 24) >= 0x20, "dark style {style} must draw border");
            assert!((l.border >> 24) >= 0x20, "light style {style} must draw border");
            assert!(d.dark && l.dark, "style {style} keeps dark glass surface");
        }
        let lg = resolve_palette(6, false, 50);
        assert_eq!(lg.bg & 0x00FF_FFFF, 0, "Liquid Glass light must use a neutral black veil, not white");
        assert!((lg.bg >> 24) <= 0x60, "Liquid Glass light at 50% tint must remain translucent");
        assert!(lg.dark, "Liquid Glass keeps light text over the dark veil");
        assert!(!resolve_palette(5, false, 50).dark, "Windows 11 light uses light surface");
        let (st6, t6, b6) = shader_params_for_style(6, false, 50, 6);
        assert_eq!(st6, 6);
        assert!((t6 - 0.19).abs() < 0.01);
        assert_eq!(b6, 6.0);
        assert_eq!(shader_params_for_style(2, false, 50, 6), (3, 0.72, 10.0));
        assert_eq!(shader_params_for_style(1, false, 50, 6).2, 0.0, "Crystal Clear must keep sharp backdrop");
    }

    #[test]
    fn disk_popup_height_and_color_thresholds() {
        assert_eq!(popup_height(KIND_DISK, 0, 3), 280.0);
        assert_eq!(disk_bar_color(50), DISK_BLUE);
        assert_eq!(disk_bar_color(80), AMBER);
        assert_eq!(disk_bar_color(95), RED);
    }

    #[test]
    fn parse_gpu_instance_extracts_pid_and_luid() {
        let parsed = parse_gpu_instance("pid_12052_luid_0x00000000_0x0000f428_phys_0_eng_0_engtype_3d");
        assert_eq!(parsed, Some((12052, 0, 0x0000_f428)));
        assert_eq!(parse_gpu_instance("invalid"), None);
    }
}
