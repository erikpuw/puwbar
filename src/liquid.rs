//! Liquid Glass for the taskbar pills, drawn with the PUW Notch shader (`render/liquid.rs` there).
//!
//! Composition brushes inside Explorer cannot bend the backdrop, so in this style the tap leaves the pills clear and
//! publishes their rectangles (pixels, relative to `Shell_TrayWnd`) through shared memory. This thread keeps a window
//! of the taskbar's size right under the taskbar, captures what lies behind it with Desktop Duplication (the tap keeps
//! the taskbar out of it, and this window excludes itself) and renders the glass: refraction that bends the backdrop
//! near the rim, a slight RGB prism, the sharp backdrop showing through at the rim, a saturation lift, a rim line lit
//! by the backdrop's own colour and a thin shadow clinging to the side walls.

use std::sync::atomic::{fence, AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};

use windows::core::{w, Interface, Result, PCSTR};
use windows::Win32::Foundation::{CloseHandle, LocalFree, E_FAIL, HANDLE, HLOCAL, HMODULE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{ID3DBlob, D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11BlendState, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader,
    ID3D11RasterizerState, ID3D11RenderTargetView, ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D,
    ID3D11VertexShader, D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BLEND_DESC,
    D3D11_BOX, D3D11_BUFFER_DESC, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_COMPARISON_NEVER, D3D11_CPU_ACCESS_WRITE,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CULL_NONE, D3D11_FILL_SOLID, D3D11_FILTER_MIN_MAG_MIP_LINEAR,
    D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_WRITE_DISCARD, D3D11_RASTERIZER_DESC, D3D11_RENDER_TARGET_BLEND_DESC,
    D3D11_SAMPLER_DESC, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_USAGE_DEFAULT,
    D3D11_USAGE_DYNAMIC, D3D11_VIEWPORT,
};
use windows::Win32::Graphics::DirectComposition::{DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIFactory2, IDXGIOutput1, IDXGIOutputDuplication, IDXGIResource, IDXGISwapChain1,
    DXGI_ERROR_ACCESS_LOST, DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO, DXGI_OUTDUPL_MOVE_RECT, DXGI_PRESENT, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Memory::{CreateFileMappingW, MapViewOfFile, FILE_MAP_ALL_ACCESS, PAGE_READWRITE};
use windows::Win32::System::Threading::{CreateEventW, OpenEventW, ResetEvent, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE};
use windows::Win32::UI::HiDpi::{GetDpiForWindow, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowW, GetForegroundWindow, GetWindow, GetWindowRect,
    IsWindowVisible, PeekMessageW, RegisterClassExW, SetWindowDisplayAffinity, SetWindowPos, ShowWindow, GW_HWNDNEXT,
    HTTRANSPARENT, MA_NOACTIVATE, MSG, PM_REMOVE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WDA_EXCLUDEFROMCAPTURE,
    WM_MOUSEACTIVATE, WM_NCHITTEST, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

/// Same limit and layout as `LiquidShared` in the tap.
const MAX_PILLS: usize = 16;
const MAX_BUTTONS: usize = 48;
const SHARED_NAME: windows::core::PCWSTR = w!("Local\\PuwBar.LiquidPills");
const CHANGED_NAME: windows::core::PCWSTR = w!("Local\\PuwBar.LiquidChanged");
/// Manual-reset, set once the overlay has presented its first glass frame; the tap keeps the native taskbar
/// background visible until then.
const READY_NAME: windows::core::PCWSTR = w!("Local\\PuwBar.LiquidReady");
/// Everyone may open them, at any integrity level: Explorer writes while PuwBar may run elevated.
const OPEN_SDDL: windows::core::PCWSTR = w!("D:(A;;GA;;;WD)S:(ML;;NW;;;LW)");

const GLASS_REVEAL: Duration = Duration::from_millis(220);
/// Changes hidden entirely behind the bar (our own redraws included) refresh the backdrop at most this often.
const UNDER_BAR_REFRESH: Duration = Duration::from_millis(500);
/// Idle wait for a new desktop frame; bounds how late a pill move is noticed while nothing on screen changes.
const IDLE_WAIT_MS: u32 = 16;
const WCA_EXCLUDED_FROM_DDA: u32 = 24;

static INTERACTIVE: AtomicBool = AtomicBool::new(true);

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
    button_count: u32,
    buttons: [[f32; 4]; MAX_BUTTONS],
}

const HLSL_SRC: &str = r#"
Texture2D bgTex : register(t0);
Texture2D rawTex : register(t1);
SamplerState bgSamp : register(s0);

cbuffer Params : register(b0) {
    float2 canvas_size;
    float scale;
    float blur_sigma;
    float tint_alpha;
    float reveal;
    float2 blur_dir;
    float count;
    float style_id;
    float is_dark;
    float interactive_on;
    float2 cursor_pos;
    float cursor_alpha;
    float hover_alpha;
    float4 hover_rect;
    float2 pulse_pos;
    float pulse_age;
    float _pad1;
    float4 pills[16];
    float4 radii[4];
};

struct VSOut {
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
};

VSOut vs_main(uint id : SV_VertexID) {
    VSOut o;
    float2 uv = float2((id << 1) & 2, id & 2);
    o.pos = float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    o.uv = uv;
    return o;
}

float4 ps_blur(VSOut inp) : SV_TARGET {
    static const float OFF[5] = { 0.0, 1.38461538, 3.23076923, 5.10, 7.0 };
    static const float W[5]   = { 0.20, 0.25, 0.10, 0.038, 0.012 };
    float3 acc = bgTex.SampleLevel(bgSamp, clamp(inp.uv, 0.001, 0.999), 0).rgb * W[0];
    [unroll]
    for (int i = 1; i < 5; ++i) {
        float2 d = blur_dir * OFF[i];
        acc += bgTex.SampleLevel(bgSamp, clamp(inp.uv + d, 0.001, 0.999), 0).rgb * W[i];
        acc += bgTex.SampleLevel(bgSamp, clamp(inp.uv - d, 0.001, 0.999), 0).rgb * W[i];
    }
    return float4(acc, 1.0);
}

float sdRoundBox(float2 p, float2 c, float2 h, float r) {
    float2 q = abs(p - c) - h + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

float sdPill(float2 p, int i) {
    float4 b = pills[i];
    float2 half_sz = b.zw * 0.5;
    float r = min(radii[i >> 2][i & 3], min(half_sz.x, half_sz.y));
    float2 q = abs(p - (b.xy + half_sz)) - half_sz + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

float sdAll(float2 p) {
    float d = 1e5;
    [loop]
    for (int i = 0; i < 16; ++i) {
        if (i >= (int)count) {
            break;
        }
        d = min(d, sdPill(p, i));
    }
    return d;
}

float3 saturateColor(float3 c, float sat) {
    float luma = dot(c, float3(0.2126, 0.7152, 0.0722));
    return saturate(lerp(float3(luma, luma, luma), c, sat));
}

float3 frostAt(float2 px) {
    return bgTex.SampleLevel(bgSamp, clamp(px / canvas_size, 0.001, 0.999), 0).rgb;
}

float3 clearAt(float2 px) {
    return rawTex.SampleLevel(bgSamp, clamp(px / canvas_size, 0.001, 0.999), 0).rgb;
}

float4 glass_px(VSOut inp) {
    float2 p = inp.uv * canvas_size;
    float sdf = sdAll(p);
    float pill_aa = max(fwidth(sdf), 0.75);
    float mask = saturate(0.5 - sdf);
    int st = (int)(style_id + 0.5);

    if (mask <= 0.0001) {
        return float4(0.0, 0.0, 0.0, 0.0);
    }

    float eps = max(0.75 * scale, 0.75);
    float2 grad = float2(
        sdAll(p + float2(eps, 0.0)) - sdAll(p - float2(eps, 0.0)),
        sdAll(p + float2(0.0, eps)) - sdAll(p - float2(0.0, eps))
    );
    float glen = length(grad);
    float2 nrm = (glen > 1e-4) ? (grad / glen) : float2(0.0, 1.0);
    bool vertical = canvas_size.y > canvas_size.x;
    float long_axis = vertical ? abs(nrm.x) : abs(nrm.y);
    float top_bias = vertical ? smoothstep(0.2, -0.85, nrm.x) : smoothstep(0.2, -0.85, nrm.y);
    float fresnel = smoothstep(-2.0 * scale, -0.5 * scale, sdf) * (1.0 - smoothstep(-0.15 * scale, 0.5 * scale, sdf));
    float crisp_rim = smoothstep(-1.15 * scale - pill_aa * 0.5, -0.35 * scale, sdf) * (1.0 - smoothstep(-0.12 * scale, pill_aa * 0.75, sdf));
    float3 col = float3(0.0, 0.0, 0.0);

    if (st == 6) {
        // Liquid Glass: curved meniscus refraction, RGB prism, saturation lift, adaptive rim & inner halo.
        float meniscus = saturate(max(-sdf, 0.0) / (22.0 * scale));
        float height = sqrt(max(0.0, 1.0 - (1.0 - meniscus) * (1.0 - meniscus)));
        float rim_f = 1.0 - height;
        float bend = pow(rim_f, 1.85);
        float2 q = p - nrm * bend * 24.0 * scale;

        float2 prism = nrm * 1.5 * scale * smoothstep(-2.0 * scale, 0.0, sdf);
        float sharp_mix = pow(rim_f, 0.8);
        col = float3(
            lerp(frostAt(q + prism).r, clearAt(q + prism).r, sharp_mix),
            lerp(frostAt(q).g, clearAt(q).g, sharp_mix),
            lerp(frostAt(q - prism).b, clearAt(q - prism).b, sharp_mix)
        );

        col = saturateColor(col, 1.35);
        float glass_lift = 0.035 * (1.0 - saturate(tint_alpha));
        col = lerp(col, float3(1.0, 1.0, 1.0), glass_lift);
        col = lerp(col, float3(0.0, 0.0, 0.0), saturate(tint_alpha));

        float3 rim_src = frostAt(p + nrm * 3.0 * scale);
        float rim_lum = dot(rim_src, float3(0.2126, 0.7152, 0.0722));
        float3 rim_col = lerp(float3(1.0, 1.0, 1.0), saturateColor(rim_src, 1.65), 0.35);
        float rim_on = lerp(0.22, lerp(0.78, 1.0, top_bias), smoothstep(0.15, 0.85, long_axis));
        float halo = smoothstep(-5.5 * scale, -0.5 * scale, sdf);
        col = lerp(col, rim_col, halo * halo * (1.0 - fresnel) * (0.03 + 0.02 * top_bias + 0.16 * rim_lum) * rim_on);
        col = lerp(col, rim_col, fresnel * (0.14 + 0.04 * top_bias + 0.52 * rim_lum) * rim_on);
    } else if (st == 5) {
        // Windows 11 Acrylic: blurred backdrop blended with native Light/Dark surface + subtle border.
        float3 base = frostAt(p);
        float3 surf = (is_dark > 0.5) ? float3(0.125, 0.125, 0.125) : float3(0.953, 0.953, 0.953);
        float surf_a = (is_dark > 0.5) ? 0.78 : 0.82;
        col = lerp(base, surf, surf_a);
        float3 border_c = (is_dark > 0.5) ? float3(1.0, 1.0, 1.0) : float3(0.0, 0.0, 0.0);
        float border_a = (is_dark > 0.5) ? 0.09 : 0.07;
        col = lerp(col, border_c, fresnel * border_a);
    } else if (st == 1) {
        // Crystal Clear: sharp luminous backdrop + glossy top sheen + subtle bottom slab depth + crisp 1px rim.
        col = saturateColor(clearAt(p), 1.12);
        col = lerp(col, float3(0.0, 0.0, 0.0), saturate(tint_alpha) * 0.85);
        float top_sheen = smoothstep(-18.0 * scale, -1.0 * scale, sdf) * pow(top_bias, 1.35) * (is_dark > 0.5 ? 0.045 : 0.07);
        col = lerp(col, float3(1.0, 1.0, 1.0), top_sheen);
        float bot_lip = smoothstep(-2.8 * scale, -0.6 * scale, sdf) * smoothstep(0.35, 0.90, long_axis) * (1.0 - top_bias);
        col *= (1.0 - bot_lip * 0.14);
        float rim_on = lerp(0.18, lerp(0.45, 1.0, top_bias), smoothstep(0.15, 0.85, long_axis));
        col = lerp(col, float3(1.0, 1.0, 1.0), crisp_rim * (is_dark > 0.5 ? 0.18 : 0.26) * rim_on);
    } else if (st == 3) {
        // Flat Frosted: blurred backdrop + dark veil + thin 0.65px catch-light rim, no shadow.
        col = frostAt(p);
        col = lerp(col, float3(0.0, 0.0, 0.0), saturate(tint_alpha));
        float thin_rim = smoothstep(-1.1 * scale, -0.35 * scale, sdf) * (1.0 - smoothstep(-0.1 * scale, 0.45 * scale, sdf));
        float rim_on = lerp(0.20, lerp(0.50, 0.95, top_bias), smoothstep(0.15, 0.85, long_axis));
        col = lerp(col, float3(1.0, 1.0, 1.0), thin_rim * (is_dark > 0.5 ? 0.22 : 0.34) * rim_on);
    } else {
        // Floating Frosted (0): vibrant blurred backdrop + silky top sheen + subtle bottom slab depth + crisp 1px rim.
        col = saturateColor(frostAt(p), 1.14);
        if (is_dark < 0.5) {
            col = lerp(col, float3(1.0, 1.0, 1.0), 0.04 * (1.0 - saturate(tint_alpha)));
        }
        col = lerp(col, float3(0.0, 0.0, 0.0), saturate(tint_alpha));
        float top_sheen = smoothstep(-16.0 * scale, -1.0 * scale, sdf) * pow(top_bias, 1.40) * (is_dark > 0.5 ? 0.035 : 0.055);
        col = lerp(col, float3(1.0, 1.0, 1.0), top_sheen);
        float bot_lip = smoothstep(-2.8 * scale, -0.6 * scale, sdf) * smoothstep(0.35, 0.90, long_axis) * (1.0 - top_bias);
        col *= (1.0 - bot_lip * 0.12);
        float rim_on = lerp(0.16, lerp(0.42, 1.0, top_bias), smoothstep(0.15, 0.85, long_axis));
        col = lerp(col, float3(1.0, 1.0, 1.0), crisp_rim * (is_dark > 0.5 ? 0.16 : 0.24) * rim_on);
    }

    if (interactive_on > 0.5) {
        // 1. Raised glass lens locked onto the hovered icon (glides smoothly between icons)
        if (hover_alpha > 0.005 && hover_rect.z > 2.0 && hover_rect.w > 2.0) {
            float2 h_half = hover_rect.zw;
            float h_rad = min(8.0 * scale, min(h_half.x, h_half.y));
            float h_sdf = sdRoundBox(p, hover_rect.xy, h_half, h_rad);
            float h_aa = max(fwidth(h_sdf), 0.75);
            float h_mask = smoothstep(h_aa, -h_aa, h_sdf) * hover_alpha;

            if (h_mask > 0.001) {
                float2 h_grad = float2(
                    sdRoundBox(p + float2(eps, 0.0), hover_rect.xy, h_half, h_rad)
                        - sdRoundBox(p - float2(eps, 0.0), hover_rect.xy, h_half, h_rad),
                    sdRoundBox(p + float2(0.0, eps), hover_rect.xy, h_half, h_rad)
                        - sdRoundBox(p - float2(0.0, eps), hover_rect.xy, h_half, h_rad)
                );
                float h_glen = length(h_grad);
                float2 h_nrm = (h_glen > 1e-4) ? (h_grad / h_glen) : float2(0.0, -1.0);
                float h_top = smoothstep(0.2, -0.85, h_nrm.y);
                float h_rim_w = lerp(0.36, lerp(0.55, 1.0, h_top), smoothstep(0.15, 0.85, abs(h_nrm.y)));
                float h_fres = smoothstep(-1.15 * scale - h_aa * 0.5, -0.35 * scale, h_sdf) * (1.0 - smoothstep(-0.15 * scale, h_aa * 0.75, h_sdf));
                float h_bg_lum = dot(col, float3(0.2126, 0.7152, 0.0722));
                float dark_boost = saturate(1.0 - h_bg_lum * 2.5);
                float3 lens_col = col;

                if (st == 6) {
                    // Liquid Glass: pure curved meniscus refraction + subtle RGB prism + adaptive backdrop-lit 1px rim (zero white fill)
                    float h_men = saturate(max(-h_sdf, 0.0) / (10.0 * scale));
                    float h_h = sqrt(max(0.0, 1.0 - (1.0 - h_men) * (1.0 - h_men)));
                    float h_rim_f = 1.0 - h_h;
                    float h_bend = pow(h_rim_f, 1.75);
                    float2 h_q = p - h_nrm * h_bend * 8.0 * scale;
                    float2 h_prism = h_nrm * 0.9 * scale * smoothstep(-2.0 * scale, 0.0, h_sdf);
                    float h_sharp = pow(h_rim_f, 0.8);
                    lens_col = float3(
                        lerp(frostAt(h_q + h_prism).r, clearAt(h_q + h_prism).r, h_sharp),
                        lerp(frostAt(h_q).g, clearAt(h_q).g, h_sharp),
                        lerp(frostAt(h_q - h_prism).b, clearAt(h_q - h_prism).b, h_sharp)
                    );
                    lens_col = saturateColor(lens_col, 1.35);
                    lens_col = lerp(lens_col, float3(1.0, 1.0, 1.0), 0.035 * (1.0 - saturate(tint_alpha)));
                    lens_col = lerp(lens_col, float3(0.0, 0.0, 0.0), saturate(tint_alpha));

                    float3 h_rsrc = frostAt(p + h_nrm * 2.5 * scale);
                    float h_rlum = dot(h_rsrc, float3(0.2126, 0.7152, 0.0722));
                    float3 h_rcol = lerp(float3(1.0, 1.0, 1.0), saturateColor(h_rsrc, 1.65), 0.35);
                    float h_halo = smoothstep(-2.5 * scale, -0.35 * scale, h_sdf);
                    lens_col = lerp(lens_col, h_rcol, h_halo * h_halo * (1.0 - h_fres) * (0.025 + 0.02 * h_top + 0.14 * h_rlum) * h_rim_w);
                    lens_col = lerp(lens_col, h_rcol, h_fres * (0.26 + 0.18 * dark_boost + 0.08 * h_top + 0.36 * h_rlum) * h_rim_w);
                } else if (st == 1) {
                    // Crystal Clear: pure sharp clear backdrop + subtle edge bevel + crisp 1px specular rim (zero white fill)
                    float h_edge = saturate(1.0 - max(-h_sdf, 0.0) / (6.0 * scale));
                    lens_col = saturateColor(clearAt(p - h_nrm * pow(h_edge, 1.8) * 1.8 * scale), 1.08);
                    lens_col = lerp(lens_col, float3(0.0, 0.0, 0.0), saturate(tint_alpha) * 0.85);
                    lens_col = lerp(lens_col, float3(1.0, 1.0, 1.0), h_fres * ((is_dark > 0.5 ? 0.46 : 0.56) + 0.18 * dark_boost) * h_rim_w);
                } else if (st == 3) {
                    // Flat Frosted: pure frosted backdrop + crisp ultra-thin rim (zero white fill)
                    lens_col = frostAt(p);
                    lens_col = lerp(lens_col, float3(0.0, 0.0, 0.0), saturate(tint_alpha));
                    float h_thin = smoothstep(-0.95 * scale - h_aa * 0.5, -0.30 * scale, h_sdf) * (1.0 - smoothstep(-0.12 * scale, h_aa * 0.75, h_sdf));
                    lens_col = lerp(lens_col, float3(1.0, 1.0, 1.0), h_thin * ((is_dark > 0.5 ? 0.30 : 0.38) + 0.16 * dark_boost) * h_rim_w);
                } else {
                    // Frosted Glass (0): pure frosted backdrop + crisp 1px top-biased rim (zero white fill)
                    lens_col = frostAt(p);
                    if (is_dark < 0.5) {
                        lens_col = lerp(lens_col, float3(1.0, 1.0, 1.0), 0.04 * (1.0 - saturate(tint_alpha)));
                    }
                    lens_col = lerp(lens_col, float3(0.0, 0.0, 0.0), saturate(tint_alpha));
                    lens_col = lerp(lens_col, float3(1.0, 1.0, 1.0), h_fres * ((is_dark > 0.5 ? 0.44 : 0.52) + 0.18 * dark_boost) * h_rim_w);
                }

                col = lerp(col, lens_col, h_mask);
            }
        }

        // 2. Cursor-reactive specular rim (crisp thin rim, slightly brighter within 1-icon width)
        if (cursor_alpha > 0.005) {
            float2 d_rim = (p - cursor_pos) / (26.0 * scale);
            float rim_spot = exp(-dot(d_rim, d_rim) * 1.50) * cursor_alpha;
            float spot_rim = (st == 6) ? fresnel : crisp_rim;
            col = lerp(col, float3(1.0, 1.0, 1.0), spot_rim * rim_spot * (is_dark > 0.5 ? 0.88 : 0.95));
        }

        // 3. Click press pulse (tight 1-icon light wave over 240ms)
        if (pulse_age < 0.99) {
            float dist_p = length(p - pulse_pos);
            float ring_r = (5.0 + pulse_age * 22.0) * scale;
            float ring = exp(-pow((dist_p - ring_r) / (5.5 * scale), 2.0));
            float core = exp(-pow(dist_p / (12.0 * scale), 2.0));
            float fade = (1.0 - pulse_age) * (1.0 - pulse_age);
            float pulse_a = (ring * 0.28 + core * 0.16) * fade;
            col = lerp(col, float3(1.0, 1.0, 1.0), pulse_a);
        }
    }

    return float4(col * mask, mask);
}

float4 ps_main(VSOut inp) : SV_TARGET {
    return glass_px(inp) * reveal;
}
"#;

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
    hover_alpha: f32,
    hover_rect: [f32; 4],
    pulse_pos: [f32; 2],
    pulse_age: f32,
    _pad1: f32,
    pills: [[f32; 4]; MAX_PILLS],
    radii: [[f32; 4]; MAX_PILLS / 4],
}

fn fail() -> windows::core::Error {
    windows::core::Error::from(E_FAIL)
}

/// Shared memory, change and ready events, created here so the tap can open them by name.
pub struct Bridge {
    view: *const Shared,
    changed: HANDLE,
    ready: HANDLE,
}

// The view and the event are process-wide kernel objects; the render thread only reads through the view.
unsafe impl Send for Bridge {}

impl Bridge {
    pub fn create() -> Option<Bridge> {
        unsafe {
            let mut sd = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(OPEN_SDDL, SDDL_REVISION_1, &mut sd, None).ok()?;
            let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd.0, bInheritHandle: false.into() };
            let map = CreateFileMappingW(HANDLE(-1isize as _), Some(&sa), PAGE_READWRITE, 0, size_of::<Shared>() as u32, SHARED_NAME);
            let Ok(map) = map else {
                let _ = LocalFree(Some(HLOCAL(sd.0)));
                return None;
            };
            let view = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, size_of::<Shared>());
            let changed = CreateEventW(Some(&sa), false, false, CHANGED_NAME);
            let ready = CreateEventW(Some(&sa), true, false, READY_NAME);
            let _ = LocalFree(Some(HLOCAL(sd.0)));
            let (changed, ready) = (changed.ok()?, ready.ok()?);
            // A stale event from an earlier run may still be open in the tap: start unsignalled.
            let _ = ResetEvent(ready);
            (!view.Value.is_null()).then_some(Bridge { view: view.Value as *const Shared, changed, ready })
        }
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

/// Starts the Liquid Glass thread; it stays idle (window hidden, no capture) until the tap publishes pills.
pub fn spawn() {
    let Some(bridge) = Bridge::create() else {
        return;
    };
    let _ = std::thread::Builder::new().name("liquid".into()).spawn(move || unsafe { run(bridge) });
}

fn smooth_progress(start: Option<Instant>, span: Duration) -> f32 {
    let t = start.map_or(1.0, |at| (at.elapsed().as_secs_f32() / span.as_secs_f32()).min(1.0));
    t * t * (3.0 - 2.0 * t)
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
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn compile_shader(entry: &str, target: &str) -> Result<ID3DBlob> {
    let entry_c = std::ffi::CString::new(entry).map_err(|_| fail())?;
    let target_c = std::ffi::CString::new(target).map_err(|_| fail())?;
    let mut code: Option<ID3DBlob> = None;
    unsafe {
        D3DCompile(
            HLSL_SRC.as_ptr() as _,
            HLSL_SRC.len(),
            None,
            None,
            None,
            PCSTR(entry_c.as_ptr() as *const u8),
            PCSTR(target_c.as_ptr() as *const u8),
            0,
            0,
            &mut code,
            None,
        )?;
    }
    code.ok_or_else(fail)
}

fn blob_bytes(b: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()) }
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
    hover_rect: [f32; 4],
    hover_alpha: f32,
    pulse_pos: [f32; 2],
    pulse_age: f32,
}

/// What the last successful render drew: pills, tray rect, tint and blur bits, style, dark, interactive.
type DrawnState = (Vec<PillRect>, RECT, u32, u32, u32, u32, bool);

struct OutputDup {
    dup: IDXGIOutputDuplication,
    rect: (i32, i32, i32, i32),
}

/// The window under the taskbar, its swap chain and the shader pipeline.
struct Overlay {
    hwnd: HWND,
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
    retry_after: Option<Instant>,
    has_frame: bool,
    /// A new duplication was opened: copy its first frame whatever the dirty rects say.
    need_full: bool,
    /// The backdrop holds a change from behind the bar that has not been rendered yet.
    under_pending: bool,
    last_report: Instant,
    reveal_start: Option<Instant>,
    /// The first reveal after start shows the glass at once, so the tap can swap the native background for it.
    revealed_once: bool,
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
        // Out of Desktop Duplication only, so screenshots still show the glass; else out of every capture.
        let mut on = 1i32;
        if !set_composition_attribute(hwnd, WCA_EXCLUDED_FROM_DDA, &mut on) {
            let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        }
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

        let vs_blob = compile_shader("vs_main", "vs_4_0")?;
        let blur_blob = compile_shader("ps_blur", "ps_4_0")?;
        let ps_blob = compile_shader("ps_main", "ps_4_0")?;
        let mut vs = None;
        d3d.CreateVertexShader(blob_bytes(&vs_blob), None, Some(&mut vs))?;
        let mut ps_blur = None;
        d3d.CreatePixelShader(blob_bytes(&blur_blob), None, Some(&mut ps_blur))?;
        let mut ps = None;
        d3d.CreatePixelShader(blob_bytes(&ps_blob), None, Some(&mut ps))?;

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
            hwnd,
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
            retry_after: None,
            has_frame: false,
            need_full: false,
            under_pending: false,
            last_report: Instant::now(),
            reveal_start: None,
            revealed_once: false,
        })
    }

    /// Hides the window and stops duplicating the desktop, so an idle Liquid Glass costs nothing.
    unsafe fn hide(&mut self) {
        if self.shown {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            self.shown = false;
        }
        self.dup = None;
        self.has_frame = false;
        self.under_pending = false;
        self.reveal_start = None;
    }

    /// Covers the taskbar window exactly and sits right under it in the topmost band.
    unsafe fn place(&mut self, tray: HWND, rc: RECT) -> Result<()> {
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        if (w, h) != self.size {
            self.swap.ResizeBuffers(0, w as u32, h as u32, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
            self.size = (w, h);
        }
        let under_tray = GetWindow(tray, GW_HWNDNEXT).ok() == Some(self.hwnd);
        if !self.shown || rc != self.placed || !under_tray {
            let flags = if self.shown { SWP_NOACTIVATE } else { SWP_NOACTIVATE | SWP_SHOWWINDOW };
            SetWindowPos(self.hwnd, Some(tray), rc.left, rc.top, w, h, flags)?;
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

    fn ensure_duplication(&mut self, cx: i32, cy: i32) -> bool {
        if let Some(d) = &self.dup {
            let (l, t, r, b) = d.rect;
            if cx >= l && cx < r && cy >= t && cy < b {
                return true;
            }
            self.dup = None;
            self.has_frame = false;
        }
        if self.retry_after.is_some_and(|t| Instant::now() < t) {
            return false;
        }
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
                Err(fail())
            })()
        };
        match created {
            Ok(d) => {
                self.dup = Some(d);
                self.retry_after = None;
                self.need_full = true;
                true
            }
            Err(_) => {
                self.retry_after = Some(Instant::now() + Duration::from_millis(1200));
                false
            }
        }
    }

    /// Takes the taskbar rectangle out of new desktop frames, waiting up to `wait_ms` for the first one. Every change
    /// under the bar is copied; changes entirely behind it (our own redraws among them) are reported for rendering at
    /// most every `UNDER_BAR_REFRESH`, and a held-back change is reported once that time has passed.
    fn capture(&mut self, rc: RECT, wait_ms: u32) -> Capture {
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        if w <= 0 || h <= 0 || self.ensure_textures(w as u32, h as u32).is_err() {
            return Capture::Unavailable;
        }
        if !self.ensure_duplication(rc.left + w / 2, rc.top + h / 2) {
            return if self.has_frame { Capture::Reused } else { Capture::Unavailable };
        }
        let (Some(out), Some(backdrop)) = (&self.dup, &self.backdrop) else {
            return Capture::Unavailable;
        };
        let (ox, oy) = (rc.left - out.rect.0, rc.top - out.rect.1);
        let mut wanted = !self.has_frame || self.need_full;
        let mut copied = false;
        let mut lost = None;
        let mut timeout = wait_ms;
        let mut changed: Vec<RECT> = Vec::new();
        let mut moves: Vec<DXGI_OUTDUPL_MOVE_RECT> = Vec::new();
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
            let mut touched = wanted;
            if info.LastPresentTime != 0 {
                match frame_changed_rects(&out.dup, &info, &mut changed, &mut moves) {
                    Some(rects) => {
                        for r in rects.iter().filter(|r| r.left < ox + w && r.right > ox && r.top < oy + h && r.bottom > oy) {
                            touched = true;
                            if r.left < ox || r.top < oy || r.right > ox + w || r.bottom > oy + h {
                                wanted = true;
                            }
                        }
                    }
                    None => {
                        touched = true;
                        wanted = true;
                    }
                }
            }
            if touched {
                if let Some(r) = &res {
                    copied |= copy_region(&self.ctx, r, &backdrop.tex, ox, oy, w, h);
                }
            }
            unsafe {
                let _ = out.dup.ReleaseFrame();
            }
        }
        if let Some(code) = lost {
            self.dup = None;
            self.retry_after = Some(Instant::now() + Duration::from_millis(if code == DXGI_ERROR_ACCESS_LOST { 500 } else { 1500 }));
        }
        if copied {
            self.need_full = false;
        }
        let report = (copied && wanted) || ((copied || self.under_pending) && self.last_report.elapsed() >= UNDER_BAR_REFRESH);
        if !report {
            self.under_pending |= copied;
            return if self.has_frame { Capture::Reused } else { Capture::Unavailable };
        }
        self.under_pending = false;
        self.last_report = Instant::now();
        if !self.has_frame {
            // The first glass after start appears at once; later reveals fade in.
            self.reveal_start = if self.revealed_once { Some(Instant::now()) } else { None };
            self.revealed_once = true;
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
            hover_rect,
            hover_alpha,
            pulse_pos,
            pulse_age,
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
            hover_alpha,
            hover_rect,
            pulse_pos,
            pulse_age,
            ..Default::default()
        };
        for (i, p) in pills.iter().take(MAX_PILLS).enumerate() {
            params.pills[i] = [p.x, p.y, p.w, p.h];
            params.radii[i / 4][i % 4] = p.r;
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

unsafe fn pump() {
    let mut msg = MSG::default();
    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
        DispatchMessageW(&msg);
    }
}

