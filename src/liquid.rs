//! Liquid Glass for the taskbar pills, drawn with the PUW Notch shader (`render/liquid.rs` there).
//!
//! Composition brushes inside Explorer cannot bend the backdrop, so in this style the tap leaves the pills clear and
//! publishes their rectangles (pixels, relative to `Shell_TrayWnd`) through shared memory. This thread keeps a window
//! of the taskbar's size right under the taskbar, captures what lies behind it with Desktop Duplication (the tap keeps
//! the taskbar out of it, and this window excludes itself) and renders the glass: refraction that bends the backdrop
//! near the rim, an RGB prism that follows that bend, the sharp backdrop showing through at the rim, a saturation lift, a rim line lit
//! by the backdrop's own colour and a thin shadow clinging to the side walls.

use std::sync::atomic::{fence, AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use windows::core::{w, Interface, Result};
use windows::Win32::Foundation::{CloseHandle, LocalFree, E_FAIL, HANDLE, HLOCAL, HMODULE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11BlendState, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader,
    ID3D11RasterizerState, ID3D11RenderTargetView, ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D,
    ID3D11VertexShader, D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BLEND_DESC,
    D3D11_BOX, D3D11_BUFFER_DESC, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_COMPARISON_NEVER, D3D11_CPU_ACCESS_READ,
    D3D11_CPU_ACCESS_WRITE,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CULL_NONE, D3D11_FILL_SOLID, D3D11_FILTER_MIN_MAG_MIP_LINEAR,
    D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_READ, D3D11_MAP_WRITE_DISCARD, D3D11_RASTERIZER_DESC, D3D11_RENDER_TARGET_BLEND_DESC,
    D3D11_SAMPLER_DESC, D3D11_SDK_VERSION, D3D11_SUBRESOURCE_DATA, D3D11_TEXTURE2D_DESC, D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_USAGE_DEFAULT,
    D3D11_USAGE_DYNAMIC, D3D11_USAGE_STAGING, D3D11_VIEWPORT,
};
use windows::Win32::Graphics::DirectComposition::{DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIDevice3, IDXGIFactory2, IDXGIOutput1, IDXGIOutputDuplication, IDXGIResource, IDXGISwapChain1,
    DXGI_ERROR_ACCESS_LOST, DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO, DXGI_OUTDUPL_MOVE_RECT, DXGI_PRESENT, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL,
};
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Memory::{CreateFileMappingW, MapViewOfFile, FILE_MAP_ALL_ACCESS, PAGE_READWRITE};
use windows::Win32::System::Threading::{CreateEventW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE};
use windows::Win32::UI::HiDpi::{GetDpiForWindow, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GetForegroundWindow, GetWindow, GetWindowRect,
    IsWindowVisible, PeekMessageW, RegisterClassExW, SetWindowDisplayAffinity, SetWindowPos, ShowWindow, GW_HWNDNEXT,
    HTTRANSPARENT, MA_NOACTIVATE, MSG, PM_REMOVE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WDA_EXCLUDEFROMCAPTURE,
    WM_MOUSEACTIVATE, WM_NCHITTEST, WM_SETTINGCHANGE, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

/// Same limit and layout as `LiquidShared` in the tap.
const MAX_PILLS: usize = 16;
/// Largest per-frame move of a pill edge (px) that counts as the tap following a slide rather than a jump.
const PILL_TRACK_STEP: f32 = 8.0;
/// How long the pill targets may stand still before a motion counts as over.
const PILL_TRACK_PAUSE: Duration = Duration::from_millis(60);
const SHARED_NAME: windows::core::PCWSTR = w!("Local\\PuwBar.LiquidPills");
const CHANGED_NAME: windows::core::PCWSTR = w!("Local\\PuwBar.LiquidChanged");
/// Set once the glass is on screen: until then the tap keeps the stock taskbar background, so the icons never show bare.
const READY_NAME: windows::core::PCWSTR = w!("Local\\PuwBar.LiquidReady");
/// How long an overlay built ahead of the first pills is kept; as long as the tap is given to attach to Explorer.
const PREBUILT_KEEP: Duration = Duration::from_secs(30);
/// Everyone may open them, at any integrity level: Explorer writes while PuwBar may run elevated.
const OPEN_SDDL: windows::core::PCWSTR = w!("D:(A;;GA;;;WD)S:(ML;;NW;;;LW)");

const GLASS_REVEAL: Duration = Duration::from_millis(220);
/// When the glass window cannot be kept out of Desktop Duplication, changes hidden entirely behind the bar (our own
/// redraws among them) refresh the backdrop at most this often, so the glass does not keep redrawing itself.
const UNDER_BAR_REFRESH: Duration = Duration::from_millis(500);
/// Idle wait for a new desktop frame; bounds how late a pill move is noticed while nothing on screen changes.
const IDLE_WAIT_MS: u32 = 16;
/// How long the bar must go untouched before its memory is trimmed, and how often that is repeated while it stays so.
const IDLE_TRIM_AFTER: Duration = Duration::from_secs(5);
const IDLE_TRIM_EVERY: Duration = Duration::from_secs(30);
/// How long the backdrop is followed frame by frame after a change behind the glass, so a drag stays smooth.
const BACKDROP_FOLLOW: Duration = Duration::from_millis(250);
/// Longest wait for the next desktop frame while following such a change (a frame comes every 16.7 ms at 60 Hz).
const FOLLOW_FRAME_WAIT_MS: u32 = 20;
/// Largest change wholly inside the bar that is checked pixel by pixel before it counts as a backdrop change, and how
/// many such changes one frame may carry (a tray icon or the clock redrawing is a few small rects).
const PROBE_W: u32 = 128;
const PROBE_H: u32 = 64;
const MAX_PROBE_RECTS: usize = 8;
/// Wait after a permission prompt, the lock screen or the snipping overlay closes: the first frames can still be dark, and Windows drops a
/// duplication opened that early within milliseconds, which left the glass black until the next retry.
const DESKTOP_SETTLE: Duration = Duration::from_millis(150);
/// How long Windows may take to keep the taskbar out of the duplication, with room to spare.
const BAR_LEAVES: Duration = Duration::from_millis(500);
/// How long the bar must stand still before the screen behind its new place is copied.
const BAR_SETTLE: Duration = Duration::from_millis(50);
const WCA_EXCLUDED_FROM_DDA: u32 = 24;
/// Speed of a pill (96 dpi px/s) at which the rim's highlight leans fully towards the motion.
const PILL_MOTION_FULL: f32 = 80.0;

static INTERACTIVE: AtomicBool = AtomicBool::new(true);
/// Windows' transparency effects are off: Liquid Glass is drawn as a plain dark (1) or light (2) surface; 0 = glass.
static SOLID: AtomicU32 = AtomicU32::new(0);
/// Windows' animation effects are off: the rim does not light up when a pill moves.
static REDUCE_MOTION: AtomicBool = AtomicBool::new(false);

/// Reads the Windows accessibility choices the glass follows; run again whenever Windows announces a settings change.
fn read_windows_effects() {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};
    let personalize = |name: windows::core::PCWSTR, default: u32| unsafe {
        let mut val = default;
        let mut bytes = size_of::<u32>() as u32;
        let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let ok = RegGetValueW(HKEY_CURRENT_USER, key.0, name.0, RRF_RT_REG_DWORD, std::ptr::null_mut(), (&raw mut val).cast(), &mut bytes) == 0;
        if ok { val } else { default }
    };
    let solid = match (personalize(w!("EnableTransparency"), 1), personalize(w!("SystemUsesLightTheme"), 0)) {
        (0, 0) => 1,
        (0, _) => 2,
        _ => 0,
    };
    SOLID.store(solid, Ordering::Relaxed);
    let mut animations = 1i32;
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animations).cast(), 0) };
    REDUCE_MOTION.store(animations == 0, Ordering::Relaxed);
}

