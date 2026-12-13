#pragma once

#include <d3d11.h>
#include <d3dcompiler.h>
#include <dxgi1_2.h>
#include <windows.ui.composition.interop.h>
#include <wrl/client.h>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cmath>
#include <cstring>
#include <mutex>
#include <thread>
#include <vector>

static constexpr uint32_t kLiquidMaxPills = 16;

struct LiquidPillRect {
    float x, y, w, h, r;
    bool operator==(LiquidPillRect const& o) const {
        return x == o.x && y == o.y && w == o.w && h == o.h && r == o.r;
    }
};

class InProcLiquid {
public:
    ~InProcLiquid() {
        Shutdown();
    }

    void UpdateAndRenderNow(
        xaml::FrameworkElement const& samplePill,
        HWND tray,
        double winW,
        double winH,
        double scale,
        std::vector<LiquidPillRect> const& rects,
        float tint,
        float blur) {
        if (!samplePill || !tray || winW <= 1.0 || winH <= 1.0 || scale <= 0.0) return;
        RECT rc{};
        if (!GetWindowRect(tray, &rc)) return;
        uint32_t pw = static_cast<uint32_t>((std::max)(1L, rc.right - rc.left));
        uint32_t ph = static_cast<uint32_t>((std::max)(1L, rc.bottom - rc.top));

        if (!EnsureAttached(samplePill, winW, winH, pw, ph)) return;

        {
            std::lock_guard<std::mutex> lock(m_gpuMutex);
            if (!m_d3d || !m_swap) return;
            if (pw != m_width || ph != m_height) {
                if (!ResizeLocked(pw, ph)) return;
            }
            m_trayRect = rc;
            m_rects = rects;
            m_scale = static_cast<float>((std::max)(1.0, scale));
            m_tint = std::clamp(tint, 0.0f, 1.0f);
            m_blur = std::clamp(blur, 0.0f, 30.0f);

            if (m_sprite) {
                m_sprite.Size(num::float2{static_cast<float>(winW), static_cast<float>(winH)});
                m_sprite.IsVisible(!m_rects.empty());
            }
            if (!m_rects.empty() && m_hasFrame) {
                RenderLocked();
            }
        }
    }

    xaml::UIElement UnderlayElement() const {
        try {
            return m_underlay.get();
        } catch (...) {
            return nullptr;
        }
    }

    void Hide() {
        std::lock_guard<std::mutex> lock(m_gpuMutex);
        m_rects.clear();
        if (m_sprite) {
            try { m_sprite.IsVisible(false); } catch (...) {}
        }
    }

    void Shutdown() {
        m_stop.store(true);
        if (m_captureThread.joinable()) {
            m_captureThread.join();
        }
        try {
            if (auto underlay = m_underlay.get()) {
                xaml::Hosting::ElementCompositionPreview::SetElementChildVisual(underlay, nullptr);
                if (auto panel = m_hostPanel.get()) {
                    uint32_t idx = 0;
                    if (panel.Children().IndexOf(underlay, idx)) {
                        panel.Children().RemoveAt(idx);
                    }
                }
            }
        } catch (...) {
        }
        m_underlay = {};
        m_hostPanel = {};

        std::lock_guard<std::mutex> lock(m_gpuMutex);
        m_sprite = nullptr;
        m_surface = nullptr;
        m_dup.Reset();
        m_backdrop = {};
        m_blurA = {};
        m_blurB = {};
        m_vs.Reset();
        m_psBlur.Reset();
        m_psMain.Reset();
        m_cbuf.Reset();
        m_sampler.Reset();
        m_blend.Reset();
        m_raster.Reset();
        m_swap.Reset();
        m_ctx.Reset();
        m_d3d.Reset();
        m_width = 0;
        m_height = 0;
        m_hasFrame = false;
        m_attached = false;
        m_stop.store(false);
    }

private:
    struct Target {
        Microsoft::WRL::ComPtr<ID3D11Texture2D> tex;
        Microsoft::WRL::ComPtr<ID3D11RenderTargetView> rtv;
        Microsoft::WRL::ComPtr<ID3D11ShaderResourceView> srv;
    };