unsafe fn run(bridge: Bridge) {
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let mut overlay: Option<Overlay> = None;
    let mut broken_until: Option<Instant> = None;
    let mut drawn: Option<DrawnState> = None;
    let mut ready_sent = false;
    let mut last_shared: Option<Shared> = None;
    let mut hide_since: Option<Instant> = None;
    let mut last_tick = Instant::now();
    let mut smooth_cursor = [0.0f32, 0.0f32];
    let mut cursor_alpha = 0.0f32;
    let mut smooth_hover = [0.0f32, 0.0f32, 0.0f32, 0.0f32];
    let mut hover_alpha = 0.0f32;
    let mut prev_lbutton = false;
    let mut pulse_pos = [0.0f32, 0.0f32];
    let mut pulse_start: Option<Instant> = None;
    let mut smooth_tint = 0.0f32;
    let mut smooth_blur = 6.0f32;
    let mut has_smooth = false;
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
            drawn = None;
            let _ = WaitForSingleObject(bridge.changed, 250);
            continue;
        };
        hide_since = None;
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
        let interactive_on = INTERACTIVE.load(Ordering::Relaxed) && matches!(shared.style, 0 | 1 | 3 | 6);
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

        let scale = (GetDpiForWindow(tray) as f32 / 96.0).max(1.0);
        let btn_count = (shared.button_count as usize).min(MAX_BUTTONS);
        let buttons = &shared.buttons[..btn_count];

        let mut pulse_age = 1.0f32;
        let mut hover_settling = false;
        if interactive_on {
            let mut pt = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
            let got_pt = windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt) != 0;
            let in_bar = got_pt && pt.x >= rc.left - 12 && pt.x <= rc.right + 12 && pt.y >= rc.top - 12 && pt.y <= rc.bottom + 12;
            let mut target_ca = 0.0f32;
            let mut target_ha = 0.0f32;
            if in_bar {
                let cx = (pt.x - rc.left) as f32;
                let cy = (pt.y - rc.top) as f32;
                // The rim light and hover follow the cursor only over the glass itself, not the bar's edges or gaps.
                let over_glass = pills.iter().any(|p| cx >= p.x && cx <= p.x + p.w && cy >= p.y && cy <= p.y + p.h);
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
                if let Some(&[bx, by, bw, bh]) = buttons.iter().find(|b| {
                    over_glass && cx >= b[0] - 1.0 && cx <= b[0] + b[2] + 1.0 && cy >= b[1] - 1.0 && cy <= b[1] + b[3] + 1.0
                }) {
                    let bcx = bx + bw * 0.5;
                    let bcy = by + bh * 0.5;
                    let edge_pad = 2.5 * scale;
                    let mut hcx = bcx;
                    let mut hcy = bcy;
                    let mut hhw = (bw * 0.5 - 2.0 * scale).max(10.0);
                    let mut hhh = (bh * 0.5 - edge_pad).max(10.0);
                    if let Some(&PillRect { x: px, y: py, w: pw, h: ph, .. }) = pills.iter().find(|p| {
                        bcx >= p.x - 2.0 && bcx <= p.x + p.w + 2.0 && bcy >= p.y - 2.0 && bcy <= p.y + p.h + 2.0
                    }) {
                        if pw >= ph {
                            // Horizontal pill: stay centered on the icon and trim 2px off the bottom edge to match visual icon center
                            let max_h = (bcy - (py + edge_pad)).min((py + ph - edge_pad) - bcy);
                            hhh = hhh.min(max_h).max(10.0);
                            hcy -= 0.5 * scale;
                            hhh = (hhh - 0.5 * scale).max(10.0);
                            let min_x = px + edge_pad;
                            let max_x = px + pw - edge_pad;
                            let l = (hcx - hhw).max(min_x);
                            let r = (hcx + hhw).min(max_x);
                            if r > l + 4.0 {
                                hcx = (l + r) * 0.5;
                                hhw = (r - l) * 0.5;
                            }
                        } else {
                            // Vertical pill: stay centered on the icon (bcx) and bound half-width symmetrically inside pill
                            let max_w = (bcx - (px + edge_pad)).min((px + pw - edge_pad) - bcx);
                            hhw = hhw.min(max_w).max(10.0);
                            let min_y = py + edge_pad;
                            let max_y = py + ph - edge_pad;
                            let t = (hcy - hhh).max(min_y);
                            let b = (hcy + hhh).min(max_y);
                            if b > t + 4.0 {
                                hcy = (t + b) * 0.5;
                                hhh = (b - t) * 0.5;
                            }
                        }
                    }
                    let target_rect = [hcx, hcy, hhw, hhh];
                    target_ha = 1.0;
                    if hover_alpha < 0.02 {
                        smooth_hover = target_rect;
                    } else {
                        let hk = 1.0 - (-dt * 22.0).exp();
                        for i in 0..4 {
                            smooth_hover[i] += (target_rect[i] - smooth_hover[i]) * hk;
                            if (target_rect[i] - smooth_hover[i]).abs() > 0.25 {
                                hover_settling = true;
                            }
                        }
                    }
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
            hover_alpha += (target_ha - hover_alpha) * ak;
            if (target_ha - hover_alpha).abs() < 0.005 { hover_alpha = target_ha; }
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
            hover_alpha = 0.0;
            prev_lbutton = false;
            pulse_start = None;
        }

        let style_fading = (target_tint - smooth_tint).abs() >= 0.002 || (target_blur - smooth_blur).abs() >= 0.05;
        let moving = o.revealing()
            || style_fading
            || hover_settling
            || (interactive_on && (cursor_alpha > 0.005 || hover_alpha > 0.005 || pulse_start.is_some()));

        if o.place(tray, rc).is_err() {
            let _ = WaitForSingleObject(bridge.changed, 250);
            continue;
        }
        let state: DrawnState = (pills.to_vec(), rc, shared.tint.to_bits(), shared.blur.to_bits(), shared.style, shared.dark, interactive_on);
        let captured = o.capture(rc, 0);
        if captured == Capture::Unavailable {
            let _ = WaitForSingleObject(bridge.changed, 100);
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
            hover_rect: smooth_hover,
            hover_alpha,
            pulse_pos,
            pulse_age,
        };
        if (moving || captured == Capture::Updated || drawn.as_ref() != Some(&state)) && o.render(pills, &frame).is_ok() {
            drawn = Some(state);
            if !ready_sent {
                // The glass is on screen under the taskbar: the tap may now hide the native background.
                let _ = SetEvent(bridge.ready);
                ready_sent = true;
            }
        }
        // Wake immediately when the tap signals a pill change, else poll for desktop updates every IDLE_WAIT_MS.
        let _ = WaitForSingleObject(bridge.changed, if moving { 8 } else { IDLE_WAIT_MS });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hlsl_shaders_compile() {
        for (entry, target) in [("vs_main", "vs_4_0"), ("ps_blur", "ps_4_0"), ("ps_main", "ps_4_0")] {
            let blob = compile_shader(entry, target).unwrap_or_else(|e| panic!("{entry} should compile: {e}"));
            assert!(!blob_bytes(&blob).is_empty());
        }
    }

    #[test]
    fn layouts_match_the_tap_and_hlsl() {
        assert_eq!(size_of::<PillRect>(), 20);
        assert_eq!(size_of::<Shared>(), 24 + 20 * MAX_PILLS + 4 + 16 * MAX_BUTTONS);
        assert_eq!(size_of::<ShaderParams>() % 16, 0);
        assert_eq!(size_of::<ShaderParams>(), 96 + 16 * MAX_PILLS + 16 * (MAX_PILLS / 4));
    }
}