pub fn set_interactive(on: bool) {
    INTERACTIVE.store(on, Ordering::Relaxed);
    unsafe {
        if let Ok(ev) = OpenEventW(EVENT_MODIFY_STATE, false, CHANGED_NAME) {
            let _ = SetEvent(ev);
            let _ = CloseHandle(ev);
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct PillRect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Shared {
    seq: i32,
    count: u32,
    tint: f32,
    blur: f32,
    style: u32,
    dark: u32,
    pills: [PillRect; MAX_PILLS],
}

const VS_BYTECODE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/liquid_vs.cso"));
const PS_BLUR_BYTECODE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/liquid_ps_blur.cso"));
const PS_MAIN_BYTECODE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/liquid_ps_main.cso"));

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ShaderParams {
    canvas_size: [f32; 2],
    scale: f32,
    blur_sigma: f32,
    tint_alpha: f32,
    reveal: f32,
    blur_dir: [f32; 2],
    count: f32,
    style_id: f32,
    is_dark: f32,
    interactive_on: f32,
    cursor_pos: [f32; 2],
    cursor_alpha: f32,
    pulse_age: f32,
    pulse_pos: [f32; 2],
    solid: f32,
    _pad1: f32,
    pills: [[f32; 4]; MAX_PILLS],
    radii: [[f32; 4]; MAX_PILLS / 4],
    motion: [[f32; 4]; MAX_PILLS / 4],
}

fn fail() -> windows::core::Error {
    windows::core::Error::from(E_FAIL)
}

/// Shared memory and change event, created here so the tap can open them by name.
pub struct Bridge {
    view: *const Shared,
    changed: HANDLE,
    ready: HANDLE,
}

// The view and the event are process-wide kernel objects; the render thread only reads through the view.
unsafe impl Send for Bridge {}

/// Runs `create` with the security attributes for objects shared with Explorer (`OPEN_SDDL`).
fn with_open_access<T>(create: impl FnOnce(&SECURITY_ATTRIBUTES) -> Option<T>) -> Option<T> {
    unsafe {
        let mut sd = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(OPEN_SDDL, SDDL_REVISION_1, &mut sd, None).ok()?;
        let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd.0, bInheritHandle: false.into() };
        let made = create(&sa);
        let _ = LocalFree(Some(HLOCAL(sd.0)));
        made
    }
}

/// Memory the tap can open by `name`; zeroed when it is new, and mapped until PuwBar ends.
pub(crate) fn shared_section(name: windows::core::PCWSTR, size: usize) -> Option<*mut core::ffi::c_void> {
    with_open_access(|sa| unsafe {
        let map = CreateFileMappingW(HANDLE(-1isize as _), Some(sa), PAGE_READWRITE, 0, size as u32, name).ok()?;
        let view = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, size).Value;
        (!view.is_null()).then_some(view)
    })
}

impl Bridge {
    pub fn create() -> Option<Bridge> {
        let view = shared_section(SHARED_NAME, size_of::<Shared>())? as *const Shared;
        with_open_access(|sa| unsafe {
            let changed = CreateEventW(Some(sa), false, false, CHANGED_NAME).ok()?;
            let ready = CreateEventW(Some(sa), true, false, READY_NAME).ok()?;
            Some(Bridge { view, changed, ready })
        })
    }

    /// A consistent copy of what the tap last wrote (seqlock: the tap makes `seq` odd while it writes).
    fn read(&self) -> Option<Shared> {
        let seq = unsafe { &*(self.view as *const AtomicI32) };
        for attempt in 0..128 {
            let before = seq.load(Ordering::Acquire);
            if before & 1 != 0 {
                if attempt % 16 == 15 {
                    std::thread::yield_now();
                } else {
                    std::hint::spin_loop();
                }
                continue;
            }
            let copy = unsafe { std::ptr::read_volatile(self.view) };
            fence(Ordering::Acquire);
            if seq.load(Ordering::Relaxed) == before {
                return Some(copy);
            }
        }
        None
    }
}

/// Starts the Liquid Glass thread; it stays idle (window hidden, no capture) until the tap publishes pills. `prebuild`
/// creates the device and the window right away instead of on the first pills.
pub fn spawn(prebuild: bool) {
    let Some(bridge) = Bridge::create() else {
        return;
    };
    let _ = std::thread::Builder::new().name("liquid".into()).spawn(move || unsafe { run(bridge, prebuild) });
}

fn smooth_progress(start: Option<Instant>, span: Duration) -> f32 {
    let t = start.map_or(1.0, |at| (at.elapsed().as_secs_f32() / span.as_secs_f32()).min(1.0));
    t * t * (3.0 - 2.0 * t)
}

/// Moves a drawn pill `cur` one frame towards its target `dst` (`prev` is the target a frame ago, `step` the last step of
/// each edge and of the radius that was being followed) and says whether it is still on its way. Works on edges, not
/// sizes: a width that lags behind a moving left edge would push out a right edge that has already arrived.
fn ease_pill(cur: &mut PillRect, dst: &PillRect, prev: &PillRect, step: &mut [f32; 5], k: f32) -> bool {
    let edges = |p: &PillRect| [p.x, p.y, p.x + p.w, p.y + p.h, p.r];
    let mut now = edges(cur);
    let mut settling = false;
    for (((c, t), p), last) in now.iter_mut().zip(edges(dst)).zip(edges(prev)).zip(step) {
        let diff = t - *c;
        // While the tap walks the target frame by frame (Windows' icon slides, the dock sliding), an edge
        // that has caught up keeps up exactly: a motion starts with a small step and is followed while
        // it keeps its direction, however fast it gets. A jump from rest is eased.
        let moved = t - p;
        let tracking = (*c - p).abs() <= 1.0
            && (moved.abs() <= PILL_TRACK_STEP || (*last != 0.0 && moved.signum() == last.signum()));
        if moved != 0.0 {
            *last = if tracking { moved } else { 0.0 };
        }
        if diff.abs() <= 0.35 || tracking {
            *c = t;
        } else {
            *c += diff * k;
            settling = true;
        }
    }
    let [left, top, right, bottom, radius] = now;
    *cur = PillRect { x: left, y: top, w: right - left, h: bottom - top, r: radius };
    settling
}

/// How fast a whole pill moved between two frames, 0 (still) to 1 (`PILL_MOTION_FULL` or more), negative towards the left
/// or the top. A pill that only grows or shrinks, as when an app opens or closes, stays at 0: its edges move one after
/// the other in opposite directions, which made the highlight swing back and forth like a blink.
fn pill_speed(before: &PillRect, now: &PillRect, dt: f32, scale: f32) -> f32 {
    let along = |start: f32, end: f32| if start * end > 0.0 { start.signum() * start.abs().min(end.abs()) } else { 0.0 };
    let x = along(now.x - before.x, now.x + now.w - before.x - before.w);
    let y = along(now.y - before.y, now.y + now.h - before.y - before.h);
    let moved = if x.abs() >= y.abs() { x } else { y };
    (moved / (dt * scale * PILL_MOTION_FULL)).clamp(-1.0, 1.0)
}

/// False while Windows shows another desktop, such as a permission prompt or the lock screen.
fn on_input_desktop() -> bool {
    use windows_sys::Win32::System::StationsAndDesktops::{
        CloseDesktop, GetThreadDesktop, GetUserObjectInformationW, OpenInputDesktop, DESKTOP_READOBJECTS, UOI_NAME,
    };
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    let name = |desktop| {
        let mut buf = [0u16; 64];
        let ok = unsafe { GetUserObjectInformationW(desktop, UOI_NAME, buf.as_mut_ptr().cast(), size_of_val(&buf) as u32, std::ptr::null_mut()) };
        (ok != 0).then_some(buf)
    };
    unsafe {
        // Refused for a desktop of the system; an elevated PuwBar may be let in, so the name decides.
        let input = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
        if input.is_null() {
            return false;
        }
        let shown = name(input);
        CloseDesktop(input);
        shown.is_some() && shown == name(GetThreadDesktop(GetCurrentThreadId()))
    }
}

fn set_composition_attribute(hwnd: HWND, attr: u32, value: &mut i32) -> bool {
    #[repr(C)]
    struct Data {
        attr: u32,
        data: *mut core::ffi::c_void,
        size: usize,
    }
    type Set = unsafe extern "system" fn(HWND, *mut Data) -> i32;
    unsafe {
        let Ok(user32) = GetModuleHandleW(w!("user32.dll")) else {
            return false;
        };
        let Some(proc) = GetProcAddress(user32, windows::core::s!("SetWindowCompositionAttribute")) else {
            return false;
        };
        let set: Set = std::mem::transmute(proc);
        set(hwnd, &mut Data { attr, data: value as *mut i32 as _, size: size_of::<i32>() }) != 0
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_SETTINGCHANGE => {
            read_windows_effects();
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

struct Target {
    tex: ID3D11Texture2D,
    rtv: ID3D11RenderTargetView,
    srv: ID3D11ShaderResourceView,
}

fn make_target(d3d: &ID3D11Device, w: u32, h: u32) -> Result<Target> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w.max(1),
        Height: h.max(1),
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
        ..Default::default()
    };
    unsafe {
        let mut tex = None;
        d3d.CreateTexture2D(&desc, None, Some(&mut tex))?;
        let tex = tex.ok_or_else(fail)?;
        let mut rtv = None;
        d3d.CreateRenderTargetView(&tex, None, Some(&mut rtv))?;
        let mut srv = None;
        d3d.CreateShaderResourceView(&tex, None, Some(&mut srv))?;
        Ok(Target { tex, rtv: rtv.ok_or_else(fail)?, srv: srv.ok_or_else(fail)? })
    }
}

/// Renders a single rounded panel through PuwBar's actual `liquid.hlsl` D3D11 shader (refraction, prism, blur, rim).
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn render_panel_glass(
    d3d: &ID3D11Device,
    bgra: &[u8],
    w: u32,
    h: u32,
    radius: f32,
    scale: f32,
    style: u32,
    dark: bool,
    tint: f32,
    blur: f32,
) -> Result<ID3D11Texture2D> {
    if w == 0 || h == 0 || bgra.len() < (w * h * 4) as usize {
        return Err(fail());
    }
    let ctx = d3d.GetImmediateContext()?;
    let raw_desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        ..Default::default()
    };
    let init = D3D11_SUBRESOURCE_DATA {
        pSysMem: bgra.as_ptr().cast(),
        SysMemPitch: w * 4,
        SysMemSlicePitch: 0,
    };
    let mut raw_tex = None;
    d3d.CreateTexture2D(&raw_desc, Some(&init), Some(&mut raw_tex))?;
    let raw_tex = raw_tex.ok_or_else(fail)?;
    let mut raw_srv = None;
    d3d.CreateShaderResourceView(&raw_tex, None, Some(&mut raw_srv))?;
    let raw_srv = raw_srv.ok_or_else(fail)?;

    let out = make_target(d3d, w, h)?;

    let mut vs = None;
    d3d.CreateVertexShader(VS_BYTECODE, None, Some(&mut vs))?;
    let vs = vs.ok_or_else(fail)?;
    let mut ps_blur = None;
    d3d.CreatePixelShader(PS_BLUR_BYTECODE, None, Some(&mut ps_blur))?;
    let ps_blur = ps_blur.ok_or_else(fail)?;
    let mut ps = None;
    d3d.CreatePixelShader(PS_MAIN_BYTECODE, None, Some(&mut ps))?;
    let ps = ps.ok_or_else(fail)?;

    let cbuf_desc = D3D11_BUFFER_DESC {
        ByteWidth: size_of::<ShaderParams>() as u32,
        Usage: D3D11_USAGE_DYNAMIC,
        BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
        ..Default::default()
    };
    let mut cbuf = None;
    d3d.CreateBuffer(&cbuf_desc, None, Some(&mut cbuf))?;
    let cbuf = cbuf.ok_or_else(fail)?;

    let samp_desc = D3D11_SAMPLER_DESC {
        Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
        AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
        AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
        ComparisonFunc: D3D11_COMPARISON_NEVER,
        MaxLOD: f32::MAX,
        ..Default::default()
    };
    let mut sampler = None;
    d3d.CreateSamplerState(&samp_desc, Some(&mut sampler))?;
    let sampler = sampler.ok_or_else(fail)?;

    let mut blend_desc = D3D11_BLEND_DESC::default();
    blend_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
        BlendEnable: false.into(),
        RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
        ..Default::default()
    };
    let mut blend = None;
    d3d.CreateBlendState(&blend_desc, Some(&mut blend))?;
    let blend = blend.ok_or_else(fail)?;

    let rast_desc = D3D11_RASTERIZER_DESC {
        FillMode: D3D11_FILL_SOLID,
        CullMode: D3D11_CULL_NONE,
        DepthClipEnable: false.into(),
        ..Default::default()
    };
    let mut raster = None;
    d3d.CreateRasterizerState(&rast_desc, Some(&mut raster))?;
    let raster = raster.ok_or_else(fail)?;

    let eff_blur = match style {
        1 => 0.0,
        5 => blur.max(18.0),
        _ => blur,
    };
    let mut params = ShaderParams {
        canvas_size: [w as f32, h as f32],
        scale,
        blur_sigma: eff_blur,
        tint_alpha: tint,
        reveal: 1.0,
        count: 1.0,
        style_id: style as f32,
        is_dark: if dark { 1.0 } else { 0.0 },
        interactive_on: 0.0,
        solid: 0.0,
        ..Default::default()
    };
    params.pills[0] = [0.0, 0.0, w as f32, h as f32];
    params.radii[0][0] = radius;

    let upload = |p: &ShaderParams| -> Result<()> {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        ctx.Map(&cbuf, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))?;
        std::ptr::copy_nonoverlapping(p, mapped.pData as *mut ShaderParams, 1);
        ctx.Unmap(&cbuf, 0);
        Ok(())
    };

    ctx.RSSetState(&raster);
    ctx.OMSetBlendState(&blend, None, 0xFFFF_FFFF);
    ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    ctx.IASetInputLayout(None);
    ctx.VSSetShader(&vs, None);
    ctx.PSSetConstantBuffers(0, Some(&[Some(cbuf.clone())]));
    ctx.PSSetSamplers(0, Some(&[Some(sampler.clone())]));

    let blur_targets;
    let frosted_srv = if eff_blur >= 0.25 {
        let (bw, bh) = ((w / 2).max(1), (h / 2).max(1));
        let ba = make_target(d3d, bw, bh)?;
        let bb = make_target(d3d, bw, bh)?;
        ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: bw as f32, Height: bh as f32, MaxDepth: 1.0, ..Default::default() }]));
        ctx.PSSetShader(&ps_blur, None);
        let passes = if eff_blur > 8.0 { 2 } else { 1 };
        let rad = (eff_blur / (passes as f32 * 4.5)).max(0.2);
        for pass in 0..passes {
            let src = if pass == 0 { &raw_srv } else { &bb.srv };
            params.blur_dir = [rad / bw as f32, 0.0];
            upload(&params)?;
            ctx.PSSetShaderResources(0, Some(&[None]));
            ctx.OMSetRenderTargets(Some(&[Some(ba.rtv.clone())]), None);
            ctx.PSSetShaderResources(0, Some(&[Some(src.clone())]));
            ctx.Draw(3, 0);

            params.blur_dir = [0.0, rad / bh as f32];
            upload(&params)?;
            ctx.PSSetShaderResources(0, Some(&[None]));
            ctx.OMSetRenderTargets(Some(&[Some(bb.rtv.clone())]), None);
            ctx.PSSetShaderResources(0, Some(&[Some(ba.srv.clone())]));
            ctx.Draw(3, 0);
        }
        blur_targets = Some((ba, bb));
        &blur_targets.as_ref().unwrap().1.srv
    } else {
        blur_targets = None;
        &raw_srv
    };

    ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() }]));
    params.blur_dir = [0.0, 0.0];
    upload(&params)?;
    ctx.PSSetShaderResources(0, Some(&[None, None]));
    ctx.OMSetRenderTargets(Some(&[Some(out.rtv.clone())]), None);
    ctx.PSSetShader(&ps, None);
    ctx.PSSetShaderResources(0, Some(&[Some(frosted_srv.clone()), Some(raw_srv.clone())]));
    ctx.Draw(3, 0);
    ctx.PSSetShaderResources(0, Some(&[None, None]));
    ctx.OMSetRenderTargets(None, None);
    ctx.Flush();
    let _ = blur_targets;
    Ok(out.tex)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Capture {
    Updated,
    Reused,
    Unavailable,
}