    struct alignas(16) ShaderParams {
        float canvas_size[2];
        float scale;
        float blur_sigma;
        float tint_alpha;
        float reveal;
        float blur_dir[2];
        float count;
        float _pad[3];
        float pills[kLiquidMaxPills][4];
        float radii[kLiquidMaxPills / 4][4];
    };

    static inline constexpr char kHlslSrc[] = R"(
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
    float3 _pad0;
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
    float mask = saturate(0.5 - sdf);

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

    float meniscus = saturate(max(-sdf, 0.0) / (22.0 * scale));
    float height = sqrt(max(0.0, 1.0 - (1.0 - meniscus) * (1.0 - meniscus)));
    float rim_f = 1.0 - height;
    float bend = pow(rim_f, 1.85);
    float2 q = p - nrm * bend * 24.0 * scale;

    float2 prism = nrm * 1.5 * scale * smoothstep(-2.0 * scale, 0.0, sdf);
    float sharp_mix = pow(rim_f, 0.8);
    float3 col = float3(
        lerp(frostAt(q + prism).r, clearAt(q + prism).r, sharp_mix),
        lerp(frostAt(q).g, clearAt(q).g, sharp_mix),
        lerp(frostAt(q - prism).b, clearAt(q - prism).b, sharp_mix)
    );

    col = saturateColor(col, 1.35);
    float glass_lift = 0.035 * (1.0 - saturate(tint_alpha));
    col = lerp(col, float3(1.0, 1.0, 1.0), glass_lift);
    col = lerp(col, float3(0.0, 0.0, 0.0), saturate(tint_alpha));

    float fresnel = smoothstep(-2.0 * scale, -0.5 * scale, sdf) * (1.0 - smoothstep(-0.15 * scale, 0.5 * scale, sdf));
    float3 rim_src = frostAt(p + nrm * 3.0 * scale);
    float rim_lum = dot(rim_src, float3(0.2126, 0.7152, 0.0722));
    float3 rim_col = lerp(float3(1.0, 1.0, 1.0), saturateColor(rim_src, 1.65), 0.35);
    bool vertical = canvas_size.y > canvas_size.x;
    float long_axis = vertical ? abs(nrm.x) : abs(nrm.y);
    float top_bias = vertical ? smoothstep(0.2, -0.85, nrm.x) : smoothstep(0.2, -0.85, nrm.y);
    float rim_on = lerp(0.22, lerp(0.78, 1.0, top_bias), smoothstep(0.15, 0.85, long_axis));
    float halo = smoothstep(-5.5 * scale, -0.5 * scale, sdf);
    col = lerp(col, rim_col, halo * halo * (1.0 - fresnel) * (0.03 + 0.02 * top_bias + 0.16 * rim_lum) * rim_on);
    col = lerp(col, rim_col, fresnel * (0.14 + 0.04 * top_bias + 0.52 * rim_lum) * rim_on);

    return float4(col * mask, mask);
}