/// Per-frame shader inputs handed to `Overlay::render`.
#[derive(Clone, Copy)]
struct Frame {
    scale: f32,
    tint: f32,
    blur: f32,
    style: u32,
    dark: u32,
    interactive_on: bool,
    cursor_pos: [f32; 2],
    cursor_alpha: f32,
    pulse_pos: [f32; 2],
    pulse_age: f32,
    solid: u32,
    /// Motion light of each pill, 0 to 1.
    motion: [f32; MAX_PILLS],
}

/// What the last successful render drew: pills, tray rect, tint and blur bits, style, dark, interactive, solid.
type DrawnState = ([PillRect; MAX_PILLS], usize, RECT, u32, u32, u32, u32, bool, u32);

struct OutputDup {
    dup: IDXGIOutputDuplication,
    rect: (i32, i32, i32, i32),
}

/// Destroys the glass window with its owner, also when the rest of `Overlay::new` fails.
struct GlassWindow(HWND);

impl Drop for GlassWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

/// The window under the taskbar, its swap chain and the shader pipeline.
struct Overlay {
    factory: IDXGIFactory2,
    d3d: ID3D11Device,
    ctx: ID3D11DeviceContext,
    swap: IDXGISwapChain1,
    _dcomp: IDCompositionDevice,
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
    vs: ID3D11VertexShader,
    ps_blur: ID3D11PixelShader,
    ps: ID3D11PixelShader,
    cbuf: ID3D11Buffer,
    sampler: ID3D11SamplerState,
    blend: ID3D11BlendState,
    raster: ID3D11RasterizerState,
    size: (i32, i32),
    placed: RECT,
    shown: bool,
    backdrop: Option<Target>,
    blur_a: Option<Target>,
    blur_b: Option<Target>,
    tex_size: (u32, u32),
    dup: Option<OutputDup>,
    /// The bar's place that `dup` was opened for, and since when it has been there.
    bar: RECT,
    bar_moved_at: Instant,
    retry_after: Option<Instant>,
    /// Windows was showing another desktop when the duplication was last needed.
    away: bool,
    /// When Windows' snipping overlay was last seen over the bar.
    snipping_at: Option<Instant>,
    has_frame: bool,
    /// A new duplication was opened: copy its first real frame whatever the dirty rects say.
    need_full: bool,
    /// Until when a newly opened duplication may still show the taskbar.
    bar_leaves_until: Instant,
    /// The backdrop holds a change from behind the bar that has not been rendered yet.
    under_pending: bool,
    last_report: Instant,
    /// Last time a change behind the glass reached the backdrop.
    backdrop_change_at: Option<Instant>,
    /// The glass window is kept out of Desktop Duplication, so every captured change is real content.
    capture_safe: bool,
    /// CPU-readable copies used to tell a taskbar redraw from a real change behind the bar.
    probe: Option<Probe>,
    reveal_start: Option<Instant>,
    /// The glass has been on screen: only from then on does it fade in when it returns.
    presented: bool,
    changed_buf: Vec<RECT>,
    moves_buf: Vec<DXGI_OUTDUPL_MOVE_RECT>,
    /// No output of this adapter showed the taskbar when the duplication was last opened.
    no_output: bool,
    /// Last field, so everything drawing into the window is released before it is destroyed.
    window: GlassWindow,
}

impl Overlay {
    unsafe fn new() -> Result<Overlay> {
        let instance = GetModuleHandleW(None)?;
        let class = w!("PuwBar.Liquid");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance.into(),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP,
            class,
            w!("PuwBar Liquid Glass"),
            WS_POPUP,
            0,
            0,
            8,
            8,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        let window = GlassWindow(hwnd);
        read_windows_effects();
        // Out of Desktop Duplication only, so screenshots still show the glass; else out of every capture.
        let mut on = 1i32;
        let capture_safe = set_composition_attribute(hwnd, WCA_EXCLUDED_FROM_DDA, &mut on)
            || SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE).is_ok();
        // Keep the taskbar glass visible during Aero Peek (thumbnail hover live preview & Show Desktop peek).
        let peek_exclude = 1i32;
        let _ = windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            hwnd.0,
            windows_sys::Win32::Graphics::Dwm::DWMWA_EXCLUDED_FROM_PEEK as u32,
            &peek_exclude as *const i32 as *const core::ffi::c_void,
            size_of::<i32>() as u32,
        );

        let make = |driver: D3D_DRIVER_TYPE| -> Result<ID3D11Device> {
            let mut dev = None;
            D3D11CreateDevice(None, driver, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, None)?;
            dev.ok_or_else(fail)
        };
        let d3d = make(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| make(D3D_DRIVER_TYPE_WARP))?;
        let ctx = d3d.GetImmediateContext()?;
        let dxgi: IDXGIDevice = d3d.cast()?;
        let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: 8,
            Height: 8,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            ..Default::default()
        };
        let swap = factory.CreateSwapChainForComposition(&d3d, &desc, None)?;
        let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
        let target = dcomp.CreateTargetForHwnd(hwnd, true)?;
        let visual = dcomp.CreateVisual()?;
        visual.SetContent(&swap)?;
        target.SetRoot(&visual)?;
        dcomp.Commit()?;

        let mut vs = None;
        d3d.CreateVertexShader(VS_BYTECODE, None, Some(&mut vs))?;
        let mut ps_blur = None;
        d3d.CreatePixelShader(PS_BLUR_BYTECODE, None, Some(&mut ps_blur))?;
        let mut ps = None;
        d3d.CreatePixelShader(PS_MAIN_BYTECODE, None, Some(&mut ps))?;

        let cbuf_desc = D3D11_BUFFER_DESC {
            ByteWidth: size_of::<ShaderParams>() as u32,
            Usage: D3D11_USAGE_DYNAMIC,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
            ..Default::default()
        };
        let mut cbuf = None;
        d3d.CreateBuffer(&cbuf_desc, None, Some(&mut cbuf))?;
        let samp_desc = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            ComparisonFunc: D3D11_COMPARISON_NEVER,
            MaxLOD: f32::MAX,
            ..Default::default()
        };
        let mut sampler = None;
        d3d.CreateSamplerState(&samp_desc, Some(&mut sampler))?;
        let mut blend_desc = D3D11_BLEND_DESC::default();
        blend_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
            BlendEnable: false.into(),
            RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            ..Default::default()
        };
        let mut blend = None;
        d3d.CreateBlendState(&blend_desc, Some(&mut blend))?;
        let rast_desc = D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, DepthClipEnable: false.into(), ..Default::default() };
        let mut raster = None;
        d3d.CreateRasterizerState(&rast_desc, Some(&mut raster))?;

        Ok(Overlay {
            factory,
            d3d,
            ctx,
            swap,
            _dcomp: dcomp,
            _target: target,
            _visual: visual,
            vs: vs.ok_or_else(fail)?,
            ps_blur: ps_blur.ok_or_else(fail)?,
            ps: ps.ok_or_else(fail)?,
            cbuf: cbuf.ok_or_else(fail)?,
            sampler: sampler.ok_or_else(fail)?,
            blend: blend.ok_or_else(fail)?,
            raster: raster.ok_or_else(fail)?,
            size: (8, 8),
            placed: RECT::default(),
            shown: false,
            backdrop: None,
            blur_a: None,
            blur_b: None,
            tex_size: (0, 0),
            dup: None,
            bar: RECT::default(),
            bar_moved_at: Instant::now(),
            retry_after: None,
            away: false,
            snipping_at: None,
            has_frame: false,
            need_full: false,
            bar_leaves_until: Instant::now(),
            under_pending: false,
            last_report: Instant::now(),
            backdrop_change_at: None,
            capture_safe,
            probe: None,
            reveal_start: None,
            presented: false,
            changed_buf: Vec::new(),
            moves_buf: Vec::new(),
            no_output: false,
            window,
        })
    }

    /// True when this overlay can never draw again and has to be rebuilt: the GPU device is gone (driver reset or
    /// update), or the adapters changed and the taskbar's monitor is no longer on this one.
    fn lost(&self) -> bool {
        unsafe { self.d3d.GetDeviceRemovedReason().is_err() || (self.no_output && !self.factory.IsCurrent().as_bool()) }
    }

    fn backdrop_changing(&self) -> bool {
        self.backdrop_change_at.is_some_and(|t| t.elapsed() < BACKDROP_FOLLOW)
    }

    fn trim(&self) {
        if let Ok(dxgi3) = self.d3d.cast::<IDXGIDevice3>() {
            unsafe {
                dxgi3.Trim();
            }
        }
    }

    /// Hides the window and stops duplicating the desktop, so an idle Liquid Glass costs nothing.
    unsafe fn hide(&mut self) {
        let was_shown = self.shown;
        if self.shown {
            let _ = ShowWindow(self.window.0, SW_HIDE);
            self.shown = false;
        }
        self.dup = None;
        self.has_frame = false;
        self.under_pending = false;
        self.reveal_start = None;
        if was_shown {
            self.changed_buf.clear();
            self.changed_buf.shrink_to(0);
            self.moves_buf.clear();
            self.moves_buf.shrink_to(0);
            self.trim();
            crate::tap::trim_memory();
        }
    }

    /// Covers the taskbar window exactly and sits right under it in the topmost band.
    unsafe fn place(&mut self, tray: HWND, rc: RECT) -> Result<()> {
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        if (w, h) != self.size {
            self.swap.ResizeBuffers(0, w as u32, h as u32, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
            self.size = (w, h);
        }
        let under_tray = GetWindow(tray, GW_HWNDNEXT).ok() == Some(self.window.0);
        if !self.shown || rc != self.placed || !under_tray {
            let flags = if self.shown { SWP_NOACTIVATE } else { SWP_NOACTIVATE | SWP_SHOWWINDOW };
            SetWindowPos(self.window.0, Some(tray), rc.left, rc.top, w, h, flags)?;
            self.placed = rc;
            self.shown = true;
        }
        Ok(())
    }

    fn ensure_textures(&mut self, w: u32, h: u32) -> Result<()> {
        if self.backdrop.is_none() || self.tex_size != (w, h) {
            self.backdrop = Some(make_target(&self.d3d, w, h)?);
            self.blur_a = Some(make_target(&self.d3d, (w / 2).max(1), (h / 2).max(1))?);
            self.blur_b = Some(make_target(&self.d3d, (w / 2).max(1), (h / 2).max(1))?);
            self.tex_size = (w, h);
            self.has_frame = false;
        }
        Ok(())
    }

    /// Frames only carry what changed, so a bar that moved needs a new duplication: its first frame is the whole screen.
    /// Until that one the glass keeps its last backdrop.
    fn ensure_duplication(&mut self, rc: RECT) -> bool {
        let (cx, cy) = ((rc.left + rc.right) / 2, (rc.top + rc.bottom) / 2);
        // An auto-hidden bar has slid off the screen: nothing to copy until it is back.
        if unsafe { MonitorFromPoint(POINT { x: cx, y: cy }, MONITOR_DEFAULTTONULL) }.is_invalid() {
            self.dup = None;
            return false;
        }
        if let Some(d) = &self.dup {
            let (l, t, r, b) = d.rect;
            let same_output = cx >= l && cx < r && cy >= t && cy < b;
            if same_output && rc == self.bar {
                return true;
            }
            self.dup = None;
            self.has_frame &= same_output;
        }
        if rc != self.bar {
            self.bar = rc;
            self.bar_moved_at = Instant::now();
        }
        if self.has_frame && self.bar_moved_at.elapsed() < BAR_SETTLE {
            return false;
        }
        if !on_input_desktop() {
            self.away = true;
            return false;
        }
        if std::mem::take(&mut self.away) {
            self.retry_after = Some(Instant::now() + DESKTOP_SETTLE);
        }
        if self.retry_after.is_some_and(|t| Instant::now() < t) {
            return false;
        }
        let mut no_output = false;
        let created = unsafe {
            (|| -> Result<OutputDup> {
                let dxgi: IDXGIDevice = self.d3d.cast()?;
                let adapter = dxgi.GetAdapter()?;
                let mut i = 0u32;
                while let Ok(out) = adapter.EnumOutputs(i) {
                    let rc = out.GetDesc()?.DesktopCoordinates;
                    if cx >= rc.left && cx < rc.right && cy >= rc.top && cy < rc.bottom {
                        let out1: IDXGIOutput1 = out.cast()?;
                        return Ok(OutputDup { dup: out1.DuplicateOutput(&self.d3d)?, rect: (rc.left, rc.top, rc.right, rc.bottom) });
                    }
                    i += 1;
                }
                no_output = true;
                Err(fail())
            })()
        };
        self.no_output = no_output;
        match created {
            Ok(d) => {
                self.dup = Some(d);
                self.retry_after = None;
                self.need_full = true;
                self.bar_leaves_until = Instant::now() + BAR_LEAVES;
                true
            }
            Err(_) => {
                self.retry_after = Some(Instant::now() + Duration::from_millis(1200));
                false
            }
        }
    }

    /// Keeps the backdrop from before the snipping overlay while it dims the screen and until it is gone for good, then
    /// has the whole bar copied afresh: the overlay's own picture must not end up in the glass.
    fn hold_backdrop(&mut self, snipping: bool) -> bool {
        if snipping {
            self.snipping_at = Some(Instant::now());
        }
        let hold = self.has_frame && self.snipping_at.is_some_and(|t| t.elapsed() < DESKTOP_SETTLE);
        if hold {
            self.need_full = true;
            self.backdrop_change_at = None;
        }
        hold
    }

    /// Takes the taskbar rectangle out of new desktop frames, waiting up to `wait_ms` for the first one. Every change
    /// under the bar is copied and reported for rendering at once. Only when the glass shows up in the duplication
    /// (`capture_safe` false) are changes entirely behind the bar held to `UNDER_BAR_REFRESH`.
    fn capture(&mut self, rc: RECT, wait_ms: u32) -> Capture {
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        if w <= 0 || h <= 0 || self.ensure_textures(w as u32, h as u32).is_err() {
            return Capture::Unavailable;
        }
        if self.hold_backdrop(snipping_over(&rc)) {
            return Capture::Reused;
        }
        if !self.ensure_duplication(rc) {
            return if self.has_frame { Capture::Reused } else { Capture::Unavailable };
        }
        let (Some(out), Some(backdrop)) = (&self.dup, &self.backdrop) else {
            return Capture::Unavailable;
        };
        let (ox, oy) = (rc.left - out.rect.0, rc.top - out.rect.1);
        // The first frame can still hold the taskbar, whose icons would stay in the glass: the frame without it changes
        // exactly the bar's rect, which counts as no news below. So every frame is copied at first.
        let mut wanted = !self.has_frame || self.need_full || Instant::now() < self.bar_leaves_until;
        let mut copied = false;
        let mut lost = None;
        let mut left = false;
        let mut snipped = false;
        let mut timeout = wait_ms;
        loop {
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut res: Option<IDXGIResource> = None;
            if let Err(e) = unsafe { out.dup.AcquireNextFrame(timeout, &mut info, &mut res) } {
                if e.code() != DXGI_ERROR_WAIT_TIMEOUT {
                    lost = Some(e.code());
                }
                break;
            }
            timeout = 0;
            // Without a present the frame holds no desktop image: right after a (re)open, as when a permission prompt
            // closes, it is all black. The last good backdrop stays until a real frame comes.
            let mut touched = false;
            if info.LastPresentTime != 0 {
                touched = wanted;
                match frame_changed_rects(&out.dup, &info, &mut self.changed_buf, &mut self.moves_buf) {
                    Some(rects) => {
                        // A rect exactly the bar's is the glass's own present (or the taskbar's): both are kept out
                        // of the duplication, so the pixels behind did not change. Taking it as news made the glass
                        // redraw itself on every desktop frame.
                        let own = |r: &RECT| r.left == ox && r.top == oy && r.right == ox + w && r.bottom == oy + h;
                        let mut inner = [RECT::default(); MAX_PROBE_RECTS];
                        let mut inner_count = 0usize;
                        let mut real = false;
                        for r in rects
                            .iter()
                            .filter(|r| !own(r) && r.left < ox + w && r.right > ox && r.top < oy + h && r.bottom > oy)
                        {
                            if r.left < ox || r.top < oy || r.right > ox + w || r.bottom > oy + h {
                                real = true;
                                wanted = true;
                            } else if inner_count < MAX_PROBE_RECTS {
                                inner[inner_count] = *r;
                                inner_count += 1;
                            } else {
                                real = true;
                            }
                        }
                        // Changes wholly inside the bar are mostly the taskbar redrawing a tray icon or the clock,
                        // which is kept out of the duplication too: they count only if the pixels behind changed.
                        if real {
                            touched = true;
                        } else if inner_count > 0 && !touched {
                            touched = !res.as_ref().is_some_and(|r| {
                                same_as_backdrop(&self.d3d, &self.ctx, &mut self.probe, r, &backdrop.tex, &inner[..inner_count], ox, oy)
                            });
                        }
                    }
                    None => {
                        touched = true;
                        wanted = true;
                    }
                }
            }
            // Checked after the frame arrived, so one of a permission prompt's desktop never becomes the backdrop.
            left = touched && !on_input_desktop();
            snipped |= touched && self.has_frame && snipping_over(&rc);
            if touched && !left && !snipped {
                if let Some(r) = &res {
                    copied |= copy_region(&self.ctx, r, &backdrop.tex, ox, oy, w, h);
                }
            }
            unsafe {
                let _ = out.dup.ReleaseFrame();
            }
            if left {
                break;
            }
        }
        if left {
            self.dup = None;
            self.away = true;
        }
        if snipped {
            self.hold_backdrop(true);
        }
        if let Some(code) = lost {
            self.dup = None;
            self.retry_after = Some(Instant::now() + Duration::from_millis(if code == DXGI_ERROR_ACCESS_LOST { 500 } else { 1500 }));
        }
        if copied {
            self.need_full = snipped;
            if wanted || self.capture_safe {
                self.backdrop_change_at = Some(Instant::now());
            }
        }
        let report = (copied && (wanted || self.capture_safe)) || ((copied || self.under_pending) && self.last_report.elapsed() >= UNDER_BAR_REFRESH);
        if !report {
            self.under_pending |= copied;
            return if self.has_frame { Capture::Reused } else { Capture::Unavailable };
        }
        self.under_pending = false;
        self.last_report = Instant::now();
        if !self.has_frame {
            self.reveal_start = self.presented.then(Instant::now);
        }
        self.has_frame = true;
        Capture::Updated
    }

    fn revealing(&self) -> bool {
        self.has_frame && smooth_progress(self.reveal_start, GLASS_REVEAL) < 1.0
    }

    fn upload(&self, params: &ShaderParams) -> Result<()> {
        unsafe {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&self.cbuf, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))?;
            std::ptr::copy_nonoverlapping(params, mapped.pData as *mut ShaderParams, 1);
            self.ctx.Unmap(&self.cbuf, 0);
        }
        Ok(())
    }

    unsafe fn render(&mut self, pills: &[PillRect], frame: &Frame) -> Result<()> {
        let Frame {
            scale,
            tint,
            blur,
            style,
            dark,
            interactive_on,
            cursor_pos,
            cursor_alpha,
            pulse_pos,
            pulse_age,
            solid,
            motion,
        } = *frame;
        let (Some(backdrop), Some(ba), Some(bb)) = (&self.backdrop, &self.blur_a, &self.blur_b) else {
            return Ok(());
        };
        let eff_blur = match style {
            1 => 0.0,
            5 => blur.max(18.0),
            _ => blur,
        };
        let reveal = if self.has_frame { smooth_progress(self.reveal_start, GLASS_REVEAL) } else { 0.0 };
        let mut params = ShaderParams {
            canvas_size: [self.size.0 as f32, self.size.1 as f32],
            scale,
            blur_sigma: eff_blur,
            tint_alpha: tint,
            reveal,
            count: pills.len().min(MAX_PILLS) as f32,
            style_id: style as f32,
            is_dark: dark as f32,
            interactive_on: if interactive_on { 1.0 } else { 0.0 },
            cursor_pos,
            cursor_alpha,
            pulse_pos,
            pulse_age,
            solid: solid as f32,
            ..Default::default()
        };
        for (i, p) in pills.iter().take(MAX_PILLS).enumerate() {
            params.pills[i] = [p.x, p.y, p.w, p.h];
            params.radii[i / 4][i % 4] = p.r;
            params.motion[i / 4][i % 4] = motion[i];
        }
        let ctx = &self.ctx;
        let back: ID3D11Texture2D = self.swap.GetBuffer(0)?;
        let mut rtv = None;
        self.d3d.CreateRenderTargetView(&back, None, Some(&mut rtv))?;
        let rtv = rtv.ok_or_else(fail)?;

        ctx.RSSetState(&self.raster);
        ctx.OMSetBlendState(&self.blend, None, 0xFFFF_FFFF);
        ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        ctx.IASetInputLayout(None);
        ctx.VSSetShader(&self.vs, None);
        ctx.PSSetConstantBuffers(0, Some(&[Some(self.cbuf.clone())]));
        ctx.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));

        // Separable half-resolution Gaussian passes driven by the blur sigma (0 = sharp glass).
        let frosted = if eff_blur >= 0.25 {
            let (bw, bh) = ((self.tex_size.0 / 2).max(1), (self.tex_size.1 / 2).max(1));
            ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: bw as f32, Height: bh as f32, MaxDepth: 1.0, ..Default::default() }]));
            ctx.PSSetShader(&self.ps_blur, None);
            let passes = if eff_blur > 8.0 { 2 } else { 1 };
            let radius = (eff_blur / (passes as f32 * 4.5)).max(0.2);
            for pass in 0..passes {
                let src = if pass == 0 { &backdrop.srv } else { &bb.srv };
                params.blur_dir = [radius / bw as f32, 0.0];
                self.upload(&params)?;
                ctx.PSSetShaderResources(0, Some(&[None]));
                ctx.OMSetRenderTargets(Some(&[Some(ba.rtv.clone())]), None);
                ctx.PSSetShaderResources(0, Some(&[Some(src.clone())]));
                ctx.Draw(3, 0);
                params.blur_dir = [0.0, radius / bh as f32];
                self.upload(&params)?;
                ctx.PSSetShaderResources(0, Some(&[None]));
                ctx.OMSetRenderTargets(Some(&[Some(bb.rtv.clone())]), None);
                ctx.PSSetShaderResources(0, Some(&[Some(ba.srv.clone())]));
                ctx.Draw(3, 0);
            }
            &bb.srv
        } else {
            &backdrop.srv
        };

        ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: self.size.0 as f32, Height: self.size.1 as f32, MaxDepth: 1.0, ..Default::default() }]));
        params.blur_dir = [0.0, 0.0];
        self.upload(&params)?;
        ctx.PSSetShaderResources(0, Some(&[None, None]));
        ctx.OMSetRenderTargets(Some(&[Some(rtv)]), None);
        ctx.PSSetShader(&self.ps, None);
        ctx.PSSetShaderResources(0, Some(&[Some(frosted.clone()), Some(backdrop.srv.clone())]));
        ctx.Draw(3, 0);
        ctx.PSSetShaderResources(0, Some(&[None, None]));
        ctx.OMSetRenderTargets(None, None);
        self.swap.Present(0, DXGI_PRESENT(0)).ok()
    }
}