float4 ps_main(VSOut inp) : SV_TARGET {
    return glass_px(inp) * reveal;
}
)";

    static controls::Panel FindRootPanel(xaml::UIElement const& content) {
        if (!content) return nullptr;
        if (auto p = content.try_as<controls::Panel>()) return p;
        try {
            int n = media::VisualTreeHelper::GetChildrenCount(content);
            for (int i = 0; i < n; ++i) {
                if (auto p = media::VisualTreeHelper::GetChild(content, i).try_as<controls::Panel>()) {
                    return p;
                }
            }
        } catch (...) {
        }
        return nullptr;
    }

    static bool CompileShader(char const* entry, char const* target, Microsoft::WRL::ComPtr<ID3DBlob>& out) {
        return SUCCEEDED(D3DCompile(
            kHlslSrc,
            sizeof(kHlslSrc) - 1,
            nullptr,
            nullptr,
            nullptr,
            entry,
            target,
            0,
            0,
            &out,
            nullptr));
    }

    static bool MakeTarget(ID3D11Device* d3d, uint32_t w, uint32_t h, Target& out) {
        D3D11_TEXTURE2D_DESC desc{};
        desc.Width = (std::max)(1u, w);
        desc.Height = (std::max)(1u, h);
        desc.MipLevels = 1;
        desc.ArraySize = 1;
        desc.Format = DXGI_FORMAT_B8G8R8A8_UNORM;
        desc.SampleDesc = {1, 0};
        desc.Usage = D3D11_USAGE_DEFAULT;
        desc.BindFlags = D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE;
        if (FAILED(d3d->CreateTexture2D(&desc, nullptr, &out.tex))) return false;
        if (FAILED(d3d->CreateRenderTargetView(out.tex.Get(), nullptr, &out.rtv))) return false;
        if (FAILED(d3d->CreateShaderResourceView(out.tex.Get(), nullptr, &out.srv))) return false;
        return true;
    }

    bool EnsureAttached(xaml::FrameworkElement const& samplePill, double winW, double winH, uint32_t pw, uint32_t ph) {
        if (m_attached) {
            if (auto u = m_underlay.get(); u && m_sprite) return true;
            Shutdown();
        }
        try {
            auto root = samplePill.XamlRoot();
            if (!root) return false;
            auto hostPanel = FindRootPanel(root.Content());
            if (!hostPanel) return false;

            controls::Border underlay;
            underlay.IsHitTestVisible(false);
            underlay.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
            underlay.VerticalAlignment(xaml::VerticalAlignment::Stretch);
            controls::Grid::SetRowSpan(underlay, 64);
            controls::Grid::SetColumnSpan(underlay, 64);
            hostPanel.Children().InsertAt(0, underlay);

            auto visual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(underlay);
            if (!visual) {
                hostPanel.Children().RemoveAt(0);
                return false;
            }
            auto compositor = visual.Compositor();
            if (!compositor) {
                hostPanel.Children().RemoveAt(0);
                return false;
            }

            if (!InitD3D(pw, ph)) {
                hostPanel.Children().RemoveAt(0);
                return false;
            }

            Microsoft::WRL::ComPtr<ABI::Windows::UI::Composition::ICompositorInterop> interop;
            if (FAILED(winrt::get_unknown(compositor)->QueryInterface(IID_PPV_ARGS(&interop))) || !interop) {
                Shutdown();
                return false;
            }
            Microsoft::WRL::ComPtr<ABI::Windows::UI::Composition::ICompositionSurface> abiSurface;
            if (FAILED(interop->CreateCompositionSurfaceForSwapChain(m_swap.Get(), &abiSurface)) || !abiSurface) {
                Shutdown();
                return false;
            }
            comp::ICompositionSurface surface{nullptr};
            winrt::copy_from_abi(surface, abiSurface.Get());
            auto brush = compositor.CreateSurfaceBrush(surface);
            brush.Stretch(comp::CompositionStretch::Fill);
            auto sprite = compositor.CreateSpriteVisual();
            sprite.Brush(brush);
            sprite.Size(num::float2{static_cast<float>(winW), static_cast<float>(winH)});
            sprite.IsVisible(false);
            xaml::Hosting::ElementCompositionPreview::SetElementChildVisual(underlay, sprite);

            m_hostPanel = winrt::make_weak(hostPanel);
            m_underlay = winrt::make_weak(underlay);
            m_surface = surface;
            m_sprite = sprite;
            m_attached = true;
            m_stop.store(false);
            m_captureThread = std::thread([this]() { CaptureLoop(); });
            return true;
        } catch (...) {
            Shutdown();
            return false;
        }
    }

    bool InitD3D(uint32_t pw, uint32_t ph) {
        std::lock_guard<std::mutex> lock(m_gpuMutex);
        auto makeDev = [&](D3D_DRIVER_TYPE drv) -> bool {
            return SUCCEEDED(D3D11CreateDevice(
                nullptr, drv, nullptr, D3D11_CREATE_DEVICE_BGRA_SUPPORT, nullptr, 0,
                D3D11_SDK_VERSION, &m_d3d, nullptr, &m_ctx));
        };
        if (!makeDev(D3D_DRIVER_TYPE_HARDWARE) && !makeDev(D3D_DRIVER_TYPE_WARP)) return false;

        Microsoft::WRL::ComPtr<IDXGIDevice> dxgi;
        Microsoft::WRL::ComPtr<IDXGIAdapter> adapter;
        Microsoft::WRL::ComPtr<IDXGIFactory2> factory;
        if (FAILED(m_d3d.As(&dxgi)) || FAILED(dxgi->GetAdapter(&adapter)) || FAILED(adapter->GetParent(IID_PPV_ARGS(&factory)))) {
            return false;
        }

        DXGI_SWAP_CHAIN_DESC1 desc{};
        desc.Width = (std::max)(1u, pw);
        desc.Height = (std::max)(1u, ph);
        desc.Format = DXGI_FORMAT_B8G8R8A8_UNORM;
        desc.SampleDesc = {1, 0};
        desc.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
        desc.BufferCount = 2;
        desc.Scaling = DXGI_SCALING_STRETCH;
        desc.SwapEffect = DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL;
        desc.AlphaMode = DXGI_ALPHA_MODE_PREMULTIPLIED;
        if (FAILED(factory->CreateSwapChainForComposition(m_d3d.Get(), &desc, nullptr, &m_swap))) return false;

        Microsoft::WRL::ComPtr<ID3DBlob> vsB, blurB, psB;
        if (!CompileShader("vs_main", "vs_4_0", vsB) || !CompileShader("ps_blur", "ps_4_0", blurB) || !CompileShader("ps_main", "ps_4_0", psB)) {
            return false;
        }
        if (FAILED(m_d3d->CreateVertexShader(vsB->GetBufferPointer(), vsB->GetBufferSize(), nullptr, &m_vs))) return false;
        if (FAILED(m_d3d->CreatePixelShader(blurB->GetBufferPointer(), blurB->GetBufferSize(), nullptr, &m_psBlur))) return false;
        if (FAILED(m_d3d->CreatePixelShader(psB->GetBufferPointer(), psB->GetBufferSize(), nullptr, &m_psMain))) return false;

        D3D11_BUFFER_DESC cdesc{};
        cdesc.ByteWidth = sizeof(ShaderParams);
        cdesc.Usage = D3D11_USAGE_DYNAMIC;
        cdesc.BindFlags = D3D11_BIND_CONSTANT_BUFFER;
        cdesc.CPUAccessFlags = D3D11_CPU_ACCESS_WRITE;
        if (FAILED(m_d3d->CreateBuffer(&cdesc, nullptr, &m_cbuf))) return false;

        D3D11_SAMPLER_DESC sdesc{};
        sdesc.Filter = D3D11_FILTER_MIN_MAG_MIP_LINEAR;
        sdesc.AddressU = D3D11_TEXTURE_ADDRESS_CLAMP;
        sdesc.AddressV = D3D11_TEXTURE_ADDRESS_CLAMP;
        sdesc.AddressW = D3D11_TEXTURE_ADDRESS_CLAMP;
        sdesc.ComparisonFunc = D3D11_COMPARISON_NEVER;
        sdesc.MaxLOD = D3D11_FLOAT32_MAX;
        if (FAILED(m_d3d->CreateSamplerState(&sdesc, &m_sampler))) return false;

        D3D11_BLEND_DESC bdesc{};
        bdesc.RenderTarget[0].BlendEnable = FALSE;
        bdesc.RenderTarget[0].RenderTargetWriteMask = D3D11_COLOR_WRITE_ENABLE_ALL;
        if (FAILED(m_d3d->CreateBlendState(&bdesc, &m_blend))) return false;

        D3D11_RASTERIZER_DESC rdesc{};
        rdesc.FillMode = D3D11_FILL_SOLID;
        rdesc.CullMode = D3D11_CULL_NONE;
        rdesc.DepthClipEnable = FALSE;
        if (FAILED(m_d3d->CreateRasterizerState(&rdesc, &m_raster))) return false;

        return ResizeLocked(pw, ph);
    }

    bool ResizeLocked(uint32_t pw, uint32_t ph) {
        if (m_width != 0 && m_height != 0) {
            if (FAILED(m_swap->ResizeBuffers(0, pw, ph, DXGI_FORMAT_UNKNOWN, 0))) return false;
        }
        m_backdrop = {};
        m_blurA = {};
        m_blurB = {};
        if (!MakeTarget(m_d3d.Get(), pw, ph, m_backdrop)) return false;
        if (!MakeTarget(m_d3d.Get(), (std::max)(1u, pw / 2), (std::max)(1u, ph / 2), m_blurA)) return false;
        if (!MakeTarget(m_d3d.Get(), (std::max)(1u, pw / 2), (std::max)(1u, ph / 2), m_blurB)) return false;
        m_width = pw;
        m_height = ph;
        m_hasFrame = false;
        return true;
    }

    bool EnsureDuplicationLocked(int cx, int cy) {
        if (m_dup) {
            if (cx >= m_dupRect.left && cx < m_dupRect.right && cy >= m_dupRect.top && cy < m_dupRect.bottom) {
                return true;
            }
            m_dup.Reset();
            m_hasFrame = false;
        }
        auto now = std::chrono::steady_clock::now();
        if (now < m_retryAfter) return false;

        Microsoft::WRL::ComPtr<IDXGIDevice> dxgi;
        Microsoft::WRL::ComPtr<IDXGIAdapter> adapter;
        if (FAILED(m_d3d.As(&dxgi)) || FAILED(dxgi->GetAdapter(&adapter))) return false;
        for (UINT i = 0;; ++i) {
            Microsoft::WRL::ComPtr<IDXGIOutput> out;
            if (FAILED(adapter->EnumOutputs(i, &out))) break;
            DXGI_OUTPUT_DESC od{};
            if (FAILED(out->GetDesc(&od))) continue;
            RECT dr = od.DesktopCoordinates;
            if (cx >= dr.left && cx < dr.right && cy >= dr.top && cy < dr.bottom) {
                Microsoft::WRL::ComPtr<IDXGIOutput1> out1;
                if (SUCCEEDED(out.As(&out1)) && SUCCEEDED(out1->DuplicateOutput(m_d3d.Get(), &m_dup))) {
                    m_dupRect = dr;
                    return true;
                }
                break;
            }
        }
        m_retryAfter = now + std::chrono::milliseconds(1200);
        return false;
    }

    void CaptureLoop() {
        while (!m_stop.load()) {
            bool updated = false;
            {
                std::lock_guard<std::mutex> lock(m_gpuMutex);
                if (m_d3d && m_backdrop.tex && !m_rects.empty() && m_width > 0 && m_height > 0) {
                    int w = static_cast<int>(m_width);
                    int h = static_cast<int>(m_height);
                    int cx = m_trayRect.left + w / 2;
                    int cy = m_trayRect.top + h / 2;
                    if (EnsureDuplicationLocked(cx, cy)) {
                        int ox = m_trayRect.left - m_dupRect.left;
                        int oy = m_trayRect.top - m_dupRect.top;
                        bool wanted = !m_hasFrame;
                        bool underBar = false;
                        bool copied = false;
                        HRESULT lostHr = S_OK;
                        for (int k = 0; k < 4; ++k) {
                            DXGI_OUTDUPL_FRAME_INFO info{};
                            Microsoft::WRL::ComPtr<IDXGIResource> res;
                            HRESULT hr = m_dup->AcquireNextFrame(0, &info, &res);
                            if (hr == DXGI_ERROR_WAIT_TIMEOUT) break;
                            if (FAILED(hr)) {
                                lostHr = hr;
                                break;
                            }
                            if (info.LastPresentTime.QuadPart != 0) {
                                if (info.TotalMetadataBufferSize > 0) {
                                    std::vector<RECT> dirty((std::max<size_t>)(1, info.TotalMetadataBufferSize / sizeof(RECT)));
                                    UINT bytes = 0;
                                    if (SUCCEEDED(m_dup->GetFrameDirtyRects(static_cast<UINT>(dirty.size() * sizeof(RECT)), dirty.data(), &bytes))) {
                                        size_t count = bytes / sizeof(RECT);
                                        for (size_t i = 0; i < count; ++i) {
                                            RECT const& r = dirty[i];
                                            if (r.left < ox + w && r.right > ox && r.top < oy + h && r.bottom > oy) {
                                                if (r.left >= ox && r.top >= oy && r.right <= ox + w && r.bottom <= oy + h) {
                                                    underBar = true;
                                                } else {
                                                    wanted = true;
                                                }
                                            }
                                        }
                                    } else {
                                        wanted = true;
                                    }
                                } else {
                                    wanted = true;
                                }
                            }
                            auto now = std::chrono::steady_clock::now();
                            if (res && (wanted || (underBar && now - m_lastCopy >= std::chrono::milliseconds(500)))) {
                                Microsoft::WRL::ComPtr<ID3D11Texture2D> desktop;
                                if (SUCCEEDED(res.As(&desktop))) {
                                    D3D11_TEXTURE2D_DESC ddesc{};
                                    desktop->GetDesc(&ddesc);
                                    int l = (std::max)(0, ox);
                                    int t = (std::max)(0, oy);
                                    int r = (std::min)(ox + w, static_cast<int>(ddesc.Width));
                                    int b = (std::min)(oy + h, static_cast<int>(ddesc.Height));
                                    if (r > l && b > t) {
                                        D3D11_BOX box{static_cast<UINT>(l), static_cast<UINT>(t), 0, static_cast<UINT>(r), static_cast<UINT>(b), 1};
                                        m_ctx->CopySubresourceRegion(m_backdrop.tex.Get(), 0, static_cast<UINT>(l - ox), static_cast<UINT>(t - oy), 0, desktop.Get(), 0, &box);
                                        copied = true;
                                    }
                                }
                            }
                            m_dup->ReleaseFrame();
                        }
                        if (FAILED(lostHr)) {
                            m_dup.Reset();
                            m_retryAfter = std::chrono::steady_clock::now() + std::chrono::milliseconds(lostHr == DXGI_ERROR_ACCESS_LOST ? 500 : 1500);
                        }
                        if (copied) {
                            m_lastCopy = std::chrono::steady_clock::now();
                            if (!m_hasFrame) m_revealStart = m_lastCopy;
                            m_hasFrame = true;
                            updated = true;
                        }
                    }
                    if (updated || (m_hasFrame && RevealProgress() < 1.0f)) {
                        RenderLocked();
                    }
                }
            }
            std::this_thread::sleep_for(std::chrono::milliseconds(updated ? 4 : 16));
        }
    }

    float RevealProgress() const {
        if (!m_hasFrame) return 0.0f;
        float elapsed = std::chrono::duration<float>(std::chrono::steady_clock::now() - m_revealStart).count();
        float t = (std::min)(1.0f, (std::max)(0.0f, elapsed / 0.22f));
        return t * t * (3.0f - 2.0f * t);
    }

    bool UploadParamsLocked(ShaderParams const& params) {
        D3D11_MAPPED_SUBRESOURCE mapped{};
        if (FAILED(m_ctx->Map(m_cbuf.Get(), 0, D3D11_MAP_WRITE_DISCARD, 0, &mapped))) return false;
        std::memcpy(mapped.pData, &params, sizeof(params));
        m_ctx->Unmap(m_cbuf.Get(), 0);
        return true;
    }

    void RenderLocked() {
        if (!m_d3d || !m_swap || !m_backdrop.srv || !m_blurA.rtv || !m_blurB.rtv) return;
        Microsoft::WRL::ComPtr<ID3D11Texture2D> back;
        Microsoft::WRL::ComPtr<ID3D11RenderTargetView> rtv;
        if (FAILED(m_swap->GetBuffer(0, IID_PPV_ARGS(&back))) || FAILED(m_d3d->CreateRenderTargetView(back.Get(), nullptr, &rtv))) {
            return;
        }

        ShaderParams params{};
        params.canvas_size[0] = static_cast<float>(m_width);
        params.canvas_size[1] = static_cast<float>(m_height);
        params.scale = m_scale;
        params.blur_sigma = m_blur;
        params.tint_alpha = m_tint;
        params.reveal = RevealProgress();
        size_t n = (std::min<size_t>)(m_rects.size(), kLiquidMaxPills);
        params.count = static_cast<float>(n);
        for (size_t i = 0; i < n; ++i) {
            params.pills[i][0] = m_rects[i].x;
            params.pills[i][1] = m_rects[i].y;
            params.pills[i][2] = m_rects[i].w;
            params.pills[i][3] = m_rects[i].h;
            params.radii[i / 4][i % 4] = m_rects[i].r;
        }

        m_ctx->RSSetState(m_raster.Get());
        m_ctx->OMSetBlendState(m_blend.Get(), nullptr, 0xFFFF'FFFF);
        m_ctx->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        m_ctx->IASetInputLayout(nullptr);
        m_ctx->VSSetShader(m_vs.Get(), nullptr, 0);
        ID3D11Buffer* cbs[] = {m_cbuf.Get()};
        m_ctx->PSSetConstantBuffers(0, 1, cbs);
        ID3D11SamplerState* samps[] = {m_sampler.Get()};
        m_ctx->PSSetSamplers(0, 1, samps);

        ID3D11ShaderResourceView* frosted = m_backdrop.srv.Get();
        if (m_blur >= 0.25f) {
            uint32_t bw = (std::max)(1u, m_width / 2);
            uint32_t bh = (std::max)(1u, m_height / 2);
            D3D11_VIEWPORT vp{0.0f, 0.0f, static_cast<float>(bw), static_cast<float>(bh), 0.0f, 1.0f};
            m_ctx->RSSetViewports(1, &vp);
            m_ctx->PSSetShader(m_psBlur.Get(), nullptr, 0);
            int passes = (m_blur > 8.0f) ? 2 : 1;
            float radius = (std::max)(0.2f, m_blur / (static_cast<float>(passes) * 4.5f));
            for (int pass = 0; pass < passes; ++pass) {
                ID3D11ShaderResourceView* src = (pass == 0) ? m_backdrop.srv.Get() : m_blurB.srv.Get();
                ID3D11ShaderResourceView* nullSrv[1] = {nullptr};

                params.blur_dir[0] = radius / static_cast<float>(bw);
                params.blur_dir[1] = 0.0f;
                UploadParamsLocked(params);
                m_ctx->PSSetShaderResources(0, 1, nullSrv);
                ID3D11RenderTargetView* rtvA[] = {m_blurA.rtv.Get()};
                m_ctx->OMSetRenderTargets(1, rtvA, nullptr);
                m_ctx->PSSetShaderResources(0, 1, &src);
                m_ctx->Draw(3, 0);

                params.blur_dir[0] = 0.0f;
                params.blur_dir[1] = radius / static_cast<float>(bh);
                UploadParamsLocked(params);
                m_ctx->PSSetShaderResources(0, 1, nullSrv);
                ID3D11RenderTargetView* rtvB[] = {m_blurB.rtv.Get()};
                m_ctx->OMSetRenderTargets(1, rtvB, nullptr);
                ID3D11ShaderResourceView* srvA = m_blurA.srv.Get();
                m_ctx->PSSetShaderResources(0, 1, &srvA);
                m_ctx->Draw(3, 0);
            }
            frosted = m_blurB.srv.Get();
        }

        D3D11_VIEWPORT vp{0.0f, 0.0f, static_cast<float>(m_width), static_cast<float>(m_height), 0.0f, 1.0f};
        m_ctx->RSSetViewports(1, &vp);
        params.blur_dir[0] = 0.0f;
        params.blur_dir[1] = 0.0f;
        UploadParamsLocked(params);
        ID3D11ShaderResourceView* nullSrvs[2] = {nullptr, nullptr};
        m_ctx->PSSetShaderResources(0, 2, nullSrvs);
        ID3D11RenderTargetView* outRtv[] = {rtv.Get()};
        m_ctx->OMSetRenderTargets(1, outRtv, nullptr);
        m_ctx->PSSetShader(m_psMain.Get(), nullptr, 0);
        ID3D11ShaderResourceView* srvs[2] = {frosted, m_backdrop.srv.Get()};
        m_ctx->PSSetShaderResources(0, 2, srvs);
        m_ctx->Draw(3, 0);
        m_ctx->PSSetShaderResources(0, 2, nullSrvs);
        m_ctx->OMSetRenderTargets(0, nullptr, nullptr);
        m_swap->Present(0, 0);
    }

    std::mutex m_gpuMutex;
    std::atomic<bool> m_stop{false};
    std::thread m_captureThread;
    bool m_attached = false;

    winrt::weak_ref<controls::Panel> m_hostPanel;
    winrt::weak_ref<controls::Border> m_underlay;
    comp::ICompositionSurface m_surface{nullptr};
    comp::SpriteVisual m_sprite{nullptr};

    Microsoft::WRL::ComPtr<ID3D11Device> m_d3d;
    Microsoft::WRL::ComPtr<ID3D11DeviceContext> m_ctx;
    Microsoft::WRL::ComPtr<IDXGISwapChain1> m_swap;
    Microsoft::WRL::ComPtr<ID3D11VertexShader> m_vs;
    Microsoft::WRL::ComPtr<ID3D11PixelShader> m_psBlur;
    Microsoft::WRL::ComPtr<ID3D11PixelShader> m_psMain;
    Microsoft::WRL::ComPtr<ID3D11Buffer> m_cbuf;
    Microsoft::WRL::ComPtr<ID3D11SamplerState> m_sampler;
    Microsoft::WRL::ComPtr<ID3D11BlendState> m_blend;
    Microsoft::WRL::ComPtr<ID3D11RasterizerState> m_raster;
    Target m_backdrop{};
    Target m_blurA{};
    Target m_blurB{};
    uint32_t m_width = 0;
    uint32_t m_height = 0;

    Microsoft::WRL::ComPtr<IDXGIOutputDuplication> m_dup;
    RECT m_dupRect{};
    std::chrono::steady_clock::time_point m_retryAfter{};
    std::chrono::steady_clock::time_point m_lastCopy{};
    std::chrono::steady_clock::time_point m_revealStart{};
    bool m_hasFrame = false;

    RECT m_trayRect{};
    std::vector<LiquidPillRect> m_rects;
    float m_scale = 1.0f;
    float m_tint = 0.0f;
    float m_blur = 6.0f;
};