/// The rectangles a desktop frame changed: where moved blocks landed, then the dirty rects. None when unknown.
fn frame_changed_rects<'a>(
    dup: &IDXGIOutputDuplication,
    info: &DXGI_OUTDUPL_FRAME_INFO,
    buf: &'a mut Vec<RECT>,
    moves: &mut Vec<DXGI_OUTDUPL_MOVE_RECT>,
) -> Option<&'a [RECT]> {
    if info.TotalMetadataBufferSize == 0 {
        return None;
    }
    let size = info.TotalMetadataBufferSize as usize;
    let max_moves = (size / size_of::<DXGI_OUTDUPL_MOVE_RECT>()).max(1);
    if moves.len() < max_moves {
        moves.resize(max_moves, DXGI_OUTDUPL_MOVE_RECT::default());
    }
    let mut bytes = 0u32;
    unsafe { dup.GetFrameMoveRects((moves.len() * size_of::<DXGI_OUTDUPL_MOVE_RECT>()) as u32, moves.as_mut_ptr(), &mut bytes) }.ok()?;
    let move_count = bytes as usize / size_of::<DXGI_OUTDUPL_MOVE_RECT>();
    let max_rects = (size / size_of::<RECT>()).max(1) + move_count;
    if buf.len() < max_rects {
        buf.resize(max_rects, RECT::default());
    }
    for (slot, m) in buf.iter_mut().zip(&moves[..move_count]) {
        *slot = m.DestinationRect;
    }
    let free = &mut buf[move_count..];
    let mut bytes = 0u32;
    unsafe { dup.GetFrameDirtyRects(size_of_val(free) as u32, free.as_mut_ptr(), &mut bytes) }.ok()?;
    Some(&buf[..move_count + bytes as usize / size_of::<RECT>()])
}

struct Probe {
    desktop: ID3D11Texture2D,
    backdrop: ID3D11Texture2D,
}

fn make_probe(d3d: &ID3D11Device) -> Result<Probe> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: PROBE_W,
        Height: PROBE_H,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_STAGING,
        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
        ..Default::default()
    };
    let make = || -> Result<ID3D11Texture2D> {
        let mut tex = None;
        unsafe { d3d.CreateTexture2D(&desc, None, Some(&mut tex))? };
        tex.ok_or_else(fail)
    };
    Ok(Probe { desktop: make()?, backdrop: make()? })
}

/// True when every rect (output coordinates, all inside the bar at `ox`, `oy`) holds in the new desktop frame the same
/// pixels the backdrop already has. A rect too large to check counts as changed.
#[allow(clippy::too_many_arguments)]
fn same_as_backdrop(
    d3d: &ID3D11Device,
    ctx: &ID3D11DeviceContext,
    probe: &mut Option<Probe>,
    res: &IDXGIResource,
    backdrop: &ID3D11Texture2D,
    rects: &[RECT],
    ox: i32,
    oy: i32,
) -> bool {
    let Ok(desktop) = res.cast::<ID3D11Texture2D>() else {
        return false;
    };
    if probe.is_none() {
        *probe = make_probe(d3d).ok();
    }
    let Some(p) = probe.as_ref() else {
        return false;
    };
    for r in rects {
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w <= 0 || h <= 0 {
            continue;
        }
        if w as u32 > PROBE_W || h as u32 > PROBE_H {
            return false;
        }
        let src = D3D11_BOX { left: r.left as u32, top: r.top as u32, front: 0, right: r.right as u32, bottom: r.bottom as u32, back: 1 };
        let held = D3D11_BOX {
            left: (r.left - ox) as u32,
            top: (r.top - oy) as u32,
            front: 0,
            right: (r.right - ox) as u32,
            bottom: (r.bottom - oy) as u32,
            back: 1,
        };
        unsafe {
            ctx.CopySubresourceRegion(&p.desktop, 0, 0, 0, 0, &desktop, 0, Some(&src));
            ctx.CopySubresourceRegion(&p.backdrop, 0, 0, 0, 0, backdrop, 0, Some(&held));
            if !same_pixels(ctx, &p.desktop, &p.backdrop, w as usize, h as usize) {
                return false;
            }
        }
    }
    true
}

/// Compares the top-left `w` x `h` BGRA pixels of two staging textures.
unsafe fn same_pixels(ctx: &ID3D11DeviceContext, a: &ID3D11Texture2D, b: &ID3D11Texture2D, w: usize, h: usize) -> bool {
    let mut ma = D3D11_MAPPED_SUBRESOURCE::default();
    if ctx.Map(a, 0, D3D11_MAP_READ, 0, Some(&mut ma)).is_err() {
        return false;
    }
    let mut mb = D3D11_MAPPED_SUBRESOURCE::default();
    if ctx.Map(b, 0, D3D11_MAP_READ, 0, Some(&mut mb)).is_err() {
        ctx.Unmap(a, 0);
        return false;
    }
    let same = (0..h).all(|y| {
        let ra = std::slice::from_raw_parts((ma.pData as *const u8).add(y * ma.RowPitch as usize), w * 4);
        let rb = std::slice::from_raw_parts((mb.pData as *const u8).add(y * mb.RowPitch as usize), w * 4);
        ra == rb
    });
    ctx.Unmap(a, 0);
    ctx.Unmap(b, 0);
    same
}

/// Copies the taskbar rectangle out of a duplicated desktop frame (`ox`, `oy` relative to the output).
fn copy_region(ctx: &ID3D11DeviceContext, res: &IDXGIResource, dst: &ID3D11Texture2D, ox: i32, oy: i32, w: i32, h: i32) -> bool {
    let Ok(desktop) = res.cast::<ID3D11Texture2D>() else {
        return false;
    };
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    unsafe { desktop.GetDesc(&mut desc) };
    let (l, t) = (ox.max(0), oy.max(0));
    let (r, b) = ((ox + w).min(desc.Width as i32), (oy + h).min(desc.Height as i32));
    if r <= l || b <= t {
        return false;
    }
    let src = D3D11_BOX { left: l as u32, top: t as u32, front: 0, right: r as u32, bottom: b as u32, back: 1 };
    unsafe { ctx.CopySubresourceRegion(dst, 0, (l - ox) as u32, (t - oy) as u32, 0, &desktop, 0, Some(&src)) };
    true
}

/// True when the foreground window covers the taskbar's whole monitor (a game or video), as the bar hides then.
unsafe fn fullscreen_over(tray: HWND) -> bool {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !GetMonitorInfoW(MonitorFromWindow(tray, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
        return false;
    }
    let m = mi.rcMonitor;
    crate::shell::fullscreen(&windows_sys::Win32::Foundation::RECT { left: m.left, top: m.top, right: m.right, bottom: m.bottom })
        && GetForegroundWindow() != tray
}

/// True while Windows' snipping overlay covers the bar at `rc`.
fn snipping_over(rc: &RECT) -> bool {
    crate::shell::snipping(&windows_sys::Win32::Foundation::RECT { left: rc.left, top: rc.top, right: rc.right, bottom: rc.bottom })
}

unsafe fn pump() {
    let mut msg = MSG::default();
    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
        DispatchMessageW(&msg);
    }
}

unsafe fn run(bridge: Bridge, prebuild: bool) {
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    // D3D11 is initialized only for Liquid Glass: ahead of the pills when it is the saved style, else on the first ones.
    let mut overlay: Option<Overlay> = if prebuild { Overlay::new().ok() } else { None };
    let prebuilt_until = Instant::now() + PREBUILT_KEEP;
    let mut broken_until: Option<Instant> = None;
    let mut drawn: Option<DrawnState> = None;
    let mut last_shared: Option<Shared> = None;
    let mut hide_since: Option<Instant> = None;
    let mut last_tick = Instant::now();
    let mut smooth_cursor = [0.0f32, 0.0f32];
    let mut cursor_alpha = 0.0f32;
    let mut prev_lbutton = false;
    let mut pulse_pos = [0.0f32, 0.0f32];
    let mut pulse_start: Option<Instant> = None;
    let mut smooth_tint = 0.0f32;
    let mut smooth_blur = 6.0f32;
    let mut has_smooth = false;
    let mut smooth_pills = [PillRect::default(); MAX_PILLS];
    let mut smooth_pill_count = 0usize;
    let mut smooth_pill_rc = RECT::default();
    let mut last_pill_target = [PillRect::default(); MAX_PILLS];
    let mut last_pill_step = [[0.0f32; 5]; MAX_PILLS];
    let mut pills_moved_at = Instant::now();
    let mut pill_motion = [0.0f32; MAX_PILLS];
    let mut last_active = Instant::now();
    let mut last_trim: Option<Instant> = None;
    loop {
        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f32().clamp(0.001, 0.05);
        last_tick = now;
        pump();
        if let Some(s) = bridge.read() {
            last_shared = Some(s);
        }
        let tray = FindWindowW(w!("Shell_TrayWnd"), None).ok();
        let mut rc = RECT::default();
        let live = match (last_shared, tray) {
            (Some(s), Some(t)) => s.count > 0 && IsWindowVisible(t).as_bool() && GetWindowRect(t, &mut rc).is_ok() && !fullscreen_over(t),
            _ => false,
        };
        let (Some(shared), Some(tray), true) = (last_shared, tray, live) else {
            if overlay.as_ref().is_some_and(|o| o.shown) {
                let start = *hide_since.get_or_insert_with(Instant::now);
                if start.elapsed() < Duration::from_millis(120) {
                    let _ = WaitForSingleObject(bridge.changed, 25);
                    continue;
                }
            }
            hide_since = None;
            if let Some(o) = overlay.as_mut() {
                o.hide();
            }
            if last_shared.is_none_or(|s| s.count == 0) && overlay.is_some() && Instant::now() >= prebuilt_until {
                overlay = None;
                crate::tap::trim_memory();
            }
            drawn = None;
            smooth_pill_count = 0;
            let _ = WaitForSingleObject(bridge.changed, 250);
            continue;
        };
        hide_since = None;
        if overlay.as_ref().is_some_and(Overlay::lost) {
            overlay = None;
            drawn = None;
            // The driver needs a moment to come back; a device that keeps failing must not be rebuilt in a tight loop.
            broken_until = Some(Instant::now() + Duration::from_millis(500));
        }
        if overlay.is_none() && broken_until.is_none_or(|t| Instant::now() >= t) {
            match Overlay::new() {
                Ok(o) => overlay = Some(o),
                Err(_) => broken_until = Some(Instant::now() + Duration::from_secs(5)),
            }
        }
        let Some(o) = overlay.as_mut() else {
            let _ = WaitForSingleObject(bridge.changed, 500);
            continue;
        };

        let count = (shared.count as usize).min(MAX_PILLS);
        let pills = &shared.pills[..count];
        let mut pills_settling = false;
        let scale = (GetDpiForWindow(tray) as f32 / 96.0).max(1.0);
        if pills != &last_pill_target[..count] {
            pills_moved_at = now;
        } else if now.duration_since(pills_moved_at) > PILL_TRACK_PAUSE {
            last_pill_step = [[0.0f32; 5]; MAX_PILLS];
        }
        if smooth_pill_count != count || smooth_pill_rc != rc {
            smooth_pills[..count].copy_from_slice(pills);
            smooth_pill_count = count;
            last_pill_step = [[0.0f32; 5]; MAX_PILLS];
            pill_motion = [0.0; MAX_PILLS];
            smooth_pill_rc = rc;
        } else {
            let pk = 1.0 - (-dt * 14.0).exp();
            let before = smooth_pills;
            for (((cur, dst), prev), step) in smooth_pills[..count]
                .iter_mut()
                .zip(pills.iter())
                .zip(last_pill_target.iter())
                .zip(last_pill_step.iter_mut())
            {
                pills_settling |= ease_pill(cur, dst, prev, step, pk);
            }
            // The highlight of a moving Liquid Glass pill leans with it smoothly and swings back once it rests.
            let leans = shared.style == 6 && SOLID.load(Ordering::Relaxed) == 0 && !REDUCE_MOTION.load(Ordering::Relaxed);
            for ((m, was), is) in pill_motion[..count].iter_mut().zip(&before).zip(&smooth_pills) {
                let speed = if leans { pill_speed(was, is, dt, scale) } else { 0.0 };
                *m += (speed - *m) * (1.0 - (-dt * 5.0).exp());
                if m.abs() < 0.01 {
                    *m = 0.0;
                }
            }
        }
        last_pill_target[..count].copy_from_slice(pills);
        let solid = if shared.style == 6 { SOLID.load(Ordering::Relaxed) } else { 0 };
        let render_pills = &smooth_pills[..count];
        let interactive_on = INTERACTIVE.load(Ordering::Relaxed) && shared.style == 6;
        let target_tint = shared.tint.clamp(0.0, 1.0);
        let target_blur = shared.blur.clamp(0.0, 30.0);
        if !has_smooth || !interactive_on {
            smooth_tint = target_tint;
            smooth_blur = target_blur;
            has_smooth = true;
        } else {
            let fade_k = 1.0 - (-dt * 14.0).exp();
            smooth_tint += (target_tint - smooth_tint) * fade_k;
            smooth_blur += (target_blur - smooth_blur) * fade_k;
            if (target_tint - smooth_tint).abs() < 0.002 { smooth_tint = target_tint; }
            if (target_blur - smooth_blur).abs() < 0.05 { smooth_blur = target_blur; }
        }

        let mut pulse_age = 1.0f32;
        let mut pt = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
        let got_pt = windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt) != 0;
        let near_bar = got_pt && pt.x >= rc.left - 12 && pt.x <= rc.right + 12 && pt.y >= rc.top - 12 && pt.y <= rc.bottom + 12;
        if interactive_on {
            let in_bar = near_bar;
            let mut target_ca = 0.0f32;
            if in_bar {
                let cx = (pt.x - rc.left) as f32;
                let cy = (pt.y - rc.top) as f32;
                // The rim light follows the cursor only over the glass itself, not the bar's edges or gaps.
                let over_glass = render_pills.iter().any(|p| cx >= p.x && cx <= p.x + p.w && cy >= p.y && cy <= p.y + p.h);
                if over_glass {
                    target_ca = 1.0;
                }
                if cursor_alpha < 0.02 {
                    smooth_cursor = [cx, cy];
                } else {
                    let ck = 1.0 - (-dt * 24.0).exp();
                    smooth_cursor[0] += (cx - smooth_cursor[0]) * ck;
                    smooth_cursor[1] += (cy - smooth_cursor[1]) * ck;
                }
                let ldown = (windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_LBUTTON as i32,
                ) as u16 & 0x8000) != 0;
                if ldown && !prev_lbutton {
                    pulse_pos = [cx, cy];
                    pulse_start = Some(now);
                }
                prev_lbutton = ldown;
            } else {
                prev_lbutton = false;
            }
            let ak = 1.0 - (-dt * 14.0).exp();
            cursor_alpha += (target_ca - cursor_alpha) * ak;
            if (target_ca - cursor_alpha).abs() < 0.005 { cursor_alpha = target_ca; }
            if let Some(p0) = pulse_start {
                let age = now.duration_since(p0).as_secs_f32() / 0.24;
                if age >= 1.0 {
                    pulse_start = None;
                } else {
                    pulse_age = age;
                }
            }
        } else {
            cursor_alpha = 0.0;
            prev_lbutton = false;
            pulse_start = None;
        }

        let style_fading = (target_tint - smooth_tint).abs() >= 0.002 || (target_blur - smooth_blur).abs() >= 0.05;
        let moving = o.revealing()
            || pills_settling
            || style_fading
            || pill_motion[..count].iter().any(|m| *m != 0.0)
            || (interactive_on && (cursor_alpha > 0.005 || pulse_start.is_some()));

        if o.place(tray, rc).is_err() {
            let _ = WaitForSingleObject(bridge.changed, 250);
            continue;
        }
        let mut pill_buf = [PillRect::default(); MAX_PILLS];
        pill_buf[..count].copy_from_slice(render_pills);
        let state: DrawnState = (pill_buf, count, rc, shared.tint.to_bits(), shared.blur.to_bits(), shared.style, shared.dark, interactive_on, solid);
        // While something changes behind the glass, block on the next desktop frame instead of sleeping: a 16 ms sleep
        // lands on 15.6 or 31 ms timer ticks, which beats against the display and makes the backdrop judder.
        let follow = o.has_frame && o.dup.is_some() && !moving && o.backdrop_changing();
        let first_wait = if !o.has_frame { 50 } else if follow { FOLLOW_FRAME_WAIT_MS } else { 0 };
        let captured = o.capture(rc, first_wait);
        if captured == Capture::Unavailable {
            let _ = WaitForSingleObject(bridge.changed, 16);
            continue;
        }
        let frame = Frame {
            scale,
            tint: smooth_tint,
            blur: smooth_blur,
            style: shared.style,
            dark: shared.dark,
            interactive_on,
            cursor_pos: smooth_cursor,
            cursor_alpha,
            pulse_pos,
            pulse_age,
            solid,
            motion: pill_motion,
        };
        let state_changed = drawn.as_ref() != Some(&state);
        let rendered = (moving || captured == Capture::Updated || state_changed) && o.render(render_pills, &frame).is_ok();
        if rendered {
            drawn = Some(state);
            if !o.presented {
                o.presented = true;
                let _ = SetEvent(bridge.ready);
            }
        }
        // Only the bar itself counts as activity: what changes behind the glass is followed on its own and must not
        // hold off the memory trim.
        if moving || near_bar || (rendered && state_changed) {
            last_active = now;
            last_trim = None;
        } else if last_active.elapsed() >= IDLE_TRIM_AFTER && last_trim.is_none_or(|t| t.elapsed() >= IDLE_TRIM_EVERY) {
            // Those background refreshes page memory back in, so an idle bar is trimmed again from time to time.
            o.trim();
            crate::tap::trim_memory();
            last_trim = Some(now);
        }
        // Wake immediately when the tap signals a pill change, else adapt polling rate to activity.
        let wait_ms = if follow {
            0
        } else if moving {
            8
        } else if near_bar || last_active.elapsed() < Duration::from_secs(2) || o.backdrop_changing() {
            IDLE_WAIT_MS
        } else {
            64
        };
        let _ = WaitForSingleObject(bridge.changed, wait_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precompiled_shaders_are_valid() {
        for (name, bytes) in [("vs_main", VS_BYTECODE), ("ps_blur", PS_BLUR_BYTECODE), ("ps_main", PS_MAIN_BYTECODE)] {
            assert!(bytes.len() > 4 && &bytes[..4] == b"DXBC", "{name} should be valid DXBC bytecode");
        }
    }

    #[test]
    #[ignore = "creates a D3D11 device and a window; run explicitly on the desktop"]
    fn dropping_the_overlay_destroys_its_window_and_it_can_be_rebuilt() {
        use windows::Win32::UI::WindowsAndMessaging::IsWindow;
        for _ in 0..2 {
            let overlay = unsafe { Overlay::new() }.expect("overlay");
            let hwnd = overlay.window.0;
            assert!(unsafe { IsWindow(Some(hwnd)) }.as_bool());
            assert!(!overlay.lost());
            drop(overlay);
            assert!(!unsafe { IsWindow(Some(hwnd)) }.as_bool());
        }
    }

    #[test]
    fn layouts_match_the_tap_and_hlsl() {
        assert_eq!(size_of::<PillRect>(), 20);
        assert_eq!(size_of::<Shared>(), 24 + 20 * MAX_PILLS);
        assert_eq!(size_of::<ShaderParams>() % 16, 0);
        assert_eq!(size_of::<ShaderParams>(), 80 + 16 * MAX_PILLS + 2 * 16 * (MAX_PILLS / 4));
    }

    #[test]
    #[ignore = "duplicates the live desktop; run explicitly on the desktop"]
    fn reopening_the_duplication_never_blanks_the_backdrop() {
        unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let tray = FindWindowW(w!("Shell_TrayWnd"), None).expect("taskbar");
            let mut rc = RECT::default();
            GetWindowRect(tray, &mut rc).expect("taskbar rect");
            let mut o = Overlay::new().expect("overlay");
            let probe = make_probe(&o.d3d).expect("probe");
            for _ in 0..5 {
                o.dup = None;
                o.retry_after = None;
                for _ in 0..20 {
                    o.capture(rc, 50);
                    if !o.has_frame {
                        continue;
                    }
                    let src = D3D11_BOX { left: 0, top: 0, front: 0, right: 1, bottom: 1, back: 1 };
                    o.ctx.CopySubresourceRegion(&probe.desktop, 0, 0, 0, 0, &o.backdrop.as_ref().expect("backdrop").tex, 0, Some(&src));
                    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                    o.ctx.Map(&probe.desktop, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).expect("map");
                    let pixel = *(mapped.pData as *const u32);
                    o.ctx.Unmap(&probe.desktop, 0);
                    // A real desktop pixel is opaque; the empty frame is all zeros.
                    assert_ne!(pixel, 0, "the empty first frame reached the backdrop");
                }
                assert!(o.has_frame && !o.need_full, "no real frame arrived");
            }
        }
    }

    #[test]
    #[ignore = "duplicates the live desktop; run explicitly on the desktop"]
    fn coming_back_from_another_desktop_waits_for_it_to_settle() {
        unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let tray = FindWindowW(w!("Shell_TrayWnd"), None).expect("taskbar");
            let mut rc = RECT::default();
            GetWindowRect(tray, &mut rc).expect("taskbar rect");
            assert!(on_input_desktop());
            let mut o = Overlay::new().expect("overlay");
            // As a retry still pending from the switch: it must neither open early nor hold the return up.
            o.away = true;
            o.retry_after = Some(Instant::now() + Duration::from_secs(5));
            assert!(!o.ensure_duplication(rc));
            std::thread::sleep(DESKTOP_SETTLE + Duration::from_millis(20));
            assert!(o.ensure_duplication(rc));
        }
    }

    #[test]
    #[ignore = "duplicates the live desktop; run explicitly on the desktop"]
    fn an_auto_hidden_bar_comes_back_with_its_glass() {
        unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let tray = FindWindowW(w!("Shell_TrayWnd"), None).expect("taskbar");
            let mut rc = RECT::default();
            GetWindowRect(tray, &mut rc).expect("taskbar rect");
            let mut o = Overlay::new().expect("overlay");
            let deadline = Instant::now() + Duration::from_secs(3);
            while !o.has_frame && Instant::now() < deadline {
                o.capture(rc, 50);
            }
            assert!(o.has_frame, "no real frame arrived");
            // Hidden, the bar keeps a sliver of 2 pixels on the screen.
            let down = rc.bottom - rc.top - 2;
            let hidden = RECT { top: rc.top + down, bottom: rc.bottom + down, ..rc };
            for _ in 0..5 {
                assert!(o.capture(hidden, 0) == Capture::Reused, "the glass has nothing to show while the bar slides");
            }
            let back = Instant::now();
            while (o.dup.is_none() || o.need_full) && back.elapsed() < Duration::from_secs(3) {
                assert!(o.capture(rc, 16) != Capture::Unavailable, "the glass is gone after the bar came back");
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(back.elapsed() < Duration::from_millis(400), "a fresh backdrop took {:?}", back.elapsed());
        }
    }

    #[test]
    #[ignore = "creates a D3D11 device and a window; run explicitly on the desktop"]
    fn the_backdrop_is_held_while_snipping_and_shortly_after() {
        let mut o = unsafe { Overlay::new() }.expect("overlay");
        assert!(!o.hold_backdrop(true), "nothing to hold before the first frame");
        o.snipping_at = None;
        o.has_frame = true;
        o.need_full = false;
        assert!(!o.hold_backdrop(false));
        assert!(!o.need_full);
        assert!(o.hold_backdrop(true));
        assert!(o.hold_backdrop(false), "the overlay may still be on screen");
        std::thread::sleep(DESKTOP_SETTLE + Duration::from_millis(20));
        assert!(!o.hold_backdrop(false));
        assert!(o.need_full, "the whole bar is copied afresh");
    }

    /// Closing the last app, as measured: the right edge jumps to its final place, and 200 ms later the left one slides in.
    #[test]
    fn an_edge_that_has_arrived_stays_while_the_other_one_moves() {
        let slide = [
            (160, 672.0), (359, 673.0), (380, 674.0), (394, 675.0), (401, 676.0), (407, 678.0), (415, 680.0), (422, 682.0),
            (429, 684.0), (436, 686.0), (442, 687.0), (450, 688.0), (456, 689.0), (471, 690.0), (484, 691.0), (499, 692.0),
            (526, 693.0), (574, 694.0),
        ];
        let pill = |left: f32, right: f32| PillRect { x: left, y: 3.0, w: right - left, h: 41.0, r: 12.0 };
        for frame in [4, 7, 16] {
            let k = 1.0 - (-(frame as f32) / 1000.0 * 14.0).exp();
            let (mut cur, mut prev, mut step) = (pill(672.0, 1249.0), pill(672.0, 1249.0), [0.0; 5]);
            for ms in (0..900).step_by(frame) {
                let dst = slide.iter().rev().find(|(at, _)| *at <= ms).map_or(pill(672.0, 1249.0), |(_, left)| pill(*left, 1227.0));
                let (left, right) = (cur.x, cur.x + cur.w);
                ease_pill(&mut cur, &dst, &prev, &mut step, k);
                assert!(cur.x >= left - 0.01, "left edge went back at {ms} ms, {frame} ms frames");
                assert!(cur.x + cur.w <= right + 0.01, "right edge went from {right} to {} at {ms} ms, {frame} ms frames", cur.x + cur.w);
                prev = dst;
            }
            assert_eq!((cur.x, cur.w), (694.0, 533.0));
        }
    }

    #[test]
    fn pill_speed_follows_a_moving_pill_and_ignores_a_resizing_one() {
        let rest = PillRect { x: 100.0, y: 4.0, w: 200.0, h: 40.0, r: 12.0 };
        let speed = |now: PillRect, scale: f32| pill_speed(&rest, &now, 0.01, scale);
        assert_eq!(speed(rest, 1.0), 0.0);
        assert!((speed(PillRect { x: 100.4, ..rest }, 1.0) - 0.5).abs() < 0.01);
        assert!((speed(PillRect { x: 100.4, ..rest }, 2.0) - 0.25).abs() < 0.01);
        assert_eq!(speed(PillRect { x: 50.0, ..rest }, 1.0), -1.0);
        assert_eq!(speed(PillRect { y: 14.0, ..rest }, 1.0), 1.0);
        // Apps opening and closing: one edge moves, or both do in opposite directions.
        for resized in [PillRect { w: 222.0, ..rest }, PillRect { x: 122.0, w: 178.0, ..rest }, PillRect { x: 90.0, w: 220.0, ..rest }] {
            assert_eq!(speed(resized, 1.0), 0.0);
        }
    }

    /// Draws a small and a large Liquid Glass pill over `backdrop` (BGRA, 720 x 48) and returns the pixels.
    fn draw_liquid(o: &mut Overlay, backdrop: &[u32], solid: u32, motion: f32) -> Vec<u32> {
        const W: u32 = 720;
        const H: u32 = 48;
        unsafe {
            if o.size != (W as i32, H as i32) {
                o.swap.ResizeBuffers(0, W, H, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0)).expect("resize");
                o.size = (W as i32, H as i32);
            }
            o.ensure_textures(W, H).expect("textures");
            let tex = &o.backdrop.as_ref().expect("backdrop").tex;
            o.ctx.UpdateSubresource(tex, 0, None, backdrop.as_ptr().cast(), W * 4, 0);
            o.has_frame = true;
            let pill = |x, w| PillRect { x, y: 4.0, w, h: 40.0, r: 12.0 };
            let mut lights = [0.0; MAX_PILLS];
            lights[1] = motion;
            let frame = Frame {
                scale: 1.0, tint: 0.19, blur: 2.0, style: 6, dark: 0, interactive_on: false, cursor_pos: [0.0; 2], cursor_alpha: 0.0,
                pulse_pos: [0.0; 2], pulse_age: 1.0, solid, motion: lights,
            };
            // Twice: buffer 0 then holds the first of the two identical frames.
            for _ in 0..2 {
                o.render(&[pill(20.0, 44.0), pill(120.0, 560.0)], &frame).expect("render");
            }
            let back: ID3D11Texture2D = o.swap.GetBuffer(0).expect("buffer");
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            back.GetDesc(&mut desc);
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.MiscFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut copy = None;
            o.d3d.CreateTexture2D(&desc, None, Some(&mut copy)).expect("staging");
            let copy = copy.expect("staging");
            o.ctx.CopyResource(&copy, &back);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            o.ctx.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).expect("map");
            let rows = (0..H as usize).flat_map(|y| {
                std::slice::from_raw_parts((mapped.pData as *const u8).add(y * mapped.RowPitch as usize).cast::<u32>(), W as usize).to_vec()
            });
            let pixels = rows.collect();
            o.ctx.Unmap(&copy, 0);
            pixels
        }
    }

    #[test]
    #[ignore = "creates a D3D11 device and a window; run explicitly on the desktop"]
    fn liquid_glass_thickens_moves_its_highlight_and_turns_solid() {
        let mut o = unsafe { Overlay::new() }.expect("overlay");
        let at = |px: &[u32], x: usize, y: usize| px[y * 720 + x];
        let alpha = |c: u32| c >> 24;
        let green = |c: u32| (c >> 8) & 0xff;
        // Darker on the left, brighter on the right.
        let ramp: Vec<u32> = (0..48 * 720).map(|i| 0xff00_0000 | ((0x20 + (i % 720) * 0x80 / 720) as u32 * 0x01_0101)).collect();
        let rest = draw_liquid(&mut o, &ramp, 0, 0.0);
        assert_eq!(alpha(at(&rest, 400, 24)), 255);
        assert!(alpha(at(&rest, 400, 45)) > alpha(at(&rest, 42, 45)), "the larger pill drops the stronger shadow");
        let flat = vec![0xff30_3030u32; 48 * 720];
        let still = draw_liquid(&mut o, &flat, 0, 0.0);
        let ends = |px: &[u32]| (green(at(px, 140, 4)), green(at(px, 660, 4)));
        let walls = |px: &[u32]| (green(at(px, 120, 24)), green(at(px, 679, 24)));
        let brightest = |px: &[u32]| (0..48).flat_map(|y| (120..680).map(move |x| (x, y))).map(|(x, y)| green(at(px, x, y))).max();
        assert!(ends(&still).0 > ends(&still).1, "at rest the light comes from the upper left");
        assert!(walls(&still).0.abs_diff(walls(&still).1) <= 1, "both end walls are lit alike");
        // The right half stays as it was while the left half turns bright.
        let left_bright: Vec<u32> = (0..48 * 720).map(|i| if i % 720 < 400 { 0xffc0_c0c0 } else { 0xff30_3030 }).collect();
        let uneven = draw_liquid(&mut o, &left_bright, 0, 0.0);
        for y in [4, 24, 43] {
            let x = if y == 24 { 679 } else { 660 };
            assert!(green(at(&uneven, x, y)).abs_diff(green(at(&still, x, y))) <= 1, "the far end's backdrop leaves the rim alone");
        }
        for motion in [-1.0, 1.0] {
            let moving = draw_liquid(&mut o, &flat, 0, motion);
            let (left, right) = ends(&moving);
            assert_eq!(right > left, motion > 0.0, "the highlight leans the way the pill moves");
            assert!(brightest(&moving) <= brightest(&still).map(|b| b + 1), "without getting brighter");
            assert_eq!(at(&moving, 20, 24), at(&still, 20, 24), "a resting pill keeps its light");
        }
        for (solid, grey) in [(1, 0x21), (2, 0xed)] {
            let plain = draw_liquid(&mut o, &ramp, solid, 0.0);
            assert_eq!(at(&plain, 200, 24), at(&plain, 600, 24), "nothing shows through");
            assert!(green(at(&plain, 400, 24)).abs_diff(grey) <= 1);
            assert_eq!(alpha(at(&plain, 400, 45)), 0);
        }
    }
}
