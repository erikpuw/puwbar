#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <unknwn.h>
#include <ocidl.h>
#include <xamlom.h>
#include <dwmapi.h>
#include <d2d1_1.h>
#include <d2d1effects.h>
#include <windows.graphics.effects.interop.h>

#ifdef GetCurrentTime
#undef GetCurrentTime
#endif

#include <winrt/base.h>
#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Foundation.Collections.h>
#include <winrt/Windows.Foundation.Numerics.h>
#include <winrt/Windows.Graphics.Effects.h>
#include <winrt/Windows.Storage.Streams.h>
#include <winrt/Windows.UI.h>
#include <winrt/Windows.UI.Composition.h>
#include <winrt/Windows.UI.Core.h>
#include <winrt/Windows.UI.Text.h>
#include <winrt/Windows.UI.Xaml.Automation.h>
#include <winrt/Windows.UI.Xaml.h>
#include <winrt/Windows.UI.Xaml.Controls.h>
#include <winrt/Windows.UI.Xaml.Hosting.h>
#include <winrt/Windows.UI.Xaml.Media.h>
#include <winrt/Windows.UI.Xaml.Media.Animation.h>
#include <winrt/Windows.UI.Xaml.Media.Imaging.h>
#include <winrt/Windows.UI.Xaml.Shapes.h>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cmath>
#include <functional>
#include <mutex>
#include <string>
#include <thread>
#include <unordered_map>
#include <vector>

namespace xaml = winrt::Windows::UI::Xaml;
namespace controls = winrt::Windows::UI::Xaml::Controls;
namespace media = winrt::Windows::UI::Xaml::Media;
namespace shapes = winrt::Windows::UI::Xaml::Shapes;
namespace comp = winrt::Windows::UI::Composition;
namespace ge = winrt::Windows::Graphics::Effects;
namespace ge_interop = ABI::Windows::Graphics::Effects;
namespace num = winrt::Windows::Foundation::Numerics;

// {7F4B2C91-3E8A-4D15-9C62-8A1F5E3B9D42}
static constexpr GUID CLSID_PuwBarTap = {
    0x7f4b2c91, 0x3e8a, 0x4d15, {0x9c, 0x62, 0x8a, 0x1f, 0x5e, 0x3b, 0x9d, 0x42}
};

static std::atomic<long> g_dllRefCount{0};
static HMODULE g_hModule = nullptr;

static constexpr uint32_t SURF_START_MENU     = 1u << 0;
static constexpr uint32_t SURF_CONTROL_CENTER = 1u << 1;
static constexpr uint32_t SURF_NOTIFICATIONS  = 1u << 2;
static constexpr uint32_t SURF_CALENDAR       = 1u << 3;
static constexpr uint32_t SURF_JUMP_LIST      = 1u << 4;
static constexpr uint32_t SURF_TOOLTIP        = 1u << 5;
static constexpr uint32_t SURF_THUMBNAIL      = 1u << 6;
static constexpr uint32_t SURF_SEARCH         = 1u << 7;
static constexpr uint32_t SURF_ALL            = 0xFFu;

static constexpr int STYLE_FROSTED_GLASS = 0; // Default frosted glass
static constexpr int STYLE_CRYSTAL_CLEAR = 1; // Transparent glass with glossy reflection
static constexpr int STYLE_ICON_REFLECT  = 2; // Completely borderless/transparent + real icon reflection
static constexpr int STYLE_FLAT_FROSTED  = 3; // v1.0.7 look: popup glass, 0.65px catch-light rim
static constexpr int STYLE_CLEAR         = 4; // Fully transparent pills: no fill, no blur, no rim, no shadow, no reflection
static constexpr int STYLE_WIN11         = 5; // Native Windows 11 Acrylic color, soft rounded pill (no transparent glass)
static constexpr int STYLE_LIQUID_GLASS  = 6; // Clear pills; puwbar.exe draws the PUW Notch Liquid Glass shader under them

static constexpr int THEME_SYSTEM = 0; // Follow Windows Light/Dark mode
static constexpr int THEME_LIGHT  = 1; // Subtle dark veil on light glass
static constexpr int THEME_DARK   = 2; // Deeper dark veil for dark mode

static constexpr int TRAY_SEPARATE = 0; // Separate single System Tray pill on the right/bottom
static constexpr int TRAY_MERGED   = 1; // Merged into one pill with the taskbar
static constexpr int TRAY_SPLIT    = 2; // Split System Tray into individual pills (notify icons, language, control center, clock)

static constexpr uint32_t WIDGET_CPU = 1u << 0;
static constexpr uint32_t WIDGET_RAM = 1u << 1;
static constexpr uint32_t WIDGET_NET = 1u << 2;
static constexpr uint32_t WIDGET_GPU = 1u << 3;
static constexpr uint32_t WIDGET_DISK = 1u << 4;
static constexpr uint32_t WIDGET_COMPACT = 1u << 5;    // off: compact horizontal text style from v1.0.35
static constexpr uint32_t WIDGET_STYLE_MASK = 3u << 6; // with COMPACT: 0=ring, 1=square, 2=no ring (with %/GB)
static constexpr uint32_t WIDGET_ITEMS = WIDGET_CPU | WIDGET_RAM | WIDGET_NET | WIDGET_GPU | WIDGET_DISK;
static constexpr uint32_t WIDGET_ALL = WIDGET_ITEMS | WIDGET_COMPACT | WIDGET_STYLE_MASK;

struct GlassConfig {
    uint32_t surfaces = SURF_ALL;
    int style = STYLE_FROSTED_GLASS;
    int theme = THEME_SYSTEM;      // Taskbar glass tone
    int popupTheme = THEME_SYSTEM; // Glass surfaces tone
    int taskbarTint = 20; // 0..100
    int popupTint = 35;   // 0..100
    int taskbarBlur = 6;  // 0..30 px
    int popupBlur = 12;   // 0..30 px
    int trayLayout = TRAY_SEPARATE;
    uint32_t widgets = 0; // WIDGET_*
    bool stop = false;

    uint64_t packed() const {
        return static_cast<uint64_t>(surfaces & SURF_ALL)
            | (static_cast<uint64_t>(style & 0xF) << 8)
            | (static_cast<uint64_t>(theme & 0x3) << 12)
            | (static_cast<uint64_t>(taskbarTint & 0x7F) << 16)
            | (static_cast<uint64_t>(popupTint & 0x7F) << 24)
            | (static_cast<uint64_t>(taskbarBlur & 0x3F) << 32)
            | (static_cast<uint64_t>(popupBlur & 0x3F) << 40)
            | (static_cast<uint64_t>(trayLayout & 0x3) << 48)
            | (static_cast<uint64_t>(popupTheme & 0x3) << 52)
            | (static_cast<uint64_t>(widgets & WIDGET_ALL) << 56);
    }
};

static bool IsWindowsDarkTheme() {
    DWORD val = 0;
    DWORD size = sizeof(val);
    if (RegGetValueW(
            HKEY_CURRENT_USER,
            L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
            L"SystemUsesLightTheme",
            RRF_RT_REG_DWORD,
            nullptr,
            &val,
            &size) == ERROR_SUCCESS) {
        return val == 0;
    }
    return true;
}

static bool IsEffectiveDark(GlassConfig const& cfg, bool isTaskbar = true) {
    int t = isTaskbar ? cfg.theme : cfg.popupTheme;
    if (t == THEME_LIGHT) return false;
    if (t == THEME_DARK) return true;
    return IsWindowsDarkTheme();
}

// Always a neutral dark veil over normal blur (no milky white tint):
// Light mode keeps a subtle dark tint (0..38%), Dark mode starts darker and goes deeper (12..76%).
static float ComputeGlassDarkAlpha(GlassConfig const& cfg, bool isTaskbar) {
    int raw = isTaskbar ? cfg.taskbarTint : cfg.popupTint;
    float pct = static_cast<float>(std::clamp(raw, 0, 100)) / 100.0f;
    if (IsEffectiveDark(cfg, isTaskbar)) {
        return 0.12f + pct * 0.64f;
    }
    return pct * 0.38f;
}

// Reads "<hex-mask>[:<style>[:<theme>:<taskbar_tint>:<popup_tint>]]" or "stop" from puwbar_dark_tint.cfg.
static GlassConfig ReadGlassConfig() {
    GlassConfig cfg;
    wchar_t modPath[MAX_PATH]{};
    DWORD len = GetModuleFileNameW(g_hModule, modPath, MAX_PATH);
    if (len == 0 || len >= MAX_PATH) return cfg;
    std::wstring path(modPath, len);
    size_t slash = path.find_last_of(L"\\/");
    if (slash == std::wstring::npos) return cfg;
    path.resize(slash + 1);
    path += L"puwbar_dark_tint.cfg";
    HANDLE h = CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (h == INVALID_HANDLE_VALUE) return cfg;
    char buf[48]{};
    DWORD read = 0;
    bool ok = ReadFile(h, buf, sizeof(buf) - 1, &read, nullptr) != 0 && read >= 1;
    CloseHandle(h);
    if (!ok) return cfg;
    if (buf[0] == 's') {
        cfg.stop = true;
        return cfg;
    }
    char* p = nullptr;
    unsigned long mask = strtoul(buf, &p, 16);
    if (p == buf) return cfg; // unreadable: keep defaults
    cfg.surfaces = static_cast<uint32_t>(mask) & SURF_ALL;
    if (*p == ':' && p[1] != '\0') {
        int parsedStyle = static_cast<int>(strtol(p + 1, &p, 10));
        if (parsedStyle == STYLE_CRYSTAL_CLEAR || parsedStyle == STYLE_ICON_REFLECT
            || parsedStyle == STYLE_FLAT_FROSTED || parsedStyle == STYLE_CLEAR
            || parsedStyle == STYLE_WIN11 || parsedStyle == STYLE_LIQUID_GLASS) {
            cfg.style = parsedStyle;
        } else {
            cfg.style = STYLE_FROSTED_GLASS;
        }
    }
    if (*p == ':' && p[1] != '\0') {
        int parsedTheme = static_cast<int>(strtol(p + 1, &p, 10));
        cfg.theme = (parsedTheme == THEME_LIGHT || parsedTheme == THEME_DARK) ? parsedTheme : THEME_SYSTEM;
        cfg.popupTheme = cfg.theme;
    }
    if (*p == ':' && p[1] != '\0') {
        cfg.taskbarTint = std::clamp(static_cast<int>(strtol(p + 1, &p, 10)), 0, 100);
    }
    if (*p == ':' && p[1] != '\0') {
        cfg.popupTint = std::clamp(static_cast<int>(strtol(p + 1, &p, 10)), 0, 100);
    }
    if (*p == ':' && p[1] != '\0') {
        cfg.taskbarBlur = std::clamp(static_cast<int>(strtol(p + 1, &p, 10)), 0, 30);
    }
    if (*p == ':' && p[1] != '\0') {
        cfg.popupBlur = std::clamp(static_cast<int>(strtol(p + 1, &p, 10)), 0, 30);
    }
    if (*p == ':' && p[1] != '\0') {
        int parsedLayout = static_cast<int>(strtol(p + 1, &p, 10));
        cfg.trayLayout = std::clamp(parsedLayout, 0, 3);
    }
    if (*p == ':' && p[1] != '\0') {
        int parsedPopupTheme = static_cast<int>(strtol(p + 1, &p, 10));
        cfg.popupTheme = (parsedPopupTheme == THEME_LIGHT || parsedPopupTheme == THEME_DARK) ? parsedPopupTheme : THEME_SYSTEM;
    }
    if (*p == ':' && p[1] != '\0') {
        cfg.widgets = static_cast<uint32_t>(strtol(p + 1, &p, 10)) & WIDGET_ALL;
    }
    return cfg;
}

struct ElementMeta {
    InstanceHandle parent = 0;
    std::wstring type;
    std::wstring name;
};

struct TrackedElement {
    winrt::weak_ref<xaml::DependencyObject> target;
    std::wstring type;
    std::wstring name;
    std::wstring parentType;
};

struct SavedProp {
    winrt::weak_ref<xaml::DependencyObject> target;
    xaml::DependencyProperty prop{nullptr};
    winrt::Windows::Foundation::IInspectable original{nullptr};
    bool wasUnset = false;
    // Whether the taskbar was vertical when the original was recorded. Explorer re-sets the frame's layout properties
    // itself when the taskbar changes between vertical and horizontal, so an original from the other orientation is stale.
    bool vertical = false;
};

struct SavedPropCallback {
    winrt::weak_ref<xaml::DependencyObject> target;
    xaml::DependencyProperty prop{nullptr};
    int64_t token = 0;
};

struct SavedSizeCallback {
    winrt::weak_ref<xaml::FrameworkElement> target;
    winrt::event_token token{};
};

struct SavedAcrylic {
    winrt::weak_ref<media::AcrylicBrush> brush;
    winrt::Windows::UI::Color tintColor{};
    double tintOpacity = 1.0;
    winrt::Windows::Foundation::IReference<double> tintLum{nullptr};
};

struct SavedTranslation {
    winrt::weak_ref<xaml::UIElement> el;
    num::float3 original{};
};

// Minimal D2D1 effect wrappers for always-on fast Backdrop Gaussian blur + glass tint.
struct GaussianBlurEffect : winrt::implements<GaussianBlurEffect, ge::IGraphicsEffect, ge::IGraphicsEffectSource, ge_interop::IGraphicsEffectD2D1Interop> {
    winrt::hstring m_name{L"Blur"};
    ge::IGraphicsEffectSource m_source{nullptr};
    float m_blur = 12.0f;

    winrt::hstring Name() const { return m_name; }
    void Name(winrt::hstring const& v) { m_name = v; }

    HRESULT STDMETHODCALLTYPE GetEffectId(GUID* id) noexcept override {
        if (!id) return E_POINTER;
        *id = CLSID_D2D1GaussianBlur;
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE GetNamedPropertyMapping(LPCWSTR, UINT*, ge_interop::GRAPHICS_EFFECT_PROPERTY_MAPPING*) noexcept override {
        return E_INVALIDARG;
    }
    HRESULT STDMETHODCALLTYPE GetPropertyCount(UINT* count) noexcept override {
        if (!count) return E_POINTER;
        *count = 3;
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE GetProperty(UINT index, ABI::Windows::Foundation::IPropertyValue** value) noexcept override {
        if (!value) return E_POINTER;
        try {
            winrt::Windows::Foundation::IInspectable boxed{nullptr};
            if (index == D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION) {
                boxed = winrt::box_value(m_blur);
            } else if (index == D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION) {
                boxed = winrt::box_value(static_cast<uint32_t>(D2D1_GAUSSIANBLUR_OPTIMIZATION_SPEED));
            } else if (index == D2D1_GAUSSIANBLUR_PROP_BORDER_MODE) {
                boxed = winrt::box_value(static_cast<uint32_t>(D2D1_BORDER_MODE_HARD));
            } else {
                return E_INVALIDARG;
            }
            return winrt::get_unknown(boxed)->QueryInterface(IID_PPV_ARGS(value));
        } catch (...) {
            return E_FAIL;
        }
    }
    HRESULT STDMETHODCALLTYPE GetSource(UINT index, ge_interop::IGraphicsEffectSource** source) noexcept override {
        if (!source || index != 0 || !m_source) return E_INVALIDARG;
        return winrt::get_unknown(m_source)->QueryInterface(IID_PPV_ARGS(source));
    }
    HRESULT STDMETHODCALLTYPE GetSourceCount(UINT* count) noexcept override {
        if (!count) return E_POINTER;
        *count = 1;
        return S_OK;
    }
};

struct ColorTintEffect : winrt::implements<ColorTintEffect, ge::IGraphicsEffect, ge::IGraphicsEffectSource, ge_interop::IGraphicsEffectD2D1Interop> {
    winrt::hstring m_name{L"Tint"};
    // Premultiplied RGBA of a flat dark-smoke veil with the given alpha.
    float m_color[4];

    explicit ColorTintEffect(float alpha)
        : m_color{0.053f * alpha, 0.067f * alpha, 0.100f * alpha, alpha} {}

    winrt::hstring Name() const { return m_name; }
    void Name(winrt::hstring const& v) { m_name = v; }

    HRESULT STDMETHODCALLTYPE GetEffectId(GUID* id) noexcept override {
        if (!id) return E_POINTER;
        *id = CLSID_D2D1Flood;
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE GetNamedPropertyMapping(LPCWSTR, UINT*, ge_interop::GRAPHICS_EFFECT_PROPERTY_MAPPING*) noexcept override {
        return E_INVALIDARG;
    }
    HRESULT STDMETHODCALLTYPE GetPropertyCount(UINT* count) noexcept override {
        if (!count) return E_POINTER;
        *count = 1;
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE GetProperty(UINT index, ABI::Windows::Foundation::IPropertyValue** value) noexcept override {
        if (!value || index != D2D1_FLOOD_PROP_COLOR) return E_INVALIDARG;
        try {
            auto boxed = winrt::Windows::Foundation::PropertyValue::CreateSingleArray(m_color);
            return winrt::get_unknown(boxed)->QueryInterface(IID_PPV_ARGS(value));
        } catch (...) {
            return E_FAIL;
        }
    }
    HRESULT STDMETHODCALLTYPE GetSource(UINT, ge_interop::IGraphicsEffectSource**) noexcept override {
        return E_INVALIDARG;
    }
    HRESULT STDMETHODCALLTYPE GetSourceCount(UINT* count) noexcept override {
        if (!count) return E_POINTER;
        *count = 0;
        return S_OK;
    }
};

struct CompositeEffect : winrt::implements<CompositeEffect, ge::IGraphicsEffect, ge::IGraphicsEffectSource, ge_interop::IGraphicsEffectD2D1Interop> {
    winrt::hstring m_name{L"Composite"};
    ge::IGraphicsEffectSource m_src0{nullptr};
    ge::IGraphicsEffectSource m_src1{nullptr};

    winrt::hstring Name() const { return m_name; }
    void Name(winrt::hstring const& v) { m_name = v; }

    HRESULT STDMETHODCALLTYPE GetEffectId(GUID* id) noexcept override {
        if (!id) return E_POINTER;
        *id = CLSID_D2D1Composite;
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE GetNamedPropertyMapping(LPCWSTR, UINT*, ge_interop::GRAPHICS_EFFECT_PROPERTY_MAPPING*) noexcept override {
        return E_INVALIDARG;
    }
    HRESULT STDMETHODCALLTYPE GetPropertyCount(UINT* count) noexcept override {
        if (!count) return E_POINTER;
        *count = 1;
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE GetProperty(UINT index, ABI::Windows::Foundation::IPropertyValue** value) noexcept override {
        if (!value || index != D2D1_COMPOSITE_PROP_MODE) return E_INVALIDARG;
        try {
            auto boxed = winrt::box_value(static_cast<uint32_t>(D2D1_COMPOSITE_MODE_SOURCE_OVER));
            return winrt::get_unknown(boxed)->QueryInterface(IID_PPV_ARGS(value));
        } catch (...) {
            return E_FAIL;
        }
    }
    HRESULT STDMETHODCALLTYPE GetSource(UINT index, ge_interop::IGraphicsEffectSource** source) noexcept override {
        if (!source) return E_POINTER;
        auto const& s = (index == 0) ? m_src0 : (index == 1 ? m_src1 : ge::IGraphicsEffectSource{nullptr});
        if (!s) return E_INVALIDARG;
        return winrt::get_unknown(s)->QueryInterface(IID_PPV_ARGS(source));
    }
    HRESULT STDMETHODCALLTYPE GetSourceCount(UINT* count) noexcept override {
        if (!count) return E_POINTER;
        *count = 2;
        return S_OK;
    }
};

// Used when the composition brush cannot be built at all.
static winrt::Windows::UI::Color FallbackGlassColor() {
    return winrt::Windows::UI::Color{110, 16, 20, 30};
}

// What sits on top of the blurred backdrop + dark veil:
//   Plain: popup glass (blur 12 + popup dark veil),
//   Lit:   Frosted pill (blur 6 + taskbar dark veil + surface sheen),
//   Smoke: Flat Frosted pill (blur 6 + taskbar dark veil, flat rim).
enum class GlassLook { Plain, Lit, Smoke };

// Surface lighting shared by Crystal Clear (as its whole background) and the Frosted pill (as a layer
// over the blurred backdrop), so both read as the same glass slab: a soft sheen right under the top
// edge that fades out, a ~4% neutral dim in the core so icons keep contrast on bright wallpapers,
// and a faint bounce along the bottom.
struct GlassSurfaceStop {
    double offset;
    uint8_t alpha;
    uint8_t rgb;
};
static constexpr GlassSurfaceStop kGlassSurface[] = {
    {0.00, 56, 255}, // ~22% sheen right under the top edge
    {0.22, 20, 255}, // ~8% sheen fading softly
    {0.55, 10, 0},   // ~4% neutral dim in the clear core
    {0.85, 8, 0},    // ~3% dim
    {1.00, 20, 255}, // ~8% faint bottom bounce
};

struct PuwGlassBrush : media::XamlCompositionBrushBaseT<PuwGlassBrush> {
    comp::Compositor m_compositor{nullptr};
    GlassLook m_look = GlassLook::Plain;
    float m_darkAlpha = 0.0f;
    float m_blurAmount = 12.0f;

    PuwGlassBrush(comp::Compositor compositor, GlassLook look, float darkAlpha, float blurAmount)
        : m_compositor(std::move(compositor)), m_look(look), m_darkAlpha(darkAlpha), m_blurAmount(blurAmount) {
        FallbackColor(FallbackGlassColor());
    }

    comp::CompositionLinearGradientBrush MakeSheen() const {
        auto g = m_compositor.CreateLinearGradientBrush();
        g.StartPoint(num::float2{0.5f, 0.0f});
        g.EndPoint(num::float2{0.5f, 1.0f});
        // Over a blurred backdrop the lighting reads stronger than over a sharp one, so it is eased.
        constexpr float kBlurredScale = 0.6f;
        for (auto const& s : kGlassSurface) {
            auto a = static_cast<uint8_t>(s.alpha * kBlurredScale + 0.5f);
            g.ColorStops().Append(m_compositor.CreateColorGradientStop(
                static_cast<float>(s.offset), winrt::Windows::UI::Color{a, s.rgb, s.rgb, s.rgb}));
        }
        return g;
    }

    // Graph: blur -> [neutral dark veil] -> [surface sheen].
    comp::CompositionEffectBrush BuildBrush() const {
        auto blur = winrt::make_self<GaussianBlurEffect>();
        blur->m_source = comp::CompositionEffectSourceParameter(L"Backdrop");
        blur->m_blur = m_blurAmount;
        ge::IGraphicsEffectSource root = blur.as<ge::IGraphicsEffectSource>();

        if (m_darkAlpha > 0.004f) {
            auto veil = winrt::make_self<CompositeEffect>();
            veil->m_name = L"Veil";
            veil->m_src0 = root;
            veil->m_src1 = winrt::make_self<ColorTintEffect>(m_darkAlpha).as<ge::IGraphicsEffectSource>();
            root = veil.as<ge::IGraphicsEffectSource>();
        }
        if (m_look == GlassLook::Lit) {
            auto sheen = winrt::make_self<CompositeEffect>();
            sheen->m_name = L"SheenComp";
            sheen->m_src0 = root;
            sheen->m_src1 = comp::CompositionEffectSourceParameter(L"Sheen");
            root = sheen.as<ge::IGraphicsEffectSource>();
        }

        auto effectBrush = m_compositor.CreateEffectFactory(root.as<ge::IGraphicsEffect>()).CreateBrush();
        effectBrush.SetSourceParameter(L"Backdrop", m_compositor.CreateBackdropBrush());
        if (m_look == GlassLook::Lit) {
            effectBrush.SetSourceParameter(L"Sheen", MakeSheen());
        }
        return effectBrush;
    }

    // Re-reads tint and blur from the config and swaps the effect graph in place, so a slider drag never has to
    // tear the styled taskbar down and rebuild it.
    void Refresh(GlassConfig const& cfg) {
        bool isTaskbar = (m_look != GlassLook::Plain);
        m_darkAlpha = ComputeGlassDarkAlpha(cfg, isTaskbar);
        m_blurAmount = static_cast<float>(isTaskbar ? cfg.taskbarBlur : cfg.popupBlur);
        if (!m_compositor) return;
        try {
            CompositionBrush(BuildBrush());
        } catch (...) {
        }
    }

    void OnConnected() {
        if (CompositionBrush() || !m_compositor) return;
        try {
            CompositionBrush(BuildBrush());
        } catch (...) {
        }
    }

    void OnDisconnected() {
        // Keep CompositionBrush alive during XAML popup slide-out/dismiss transitions
        // (e.g. Jump List close animation); WinRT releases it automatically on destruction.
    }
};

// Every live glass brush, so tint/blur/tone changes can refresh them in place (see PuwBarTap::RefreshGlassBrushes).
static std::mutex g_glassBrushesMutex;
static std::vector<winrt::weak_ref<media::XamlCompositionBrushBase>> g_glassBrushes;

static media::Brush MakePuwGlass(xaml::DependencyObject const& obj, GlassLook look = GlassLook::Plain) {
    try {
        if (auto el = obj.try_as<xaml::UIElement>()) {
            auto visual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(el);
            if (visual) {
                if (auto compositor = visual.Compositor()) {
                    GlassConfig cfg = ReadGlassConfig();
                    bool isTaskbar = (look != GlassLook::Plain);
                    float darkAlpha = ComputeGlassDarkAlpha(cfg, isTaskbar);
                    float blurAmount = static_cast<float>(isTaskbar ? cfg.taskbarBlur : cfg.popupBlur);
                    media::XamlCompositionBrushBase brush = winrt::make<PuwGlassBrush>(compositor, look, darkAlpha, blurAmount);
                    {
                        std::lock_guard<std::mutex> lock(g_glassBrushesMutex);
                        g_glassBrushes.push_back(winrt::make_weak(brush));
                    }
                    return brush;
                }
            }
        }
    } catch (...) {
    }
    return media::SolidColorBrush(FallbackGlassColor());
}

static media::SolidColorBrush MakePuwBorder() {
    // Delicate 15% white hairline glass edge for popups
    return media::SolidColorBrush(winrt::Windows::UI::Color{38, 255, 255, 255});
}

static media::LinearGradientBrush MakeGlassSlabRim(float strength = 1.0f) {
    // Glass thickness cue shared by Frosted and Crystal Clear pills: bright catch-light on top,
    // the side walls turn dark (light passing through the slab edge), then a bottom bounce.
    // `strength` scales every alpha: the blurred Frosted pill reads brighter than the clear one, so its rim is softer.
    media::LinearGradientBrush rim;
    rim.StartPoint(winrt::Windows::Foundation::Point{0.5f, 0.0f});
    rim.EndPoint(winrt::Windows::Foundation::Point{0.5f, 1.0f});

    auto addStop = [&](double offset, uint8_t a, uint8_t rgb) {
        media::GradientStop stop;
        stop.Offset(offset);
        stop.Color(winrt::Windows::UI::Color{static_cast<uint8_t>(a * strength + 0.5f), rgb, rgb, rgb});
        rim.GradientStops().Append(stop);
    };
    addStop(0.00, 150, 255); // ~59% top catch-light
    addStop(0.12, 46, 255);  // ~18% shoulder
    addStop(0.40, 36, 0);    // ~14% dark side wall
    addStop(0.75, 28, 0);    // ~11% dark side wall
    addStop(0.92, 40, 255);  // ~16% lower curve
    addStop(1.00, 90, 255);  // ~35% bottom bounce
    return rim;
}

static media::LinearGradientBrush MakeCrystalClearBackground() {
    // Zero blur: the clear glass is just the shared surface lighting over the untouched backdrop.
    media::LinearGradientBrush bg;
    bg.StartPoint(winrt::Windows::Foundation::Point{0.5f, 0.0f});
    bg.EndPoint(winrt::Windows::Foundation::Point{0.5f, 1.0f});
    for (auto const& s : kGlassSurface) {
        media::GradientStop stop;
        stop.Offset(s.offset);
        stop.Color(winrt::Windows::UI::Color{s.alpha, s.rgb, s.rgb, s.rgb});
        bg.GradientStops().Append(stop);
    }
    return bg;
}

static winrt::weak_ref<shapes::Shape> g_nativeBackgroundFill;

static media::Brush GetNativeTaskbarBrush() {
    if (auto sh = g_nativeBackgroundFill.get()) {
        try {
            return sh.Fill();
        } catch (...) {
        }
    }
    return nullptr;
}

static media::Brush MakeWin11NativeBackground(media::Brush const& nativeBrush = nullptr) {
    GlassConfig cfg = ReadGlassConfig();
    bool dark = IsEffectiveDark(cfg, true);
    if (nativeBrush && dark == IsWindowsDarkTheme()) {
        return nativeBrush;
    }
    media::AcrylicBrush ac;
    ac.BackgroundSource(media::AcrylicBackgroundSource::HostBackdrop);
    ac.AlwaysUseFallback(false);
    if (dark) {
        ac.TintColor(winrt::Windows::UI::Color{255, 44, 44, 44});
        ac.FallbackColor(winrt::Windows::UI::Color{255, 36, 36, 36});
        ac.TintOpacity(0.65);
        ac.TintLuminosityOpacity(0.85);
    } else {
        ac.TintColor(winrt::Windows::UI::Color{255, 243, 243, 243});
        ac.FallbackColor(winrt::Windows::UI::Color{255, 238, 238, 238});
        ac.TintOpacity(0.70);
        ac.TintLuminosityOpacity(0.85);
    }
    return ac;
}

static media::LinearGradientBrush MakeHairlineCatchRim() {
    // v1.0.7 hairline catch-light: ~28% top edge, ~10% sides, ~20% bottom bounce, all white.
    media::LinearGradientBrush rim;
    rim.StartPoint(winrt::Windows::Foundation::Point{0.5f, 0.0f});
    rim.EndPoint(winrt::Windows::Foundation::Point{0.5f, 1.0f});

    auto addStop = [&](double offset, uint8_t a) {
        media::GradientStop stop;
        stop.Offset(offset);
        stop.Color(winrt::Windows::UI::Color{a, 255, 255, 255});
        rim.GradientStops().Append(stop);
    };
    addStop(0.00, 71); // ~28% top edge
    addStop(0.18, 30); // ~12% shoulder
    addStop(0.55, 26); // ~10% sides
    addStop(0.88, 33); // ~13% lower curve
    addStop(1.00, 51); // ~20% bottom bounce
    return rim;
}

static media::Brush MakeTaskbarPillBackground(
    xaml::DependencyObject const& obj,
    int style,
    media::Brush const& nativeBrush = nullptr) {
    if (style == STYLE_ICON_REFLECT || style == STYLE_CLEAR || style == STYLE_LIQUID_GLASS) {
        return media::SolidColorBrush(winrt::Windows::UI::Color{0, 0, 0, 0});
    }
    if (style == STYLE_WIN11) {
        return MakeWin11NativeBackground(nativeBrush);
    }
    if (style == STYLE_CRYSTAL_CLEAR) {
        return MakeCrystalClearBackground();
    }
    if (style == STYLE_FLAT_FROSTED) {
        return MakePuwGlass(obj, GlassLook::Smoke);
    }
    return MakePuwGlass(obj, GlassLook::Lit);
}

// Windows 11 keeps the stock taskbar surface: a shadow around it, but no glass rim.
static bool HasGlassRim(int style) {
    return style == STYLE_FROSTED_GLASS || style == STYLE_CRYSTAL_CLEAR || style == STYLE_FLAT_FROSTED;
}

static media::Brush MakeTaskbarPillBorder(int style) {
    if (!HasGlassRim(style)) {
        return media::SolidColorBrush(winrt::Windows::UI::Color{0, 0, 0, 0});
    }
    if (style == STYLE_FLAT_FROSTED) {
        return MakeHairlineCatchRim();
    }
    return MakeGlassSlabRim(style == STYLE_CRYSTAL_CLEAR ? 1.0f : 0.6f);
}

static xaml::Thickness TaskbarPillBorderThickness(int style) {
    if (!HasGlassRim(style)) {
        return xaml::Thickness{0.0, 0.0, 0.0, 0.0};
    }
    double t = (style == STYLE_FLAT_FROSTED) ? 0.65 : 1.0;
    return xaml::Thickness{t, t, t, t};
}

// ---- Liquid Glass bridge -------------------------------------------------------------------------------------------
// Composition brushes cannot bend the backdrop, so in Liquid Glass the pills stay clear and puwbar.exe draws the glass
// with the PUW Notch shader in a window right under the taskbar. The tap hands it each pill's rectangle (pixels,
// relative to the taskbar window) through shared memory, and keeps the taskbar out of Desktop Duplication so the
// shader samples what lies behind the bar rather than its icons. Layout matches puwbar's `liquid::Shared`.
static constexpr uint32_t kLiquidMaxPills = 16;
struct LiquidPillRect {
    float x, y, w, h, r;
    bool operator==(LiquidPillRect const& o) const {
        return x == o.x && y == o.y && w == o.w && h == o.h && r == o.r;
    }
};
struct LiquidShared {
    volatile LONG seq; // odd while the tap writes
    uint32_t count;
    float tint;        // dark veil alpha, as the frosted pill's
    float blur;        // Gaussian sigma in pixels
    uint32_t style;    // STYLE_*
    uint32_t dark;     // 1 = dark, 0 = light
    LiquidPillRect pills[kLiquidMaxPills];
};

static bool UsesD3dOverlay(int style) {
    return style == STYLE_LIQUID_GLASS;
}

static bool UsesNativeGlassPills(int style) {
    return style == STYLE_FROSTED_GLASS || style == STYLE_CRYSTAL_CLEAR
        || style == STYLE_FLAT_FROSTED || style == STYLE_WIN11;
}

static bool UsesOverlayPills(int style) {
    return UsesNativeGlassPills(style) || UsesD3dOverlay(style);
}

// Whether PublishLiquidPills has anything to follow on the taskbar.
static bool TracksTaskbar(GlassConfig const& cfg) {
    return UsesOverlayPills(cfg.style) || (cfg.trayLayout & TRAY_MERGED) != 0 || (cfg.widgets & WIDGET_ITEMS) != 0;
}

static std::mutex g_liquidMutex;
struct LiquidPill {
    winrt::weak_ref<xaml::FrameworkElement> el;
    winrt::event_token layoutToken{};
};
static std::vector<LiquidPill> g_liquidPills;
static std::vector<LiquidPillRect> g_liquidLast;
static std::atomic<bool> g_chevronValid{false};
static std::atomic<int> g_chevronScreenX{0};
static std::atomic<int> g_chevronScreenY{0};
static float g_liquidTint = 0.0f;
static float g_liquidBlur = 6.0f;
static uint32_t g_liquidStyle = STYLE_FROSTED_GLASS;
static uint32_t g_liquidDark = 1;
static winrt::weak_ref<xaml::DependencyObject> g_overlayTaskFrame;
static winrt::weak_ref<xaml::FrameworkElement> g_overlayRootGrid;
static winrt::weak_ref<xaml::DependencyObject> g_overlayTrayFrame;
static winrt::weak_ref<xaml::FrameworkElement> g_overlayTrayGrid;

// Native Windows Composition pill layer for styles 0, 1, 3, and 5 (UI thread only).
static winrt::weak_ref<controls::Panel> g_nativePillHost;
static controls::Canvas g_nativePillCanvas{nullptr};
struct NativePill {
    controls::Canvas root;  // placed and slid as one (BindPillEdges)
    controls::Image shadow; // hollow, so see-through glass stays clean (PaintPillShadow)
    controls::Border glass;
    controls::Canvas layer{nullptr}; // the one it is on: g_nativePillCanvas, g_nativeTrayLayer or g_widgetCanvas
    int shadowRadius = -1; // what the shadow picture was painted for
    int shadowLarge = -1;
    double shadowScale = 0.0;
};
static std::vector<NativePill> g_nativePills;
// The canvas sits in RootGrid, inside the apps frame, so it already moves with the merged dock's apps shift. The tray
// pills sit in g_nativeTrayLayer, whose transform repeats the tray frame's shift (set and slid together with it),
// so they stay on the tray through every slide.
static controls::Canvas g_nativeTrayLayer{nullptr};
static media::TranslateTransform g_nativeTrayFollow{nullptr};
// Holds the widgets' numbers and, but for Liquid Glass, their glass. It is anchored as a whole, so all of it moves on the
// very frame the taskbar does: to the Start button while the apps are centred (AnchorWidgets), else to the tray frame.
static controls::Canvas g_widgetCanvas{nullptr};
static media::TranslateTransform g_widgetFollow{nullptr};
static bool g_widgetOnTray = false;
static int g_nativePillStyle = -1;
static bool g_nativePillDark = false;
static winrt::weak_ref<xaml::UIElement> g_nativeAnchoredStart;
static winrt::weak_ref<xaml::UIElement> g_nativeAnchoredLast;
static winrt::Windows::UI::Composition::CompositionPropertySet g_nativeEdgeBase{nullptr};
static bool g_liquidD3dActive = false;

static void ClearPillEdgeBinding(xaml::UIElement const& b) {
    try {
        if (auto visual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(b)) {
            for (auto prop : {L"Translation.X", L"Translation.Y", L"Scale.X", L"Scale.Y"}) visual.StopAnimation(prop);
            visual.Scale(num::float3{1.0f, 1.0f, 1.0f});
        }
        b.Translation(num::float3{0.0f, 0.0f, 0.0f});
    } catch (...) {
    }
    g_nativeAnchoredStart = {};
    g_nativeAnchoredLast = {};
    g_nativeEdgeBase = nullptr;
}

// The bar's axis the icons slide along: Y on a vertical taskbar.
static bool g_slideVertical = false;

// Final layout position of an icon along the bar inside its parent. Windows sets the icon's visual Offset only when its
// slide starts, ~100 ms after layout, so the final position has to come from layout.
static bool LayoutPosInParent(xaml::UIElement const& el, float& x) {
    auto parent = media::VisualTreeHelper::GetParent(el).try_as<xaml::UIElement>();
    if (!parent) return false;
    auto pt = el.TransformToVisual(parent).TransformPoint({0.0f, 0.0f});
    x = g_slideVertical ? pt.Y : pt.X;
    return true;
}

static bool FinalPosInParent(xaml::UIElement const& el, float& x);

// The pill is placed at the apps' final bounds, while Windows slides every icon there through an animation of its
// visual Offset, and not by the same amount (on close the icons after the closed app gather first). Each edge carries
// the distance its end icon still has to travel (animated Offset minus final position, re-read on each sync): Translation
// moves the Start side, Scale (anchored at the Start side) stretches the far side, along X or, on a vertical bar, Y. Edges never come in past their final
// place (maxLeft, minRight), so the pill does not shrink and grow back while Windows gathers and recentres the icons.
static void BindPillEdges(xaml::UIElement const& b, xaml::UIElement const& startEl, xaml::UIElement const& lastEl,
                          float width, float maxLeft, float cut) {
    if (!startEl || !lastEl || width < 1.0f) return;
    try {
        float startX = 0.0f, lastX = 0.0f;
        if (!FinalPosInParent(startEl, startX) || !FinalPosInParent(lastEl, lastX)) return;
        auto cs = g_nativeAnchoredStart.get();
        auto cl = g_nativeAnchoredLast.get();
        bool same = g_nativeEdgeBase && cs && cs == startEl && cl && cl == lastEl;
        if (!same) {
            auto startVisual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(startEl);
            auto lastVisual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(lastEl);
            xaml::Hosting::ElementCompositionPreview::SetIsTranslationEnabled(b, true);
            auto borderVisual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(b);
            if (!startVisual || !lastVisual || !borderVisual) return;
            auto compositor = borderVisual.Compositor();
            if (!compositor) return;
            for (auto prop : {L"Translation.X", L"Translation.Y", L"Scale.X", L"Scale.Y"}) borderVisual.StopAnimation(prop);
            borderVisual.CenterPoint(num::float3{0.0f, 0.0f, 0.0f});
            g_nativeEdgeBase = compositor.CreatePropertySet();
            g_nativeEdgeBase.InsertScalar(L"startX", startX);
            g_nativeEdgeBase.InsertScalar(L"lastX", lastX);
            g_nativeEdgeBase.InsertScalar(L"w", width);
            g_nativeEdgeBase.InsertScalar(L"maxLeft", maxLeft);
            g_nativeEdgeBase.InsertScalar(L"minRight", width - cut);
            std::wstring ax = g_slideVertical ? L"Y" : L"X";
            std::wstring startD = L"Min(start.Offset." + ax + L" - base.startX, base.maxLeft)";
            auto move = compositor.CreateExpressionAnimation(startD);
            move.SetReferenceParameter(L"start", startVisual);
            move.SetReferenceParameter(L"base", g_nativeEdgeBase);
            auto stretch = compositor.CreateExpressionAnimation(
                // A new icon waits parked off-screen before it appears: ignore its distance until then.
                L"Max(0.01, (Max(base.w + (Abs(last.Offset." + ax + L" - base.lastX) > 1000 ? 0 : last.Offset." + ax +
                L" - base.lastX), base.minRight) - " + startD + L") / base.w)");
            stretch.SetReferenceParameter(L"start", startVisual);
            stretch.SetReferenceParameter(L"last", lastVisual);
            stretch.SetReferenceParameter(L"base", g_nativeEdgeBase);
            borderVisual.StartAnimation(L"Translation." + ax, move);
            borderVisual.StartAnimation(L"Scale." + ax, stretch);
            g_nativeAnchoredStart = winrt::make_weak(startEl);
            g_nativeAnchoredLast = winrt::make_weak(lastEl);
            return;
        }
        g_nativeEdgeBase.InsertScalar(L"startX", startX);
        g_nativeEdgeBase.InsertScalar(L"lastX", lastX);
        g_nativeEdgeBase.InsertScalar(L"w", width);
        g_nativeEdgeBase.InsertScalar(L"maxLeft", maxLeft);
        g_nativeEdgeBase.InsertScalar(L"minRight", width - cut);
    } catch (...) {
    }
}

static void ClearNativePillOverlay() {
    try {
        if (g_nativePillCanvas) {
            if (auto host = g_nativePillHost.get()) {
                uint32_t idx = 0;
                if (host.Children().IndexOf(g_nativePillCanvas, idx)) {
                    host.Children().RemoveAt(idx);
                }
            }
        }
        for (auto const& pill : g_nativePills) {
            uint32_t idx = 0;
            if (pill.layer && pill.layer == g_widgetCanvas && pill.layer.Children().IndexOf(pill.root, idx)) {
                pill.layer.Children().RemoveAt(idx);
            }
        }
    } catch (...) {
    }
    g_nativePills.clear();
    g_nativePillCanvas = nullptr;
    g_nativeTrayLayer = nullptr;
    g_nativeTrayFollow = nullptr;
    g_nativePillHost = {};
    g_nativePillStyle = -1;
    g_nativeAnchoredStart = {};
    g_nativeAnchoredLast = {};
    g_nativeEdgeBase = nullptr;
}

static controls::Panel EnsureNativePillHost(double winW, double winH) {
    if (auto existing = g_nativePillHost.get()) {
        if (g_nativePillCanvas) return existing;
    }
    controls::Panel bestPanel{nullptr};
    if (auto root = g_overlayRootGrid.get()) {
        if (auto panel = root.try_as<controls::Panel>()) {
            bestPanel = panel;
        }
    }
    if (!bestPanel) {
        xaml::DependencyObject cur = g_overlayRootGrid.get();
        if (!cur) cur = g_overlayTaskFrame.get();
        for (int depth = 0; cur && depth < 8; ++depth) {
            try {
                cur = media::VisualTreeHelper::GetParent(cur);
                if (!cur) break;
                if (auto panel = cur.try_as<controls::Panel>()) {
                    if (panel.ActualWidth() >= winW - 2.0 && panel.ActualHeight() >= winH - 2.0) {
                        bestPanel = panel;
                        break;
                    }
                }
            } catch (...) {
                break;
            }
        }
    }
    if (!bestPanel) return nullptr;
    try {
        ClearNativePillOverlay();
        controls::Canvas canvas;
        canvas.IsHitTestVisible(false);
        canvas.Width(winW);
        canvas.Height(winH);
        canvas.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        canvas.VerticalAlignment(xaml::VerticalAlignment::Stretch);
        controls::Grid::SetRowSpan(canvas, 64);
        controls::Grid::SetColumnSpan(canvas, 64);
        bestPanel.Children().InsertAt(0, canvas);
        controls::Canvas trayLayer;
        trayLayer.IsHitTestVisible(false);
        media::TranslateTransform follow;
        trayLayer.RenderTransform(follow);
        canvas.Children().Append(trayLayer);
        g_nativePillHost = winrt::make_weak(bestPanel);
        g_nativePillCanvas = canvas;
        g_nativeTrayLayer = trayLayer;
        g_nativeTrayFollow = follow;
        return bestPanel;
    } catch (...) {
        ClearNativePillOverlay();
        return nullptr;
    }
}

static void StyleNativePillBorder(controls::Border const& b, int style, bool dark) {
    b.Background(MakeTaskbarPillBackground(b, style, GetNativeTaskbarBrush()));
    b.BorderBrush(MakeTaskbarPillBorder(style));
    b.BorderThickness(TaskbarPillBorderThickness(style));
    if (style == STYLE_WIN11) {
        b.RequestedTheme(dark ? xaml::ElementTheme::Dark : xaml::ElementTheme::Light);
    } else {
        b.RequestedTheme(xaml::ElementTheme::Default);
    }
}

// The Liquid Glass shadow (liquid.hlsl) for the pills Windows draws: same width, drop and strength by pill size. The
// backdrop's brightness is not known here, so its dimming is fixed at the shader's middle value.
static constexpr double kPillShadowDim = 0.8;

// It ends halfway to the next pill, so split tray pills keep their own rims clean.
static void PaintPillShadow(NativePill& pill, size_t index, std::vector<LiquidPillRect> const& rects, double scale) {
    auto const& r = rects[index];
    int radius = static_cast<int>(std::lround((std::min)(r.r, (std::min)(r.w, r.h) * 0.5f)));
    int margin = static_cast<int>(std::ceil(8.0 * scale));
    double t = std::clamp((std::sqrt(static_cast<double>(r.w) * r.h) / scale - 40.0) / 110.0, 0.0, 1.0);
    int largeStep = static_cast<int>(std::lround(t * t * (3.0 - 2.0 * t) * 32.0));
    if (radius != pill.shadowRadius || largeStep != pill.shadowLarge || scale != pill.shadowScale) {
        double large = largeStep / 32.0;
        double thick = 0.7 + 0.6 * large;
        double strength = (0.14 + 0.32 * large) * kPillShadowDim;
        // Corners plus a one-pixel middle that the nine-grid stretches along the pill.
        int side = 2 * (margin + radius) + 1;
        double half = radius + 0.5, centre = side * 0.5;
        auto outside = [&](double x, double y) {
            double qx = std::abs(x - centre) - half + radius, qy = std::abs(y - centre) - half + radius;
            return std::hypot((std::max)(qx, 0.0), (std::max)(qy, 0.0)) + (std::min)((std::max)(qx, qy), 0.0) - radius;
        };
        media::Imaging::WriteableBitmap bmp(side, side);
        uint8_t* px = bmp.PixelBuffer().data();
        for (int y = 0; y < side; ++y) {
            for (int x = 0; x < side; ++x) {
                double cx = x + 0.5, cy = y + 0.5;
                double open = 1.0 - std::clamp(0.5 - outside(cx, cy), 0.0, 1.0);
                double away = (std::max)(outside(cx, cy - 0.75 * thick * scale), 0.0);
                uint8_t* c = px + (static_cast<size_t>(y) * side + x) * 4;
                c[0] = c[1] = c[2] = 0;
                c[3] = static_cast<uint8_t>(std::lround(255.0 * open * strength * std::exp(-away / (1.2 * thick * scale))));
            }
        }
        bmp.Invalidate();
        double edge = margin + radius;
        pill.shadow.Source(bmp);
        pill.shadow.NineGrid(xaml::Thickness{edge, edge, edge, edge});
        // The picture is in screen pixels.
        media::ScaleTransform toDip;
        toDip.ScaleX(1.0 / scale);
        toDip.ScaleY(1.0 / scale);
        pill.shadow.RenderTransform(toDip);
        controls::Canvas::SetLeft(pill.shadow, -margin / scale);
        controls::Canvas::SetTop(pill.shadow, -margin / scale);
        pill.shadowRadius = radius;
        pill.shadowLarge = largeStep;
        pill.shadowScale = scale;
    }
    pill.shadow.Width(r.w + 2.0 * margin);
    pill.shadow.Height(r.h + 2.0 * margin);
    float left = static_cast<float>(margin), top = left, right = left, bottom = left; // room on each side
    for (size_t i = 0; i < rects.size(); ++i) {
        if (i == index) continue;
        auto const& o = rects[i];
        if (o.x >= r.x + r.w) right = (std::min)(right, (o.x - r.x - r.w) * 0.5f);
        else if (o.x + o.w <= r.x) left = (std::min)(left, (r.x - o.x - o.w) * 0.5f);
        else if (o.y >= r.y + r.h) bottom = (std::min)(bottom, (o.y - r.y - r.h) * 0.5f);
        else if (o.y + o.h <= r.y) top = (std::min)(top, (r.y - o.y - o.h) * 0.5f);
    }
    media::RectangleGeometry room;
    room.Rect(winrt::Windows::Foundation::Rect{margin - left, margin - top, r.w + left + right, r.h + top + bottom});
    pill.shadow.Clip(room);
}

static winrt::Windows::Foundation::Rect LiveBoundsToRoot(xaml::UIElement const& el, winrt::Windows::Foundation::Rect r);

static void SyncNativePillOverlay(
    std::vector<LiquidPillRect> const& rects,
    double scale,
    double winW,
    double winH,
    GlassConfig const& cfg,
    xaml::UIElement const& firstAppEl = nullptr,
    xaml::UIElement const& lastAppEl = nullptr,
    bool vertical = false,
    float edgeMaxLeft = 0.0f,
    float edgeCut = 0.0f,
    size_t trayBegin = 0,
    size_t trayEnd = 0,
    double trayShift = 0.0,
    bool trayShiftSliding = false,
    std::vector<double> const& widgetLefts = {}) { // of the last pills in rects, on g_widgetCanvas
    auto host = EnsureNativePillHost(winW, winH);
    if (!host || !g_nativePillCanvas || !g_nativeTrayLayer) return;
    try {
        g_nativePillCanvas.Width(winW);
        g_nativePillCanvas.Height(winH);
        winrt::Windows::Foundation::Rect baseRect{0.0f, 0.0f, 0.0f, 0.0f};
        try {
            baseRect = LiveBoundsToRoot(host, baseRect);
        } catch (...) {
        }
        bool dark = IsEffectiveDark(cfg, true);
        bool restyle = (g_nativePillStyle != cfg.style || g_nativePillDark != dark);
        while (g_nativePills.size() < rects.size()) {
            NativePill pill;
            pill.root.IsHitTestVisible(false);
            pill.shadow.Stretch(media::Stretch::Fill);
            pill.glass.BackgroundSizing(controls::BackgroundSizing::InnerBorderEdge);
            // The shadow comes after the glass: the blur reads what is drawn before it and would smear the shadow inside.
            pill.root.Children().Append(pill.glass);
            pill.root.Children().Append(pill.shadow);
            StyleNativePillBorder(pill.glass, cfg.style, dark);
            g_nativePills.push_back(pill);
        }
        // Outside a slide the layer simply holds the tray frame's shift (a slide sets it itself, see SlideRenderShift).
        if (!trayShiftSliding) {
            g_nativeTrayFollow.X(vertical ? 0.0 : trayShift);
            g_nativeTrayFollow.Y(vertical ? trayShift : 0.0);
        }
        if (restyle) {
            for (auto const& pill : g_nativePills) {
                StyleNativePillBorder(pill.glass, cfg.style, dark);
            }
            g_nativePillStyle = cfg.style;
            g_nativePillDark = dark;
        }
        for (size_t i = 0; i < g_nativePills.size(); ++i) {
            auto& pill = g_nativePills[i];
            auto const& b = pill.root;
            bool inTray = i >= trayBegin && i < trayEnd && i < rects.size();
            bool isWidget = i < rects.size() && i + widgetLefts.size() >= rects.size();
            auto layer = isWidget ? g_widgetCanvas : (inTray ? g_nativeTrayLayer : g_nativePillCanvas);
            if (layer != pill.layer) {
                uint32_t idx = 0;
                if (pill.layer && pill.layer.Children().IndexOf(b, idx)) pill.layer.Children().RemoveAt(idx);
                if (isWidget) {
                    layer.Children().InsertAt(0, b); // under the numbers
                } else {
                    layer.Children().Append(b);
                }
                pill.layer = layer;
            }
            if (i < rects.size()) {
                auto const& r = rects[i];
                double rad = r.r / scale;
                // A tray pill is placed where it sits without the tray's shift; its layer adds the shift.
                double followX = (inTray && !vertical) ? trayShift : 0.0;
                double followY = (inTray && vertical) ? trayShift : 0.0;
                b.Visibility(xaml::Visibility::Visible);
                controls::Canvas::SetLeft(b, isWidget ? widgetLefts[i + widgetLefts.size() - rects.size()]
                                                      : r.x / scale - baseRect.X - followX);
                controls::Canvas::SetTop(b, r.y / scale - baseRect.Y - followY);
                pill.glass.Width((std::max)(0.0, static_cast<double>(r.w) / scale));
                pill.glass.Height((std::max)(0.0, static_cast<double>(r.h) / scale));
                pill.glass.CornerRadius(xaml::CornerRadius{rad, rad, rad, rad});
                PaintPillShadow(pill, i, rects, scale);
                if (i == 0) {
                    if (firstAppEl && lastAppEl) {
                        BindPillEdges(b, firstAppEl, lastAppEl, static_cast<float>((vertical ? r.h : r.w) / scale),
                                      edgeMaxLeft, edgeCut);
                    } else {
                        ClearPillEdgeBinding(b);
                    }
                }
            } else {
                if (i == 0) ClearPillEdgeBinding(b);
                b.Visibility(xaml::Visibility::Collapsed);
            }
        }
    } catch (...) {
    }
}
// Clips that cut the dock's and tray's hit area to the glass band: Windows' buttons run the bar's full height, so
// the screen edge under the glass still reached an icon (tooltip, click).
struct GlassHitClip {
    winrt::weak_ref<xaml::FrameworkElement> el;
    media::RectangleGeometry geom{nullptr};
};
static std::vector<GlassHitClip> g_glassHitClips;
static bool g_liquidPublishedParams = false;
static bool g_liquidDdaExcluded = false;
static xaml::DispatcherTimer g_liquidTimer{nullptr};
static winrt::event_token g_liquidTickToken{};
static bool g_liquidBatching = false;
static winrt::event_token g_liquidRenderToken{};
static bool g_liquidRenderHooked = false;
static int g_liquidRenderFrames = 0;

static std::mutex g_liquidViewMutex;
static HANDLE g_liquidMap = nullptr;
static LiquidShared* g_liquidView = nullptr;

static void PublishLiquidPills();
static void SyncOtherTaskbars(GlassConfig const& cfg);
static void ClearOtherTaskbarPills();

static void ScheduleLiquidPublish(int frames = 2) {
    g_liquidRenderFrames = (std::max)(g_liquidRenderFrames, frames);
    if (g_liquidRenderHooked) return;
    try {
        g_liquidRenderToken = media::CompositionTarget::Rendering(
            [](winrt::Windows::Foundation::IInspectable const&, winrt::Windows::Foundation::IInspectable const&) {
                PublishLiquidPills();
                if (--g_liquidRenderFrames <= 0) {
                    g_liquidRenderFrames = 0;
                    if (g_liquidRenderHooked) {
                        g_liquidRenderHooked = false;
                        try { media::CompositionTarget::Rendering(g_liquidRenderToken); } catch (...) {}
                    }
                }
            });
        g_liquidRenderHooked = true;
    } catch (...) {
        g_liquidRenderHooked = false;
        PublishLiquidPills();
    }
}

// Liquid Glass comes from another process, a moment after the icons. On the first styling the stock background stays until
// puwbar.exe reports its glass on screen (or kGlassHoldMs passes), so the icons are never seen without anything behind.
static constexpr ULONGLONG kGlassHoldMs = 2000;
static std::vector<std::function<void()>> g_heldBackgrounds; // each collapses one stock background part
static ULONGLONG g_glassHoldUntil = 0;
static bool g_firstStyling = true;

static bool LiquidGlassPending() {
    HANDLE ready = OpenEventW(SYNCHRONIZE, FALSE, L"Local\\PuwBar.LiquidReady");
    if (!ready) return false;
    bool pending = WaitForSingleObject(ready, 0) == WAIT_TIMEOUT;
    CloseHandle(ready);
    return pending;
}

static void HoldBackground(std::function<void()> collapse) {
    if (g_heldBackgrounds.empty()) g_glassHoldUntil = GetTickCount64() + kGlassHoldMs;
    g_heldBackgrounds.push_back(std::move(collapse));
    ScheduleLiquidPublish();
}

// Checked every frame while something is held; without a frame callback to check from, nothing is held.
static void ReleaseHeldBackgrounds() {
    if (g_heldBackgrounds.empty()) return;
    if (g_liquidRenderHooked && GetTickCount64() < g_glassHoldUntil && LiquidGlassPending()) {
        ScheduleLiquidPublish();
        return;
    }
    std::vector<std::function<void()>> held;
    held.swap(g_heldBackgrounds);
    for (auto const& collapse : held) {
        try {
            collapse();
        } catch (...) {
        }
    }
}

// The merged dock slides its frames instead of jumping them (see SlideRenderShift); the glass publishes every frame
// until g_shiftSlideUntil.
struct ShiftSlide {
    winrt::weak_ref<xaml::UIElement> el;
    media::Animation::Storyboard sb{nullptr};
    double target = 0.0;
    ULONGLONG until = 0;
    double from = 0.0; // where the slide starts, along its axis
    bool vertical = false;
};
static std::vector<ShiftSlide> g_shiftSlides;
static ULONGLONG g_shiftSlideUntil = 0;

static ShiftSlide* FindShiftSlide(xaml::UIElement const& el) {
    ULONGLONG now = GetTickCount64();
    for (auto& e : g_shiftSlides) {
        if (auto cur = e.el.get(); cur && cur == el && now < e.until) return &e;
    }
    return nullptr;
}

static void StopShiftSlide(xaml::UIElement const& el) {
    g_shiftSlides.erase(std::remove_if(g_shiftSlides.begin(), g_shiftSlides.end(),
                                       [&](ShiftSlide const& e) {
                                           auto cur = e.el.get();
                                           if (cur && cur != el) return false;
                                           try {
                                               e.sb.Stop();
                                           } catch (...) {
                                           }
                                           return true;
                                       }),
                        g_shiftSlides.end());
}

// The merged dock's tray frame: the parent of the tray grid.
static xaml::UIElement TrayDockFrame() {
    try {
        if (auto g = g_overlayTrayGrid.get()) return media::VisualTreeHelper::GetParent(g).try_as<xaml::UIElement>();
    } catch (...) {
    }
    return nullptr;
}

// The layers that repeat the tray frame's shift.
static std::vector<media::TranslateTransform> TrayFollowers() {
    std::vector<media::TranslateTransform> all;
    if (g_nativeTrayFollow) all.push_back(g_nativeTrayFollow);
    if (g_widgetFollow && g_widgetOnTray) all.push_back(g_widgetFollow);
    return all;
}

static void MirrorTrayFollow(xaml::UIElement const& el, double x, double y) {
    if (!el || el != TrayDockFrame()) return;
    for (auto const& follow : TrayFollowers()) {
        follow.X(x);
        follow.Y(y);
    }
}

static void ZeroRenderShift(xaml::DependencyObject const& obj, bool clearProperty = false) {
    if (!obj) return;
    try {
        StopShiftSlide(obj.try_as<xaml::UIElement>());
        if (!clearProperty) {
            if (auto el = obj.try_as<xaml::UIElement>()) {
                if (auto tt = el.RenderTransform().try_as<media::TranslateTransform>()) {
                    tt.X(0.0);
                    tt.Y(0.0);
                    MirrorTrayFollow(el, 0.0, 0.0);
                    return;
                }
            }
        }
        if (clearProperty) {
            obj.ClearValue(xaml::UIElement::RenderTransformProperty());
        }
    } catch (...) {
    }
}

static void SetTaskbarDdaExcluded(bool on) {
    if (on == g_liquidDdaExcluded) return;
    HWND tray = FindWindowW(L"Shell_TrayWnd", nullptr);
    if (!tray) return;
    struct Data { DWORD attr; PVOID data; SIZE_T size; };
    using SetFn = BOOL(WINAPI*)(HWND, Data*);
    static SetFn set = reinterpret_cast<SetFn>(GetProcAddress(GetModuleHandleW(L"user32.dll"), "SetWindowCompositionAttribute"));
    if (!set) return;
    BOOL flag = on ? TRUE : FALSE;
    Data d{24 /* WCA_EXCLUDED_FROM_DDA */, &flag, sizeof(flag)};
    if (set(tray, &d)) g_liquidDdaExcluded = on;
}

// Caller holds g_liquidViewMutex. Keeps the section handle open alongside the view so the kernel name
// survives puwbar.exe restarts; otherwise a restarted host creates a fresh empty section while the tap
// keeps writing into the orphaned one.
static LiquidShared* LiquidViewLocked() {
    if (g_liquidView) return g_liquidView;
    HANDLE map = OpenFileMappingW(FILE_MAP_WRITE | FILE_MAP_READ, FALSE, L"Local\\PuwBar.LiquidPills");
    if (!map) return nullptr;
    auto* view = static_cast<LiquidShared*>(MapViewOfFile(map, FILE_MAP_WRITE | FILE_MAP_READ, 0, 0, sizeof(LiquidShared)));
    if (!view) {
        CloseHandle(map);
        return nullptr;
    }
    g_liquidMap = map;
    g_liquidView = view;
    return g_liquidView;
}

static void CloseLiquidView() {
    std::lock_guard<std::mutex> lock(g_liquidViewMutex);
    if (g_liquidView) {
        UnmapViewOfFile(g_liquidView);
        g_liquidView = nullptr;
    }
    if (g_liquidMap) {
        CloseHandle(g_liquidMap);
        g_liquidMap = nullptr;
    }
}

static bool IsAuxiliaryHostProcess();

static void WriteLiquidShared(std::vector<LiquidPillRect> const& rects) {
    if (IsAuxiliaryHostProcess()) return;
    std::lock_guard<std::mutex> lock(g_liquidViewMutex);
    LiquidShared* view = LiquidViewLocked();
    if (!view) return;
    InterlockedIncrement(&view->seq);
    view->count = static_cast<uint32_t>((std::min)(rects.size(), static_cast<size_t>(kLiquidMaxPills)));
    view->tint = g_liquidTint;
    view->blur = g_liquidBlur;
    view->style = g_liquidStyle;
    view->dark = g_liquidDark;
    for (size_t i = 0; i < view->count; ++i) view->pills[i] = rects[i];
    InterlockedIncrement(&view->seq);
    if (HANDLE ev = OpenEventW(EVENT_MODIFY_STATE, FALSE, L"Local\\PuwBar.LiquidChanged")) {
        SetEvent(ev);
        CloseHandle(ev);
    }
}

static bool IsDescendantOf(xaml::DependencyObject child, xaml::DependencyObject const& ancestor) {
    if (!child || !ancestor) return false;
    try {
        for (int depth = 0; child && depth < 12; ++depth) {
            if (child == ancestor) return true;
            child = media::VisualTreeHelper::GetParent(child);
        }
    } catch (...) {
    }
    return false;
}

// The merged-dock frame that is `el` or its nearest ancestor, or null.
static xaml::UIElement MergedDockFrameOf(xaml::UIElement const& el) {
    xaml::UIElement frames[4]{nullptr, nullptr, nullptr, nullptr};
    try {
        if (auto g = g_overlayRootGrid.get()) frames[0] = media::VisualTreeHelper::GetParent(g).try_as<xaml::UIElement>();
        if (auto g = g_overlayTrayGrid.get()) frames[1] = media::VisualTreeHelper::GetParent(g).try_as<xaml::UIElement>();
        if (auto f = g_overlayTaskFrame.get()) frames[2] = f.try_as<xaml::UIElement>();
        if (auto f = g_overlayTrayFrame.get()) frames[3] = f.try_as<xaml::UIElement>();
        xaml::DependencyObject cur = el;
        for (int depth = 0; cur && depth < 24; ++depth) {
            for (auto const& f : frames) {
                if (f && cur == f) return f;
            }
            cur = media::VisualTreeHelper::GetParent(cur);
        }
    } catch (...) {
    }
    return nullptr;
}

// The render shift a merged-dock frame is drawn with now.
static winrt::Windows::Foundation::Point LiveShift(xaml::UIElement const& frame) {
    auto tt = frame.RenderTransform().try_as<media::TranslateTransform>();
    if (!tt) return {0.0f, 0.0f};
    double sx = tt.X(), sy = tt.Y();
    // A slide begun this frame has not ticked yet, so the transform still reads its end value: use its start.
    if (auto sl = FindShiftSlide(frame); sl && sl->sb && sl->sb.GetCurrentTime().count() == 0) {
        (sl->vertical ? sy : sx) = sl->from;
    }
    return {static_cast<float>(sx), static_cast<float>(sy)};
}

// Bounds of `local` (in el's space) on the taskbar root. TransformToVisual keeps a merged-dock frame's old
// RenderTransform for several frames after SyncMergedDockShift moves it, so the glass trailed the icons;
// the frames' live translate is added here instead.
static winrt::Windows::Foundation::Rect LiveBoundsToRoot(xaml::UIElement const& el, winrt::Windows::Foundation::Rect r) {
    xaml::UIElement cur = el;
    for (int hop = 0; cur && hop < 4; ++hop) {
        auto frame = MergedDockFrameOf(cur);
        if (!frame) break;
        if (frame != cur) r = cur.TransformToVisual(frame).TransformBounds(r);
        auto off = frame.ActualOffset();
        r.X += off.x;
        r.Y += off.y;
        auto shift = LiveShift(frame);
        r.X += shift.X;
        r.Y += shift.Y;
        cur = media::VisualTreeHelper::GetParent(frame).try_as<xaml::UIElement>();
        if (!cur) return r;
    }
    return cur.TransformToVisual(nullptr).TransformBounds(r);
}

// Fits every glass hit clip to the band the pills cover: [topIn, winH - botIn] on a horizontal bar, [2, winW - 2] on a
// vertical one, in root DIP. UI thread only.
static void UpdateGlassHitClips(bool vertical, double winW, double winH, double topIn, double botIn) {
    for (auto const& c : g_glassHitClips) {
        try {
            auto el = c.el.get();
            if (!el || !c.geom) continue;
            auto o = LiveBoundsToRoot(el, winrt::Windows::Foundation::Rect{0.0f, 0.0f, 0.0f, 0.0f});
            winrt::Windows::Foundation::Rect want = vertical
                ? winrt::Windows::Foundation::Rect{static_cast<float>(2.0 - o.X), -10000.0f, static_cast<float>(winW - 4.0), 30000.0f}
                : winrt::Windows::Foundation::Rect{-10000.0f, static_cast<float>(topIn - o.Y), 30000.0f, static_cast<float>(winH - botIn - topIn)};
            auto cur = c.geom.Rect();
            if (cur.X != want.X || cur.Y != want.Y || cur.Width != want.Width || cur.Height != want.Height) c.geom.Rect(want);
        } catch (...) {
        }
    }
}

// A System Tray child that gets its own pill when the tray is split.
static bool IsSplitTrayPillChild(xaml::FrameworkElement const& ch, bool vertical) {
    if (!ch || ch.Visibility() != xaml::Visibility::Visible) return false;
    double cw = ch.ActualWidth(), chH = ch.ActualHeight();
    if (cw < 8.0 || chH < 8.0) return false;
    return !(ch.Name() == L"ShowDesktopStack" && (vertical ? chH : cw) < 16.0);
}

// The thin Show desktop strip at the end of the tray: too small for a pill of its own, so the last split pill
// stretches over it.
static bool IsThinShowDesktop(xaml::FrameworkElement const& ch, bool vertical) {
    if (!ch || ch.Visibility() != xaml::Visibility::Visible || ch.Name() != L"ShowDesktopStack") return false;
    double along = vertical ? ch.ActualHeight() : ch.ActualWidth();
    double across = vertical ? ch.ActualWidth() : ch.ActualHeight();
    return along >= 1.0 && along < 16.0 && across >= 8.0;
}

// Windows slides taskbar icons with implicit Offset animations (333 ms) that may wait first: on app close the icons
// after the closed one wait ~167 ms and the Start side ~343 ms. The visual Offset already holds the final position;
// TransformToVisual follows the slide while it runs but reports the final position while it waits (and for a frame
// or few after the wait, until the compositor starts it). SlideHold tracks each icon so PuwBar knows both where the
// icon is drawn now and where it ends up. Horizontal bars only.
struct SlideHold {
    winrt::weak_ref<xaml::UIElement> el;
    float off = 0.0f;
    float heldDelta = 0.0f;
    ULONGLONG heldUntil = 0;
    ULONGLONG animEnd = 0;
    ULONGLONG pendingSince = 0;
};
static std::vector<SlideHold> g_slideHolds;
static ULONGLONG g_slideActiveUntil = 0;

static SlideHold* FindSlideHold(xaml::UIElement const& el) {
    for (auto& e : g_slideHolds) {
        if (auto cur = e.el.get(); cur && cur == el) return &e;
    }
    return nullptr;
}

// Final position of the icon inside its parent: its Offset once Windows has set it, or layout while Windows has yet to.
static bool FinalPosInParent(xaml::UIElement const& el, float& x) {
    if (!LayoutPosInParent(el, x)) return false;
    try {
        if (auto h = FindSlideHold(el); h && GetTickCount64() < h->animEnd) x = h->off;
    } catch (...) {
    }
    return true;
}

// Returns how far the icon is drawn from where TransformToVisual puts it (non-zero only while its slide waits), and
// in toFinal how far it still is from its final position.
static float SlideHoldDelta(xaml::UIElement const& el, ULONGLONG now, float& toFinal) {
    toFinal = 0.0f;
    try {
        auto v = xaml::Hosting::ElementCompositionPreview::GetElementVisual(el);
        float layoutX = 0.0f;
        if (!v || !LayoutPosInParent(el, layoutX)) return 0.0f;
        float off = g_slideVertical ? v.Offset().y : v.Offset().x;
        SlideHold* h = FindSlideHold(el);
        if (!h) {
            g_slideHolds.push_back(SlideHold{winrt::make_weak(el), off, 0.0f, 0, 0, 0});
            return 0.0f;
        }
        if (off != h->off) {
            ULONGLONG delay = 0, dur = 0;
            if (auto ia = v.ImplicitAnimations(); ia && ia.HasKey(L"Offset")) {
                if (auto kf = ia.Lookup(L"Offset").try_as<winrt::Windows::UI::Composition::KeyFrameAnimation>()) {
                    delay = static_cast<ULONGLONG>((std::max)(0LL, static_cast<long long>(kf.DelayTime().count() / 10000)));
                    dur = static_cast<ULONGLONG>((std::max)(0LL, static_cast<long long>(kf.Duration().count() / 10000)));
                }
            }
            float from = (now < h->heldUntil) ? h->off + h->heldDelta : h->off;
            h->heldDelta = from - off;
            h->heldUntil = (dur > 0) ? now + delay : 0;
            h->off = off;
            h->animEnd = now + delay + dur;
            h->pendingSince = 0;
            if (dur > 0) g_slideActiveUntil = (std::max)(g_slideActiveUntil, h->animEnd);
        }
        if (now < h->animEnd) {
            toFinal = off - layoutX;
            if (now < h->heldUntil) return h->heldDelta;
            // After the wait the compositor takes a frame or few to start the slide: keep the old position until the
            // icon really moves (at most 80 ms).
            if (h->heldUntil && now < h->heldUntil + 80 && std::fabs(layoutX - off) <= 0.5f) return h->heldDelta;
            return 0.0f;
        }
        // Layout can run a frame before Windows moves the visual: until then the icon still sits at its Offset.
        if (std::fabs(layoutX - off) > 0.5f) {
            if (!h->pendingSince) h->pendingSince = now;
            if (now - h->pendingSince < 400) { // a lasting mismatch is not a pending slide
                g_slideActiveUntil = (std::max)(g_slideActiveUntil, now + 50);
                return off - layoutX;
            }
            return 0.0f;
        }
        h->pendingSince = 0;
        return 0.0f;
    } catch (...) {
        return 0.0f;
    }
}

// Apps extents along the bar while icons slide: where they end up, and where they were before the slide.
struct SlideExtents {
    bool valid = false;
    bool active = false;
    float finalMin = 0.0f, finalMax = 0.0f;
    float restMin = 0.0f, restMax = 0.0f;
    // The final extents without an icon that sits on top of another: the one Windows is still taking away after its
    // app closed, before it parks it off-screen.
    float slotMin = 0.0f, slotMax = 0.0f;
};
static bool g_slideRestValid = false;
static float g_slideRestMin = 0.0f, g_slideRestMax = 0.0f;
// How far each edge has already gone towards its final place during the running slide.
static bool g_slideReachValid = false;
static float g_slideReachMin = 0.0f, g_slideReachMax = 0.0f;

static bool MeasureAppsBounds(
    xaml::FrameworkElement const& rootGrid,
    double winW,
    double winH,
    winrt::Windows::Foundation::Rect& outApps,
    std::vector<winrt::Windows::Foundation::Rect>& outExtras,
    xaml::UIElement const& relativeTo = nullptr,
    xaml::UIElement* outFirstApp = nullptr,
    xaml::UIElement* outLastApp = nullptr,
    bool holdWaitingSlides = false,
    SlideExtents* slide = nullptr) {
    outApps = winrt::Windows::Foundation::Rect{0.0f, 0.0f, 0.0f, 0.0f};
    outExtras.clear();
    if (outFirstApp) *outFirstApp = nullptr;
    if (outLastApp) *outLastApp = nullptr;
    if (!rootGrid) return false;
    xaml::DependencyObject container = rootGrid;
    try {
        int rn = media::VisualTreeHelper::GetChildrenCount(rootGrid);
        for (int i = 0; i < rn; ++i) {
            auto ch = media::VisualTreeHelper::GetChild(rootGrid, i);
            if (auto fe = ch.try_as<xaml::FrameworkElement>()) {
                if (fe.Name() == L"TaskbarFrameRepeater") {
                    container = ch;
                    break;
                }
            }
        }
    } catch (...) {
    }
    bool haveApps = false;
    float minX = 0.0f, minY = 0.0f, maxX = 0.0f, maxY = 0.0f;
    ULONGLONG now = GetTickCount64();
    bool vert = winW < winH;
    bool trackSlides = slide != nullptr;
    std::vector<std::pair<float, float>> finalSpans;
    if (slide) *slide = SlideExtents{};
    if (trackSlides && vert != g_slideVertical) {
        // Positions held for the other axis mean nothing now.
        g_slideVertical = vert;
        g_slideHolds.clear();
        g_slideRestValid = false;
    }
    if (trackSlides) {
        g_slideHolds.erase(std::remove_if(g_slideHolds.begin(), g_slideHolds.end(),
                                          [](SlideHold const& h) { return !h.el.get(); }),
                           g_slideHolds.end());
    }
    try {
        int n = media::VisualTreeHelper::GetChildrenCount(container);
        for (int i = 0; i < n; ++i) {
            auto ch = media::VisualTreeHelper::GetChild(container, i);
            auto fe = ch.try_as<xaml::FrameworkElement>();
            if (!fe) continue;
            if (fe.Visibility() != xaml::Visibility::Visible) continue;
            auto cn = winrt::get_class_name(ch);
            if (cn == L"Taskbar.TaskbarExtensionElement"
                || cn == L"SystemTray.SystemTrayFrame"
                || cn == L"Taskbar.TaskbarBackground"
                || cn == L"Taskbar.Gripper"
                || cn == L"Windows.UI.Xaml.Shapes.Rectangle") {
                continue;
            }
            double ew = fe.ActualWidth();
            double eh = fe.ActualHeight();
            if (ew < 2.0 || eh < 2.0) continue;
            winrt::Windows::Foundation::Rect local{0.0f, 0.0f, static_cast<float>(ew), static_cast<float>(eh)};
            auto b = relativeTo ? fe.TransformToVisual(relativeTo).TransformBounds(local) : LiveBoundsToRoot(fe, local);
            if (b.Width < 2.0f || b.Height < 2.0f) continue;
            float held = 0.0f, toFinal = 0.0f;
            bool isExtra = (cn == L"Taskbar.AugmentedEntryPointButton");
            if (trackSlides && !isExtra) {
                held = SlideHoldDelta(fe, now, toFinal);
                float& pos = vert ? b.Y : b.X;
                float fx = pos + toFinal;
                float len = vert ? b.Height : b.Width;
                // A recycled icon parked off-screen is not part of where the apps end up.
                if (fx >= -40.0f && fx <= static_cast<float>((vert ? winH : winW) + 40.0)) finalSpans.push_back({fx, fx + len});
                if (holdWaitingSlides) pos += held;
            }
            if (b.X < -40.0f || b.Y < -40.0f || b.X > static_cast<float>(winW + 40.0) || b.Y > static_cast<float>(winH + 40.0)) {
                continue;
            }
            if (cn == L"Taskbar.AugmentedEntryPointButton") {
                outExtras.push_back(b);
                continue;
            }
            if (!haveApps) {
                minX = b.X;
                minY = b.Y;
                maxX = b.X + b.Width;
                maxY = b.Y + b.Height;
                if (outFirstApp) *outFirstApp = fe;
                if (outLastApp) *outLastApp = fe;
                haveApps = true;
            } else {
                if (outFirstApp) {
                    if (!vert ? (b.X < minX) : (b.Y < minY)) *outFirstApp = fe;
                }
                if (outLastApp) {
                    if (!vert ? (b.X + b.Width > maxX) : (b.Y + b.Height > maxY)) *outLastApp = fe;
                }
                minX = (std::min)(minX, b.X);
                minY = (std::min)(minY, b.Y);
                maxX = (std::max)(maxX, b.X + b.Width);
                maxY = (std::max)(maxY, b.Y + b.Height);
            }
        }
    } catch (...) {
    }
    if (trackSlides && haveApps && !finalSpans.empty()) {
        float& lo = vert ? minY : minX;
        float& hi = vert ? maxY : maxX;
        float finalMin = finalSpans[0].first, finalMax = finalSpans[0].second;
        for (auto const& e : finalSpans) {
            finalMin = (std::min)(finalMin, e.first);
            finalMax = (std::max)(finalMax, e.second);
        }
        // Windows' slides are not monotonic (on close the icons gather in, then the bar recentres outwards), so
        // each pill edge only moves from where it was towards where it ends up and never comes in past that.
        slide->valid = true;
        slide->active = now < g_slideActiveUntil;
        slide->finalMin = finalMin;
        slide->finalMax = finalMax;
        slide->slotMin = finalMax;
        slide->slotMax = finalMin;
        for (auto const& e : finalSpans) {
            bool stackedLeft = false, stackedRight = false;
            float quarter = (e.second - e.first) * 0.25f;
            for (auto const& f : finalSpans) {
                if (&f == &e) continue;
                if (e.first > f.first + 0.5f && e.first < f.second - quarter) stackedRight = true;
                if (e.second < f.second - 0.5f && e.second > f.first + quarter) stackedLeft = true;
            }
            if (!stackedLeft) slide->slotMin = (std::min)(slide->slotMin, e.first);
            if (!stackedRight) slide->slotMax = (std::max)(slide->slotMax, e.second);
        }
        if (slide->slotMax <= slide->slotMin) {
            slide->slotMin = finalMin;
            slide->slotMax = finalMax;
        }
        if (relativeTo) {
            // Rest extents are kept in root coordinates only.
        } else if (!slide->active || !g_slideRestValid) {
            g_slideRestMin = slide->active ? finalMin : lo;
            g_slideRestMax = slide->active ? finalMax : hi;
            g_slideRestValid = true;
        }
        slide->restMin = g_slideRestMin;
        slide->restMax = g_slideRestMax;
        if (holdWaitingSlides && slide->active && !relativeTo) {
            lo = (std::min)(lo, (std::max)(g_slideRestMin, finalMin));
            hi = (std::max)(hi, (std::min)(g_slideRestMax, finalMax));
            // An edge growing out does not come back in before it gets there: the last icon slides in before a new
            // one appears past it.
            if (!g_slideReachValid) {
                g_slideReachMin = lo;
                g_slideReachMax = hi;
                g_slideReachValid = true;
            }
            if (finalMin < g_slideRestMin) {
                g_slideReachMin = (std::min)(g_slideReachMin, (std::max)(lo, finalMin));
                lo = (std::min)(lo, g_slideReachMin);
            }
            if (finalMax > g_slideRestMax) {
                g_slideReachMax = (std::max)(g_slideReachMax, (std::min)(hi, finalMax));
                hi = (std::max)(hi, g_slideReachMax);
            }
        } else if (!relativeTo) {
            g_slideReachValid = false;
        }
    }
    if (haveApps && (maxX - minX) > 2.0f && (maxY - minY) > 2.0f) {
        outApps = winrt::Windows::Foundation::Rect{minX, minY, maxX - minX, maxY - minY};
        return true;
    }
    return false;
}

static double PillRadius(int style);
enum class TaskbarEdge { Bottom, Top, Left, Right };
static TaskbarEdge GetTaskbarEdge();
static bool IsTaskbarAlignedStart();
static void SetRenderShift(xaml::UIElement const& el, bool vertical, double shift, bool publish);

// Moves a horizontal shift to `want` with Windows' icon slide: holds for delayMs, then eases over durMs along the curve
// fitted to the taskbar's own Offset slide.
static void SlideRenderShift(xaml::UIElement const& el, bool vertical, double want, double delayMs, double durMs) {
    namespace anim = media::Animation;
    auto at = [](double v) {
        return anim::KeyTimeHelper::FromTimeSpan(winrt::Windows::Foundation::TimeSpan{static_cast<int64_t>(v * 10000.0)});
    };
    auto tt = el.RenderTransform().try_as<media::TranslateTransform>();
    if (!tt) {
        tt = media::TranslateTransform{};
        el.RenderTransform(tt);
    }
    double from = vertical ? tt.Y() : tt.X(); // the running slide's current value, if one runs
    StopShiftSlide(el);
    // Where it rests once the slide ends (FillBehavior Stop falls back to it).
    tt.X(vertical ? 0.0 : want);
    tt.Y(vertical ? want : 0.0);
    const wchar_t* axis = vertical ? L"Y" : L"X";
    anim::DoubleAnimationUsingKeyFrames a;
    anim::DiscreteDoubleKeyFrame k0;
    k0.KeyTime(at(0.0));
    k0.Value(from);
    a.KeyFrames().Append(k0);
    if (delayMs > 0.0) {
        anim::DiscreteDoubleKeyFrame k1;
        k1.KeyTime(at(delayMs));
        k1.Value(from);
        a.KeyFrames().Append(k1);
    }
    anim::SplineDoubleKeyFrame k2;
    k2.KeyTime(at(delayMs + durMs));
    k2.Value(want);
    anim::KeySpline ks;
    ks.ControlPoint1(winrt::Windows::Foundation::Point{0.55f, 0.0f});
    ks.ControlPoint2(winrt::Windows::Foundation::Point{0.05f, 1.0f});
    k2.KeySpline(ks);
    a.KeyFrames().Append(k2);
    a.FillBehavior(anim::FillBehavior::Stop);
    anim::Storyboard sb;
    anim::Storyboard::SetTarget(a, tt);
    anim::Storyboard::SetTargetProperty(a, axis);
    sb.Children().Append(a);
    // The layers that go with the tray slide in the same storyboard, so they move with the tray frame on every frame.
    MirrorTrayFollow(el, vertical ? 0.0 : want, vertical ? want : 0.0);
    for (auto const& follow : el == TrayDockFrame() ? TrayFollowers() : std::vector<media::TranslateTransform>{}) {
        anim::DoubleAnimationUsingKeyFrames f;
        for (auto const& k : a.KeyFrames()) {
            if (auto d = k.try_as<anim::DiscreteDoubleKeyFrame>()) {
                anim::DiscreteDoubleKeyFrame c;
                c.KeyTime(d.KeyTime());
                c.Value(d.Value());
                f.KeyFrames().Append(c);
            } else if (auto sp = k.try_as<anim::SplineDoubleKeyFrame>()) {
                anim::SplineDoubleKeyFrame c;
                c.KeyTime(sp.KeyTime());
                c.Value(sp.Value());
                anim::KeySpline cks;
                cks.ControlPoint1(sp.KeySpline().ControlPoint1());
                cks.ControlPoint2(sp.KeySpline().ControlPoint2());
                c.KeySpline(cks);
                f.KeyFrames().Append(c);
            }
        }
        f.FillBehavior(anim::FillBehavior::Stop);
        anim::Storyboard::SetTarget(f, follow);
        anim::Storyboard::SetTargetProperty(f, axis);
        sb.Children().Append(f);
    }
    sb.Begin();
    ULONGLONG until = GetTickCount64() + static_cast<ULONGLONG>(delayMs + durMs);
    g_shiftSlides.push_back(ShiftSlide{winrt::make_weak(el), sb, want, until, from, vertical});
    g_shiftSlideUntil = (std::max)(g_shiftSlideUntil, until);
    ScheduleLiquidPublish();
}

// With delayMs >= 0 a horizontal change slides (SlideRenderShift) instead of jumping.
static bool ApplyShiftIfChanged(xaml::UIElement const& el, bool vertical, double want, double delayMs = -1.0,
                                double durMs = 0.0) {
    if (!el) return false;
    try {
        ShiftSlide* running = FindShiftSlide(el);
        if (running) {
            if (std::abs(running->target - want) <= 0.5) return false;
        } else if (auto tt = el.RenderTransform().try_as<media::TranslateTransform>()) {
            double cur = vertical ? tt.Y() : tt.X();
            double other = vertical ? tt.X() : tt.Y();
            if (std::abs(cur - want) <= 0.5 && std::abs(other) <= 0.5) return false;
        }
        if (delayMs >= 0.0) {
            SlideRenderShift(el, vertical, want, delayMs, durMs);
            return true;
        }
        SetRenderShift(el, !vertical, 0.0, false);
        SetRenderShift(el, vertical, want, false);
        return true;
    } catch (...) {
    }
    return false;
}

// Tells the main taskbar from another monitor's by its tray: only the main one has the notification icons, the others get
// a clock of their own. 1 main, 0 another monitor's, -1 while the tray is not laid out.
static int TaskbarKindByTray(xaml::DependencyObject const& node, int depth = 0) {
    if (!node || depth > 24) return -1;
    auto fe = node.try_as<xaml::FrameworkElement>();
    bool grid = fe && fe.Name() == L"SystemTrayFrameGrid";
    bool icons = false;
    int n = media::VisualTreeHelper::GetChildrenCount(node);
    for (int i = 0; i < n; ++i) {
        auto child = media::VisualTreeHelper::GetChild(node, i);
        if (!grid) {
            int kind = TaskbarKindByTray(child, depth + 1);
            if (kind >= 0) return kind;
            continue;
        }
        auto part = child.try_as<xaml::FrameworkElement>();
        if (!part || part.Visibility() != xaml::Visibility::Visible || part.ActualWidth() <= 1.0 || part.ActualHeight() <= 1.0) continue;
        auto name = part.Name();
        if (name == L"SecondaryClockStack") return 0;
        icons = icons || name == L"ControlCenterButton" || name == L"NotifyIconStack";
    }
    return icons ? 1 : -1;
}

static bool IsMainTaskbarElement(xaml::FrameworkElement const& fe) {
    if (!fe) return false;
    try {
        auto root = fe.XamlRoot();
        if (!root) return true;
        HWND trayHwnd = FindWindowW(L"Shell_TrayWnd", nullptr);
        RECT rc{};
        if (!trayHwnd || !GetWindowRect(trayHwnd, &rc)) return true;
        double scale = static_cast<double>(GetDpiForWindow(trayHwnd)) / 96.0;
        if (scale <= 0.0) return true;
        double winW = static_cast<double>(rc.right - rc.left) / scale;
        double winH = static_cast<double>(rc.bottom - rc.top) / scale;
        auto size = root.Size();
        if (std::abs(size.Width - winW) > 4.0 || std::abs(size.Height - winH) > 4.0) return false;
        if (!FindWindowW(L"Shell_SecondaryTrayWnd", nullptr)) return true;
        // Equal monitors have taskbars of the same size.
        int kind = TaskbarKindByTray(root.Content());
        if (kind >= 0) return kind == 1;
        // Not laid out yet, as on a monitor just plugged in: it is another one if the main taskbar is already known.
        auto apps = g_overlayRootGrid.get();
        auto tray = g_overlayTrayGrid.get();
        return !apps || !tray || apps.XamlRoot() == root || tray.XamlRoot() == root;
    } catch (...) {
    }
    return true;
}

// PuwBar's glass and dock layout only go on the main taskbar. Those of the other monitors keep Windows' own background and
// places: without glass under them their icons would lie bare on the wallpaper.
static bool OnOtherTaskbar(xaml::DependencyObject const& obj) {
    if (!FindWindowW(L"Shell_SecondaryTrayWnd", nullptr)) return false;
    auto fe = obj.try_as<xaml::FrameworkElement>();
    return fe && !IsMainTaskbarElement(fe);
}

// Windows' wait and slide time for the apps' current slide, from the first app (else the last) that is moving.
// False while Windows has laid the icons out but not yet started their slides, so the timing is not known yet.
static constexpr double kDockSlideMs = 333.0; // Windows' icon slide

// Sets the apps' extent along the bar.
static void SetAppsSpan(winrt::Windows::Foundation::Rect& r, bool vertical, float lo, float hi) {
    (vertical ? r.Y : r.X) = lo;
    (vertical ? r.Height : r.Width) = hi - lo;
}

static bool AppsSlideTiming(xaml::UIElement const& first, xaml::UIElement const& last, double& delayMs, double& durMs) {
    ULONGLONG now = GetTickCount64();
    delayMs = 0.0;
    durMs = kDockSlideMs;
    for (auto const& el : {first, last}) {
        SlideHold* h = el ? FindSlideHold(el) : nullptr;
        if (!h) continue;
        if (now < h->animEnd) {
            ULONGLONG start = (std::max)(now, h->heldUntil);
            delayMs = static_cast<double>(start - now);
            durMs = static_cast<double>(h->animEnd - start);
            return true;
        }
        if (h->pendingSince) return false;
    }
    return true;
}

static bool SyncMergedDockShift(GlassConfig const& cfg) {
    auto rootGrid = g_overlayRootGrid.get();
    auto trayGrid = g_overlayTrayGrid.get();
    xaml::DependencyObject taskFrame{nullptr};
    xaml::DependencyObject trayFrame{nullptr};
    try {
        if (rootGrid) taskFrame = media::VisualTreeHelper::GetParent(rootGrid);
    } catch (...) {}
    if (!taskFrame) taskFrame = g_overlayTaskFrame.get();
    try {
        if (trayGrid) trayFrame = media::VisualTreeHelper::GetParent(trayGrid);
    } catch (...) {}
    if (!trayFrame) trayFrame = g_overlayTrayFrame.get();

    bool merged = (cfg.trayLayout & TRAY_MERGED) != 0;
    bool split = (cfg.trayLayout & TRAY_SPLIT) != 0;
    if (!merged) {
        // Back to Windows' own places, sliding like the merge did.
        TaskbarEdge e = GetTaskbarEdge();
        bool vert = (e == TaskbarEdge::Left || e == TaskbarEdge::Right);
        bool c1 = ApplyShiftIfChanged(taskFrame.try_as<xaml::UIElement>(), vert, 0.0, 0.0, kDockSlideMs);
        bool c2 = ApplyShiftIfChanged(trayFrame.try_as<xaml::UIElement>(), vert, 0.0, 0.0, kDockSlideMs);
        return c1 || c2;
    }
    if (!taskFrame || !rootGrid || !trayFrame || !trayGrid) return false;

    HWND trayHwnd = FindWindowW(L"Shell_TrayWnd", nullptr);
    RECT rc{};
    if (!trayHwnd || !GetWindowRect(trayHwnd, &rc)) return false;
    double scale = static_cast<double>(GetDpiForWindow(trayHwnd)) / 96.0;
    if (scale <= 0.0) return false;
    double winW = static_cast<double>(rc.right - rc.left) / scale;
    double winH = static_cast<double>(rc.bottom - rc.top) / scale;
    TaskbarEdge edge = GetTaskbarEdge();
    bool vertical = (edge == TaskbarEdge::Left || edge == TaskbarEdge::Right);
    bool startAligned = IsTaskbarAlignedStart();

    try {
        auto tfUi = taskFrame.try_as<xaml::UIElement>();
        auto trUi = trayFrame.try_as<xaml::UIElement>();
        if (!tfUi || !trUi) return false;

        winrt::Windows::Foundation::Rect appsRect{};
        std::vector<winrt::Windows::Foundation::Rect> extraRects;
        SlideExtents slide{};
        xaml::UIElement firstApp{nullptr}, lastApp{nullptr};
        if (!MeasureAppsBounds(rootGrid, winW, winH, appsRect, extraRects, tfUi, &firstApp, &lastApp, false,
                               &slide)) {
            return false;
        }
        if (slide.valid) {
            // Centre the dock on where the apps end up: their slides would otherwise drag it around frame by frame.
            SetAppsSpan(appsRect, vertical, slide.slotMin, slide.slotMax);
        }
        double trayW = trayGrid.ActualWidth();
        double trayH = trayGrid.ActualHeight();
        if (trayW <= 1.0 || trayH <= 1.0) return false;

        bool trayInsideTask = IsDescendantOf(trayFrame, taskFrame);
        auto trayBaseRef = trayInsideTask ? tfUi : xaml::UIElement{nullptr};
        double baseTrayX = winW - trayW;
        double baseTrayY = winH - trayH;
        try {
            if (auto trayParent = media::VisualTreeHelper::GetParent(trayFrame).try_as<xaml::UIElement>()) {
                auto pPt = trayParent.TransformToVisual(trayBaseRef).TransformPoint(winrt::Windows::Foundation::Point{0.0f, 0.0f});
                auto fOff = trUi.ActualOffset();
                auto gPt = trayGrid.TransformToVisual(trUi).TransformPoint(winrt::Windows::Foundation::Point{0.0f, 0.0f});
                baseTrayX = static_cast<double>(pPt.X) + static_cast<double>(fOff.x) + static_cast<double>(gPt.X);
                baseTrayY = static_cast<double>(pPt.Y) + static_cast<double>(fOff.y) + static_cast<double>(gPt.Y);
            }
        } catch (...) {
        }

        double joinGap = split ? 4.0 : 8.0;
        // Glass drawn past the tray's own extent along the bar: the single pill pads 4 DIP (before sideIn),
        // split pills end 0.5 DIP inside their last child (the thin Show desktop strip included), so the glass is centred, not the grid.
        double trayGlassEnd = (vertical ? trayH : trayW) + 4.0;
        if (split) {
            double lastEnd = -1.0;
            try {
                int n = media::VisualTreeHelper::GetChildrenCount(trayGrid);
                for (int i = 0; i < n; ++i) {
                    auto ch = media::VisualTreeHelper::GetChild(trayGrid, i).try_as<xaml::FrameworkElement>();
                    if (!IsSplitTrayPillChild(ch, vertical) && !IsThinShowDesktop(ch, vertical)) continue;
                    auto b = ch.TransformToVisual(trayGrid).TransformBounds(winrt::Windows::Foundation::Rect{
                        0.0f, 0.0f, static_cast<float>(ch.ActualWidth()), static_cast<float>(ch.ActualHeight())});
                    lastEnd = (std::max)(lastEnd, static_cast<double>(vertical ? b.Y + b.Height : b.X + b.Width));
                }
            } catch (...) {
            }
            if (lastEnd > 0.0) trayGlassEnd = lastEnd - 0.5;
        }
        bool changed = false;
        // Shifts land on whole device pixels: a fractional one draws the icons and text between pixels, blurred.
        auto snap = [scale](double v) { return std::round(v * scale) / scale; };
        // The frames slide to their new places: with the apps' own slide while Windows slides the icons (and wait
        // until it starts them), else over kDockSlideMs (merging, splitting, a tray that changed size).
        auto slideFrames = [&](bool vert, double wantTask, double wantTray) {
            double delayMs = 0.0, durMs = kDockSlideMs;
            if (slide.valid && slide.active && !AppsSlideTiming(firstApp, lastApp, delayMs, durMs)) return false;
            bool moved = ApplyShiftIfChanged(tfUi, vert, wantTask, delayMs, durMs);
            moved |= ApplyShiftIfChanged(trUi, vert, wantTray, delayMs, durMs);
            return moved;
        };
        if (!vertical) {
            double appsW = static_cast<double>(appsRect.Width);
            double baseAppsX = static_cast<double>(appsRect.X);
            double totalW = appsW + joinGap + trayW;
            double glassW = 4.0 + appsW + joinGap + trayGlassEnd;
            double maxLeft = (winW - totalW - 8.0) > 8.0 ? (winW - totalW - 8.0) : 8.0;
            double targetAppsLeft = startAligned
                ? 8.0
                : std::clamp((winW - glassW) * 0.5 + 4.0, 8.0, maxLeft);
            double wantTaskX = snap(targetAppsLeft - baseAppsX);
            double wantTrayX = snap((targetAppsLeft + appsW + joinGap) - (baseTrayX + (trayInsideTask ? wantTaskX : 0.0)));
            changed |= slideFrames(false, wantTaskX, wantTrayX);
        } else {
            double appsH = static_cast<double>(appsRect.Height);
            double baseAppsY = static_cast<double>(appsRect.Y);
            double totalH = appsH + joinGap + trayH;
            double glassH = 4.0 + appsH + joinGap + trayGlassEnd;
            double maxTop = (winH - totalH - 4.0) > 4.0 ? (winH - totalH - 4.0) : 4.0;
            double targetAppsTop = startAligned
                ? 4.0
                : std::floor(std::clamp((winH - glassH) * 0.5 + 4.0, 4.0, maxTop));
            double wantTaskY = snap(targetAppsTop - baseAppsY);
            double wantTrayY = snap((targetAppsTop + appsH + joinGap) - (baseTrayY + (trayInsideTask ? wantTaskY : 0.0)));
            changed |= slideFrames(true, wantTaskY, wantTrayY);
        }
        return changed;
    } catch (...) {
    }
    return false;
}

static void AlignOverflowPopupToChevron() {
    GlassConfig cfg = ReadGlassConfig();
    if (cfg.stop || (cfg.trayLayout & TRAY_MERGED) == 0 || !g_chevronValid.load()) return;
    HWND ov = FindWindowW(L"TopLevelWindowForOverflowXamlIsland", nullptr);
    if (!ov || !IsWindowVisible(ov)) return;
    RECT ovRc{};
    if (!GetWindowRect(ov, &ovRc)) return;
    int ovW = ovRc.right - ovRc.left;
    int ovH = ovRc.bottom - ovRc.top;
    if (ovW <= 8 || ovH <= 8) return;

    HWND tray = FindWindowW(L"Shell_TrayWnd", nullptr);
    HMONITOR mon = MonitorFromWindow(tray ? tray : ov, MONITOR_DEFAULTTONEAREST);
    MONITORINFO mi{sizeof(mi)};
    if (!GetMonitorInfoW(mon, &mi)) return;
    RECT work = mi.rcWork;

    TaskbarEdge edge = GetTaskbarEdge();
    bool vertical = (edge == TaskbarEdge::Left || edge == TaskbarEdge::Right);
    int chevX = g_chevronScreenX.load();
    int chevY = g_chevronScreenY.load();
    int newX = ovRc.left;
    int newY = ovRc.top;
    if (!vertical) {
        int minX = work.left + 8;
        int maxX = (std::max)(minX, static_cast<int>(work.right) - ovW - 8);
        newX = std::clamp(chevX - ovW / 2, minX, maxX);
    } else {
        int minY = work.top + 8;
        int maxY = (std::max)(minY, static_cast<int>(work.bottom) - ovH - 8);
        newY = std::clamp(chevY - ovH / 2, minY, maxY);
    }
    if (std::abs(newX - ovRc.left) > 2 || std::abs(newY - ovRc.top) > 2) {
        SetWindowPos(ov, nullptr, newX, newY, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

// The widgets: circular gradient-arc pills of the current glass beside the taskbar's own, one capsule per widget.
// Single gauges sit in a perfect circle; multi-GPU and multi-disk gauges share one stadium capsule. Their visuals live
// on a canvas of PuwBar's own, like the glass; nothing of Windows moves for them.
enum WidgetStat : size_t { // the numbers puwbar.exe writes (src/widget.rs), a LONG each; -1 while unknown
    kStatCpu, // percent
    kStatRam,
    kStatGpuIgpu,
    kStatGpuDgpu,
    kStatDown, // bytes per second
    kStatUp,
    kStatDiskPct, // total used percent across all fixed drives
    kStatRects = kStatDiskPct + 1, // screen rects [l, t, r, b] for clickable pills: 0=CPU, 1=RAM, 2=NET, 3=GPU, 4=DISK
    kStatCount = kStatRects + 20,
};
static HANDLE g_widgetMap = nullptr;
static volatile LONG* g_widgetStats = nullptr;

enum class GaugeKind { Single, DualNet };
struct WidgetGauge {
    GaugeKind kind = GaugeKind::Single;
    size_t statVal = 0; // CPU/RAM/GPU percent, or disk free MB, or down bytes/s
    size_t statPct = 0; // arc fill percent (for Disk: kStatDiskPct + i; for DualNet: up bytes/s)
    bool isDisk = false;
    bool showArc = true;
    int lastPct = -2;
    int lastPct2 = -2;
    int lastDark = -1;
    double lastFontSz = 0.0;
    controls::Grid root{nullptr};
    shapes::Path track{nullptr};
    shapes::Path active{nullptr};
    shapes::Path track2{nullptr};
    shapes::Path active2{nullptr};
    controls::TextBlock numText{nullptr};
    controls::TextBlock downText{nullptr};
    controls::TextBlock upText{nullptr};
    controls::TextBlock downArrow{nullptr};
    controls::TextBlock upArrow{nullptr};
    controls::TextBlock bottomEl{nullptr};
};
// Classic v1.0.35 horizontal item (used when WIDGET_RING is off).
struct WidgetItem {
    size_t stat = 0; // WidgetStat (or kStatGpuDgpu sentinel for max of iGPU/dGPU)
    std::wstring label; // before the number
    winrt::hstring (*format)(LONG) = nullptr;
    controls::StackPanel root{nullptr};
    controls::TextBlock value{nullptr};
    double width = 0.0;
};
struct WidgetPill {
    uint32_t bit = 0; // WIDGET_*
    std::vector<WidgetGauge> gauges;
    std::vector<WidgetItem> items;
    controls::Grid box{nullptr};
    controls::StackPanel row{nullptr};
    double width = 0.0;
    double left = 0.0; // on g_widgetCanvas, DIP
    bool shown = false;
};
static winrt::weak_ref<controls::Panel> g_widgetHost;
static winrt::weak_ref<xaml::UIElement> g_widgetStart; // the anchor of centred apps
static winrt::Windows::UI::Composition::CompositionPropertySet g_widgetBase{nullptr};
static std::vector<WidgetPill> g_widgetPills; // from the taskbar outwards; the outermost gives way first
static int g_widgetGpuMode = -1; // 1=iGPU, 2=dGPU, 3=both
static int g_widgetCompactStyle = -1; // 0=classic v1.0.35, 1=ring (circle/square), 2=plain no ring
static int g_widgetSide = -1;
static ULONGLONG g_widgetHideUntil = 0;

static constexpr double kWidgetPad = 8.0;
static constexpr double kWidgetItemGap = 6.0;
static constexpr double kWidgetEndPad = 8.0;

static constexpr double kGaugeSize = 37.0;
static constexpr double kGaugeCenter = 18.5;
// Odd 37x37 inside the 41x41 pill leaves an exact 2.0 DIP box margin + 2.0 DIP arc inset = 4.0 px on all sides.
static constexpr double kGaugeCy = 18.5;
static constexpr double kGaugeRadius = 15.2;
static constexpr double kGaugePad = 2.0;
static constexpr double kGaugeGap = 1.0;
static constexpr double kPlainGaugeSize = 39.0;
static constexpr double kPlainGaugePad = 1.0;
static constexpr double kPlainGaugeGap = 1.0;
static constexpr double kArcStart = -132.0;
static constexpr double kArcEnd = 132.0;
static constexpr double kDualTopGap = 8.0;
static constexpr double kWidgetGap = 6.0; // to the taskbar's own pills; the widgets sit closer to each other (PlaceWidgets)
static constexpr ULONGLONG kWidgetMoveMs = 180; // away for this long, or until a running dock slide ends, while they change sides

static winrt::Windows::Foundation::Point GaugePolar(double cx, double cy, double r, double deg) {
    constexpr double kPi = 3.14159265358979323846;
    double rad = (deg - 90.0) * kPi / 180.0;
    return {static_cast<float>(cx + r * std::cos(rad)), static_cast<float>(cy + r * std::sin(rad))};
}

static media::PathGeometry MakeArcGeometry(double cx, double cy, double r, double startDeg, double endDeg, bool cw) {
    media::PathGeometry geo;
    media::PathFigure fig;
    fig.IsClosed(false);
    fig.IsFilled(false);
    fig.StartPoint(GaugePolar(cx, cy, r, startDeg));
    media::ArcSegment seg;
    seg.Point(GaugePolar(cx, cy, r, endDeg));
    seg.Size(winrt::Windows::Foundation::Size{static_cast<float>(r), static_cast<float>(r)});
    seg.SweepDirection(cw ? media::SweepDirection::Clockwise : media::SweepDirection::Counterclockwise);
    seg.IsLargeArc(std::abs(endDeg - startDeg) > 180.0);
    fig.Segments().Append(seg);
    geo.Figures().Append(fig);
    return geo;
}

static media::SolidColorBrush MakeColorBrush(uint8_t a, uint8_t r, uint8_t g, uint8_t b) {
    return media::SolidColorBrush(winrt::Windows::UI::Color{a, r, g, b});
}

static media::LinearGradientBrush MakeGaugeGradientBrush() {
    media::LinearGradientBrush brush;
    brush.MappingMode(media::BrushMappingMode::Absolute);
    brush.StartPoint(winrt::Windows::Foundation::Point{4.0f, 30.0f});
    brush.EndPoint(winrt::Windows::Foundation::Point{33.0f, 24.0f});
    media::GradientStop s0, s1, s2;
    s0.Color(winrt::Windows::UI::Color{255, 0x3d, 0xdc, 0x84});
    s0.Offset(0.0);
    s1.Color(winrt::Windows::UI::Color{255, 0xff, 0xb0, 0x20});
    s1.Offset(0.52);
    s2.Color(winrt::Windows::UI::Color{255, 0xff, 0x4d, 0x6d});
    s2.Offset(1.0);
    brush.GradientStops().Append(s0);
    brush.GradientStops().Append(s1);
    brush.GradientStops().Append(s2);
    return brush;
}

static double NetLogPct(LONG bytesPerSec) {
    if (bytesPerSec <= 0) return 0.0;
    double kb = static_cast<double>(bytesPerSec) / 1024.0;
    double pct = (std::log10(kb + 1.0) / std::log10(500.0 * 1024.0 + 1.0)) * 100.0;
    return std::clamp(pct, 8.0, 100.0);
}

struct NetPairText {
    winrt::hstring down;
    winrt::hstring up;
    winrt::hstring unit;
};

static winrt::hstring FormatCompactOneDecimal(double v) {
    if (v > 0.0 && v < 10.0) {
        long tenths = std::lround(v * 10.0);
        if (tenths % 10 != 0) {
            return winrt::hstring(std::to_wstring(tenths / 10) + L"." + std::to_wstring(tenths % 10));
        }
        return winrt::hstring(std::to_wstring(tenths / 10));
    }
    return winrt::hstring(std::to_wstring(std::lround(v)));
}

static NetPairText FormatNetPair(LONG downBytes, LONG upBytes) {
    if (downBytes < 0 && upBytes < 0) return {L"\u2013", L"\u2013", L"MB/s"};
    double d = downBytes > 0 ? static_cast<double>(downBytes) / (1024.0 * 1024.0) : 0.0;
    double u = upBytes > 0 ? static_cast<double>(upBytes) / (1024.0 * 1024.0) : 0.0;
    double peak = (std::max)(d, u);
    if (peak < 1.0) {
        return {winrt::hstring(std::to_wstring(std::lround(d * 1024.0))),
                winrt::hstring(std::to_wstring(std::lround(u * 1024.0))), L"KB/s"};
    }
    if (peak < 1000.0) {
        return {FormatCompactOneDecimal(d), FormatCompactOneDecimal(u), L"MB/s"};
    }
    return {FormatCompactOneDecimal(d / 1024.0), FormatCompactOneDecimal(u / 1024.0), L"GB/s"};
}

static void ClearWidgets() {
    try {
        if (auto host = g_widgetHost.get(); host && g_widgetCanvas) {
            uint32_t idx = 0;
            if (host.Children().IndexOf(g_widgetCanvas, idx)) host.Children().RemoveAt(idx);
        }
    } catch (...) {
    }
    g_widgetHost = {};
    g_widgetCanvas = nullptr;
    g_widgetFollow = nullptr;
    g_widgetOnTray = false;
    g_widgetStart = {};
    g_widgetBase = nullptr;
    g_widgetPills.clear();
    g_widgetGpuMode = -1;
    g_widgetCompactStyle = -1;
    g_widgetSide = -1;
    g_widgetHideUntil = 0;
    if (g_widgetStats) {
        for (size_t i = 0; i < 20; ++i) g_widgetStats[kStatRects + i] = 0;
        UnmapViewOfFile(const_cast<LONG*>(g_widgetStats));
    }
    if (g_widgetMap) CloseHandle(g_widgetMap);
    g_widgetStats = nullptr;
    g_widgetMap = nullptr;
}

static shapes::Path MakeArcPath(double strokeThickness, media::Brush const& stroke) {
    shapes::Path p;
    p.Width(kGaugeSize);
    p.Height(kGaugeSize);
    p.StrokeThickness(strokeThickness);
    p.StrokeStartLineCap(media::PenLineCap::Round);
    p.StrokeEndLineCap(media::PenLineCap::Round);
    p.Stroke(stroke);
    p.IsHitTestVisible(false);
    return p;
}

static WidgetGauge MakeSingleGauge(size_t statVal, size_t statPct, bool isDisk, wchar_t const* bottomText,
                                   bool bottomIsIcon, wchar_t const* name, bool showArc = true) {
    WidgetGauge g;
    g.kind = GaugeKind::Single;
    g.statVal = statVal;
    g.statPct = statPct;
    g.isDisk = isDisk;
    g.showArc = showArc;
    double boxSz = showArc ? kGaugeSize : kPlainGaugeSize;
    g.root = controls::Grid{};
    g.root.Width((!showArc && isDisk) ? 42.0 : boxSz);
    g.root.Height(boxSz);
    g.root.IsHitTestVisible(false);
    xaml::Automation::AutomationProperties::SetName(g.root, name);

    if (showArc) {
        g.track = MakeArcPath(2.6, MakeColorBrush(46, 255, 255, 255));
        g.track.Data(MakeArcGeometry(kGaugeCenter, kGaugeCy, kGaugeRadius, kArcStart, kArcEnd, true));
        g.root.Children().Append(g.track);

        g.active = MakeArcPath(2.6, isDisk ? media::Brush(MakeColorBrush(255, 0x4c, 0xc2, 0xff))
                                           : media::Brush(MakeGaugeGradientBrush()));
        g.active.Visibility(xaml::Visibility::Collapsed);
        g.root.Children().Append(g.active);
    }

    g.numText = controls::TextBlock{};
    g.numText.IsTextScaleFactorEnabled(false);
    g.numText.HorizontalAlignment(xaml::HorizontalAlignment::Center);
    g.numText.VerticalAlignment(xaml::VerticalAlignment::Center);
    g.numText.Margin(xaml::Thickness{0.0, 0.0, 0.0, showArc ? 3.0 : 8.5});
    g.numText.LineStackingStrategy(xaml::LineStackingStrategy::BlockLineHeight);
    g.numText.LineHeight(showArc ? 12.6 : 13.0);
    g.numText.FontSize(showArc ? 12.2 : 12.5);
    g.numText.FontWeight(winrt::Windows::UI::Text::FontWeights::Bold());
    g.numText.Text(L"\u2013");
    g.root.Children().Append(g.numText);

    g.bottomEl = controls::TextBlock{};
    g.bottomEl.IsTextScaleFactorEnabled(false);
    g.bottomEl.HorizontalAlignment(xaml::HorizontalAlignment::Center);
    g.bottomEl.VerticalAlignment(xaml::VerticalAlignment::Bottom);
    g.bottomEl.Margin(xaml::Thickness{0.0, 0.0, 0.0, showArc ? 2.0 : (bottomIsIcon ? 3.5 : 3.2)});
    if (bottomIsIcon) {
        double iconSz = showArc ? 9.5 : 11.5;
        g.bottomEl.LineStackingStrategy(xaml::LineStackingStrategy::BlockLineHeight);
        g.bottomEl.LineHeight(iconSz);
        g.bottomEl.FontFamily(media::FontFamily(L"Segoe Fluent Icons"));
        g.bottomEl.FontSize(iconSz);
    } else {
        // Letters keep the font's own line height: a smaller line box cut the feet off "iGPU" and "dGPU".
        std::wstring lbl(bottomText ? bottomText : L"");
        double fontSz = showArc ? (lbl.size() >= 4 ? 6.8 : (lbl.size() == 3 ? 7.2 : 7.8)) : (lbl.size() >= 4 ? 7.4 : 8.2);
        g.bottomEl.FontSize(fontSz);
        g.bottomEl.FontWeight(winrt::Windows::UI::Text::FontWeights::Bold());
    }
    g.bottomEl.Text(bottomText ? bottomText : L"");
    g.root.Children().Append(g.bottomEl);
    return g;
}

static WidgetGauge MakeDualNetGauge(bool showArcs = true) {
    WidgetGauge g;
    g.kind = GaugeKind::DualNet;
    g.statVal = kStatDown;
    g.statPct = kStatUp;
    g.showArc = showArcs;
    double boxSz = showArcs ? kGaugeSize : kPlainGaugeSize;
    g.root = controls::Grid{};
    g.root.Width(boxSz);
    g.root.Height(boxSz);
    g.root.IsHitTestVisible(false);
    xaml::Automation::AutomationProperties::SetName(g.root, L"Network");

    auto downBrush = MakeColorBrush(255, 0x38, 0xbd, 0xf8);
    auto upBrush = MakeColorBrush(255, 0xa7, 0x8b, 0xfa);
    auto trackBrush = MakeColorBrush(46, 255, 255, 255);

    if (showArcs) {
        g.track = MakeArcPath(2.6, trackBrush);
        g.track.Data(MakeArcGeometry(kGaugeCenter, kGaugeCy, kGaugeRadius, kArcStart, -kDualTopGap, true));
        g.root.Children().Append(g.track);

        g.active = MakeArcPath(2.6, downBrush);
        g.active.Visibility(xaml::Visibility::Collapsed);
        g.root.Children().Append(g.active);

        g.track2 = MakeArcPath(2.6, trackBrush);
        g.track2.Data(MakeArcGeometry(kGaugeCenter, kGaugeCy, kGaugeRadius, kArcEnd, kDualTopGap, false));
        g.root.Children().Append(g.track2);

        g.active2 = MakeArcPath(2.6, upBrush);
        g.active2.Visibility(xaml::Visibility::Collapsed);
        g.root.Children().Append(g.active2);
    }

    controls::StackPanel center;
    center.Orientation(controls::Orientation::Vertical);
    center.HorizontalAlignment(xaml::HorizontalAlignment::Center);
    center.VerticalAlignment(xaml::VerticalAlignment::Center);
    center.Margin(xaml::Thickness{0.0, 0.0, 0.0, showArcs ? 4.8 : 8.5});
    center.Spacing(showArcs ? 0.6 : 1.0);

    auto makeNetRow = [&](wchar_t const* arrowGlyph, media::SolidColorBrush const& brush,
                          controls::TextBlock& arrowOut, controls::TextBlock& valOut) {
        controls::StackPanel row;
        row.Orientation(controls::Orientation::Horizontal);
        row.HorizontalAlignment(xaml::HorizontalAlignment::Center);
        row.VerticalAlignment(xaml::VerticalAlignment::Center);
        row.Spacing(1.5);

        arrowOut = controls::TextBlock{};
        arrowOut.IsTextScaleFactorEnabled(false);
        arrowOut.VerticalAlignment(xaml::VerticalAlignment::Center);
        arrowOut.FontSize(showArcs ? 5.8 : 7.0);
        arrowOut.Foreground(brush);
        arrowOut.Text(arrowGlyph);
        row.Children().Append(arrowOut);

        valOut = controls::TextBlock{};
        valOut.IsTextScaleFactorEnabled(false);
        valOut.VerticalAlignment(xaml::VerticalAlignment::Center);
        valOut.LineStackingStrategy(xaml::LineStackingStrategy::BlockLineHeight);
        valOut.LineHeight(showArcs ? 8.8 : 10.2);
        valOut.FontWeight(winrt::Windows::UI::Text::FontWeights::Bold());
        valOut.FontSize(showArcs ? 8.4 : 9.8);
        valOut.Foreground(brush);
        valOut.Text(L"\u2013");
        row.Children().Append(valOut);
        center.Children().Append(row);
    };

    makeNetRow(L"\u25BC", downBrush, g.downArrow, g.downText);
    makeNetRow(L"\u25B2", upBrush, g.upArrow, g.upText);

    g.root.Children().Append(center);

    g.bottomEl = controls::TextBlock{};
    g.bottomEl.IsTextScaleFactorEnabled(false);
    g.bottomEl.HorizontalAlignment(xaml::HorizontalAlignment::Center);
    g.bottomEl.VerticalAlignment(xaml::VerticalAlignment::Bottom);
    g.bottomEl.Margin(xaml::Thickness{0.0, 0.0, 0.0, showArcs ? 2.0 : 2.6});
    g.bottomEl.FontSize(showArcs ? 6.6 : 7.6);
    g.bottomEl.FontWeight(winrt::Windows::UI::Text::FontWeights::Bold());
    g.bottomEl.Text(L"MB/s");
    g.root.Children().Append(g.bottomEl);
    return g;
}

static winrt::hstring PercentText(LONG percent) {
    if (percent < 0) return L"\u2013";
    return winrt::hstring(std::to_wstring((std::min)(percent, 100L)) + L"%");
}

// `v` counts units[unit]; at most three digits come out, and a decimal only in a larger unit.
static winrt::hstring SizeText(double v, size_t unit) {
    static constexpr wchar_t const* units[] = {L" KB", L" MB", L" GB", L" TB"};
    if (v < 0.0) return L"\u2013";
    bool whole = v < 999.5;
    for (; v >= 999.5 && unit + 1 < ARRAYSIZE(units); ++unit) v /= 1024.0;
    if (whole || v >= 9.95) return winrt::hstring(std::to_wstring(std::lround(v)) + units[unit]);
    wchar_t point[4] = L".";
    GetLocaleInfoEx(LOCALE_NAME_USER_DEFAULT, LOCALE_SDECIMAL, point, ARRAYSIZE(point));
    long tenths = std::lround(v * 10.0);
    return winrt::hstring(std::to_wstring(tenths / 10) + point + std::to_wstring(tenths % 10) + units[unit]);
}

static winrt::hstring RateText(LONG bytes) { return SizeText(bytes / 1024.0, 0); }

static WidgetItem MakeWidgetItem(size_t stat, winrt::hstring (*format)(LONG), wchar_t const* icon, double iconSize,
                                 wchar_t const* name, wchar_t const* longest, std::wstring const& label = {},
                                 double fontSize = 12.0) {
    WidgetItem it;
    it.stat = stat;
    it.label = label;
    it.format = format;
    it.root = controls::StackPanel{};
    it.root.Orientation(controls::Orientation::Horizontal);
    auto add = [&](controls::TextBlock const& t) {
        t.IsTextScaleFactorEnabled(false);
        t.VerticalAlignment(xaml::VerticalAlignment::Center);
        t.Measure(winrt::Windows::Foundation::Size{1000.0f, 1000.0f});
        it.width += std::ceil(t.DesiredSize().Width);
        it.root.Children().Append(t);
    };
    if (icon) {
        controls::TextBlock glyph;
        glyph.FontFamily(media::FontFamily(L"Segoe Fluent Icons"));
        glyph.FontSize(iconSize);
        glyph.Text(icon);
        glyph.Margin(xaml::Thickness{0.0, 0.0, 4.0, 0.0});
        xaml::Automation::AutomationProperties::SetName(glyph, name);
        add(glyph);
    }
    it.value = controls::TextBlock{};
    it.value.FontSize(fontSize); // as the taskbar clock (11.0 for 2-line classic network)
    it.value.TextAlignment(xaml::TextAlignment::Center);
    it.value.Text(label + longest);
    add(it.value);
    it.value.Width(std::ceil(it.value.DesiredSize().Width));
    return it;
}

static void SetWidgetItems(WidgetPill& pill, std::vector<WidgetItem> items) {
    pill.row.Children().Clear();
    pill.width = kWidgetPad + kWidgetEndPad + kWidgetItemGap * (items.size() - 1);
    for (auto const& it : items) {
        pill.row.Children().Append(it.root);
        pill.width += it.width;
    }
    pill.items = std::move(items);
}

static void SetWidgetNetClassic(WidgetPill& pill, WidgetItem down, WidgetItem up) {
    pill.row.Children().Clear();
    controls::StackPanel col;
    col.Orientation(controls::Orientation::Vertical);
    col.VerticalAlignment(xaml::VerticalAlignment::Center);
    col.Spacing(0.0);
    col.Children().Append(down.root);
    col.Children().Append(up.root);
    pill.row.Children().Append(col);
    pill.width = kWidgetPad + kWidgetEndPad + (std::max)(down.width, up.width);
    pill.items = {std::move(down), std::move(up)};
}

static void SetWidgetGauges(WidgetPill& pill, std::vector<WidgetGauge> gauges) {
    pill.row.Children().Clear();
    size_t n = gauges.size();
    bool arc = !gauges.empty() && gauges[0].showArc;
    double pad = arc ? kGaugePad : kPlainGaugePad;
    double gap = arc ? kGaugeGap : kPlainGaugeGap;
    double totalW = 0.0;
    for (auto const& g : gauges) {
        totalW += g.root.Width();
        pill.row.Children().Append(g.root);
    }
    pill.width = (n <= 1) ? (std::max)(40.0, totalW + pad) : (pad * 2.0 + totalW + (n - 1) * gap);
    pill.gauges = std::move(gauges);
}

static bool EnsureWidgets(int mode) {
    auto host = g_overlayRootGrid.get().try_as<controls::Panel>();
    if (!host) return false;
    if (g_widgetCanvas && g_widgetHost.get() == host && g_widgetCompactStyle == mode) return true;
    bool compactStyle = mode != 0;
    bool showArc = mode == 1;
    ClearWidgets();
    controls::Canvas canvas;
    canvas.IsHitTestVisible(false);
    controls::Grid::SetRowSpan(canvas, 64);
    controls::Grid::SetColumnSpan(canvas, 64);
    media::TranslateTransform follow;
    canvas.RenderTransform(follow);
    // Memory is the nearest, so the two read processor, memory before centred apps.
    std::vector<WidgetPill> pills{{WIDGET_RAM}, {WIDGET_CPU}, {WIDGET_NET}, {WIDGET_GPU}, {WIDGET_DISK}};
    for (auto& pill : pills) {
        pill.box = controls::Grid{};
        pill.box.IsHitTestVisible(false);
        pill.box.Visibility(xaml::Visibility::Collapsed);
        pill.row = controls::StackPanel{};
        pill.row.Orientation(controls::Orientation::Horizontal);
        if (compactStyle) {
            pill.row.HorizontalAlignment(xaml::HorizontalAlignment::Center);
            pill.row.VerticalAlignment(xaml::VerticalAlignment::Center);
            pill.row.Spacing(showArc ? kGaugeGap : kPlainGaugeGap);
        } else {
            pill.row.HorizontalAlignment(xaml::HorizontalAlignment::Center);
            pill.row.VerticalAlignment(xaml::VerticalAlignment::Center);
            pill.row.Padding(xaml::Thickness{0.0, 0.0, 0.0, 0.0});
            pill.row.Spacing(kWidgetItemGap);
        }
        pill.box.Children().Append(pill.row);
        canvas.Children().Append(pill.box);
    }
    if (compactStyle) {
        std::vector<WidgetGauge> ramGauges, cpuGauges, netGauges, gpuGauges, diskGauges;
        ramGauges.push_back(MakeSingleGauge(kStatRam, kStatRam, false, L"RAM", false, L"RAM", showArc));
        cpuGauges.push_back(MakeSingleGauge(kStatCpu, kStatCpu, false, L"CPU", false, L"CPU", showArc));
        netGauges.push_back(MakeDualNetGauge(showArc));
        gpuGauges.push_back(MakeSingleGauge(kStatGpuDgpu, kStatGpuDgpu, false, L"\uF211", true, L"GPU", showArc));
        diskGauges.push_back(MakeSingleGauge(kStatDiskPct, kStatDiskPct, true, L"DISK", false, L"DISK", showArc));
        SetWidgetGauges(pills[0], std::move(ramGauges));
        SetWidgetGauges(pills[1], std::move(cpuGauges));
        SetWidgetGauges(pills[2], std::move(netGauges));
        SetWidgetGauges(pills[3], std::move(gpuGauges));
        SetWidgetGauges(pills[4], std::move(diskGauges));
    } else {
        // 16 is the size of the tray icons.
        SetWidgetItems(pills[0], {MakeWidgetItem(kStatRam, PercentText, L"\uEEA0", 16.0, L"RAM", L"100%")});
        SetWidgetItems(pills[1], {MakeWidgetItem(kStatCpu, PercentText, L"\uEEA1", 16.0, L"CPU", L"100%")});
        SetWidgetNetClassic(
            pills[2],
            MakeWidgetItem(kStatDown, RateText, L"\uE74B", 10.0, L"Download", L"999 KB", {}, 11.0),
            MakeWidgetItem(kStatUp, RateText, L"\uE74A", 10.0, L"Upload", L"999 KB", {}, 11.0));
        SetWidgetItems(pills[3], {MakeWidgetItem(kStatGpuDgpu, PercentText, L"\uF211", 16.0, L"GPU", L"100%")});
        SetWidgetItems(pills[4], {MakeWidgetItem(kStatDiskPct, PercentText, L"\uEDA2", 16.0, L"Disk", L"100%")});
    }
    // Above the glass, which is the first child, and under everything of Windows.
    uint32_t at = 0;
    if (g_nativePillCanvas && host.Children().IndexOf(g_nativePillCanvas, at)) ++at;
    host.Children().InsertAt(at, canvas);
    g_widgetHost = winrt::make_weak(host);
    g_widgetCanvas = canvas;
    g_widgetFollow = follow;
    g_widgetPills = std::move(pills);
    g_widgetCompactStyle = mode;
    return true;
}

// Where each widget pill starts along a horizontal bar (root DIP), or a negative number when it does not show; worked out
// from where the glass ends up once every slide is over. Centred apps: just before them. Apps at the start: before the tray, or after
// it when it is merged with them.
static std::vector<double> PlaceWidgets(GlassConfig const& cfg, double scale, double winW, double pillH,
                                        double appsLeft, double appsRight, double trayLeft, double trayRight,
                                        std::vector<winrt::Windows::Foundation::Rect> const& extras) {
    std::vector<double> at(g_widgetPills.size(), -1.0);
    bool merged = (cfg.trayLayout & TRAY_MERGED) != 0;
    bool start = IsTaskbarAlignedStart();
    if (start && trayRight <= trayLeft) return at;
    int side = !start ? 0 : (merged ? 2 : 1);
    ULONGLONG now = GetTickCount64();
    if (side != g_widgetSide) {
        if (g_widgetSide >= 0) g_widgetHideUntil = (std::max)(now + kWidgetMoveMs, g_shiftSlideUntil);
        g_widgetSide = side;
    }
    if (now < g_widgetHideUntil) return at;
    double gap = (cfg.trayLayout == (TRAY_MERGED | TRAY_SPLIT)) ? 3.0 : kWidgetGap;
    double lo = 2.0, hi = winW - 2.0;
    if (side == 0) {
        hi = appsLeft - gap;
    } else if (side == 1) {
        lo = appsRight + kWidgetGap;
        hi = trayLeft - gap;
    } else {
        lo = trayRight + gap;
    }
    // Windows' own Widgets button keeps its place.
    for (auto const& e : extras) {
        double from = e.X, to = e.X + e.Width;
        if (to <= lo || from >= hi) continue;
        if ((from + to) < (lo + hi)) {
            lo = to + kWidgetGap;
        } else {
            hi = from - kWidgetGap;
        }
    }
    // Only a hairline parts the widgets, so everything here is in whole pixels: rounding must not close it.
    lo = std::round(lo * scale) / scale;
    hi = std::round(hi * scale) / scale;
    double hairline = (std::max)(1.0, std::round(scale)) / scale;
    bool compactStyle = (cfg.widgets & WIDGET_COMPACT) != 0;
    for (size_t i = 0; i < at.size(); ++i) {
        auto& pill = g_widgetPills[i];
        bool empty = compactStyle ? pill.gauges.empty() : pill.items.empty();
        if (!(cfg.widgets & pill.bit) || empty) continue;
        double w = (compactStyle && pill.gauges.size() == 1) ? pillH : pill.width;
        w = std::ceil(w * scale - 0.01) / scale;
        pill.width = w;
        // A little more room is asked for to come back than to stay, so it does not flicker at the limit.
        if (hi - lo < w + (pill.shown ? 0.0 : 8.0)) break;
        if (side == 2) {
            at[i] = lo;
            lo += w + hairline;
        } else {
            at[i] = hi - w;
            hi -= w + hairline;
        }
    }
    return at;
}

// Ties the widgets' layer to the Start button: Windows slides that through its visual Offset, and the layer goes along by
// the distance still to travel, never further left of its final place than maxLeft, like the apps' glass (BindPillEdges).
static void AnchorWidgets(xaml::UIElement const& start, float maxLeft) {
    try {
        float startX = 0.0f;
        bool on = start && FinalPosInParent(start, startX);
        if (on && g_widgetBase && g_widgetStart.get() == start) {
            g_widgetBase.InsertScalar(L"startX", startX);
            g_widgetBase.InsertScalar(L"maxLeft", maxLeft);
            return;
        }
        if (!on && !g_widgetBase) return;
        xaml::Hosting::ElementCompositionPreview::SetIsTranslationEnabled(g_widgetCanvas, true);
        auto layer = xaml::Hosting::ElementCompositionPreview::GetElementVisual(g_widgetCanvas);
        layer.StopAnimation(L"Translation.X");
        g_widgetStart = {};
        g_widgetBase = nullptr;
        if (!on) {
            g_widgetCanvas.Translation(num::float3{0.0f, 0.0f, 0.0f});
            return;
        }
        auto base = layer.Compositor().CreatePropertySet();
        base.InsertScalar(L"startX", startX);
        base.InsertScalar(L"maxLeft", maxLeft);
        auto move = layer.Compositor().CreateExpressionAnimation(L"Min(start.Offset.X - base.startX, base.maxLeft)");
        move.SetReferenceParameter(L"start", xaml::Hosting::ElementCompositionPreview::GetElementVisual(start));
        move.SetReferenceParameter(L"base", base);
        layer.StartAnimation(L"Translation.X", move);
        g_widgetStart = winrt::make_weak(start);
        g_widgetBase = base;
    } catch (...) {
    }
}

static LONG WidgetValue(size_t stat) {
    return g_widgetStats ? g_widgetStats[stat] : -1;
}

// Switches the GPU pill between 1 circular gauge (single GPU with icon) and 2 gauges (iGPU + dGPU in one capsule).
static void SyncWidgetGpus() {
    if (g_widgetPills.size() < 4) return;
    bool hasI = WidgetValue(kStatGpuIgpu) >= 0;
    bool hasD = WidgetValue(kStatGpuDgpu) >= 0;
    int mode = (hasI ? 1 : 0) | (hasD ? 2 : 0);
    if (mode == 0 || mode == g_widgetGpuMode) return;
    g_widgetGpuMode = mode;
    bool showArc = g_widgetCompactStyle == 1;
    std::vector<WidgetGauge> gauges;
    if (mode == 3) {
        gauges.push_back(MakeSingleGauge(kStatGpuIgpu, kStatGpuIgpu, false, L"iGPU", false, L"iGPU", showArc));
        gauges.push_back(MakeSingleGauge(kStatGpuDgpu, kStatGpuDgpu, false, L"dGPU", false, L"dGPU", showArc));
    } else if (mode == 1) {
        gauges.push_back(MakeSingleGauge(kStatGpuIgpu, kStatGpuIgpu, false, L"\uF211", true, L"GPU", showArc));
    } else {
        gauges.push_back(MakeSingleGauge(kStatGpuDgpu, kStatGpuDgpu, false, L"\uF211", true, L"GPU", showArc));
    }
    SetWidgetGauges(g_widgetPills[3], std::move(gauges));
}

static bool NeedsDouble(double cur, double want) {
    return std::isnan(cur) || std::abs(cur - want) > 0.01;
}

// Updates numbers, arc fills and theme brushes on a widget pill, or hides it when it does not show.
static void SyncWidgetPill(WidgetPill& pill, xaml::ElementTheme theme, double top, double height) {
    auto want = pill.shown ? xaml::Visibility::Visible : xaml::Visibility::Collapsed;
    if (pill.box.Visibility() != want) pill.box.Visibility(want);
    if (!pill.shown) return;
    if (pill.box.RequestedTheme() != theme) pill.box.RequestedTheme(theme);

    if (g_widgetCompactStyle == 0) {
        for (auto const& it : pill.items) {
            LONG val = (pill.bit == WIDGET_GPU)
                ? (std::max)(WidgetValue(kStatGpuIgpu), WidgetValue(kStatGpuDgpu))
                : WidgetValue(it.stat);
            auto text = it.label + it.format(val);
            if (it.value.Text() != text) it.value.Text(text);
        }
        if (NeedsDouble(controls::Canvas::GetLeft(pill.box), pill.left)) controls::Canvas::SetLeft(pill.box, pill.left);
        if (NeedsDouble(controls::Canvas::GetTop(pill.box), top)) controls::Canvas::SetTop(pill.box, top);
        if (NeedsDouble(pill.box.Width(), pill.width)) pill.box.Width(pill.width);
        if (NeedsDouble(pill.box.Height(), height)) pill.box.Height(height);
        return;
    }

    int darkInt = (theme == xaml::ElementTheme::Dark) ? 1 : 0;
    media::SolidColorBrush trackBrush{nullptr}, textBrush{nullptr}, subBrush{nullptr};
    bool needTheme = false;
    for (auto const& g : pill.gauges) {
        if (g.lastDark != darkInt) {
            needTheme = true;
            break;
        }
    }
    if (needTheme) {
        trackBrush = darkInt ? MakeColorBrush(46, 255, 255, 255) : MakeColorBrush(38, 15, 23, 42);
        textBrush = darkInt ? MakeColorBrush(255, 244, 246, 250) : MakeColorBrush(255, 17, 24, 39);
        subBrush = darkInt ? MakeColorBrush(178, 255, 255, 255) : MakeColorBrush(165, 15, 23, 42);
    }

    for (auto& g : pill.gauges) {
        bool themeChanged = g.lastDark != darkInt;
        if (themeChanged) {
            g.lastDark = darkInt;
            if (g.track) g.track.Stroke(trackBrush);
            g.bottomEl.Foreground(subBrush);
        }
        if (g.kind == GaugeKind::Single) {
            LONG val = WidgetValue(g.statVal);
            LONG pctRaw = WidgetValue(g.statPct);
            int pct = pctRaw < 0 ? 0 : static_cast<int>(std::clamp(pctRaw, 0L, 100L));
            winrt::hstring numStr;
            if (val < 0) {
                numStr = L"\u2013";
            } else {
                auto n = std::to_wstring((std::min)(val, 100L));
                numStr = g.showArc ? winrt::hstring(n) : winrt::hstring(n + L"%");
            }
            size_t numLen = numStr.size();
            double numSz, numLh;
            if (g.showArc) {
                numSz = numLen >= 4 ? 9.2 : (numLen == 3 ? 10.4 : 12.2);
                numLh = numLen >= 4 ? 9.8 : (numLen == 3 ? 11.0 : 12.6);
            } else {
                numSz = numLen >= 5 ? 9.4 : (numLen == 4 ? 10.6 : 12.2);
                numLh = numSz + 0.6;
            }
            if (g.numText.Text() != numStr) g.numText.Text(numStr);
            if (g.lastFontSz != numSz) {
                g.lastFontSz = numSz;
                g.numText.FontSize(numSz);
                g.numText.LineHeight(numLh);
            }
            if (themeChanged) g.numText.Foreground(textBrush);
            if (g.showArc && pct != g.lastPct) {
                g.lastPct = pct;
                if (pct <= 0) {
                    g.active.Visibility(xaml::Visibility::Collapsed);
                } else {
                    double endDeg = kArcStart + (kArcEnd - kArcStart) * (static_cast<double>(pct) / 100.0);
                    g.active.Data(MakeArcGeometry(kGaugeCenter, kGaugeCy, kGaugeRadius, kArcStart, endDeg, true));
                    g.active.Visibility(xaml::Visibility::Visible);
                }
            }
        } else {
            LONG down = WidgetValue(g.statVal);
            LONG up = WidgetValue(g.statPct);
            auto pair = FormatNetPair(down, up);
            size_t maxLen = (std::max)(pair.down.size(), pair.up.size());
            double sz = g.showArc
                ? (maxLen <= 2 ? 8.4 : (maxLen == 3 ? 7.6 : 6.8))
                : (maxLen <= 2 ? 9.8 : (maxLen == 3 ? 8.8 : 7.8));
            double lh = sz + 0.4;
            if (g.downText.Text() != pair.down) g.downText.Text(pair.down);
            if (g.upText.Text() != pair.up) g.upText.Text(pair.up);
            if (g.bottomEl.Text() != pair.unit) g.bottomEl.Text(pair.unit);
            if (g.lastFontSz != sz) {
                g.lastFontSz = sz;
                g.downText.FontSize(sz);
                g.downText.LineHeight(lh);
                g.upText.FontSize(sz);
                g.upText.LineHeight(lh);
            }
            if (g.showArc) {
                if (themeChanged) g.track2.Stroke(trackBrush);
                int dPct = static_cast<int>(std::lround(NetLogPct(down)));
                int uPct = static_cast<int>(std::lround(NetLogPct(up)));
                if (dPct != g.lastPct) {
                    g.lastPct = dPct;
                    if (dPct <= 0) {
                        g.active.Visibility(xaml::Visibility::Collapsed);
                    } else {
                        double dEnd = kArcStart + (-kDualTopGap - kArcStart) * (static_cast<double>(dPct) / 100.0);
                        g.active.Data(MakeArcGeometry(kGaugeCenter, kGaugeCy, kGaugeRadius, kArcStart, dEnd, true));
                        g.active.Visibility(xaml::Visibility::Visible);
                    }
                }
                if (uPct != g.lastPct2) {
                    g.lastPct2 = uPct;
                    if (uPct <= 0) {
                        g.active2.Visibility(xaml::Visibility::Collapsed);
                    } else {
                        double uEnd = kArcEnd - (kArcEnd - kDualTopGap) * (static_cast<double>(uPct) / 100.0);
                        g.active2.Data(MakeArcGeometry(kGaugeCenter, kGaugeCy, kGaugeRadius, kArcEnd, uEnd, false));
                        g.active2.Visibility(xaml::Visibility::Visible);
                    }
                }
            }
        }
    }
    if (NeedsDouble(controls::Canvas::GetLeft(pill.box), pill.left)) controls::Canvas::SetLeft(pill.box, pill.left);
    if (NeedsDouble(controls::Canvas::GetTop(pill.box), top)) controls::Canvas::SetTop(pill.box, top);
    if (NeedsDouble(pill.box.Width(), pill.width)) pill.box.Width(pill.width);
    if (NeedsDouble(pill.box.Height(), height)) pill.box.Height(height);
}

static void OpenWidgetStats() {
    if (g_widgetStats) return;
    g_widgetMap = OpenFileMappingW(FILE_MAP_READ | FILE_MAP_WRITE, FALSE, L"Local\\PuwBar.Stats");
    if (!g_widgetMap) return;
    g_widgetStats = static_cast<LONG*>(MapViewOfFile(g_widgetMap, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, kStatCount * sizeof(LONG)));
    if (!g_widgetStats) {
        CloseHandle(g_widgetMap);
        g_widgetMap = nullptr;
    }
}

// Measures real visible button & tray bounds on the main taskbar and hands them to puwbar.exe. UI thread only.
static void PublishLiquidPills() {
    ReleaseHeldBackgrounds();
    if (IsAuxiliaryHostProcess() || g_liquidBatching) return;
    GlassConfig cfg = ReadGlassConfig();
    bool shiftChanged = (!cfg.stop && SyncMergedDockShift(cfg));
    if (shiftChanged) {
        {
            std::lock_guard<std::mutex> lock(g_liquidMutex);
            g_liquidPublishedParams = false;
        }
        ScheduleLiquidPublish(2);
    }
    {
        std::lock_guard<std::mutex> lock(g_liquidMutex);
        float newTint = ComputeGlassDarkAlpha(cfg, true);
        float newBlur = static_cast<float>(cfg.taskbarBlur);
        uint32_t newStyle = static_cast<uint32_t>(cfg.style);
        uint32_t newDark = IsEffectiveDark(cfg, true) ? 1u : 0u;
        if (g_liquidTint != newTint || g_liquidBlur != newBlur || g_liquidStyle != newStyle || g_liquidDark != newDark) {
            g_liquidTint = newTint;
            g_liquidBlur = newBlur;
            g_liquidStyle = newStyle;
            g_liquidDark = newDark;
            g_liquidPublishedParams = false;
        }
    }
    bool overlay = UsesOverlayPills(cfg.style);
    if (g_widgetCanvas && (cfg.stop || !(cfg.widgets & WIDGET_ITEMS))) ClearWidgets();
    if (cfg.stop || !overlay) {
        ClearNativePillOverlay();
        ClearOtherTaskbarPills();
        bool needClear = false;
        {
            std::lock_guard<std::mutex> lock(g_liquidMutex);
            needClear = !g_liquidLast.empty() || g_liquidDdaExcluded || g_liquidD3dActive;
            g_liquidLast.clear();
            g_liquidPublishedParams = false;
        }
        if (needClear) {
            g_liquidD3dActive = false;
            SetTaskbarDdaExcluded(false);
            WriteLiquidShared({});
        }
        if (cfg.stop || !(cfg.widgets & WIDGET_ITEMS)) return;
    }
    // The other monitors' taskbars are published here, on the same thread; everything below is the main one's.
    SyncOtherTaskbars(cfg);
    auto rootGrid = g_overlayRootGrid.get();
    auto trayGrid = g_overlayTrayGrid.get();
    if (!rootGrid && !trayGrid) return;

    HWND tray = FindWindowW(L"Shell_TrayWnd", nullptr);
    RECT rc{};
    if (!tray || !GetWindowRect(tray, &rc)) return;
    double scale = static_cast<double>(GetDpiForWindow(tray)) / 96.0;
    if (scale <= 0.0) return;
    double winW = (rc.right - rc.left) / scale;
    double winH = (rc.bottom - rc.top) / scale;
    TaskbarEdge edge = GetTaskbarEdge();
    bool vertical = (edge == TaskbarEdge::Left || edge == TaskbarEdge::Right);
    double topIn = (edge == TaskbarEdge::Top ? 4.0 : 3.0);
    double botIn = (edge == TaskbarEdge::Top ? 2.0 : 4.0);
    float radiusPx = static_cast<float>(PillRadius(cfg.style) * scale);
    UpdateGlassHitClips(vertical, winW, winH, topIn, botIn);

    auto isMainRoot = [&](xaml::FrameworkElement const& fe) -> bool {
        if (!fe) return false;
        try {
            if (fe.Visibility() != xaml::Visibility::Visible) return false;
            if (auto root = fe.XamlRoot()) {
                auto size = root.Size();
                return std::abs(size.Width - winW) <= 2.0 && std::abs(size.Height - winH) <= 2.0;
            }
        } catch (...) {
        }
        return false;
    };

    // Every single pill's left and right edges come in by the same amount, so the glass stays centred (SyncMergedDockShift).
    double sideIn = vertical ? 0.0 : 2.0;
    auto makeRawDipPill = [&](double x0, double y0, double x1, double y1) -> LiquidPillRect {
        return LiquidPillRect{
            static_cast<float>(std::round(x0 * scale)),
            static_cast<float>(std::round(y0 * scale)),
            static_cast<float>(std::round((x1 - x0) * scale)),
            static_cast<float>(std::round((y1 - y0) * scale)),
            radiusPx};
    };
    auto makeDipPill = [&](double x0, double y0, double x1, double y1) -> LiquidPillRect {
        return makeRawDipPill(x0 + sideIn, y0, x1 - sideIn, y1);
    };

    std::vector<LiquidPillRect> rects;
    bool hasAppsPill = false;
    double appsX0 = 0.0, appsY0 = 0.0, appsX1 = 0.0, appsY1 = 0.0;
    std::vector<winrt::Windows::Foundation::Rect> extraRects;

    xaml::UIElement firstAppEl{nullptr};
    xaml::UIElement lastAppEl{nullptr};
    SlideExtents slide{};
    double appsToGo = 0.0; // how far the left end of the apps' glass still is from its final place
    if (rootGrid && isMainRoot(rootGrid)) {
        winrt::Windows::Foundation::Rect appsRect{};
        bool d3d = UsesD3dOverlay(cfg.style);
        if (MeasureAppsBounds(rootGrid, winW, winH, appsRect, extraRects, nullptr, &firstAppEl, &lastAppEl,
                              d3d, &slide)) {
            if (d3d && slide.valid) appsToGo = appsRect.X - slide.finalMin;
            if (!d3d && slide.valid) {
                // Native pills sit at the final position; their composition binding draws the slide (BindPillEdges).
                SetAppsSpan(appsRect, vertical, slide.finalMin, slide.finalMax);
            }
            if (!vertical) {
                appsX0 = (std::max)(2.0, static_cast<double>(appsRect.X) - 4.0);
                appsX1 = (std::min)(winW - 2.0, static_cast<double>(appsRect.X + appsRect.Width) + 4.0);
                appsY0 = topIn;
                appsY1 = (std::max)(appsY0 + 8.0, winH - botIn);
            } else {
                appsX0 = 2.0;
                appsX1 = (std::max)(appsX0 + 8.0, winW - 2.0);
                appsY0 = (std::max)(2.0, static_cast<double>(appsRect.Y) - 4.0);
                appsY1 = (std::min)(winH - 2.0, static_cast<double>(appsRect.Y + appsRect.Height) + 4.0);
            }
            if (appsX1 - appsX0 > 4.0 && appsY1 - appsY0 > 4.0) {
                hasAppsPill = true;
            }
        }
    }

    bool merged = (cfg.trayLayout & TRAY_MERGED) != 0;
    bool split = (cfg.trayLayout & TRAY_SPLIT) != 0;
    bool hasTraySingle = false;
    double trayX0 = 0.0, trayY0 = 0.0, trayX1 = 0.0, trayY1 = 0.0;
    std::vector<LiquidPillRect> splitTrayPills;

    if (trayGrid && isMainRoot(trayGrid)) {
        try {
            double tw = trayGrid.ActualWidth();
            double th = trayGrid.ActualHeight();
            if (tw > 2.0 && th > 2.0) {
                if (!split) {
                    auto tb = LiveBoundsToRoot(trayGrid,
                        winrt::Windows::Foundation::Rect{0.0f, 0.0f, static_cast<float>(tw), static_cast<float>(th)});
                    if (!vertical) {
                        trayX0 = (std::max)(2.0, static_cast<double>(tb.X) - 4.0);
                        trayX1 = (std::min)(winW - 2.0, static_cast<double>(tb.X + tb.Width) + 4.0);
                        trayY0 = topIn;
                        trayY1 = (std::max)(trayY0 + 8.0, winH - botIn);
                    } else {
                        trayX0 = 2.0;
                        trayX1 = (std::max)(trayX0 + 8.0, winW - 2.0);
                        trayY0 = (std::max)(2.0, static_cast<double>(tb.Y) - 4.0);
                        trayY1 = (std::min)(winH - 2.0, static_cast<double>(tb.Y + tb.Height) + 4.0);
                    }
                    if (trayX1 - trayX0 > 4.0 && trayY1 - trayY0 > 4.0) {
                        hasTraySingle = true;
                    }
                } else {
                    int n = media::VisualTreeHelper::GetChildrenCount(trayGrid);
                    bool haveNotify = false;
                    double nX0 = 0.0, nY0 = 0.0, nX1 = 0.0, nY1 = 0.0;
                    double showDesktopEnd = -1.0; // DIP, along the bar
                    for (int i = 0; i < n; ++i) {
                        auto ch = media::VisualTreeHelper::GetChild(trayGrid, i).try_as<xaml::FrameworkElement>();
                        if (IsThinShowDesktop(ch, vertical)) {
                            auto sb = LiveBoundsToRoot(ch, winrt::Windows::Foundation::Rect{0.0f, 0.0f,
                                static_cast<float>(ch.ActualWidth()), static_cast<float>(ch.ActualHeight())});
                            showDesktopEnd = vertical ? sb.Y + sb.Height : sb.X + sb.Width;
                            continue;
                        }
                        if (!IsSplitTrayPillChild(ch, vertical)) continue;
                        double cw = ch.ActualWidth(), chH = ch.ActualHeight();
                        std::wstring cname(ch.Name());
                        auto cb = LiveBoundsToRoot(ch,
                            winrt::Windows::Foundation::Rect{0.0f, 0.0f, static_cast<float>(cw), static_cast<float>(chH)});
                        if (cname == L"NotifyIconStack" || cname == L"NotificationAreaIcons") {
                            if (!haveNotify) {
                                nX0 = cb.X; nY0 = cb.Y; nX1 = cb.X + cb.Width; nY1 = cb.Y + cb.Height;
                                haveNotify = true;
                            } else {
                                nX0 = (std::min)(nX0, static_cast<double>(cb.X));
                                nY0 = (std::min)(nY0, static_cast<double>(cb.Y));
                                nX1 = (std::max)(nX1, static_cast<double>(cb.X + cb.Width));
                                nY1 = (std::max)(nY1, static_cast<double>(cb.Y + cb.Height));
                            }
                            continue;
                        }
                        if (!vertical) {
                            splitTrayPills.push_back(makeRawDipPill(cb.X + 0.5, topIn, cb.X + cb.Width - 0.5, (std::max)(topIn + 8.0, winH - botIn)));
                        } else {
                            splitTrayPills.push_back(makeRawDipPill(2.0, cb.Y + 0.5, (std::max)(10.0, winW - 2.0), cb.Y + cb.Height - 0.5));
                        }
                    }
                    if (haveNotify) {
                        if (!vertical) {
                            splitTrayPills.insert(splitTrayPills.begin(), makeRawDipPill(nX0 + 0.5, topIn, nX1 - 0.5, (std::max)(topIn + 8.0, winH - botIn)));
                        } else {
                            splitTrayPills.insert(splitTrayPills.begin(), makeRawDipPill(2.0, nY0 + 0.5, (std::max)(10.0, winW - 2.0), nY1 - 0.5));
                        }
                    }
                    if (showDesktopEnd > 0.0 && !splitTrayPills.empty()) {
                        // Stretch the pill that ends last over the Show desktop strip.
                        auto endOf = [vertical](LiquidPillRect const& r) { return vertical ? r.y + r.h : r.x + r.w; };
                        auto last = std::max_element(splitTrayPills.begin(), splitTrayPills.end(),
                            [&](LiquidPillRect const& a, LiquidPillRect const& b) { return endOf(a) < endOf(b); });
                        float endPx = static_cast<float>(std::round((showDesktopEnd - 0.5) * scale));
                        if (!vertical) {
                            last->w = (std::max)(last->w, endPx - last->x);
                        } else {
                            last->h = (std::max)(last->h, endPx - last->y);
                        }
                    }
                }
                bool foundChevron = false;
                double chevCx = 0.0, chevCy = 0.0;
                bool haveFirstTrayBtn = false;
                double firstPrimary = 1e9, firstCx = 0.0, firstCy = 0.0;
                std::function<void(xaml::DependencyObject const&, int)> collectTrayButtons =
                    [&](xaml::DependencyObject const& node, int depth) {
                        if (!node || depth > 24) return;
                        try {
                            if (auto fe = node.try_as<xaml::FrameworkElement>()) {
                                if (fe.Visibility() != xaml::Visibility::Visible) return;
                                std::wstring cname(fe.Name());
                                if (cname == L"ShowDesktopStack") return;
                                std::wstring ctype(winrt::get_class_name(node));
                                if (ctype == L"SystemTray.NotifyIconView"
                                    || ctype == L"SystemTray.ChevronIconView"
                                    || ctype == L"SystemTray.OmniButton"
                                    || ctype == L"SystemTray.IconView"
                                    || ctype == L"SystemTray.StackView"
                                    || cname == L"ContainerGrid") {
                                    double cw = fe.ActualWidth(), chH = fe.ActualHeight();
                                    if (cw >= 14.0 && chH >= 14.0) {
                                        auto cb = LiveBoundsToRoot(fe,
                                            winrt::Windows::Foundation::Rect{0.0f, 0.0f, static_cast<float>(cw), static_cast<float>(chH)});
                                        double bCx = static_cast<double>(cb.X) + static_cast<double>(cb.Width) * 0.5;
                                        double bCy = static_cast<double>(cb.Y) + static_cast<double>(cb.Height) * 0.5;
                                        if (!foundChevron && (ctype == L"SystemTray.ChevronIconView"
                                            || cname == L"Chevron" || cname == L"NotifyIconChevron" || cname == L"ChevronButton")) {
                                            foundChevron = true;
                                            chevCx = bCx;
                                            chevCy = bCy;
                                        }
                                        double primary = vertical ? static_cast<double>(cb.Y) : static_cast<double>(cb.X);
                                        if (!haveFirstTrayBtn || primary < firstPrimary) {
                                            haveFirstTrayBtn = true;
                                            firstPrimary = primary;
                                            firstCx = bCx;
                                            firstCy = bCy;
                                        }
                                    }
                                    return;
                                }
                            }
                            int cnt = media::VisualTreeHelper::GetChildrenCount(node);
                            for (int i = 0; i < cnt; ++i) {
                                collectTrayButtons(media::VisualTreeHelper::GetChild(node, i), depth + 1);
                            }
                        } catch (...) {
                        }
                    };
                collectTrayButtons(trayGrid, 0);
                if (foundChevron || haveFirstTrayBtn) {
                    double cx = foundChevron ? chevCx : firstCx;
                    double cy = foundChevron ? chevCy : firstCy;
                    g_chevronScreenX.store(rc.left + static_cast<int>(std::lround(cx * scale)));
                    g_chevronScreenY.store(rc.top + static_cast<int>(std::lround(cy * scale)));
                    g_chevronValid.store(true);
                    AlignOverflowPopupToChevron();
                }
            }
        } catch (...) {
        }
    }

    {
        // Keep publishing every frame while a Windows icon slide (see SlideHold) or a dock slide is waiting or running.
        ULONGLONG nowMs = GetTickCount64();
        ULONGLONG until = (std::max)(g_slideActiveUntil, g_shiftSlideUntil);
        if (nowMs < until) ScheduleLiquidPublish(static_cast<int>((until - nowMs) / 16) + 2);
    }

    double mergedGap = vertical
        ? ((std::max)(appsY0, trayY0) - (std::min)(appsY1, trayY1))
        : ((std::max)(appsX0, trayX0) - (std::min)(appsX1, trayX1));
    bool appsOwnPill = hasAppsPill;
    if (merged && !split && hasAppsPill && hasTraySingle && mergedGap <= 48.0) {
        appsOwnPill = false;
        rects.push_back(makeDipPill(
            (std::min)(appsX0, trayX0),
            (std::min)(appsY0, trayY0),
            (std::max)(appsX1, trayX1),
            (std::max)(appsY1, trayY1)));
    } else {
        if (hasAppsPill) rects.push_back(makeDipPill(appsX0, appsY0, appsX1, appsY1));
        if (hasTraySingle) rects.push_back(makeDipPill(trayX0, trayY0, trayX1, trayY1));
        for (auto const& sp : splitTrayPills) {
            if (rects.size() >= kLiquidMaxPills) break;
            rects.push_back(sp);
        }
    }
    for (auto const& er : extraRects) {
        if (rects.size() >= kLiquidMaxPills) break;
        if (!vertical) {
            rects.push_back(makeDipPill((std::max)(2.0, static_cast<double>(er.X) - 2.0), topIn, (std::min)(winW - 2.0, static_cast<double>(er.X + er.Width) + 2.0), (std::max)(topIn + 8.0, winH - botIn)));
        } else {
            rects.push_back(makeDipPill(2.0, (std::max)(2.0, static_cast<double>(er.Y) - 2.0), (std::max)(10.0, winW - 2.0), (std::min)(winH - 2.0, static_cast<double>(er.Y + er.Height) + 2.0)));
        }
    }

    // Each edge only moves from its old place towards its final one (see SlideExtents): how far left of its final
    // place the left edge may sit, and how far in from its final place the right edge may come.
    float edgeMaxLeft = 0.0f, edgeCut = 0.0f;
    if (slide.valid) {
        edgeMaxLeft = (std::max)(0.0f, slide.restMin - slide.finalMin);
        edgeCut = (std::max)(0.0f, slide.finalMax - slide.restMax);
    }
    // The tray frame's own shift, for the layers that go with it when it sits inside the apps frame (the canvases already
    // move with that one).
    double trayShift = 0.0;
    bool traySliding = false;
    auto trayDock = TrayDockFrame();
    bool trayInApps = trayDock && IsDescendantOf(trayDock, g_overlayTaskFrame.get());
    if (trayInApps) {
        auto shift = LiveShift(trayDock);
        trayShift = vertical ? shift.Y : shift.X;
        traySliding = FindShiftSlide(trayDock) != nullptr;
    }

    std::vector<double> widgetLefts;
    if (cfg.widgets & WIDGET_ITEMS) {
        try {
            double trayLeft = trayX0 + sideIn, trayRight = trayX1 - sideIn;
            for (size_t i = 0; i < splitTrayPills.size(); ++i) {
                double from = splitTrayPills[i].x / scale, to = from + splitTrayPills[i].w / scale;
                trayLeft = i ? (std::min)(trayLeft, from) : from;
                trayRight = i ? (std::max)(trayRight, to) : to;
            }
            bool compactStyle = (cfg.widgets & WIDGET_COMPACT) != 0;
            uint32_t styleIdx = (cfg.widgets & WIDGET_STYLE_MASK) >> 6; // 0=ring circle, 1=ring square, 2=plain square, 3=plain circle
            int widgetMode = !compactStyle ? 0 : (styleIdx >= 2 ? 2 : 1);
            bool circlePill = compactStyle && (styleIdx == 0 || styleIdx == 3);
            if (EnsureWidgets(widgetMode)) {
                OpenWidgetStats();
                if (compactStyle) {
                    SyncWidgetGpus();
                }
                // The colour of the taskbar clock, but the Windows 11 style is a solid surface in PuwBar's own tone.
                bool dark = cfg.style == STYLE_WIN11 ? IsEffectiveDark(cfg, true) : IsWindowsDarkTheme();
                auto theme = dark ? xaml::ElementTheme::Dark : xaml::ElementTheme::Light;
                double bottom = (std::max)(topIn + 8.0, winH - botIn);
                double pillH = bottom - topIn;
                std::vector<double> at(g_widgetPills.size(), -1.0);
                if (!vertical && hasAppsPill) {
                    double left = slide.valid ? slide.finalMin : appsX0 + 4.0;
                    double right = slide.valid ? slide.finalMax : appsX1 - 4.0;
                    at = PlaceWidgets(cfg, scale, winW, pillH, left - 2.0, right + 2.0, trayLeft, trayRight, extraRects);
                }
                bool centred = g_widgetSide == 0;
                g_widgetOnTray = !centred && trayInApps;
                if (!g_widgetOnTray || !traySliding) g_widgetFollow.X(g_widgetOnTray ? trayShift : 0.0);
                AnchorWidgets(centred ? firstAppEl : nullptr, edgeMaxLeft);
                auto base = LiveBoundsToRoot(g_widgetHost.get(), winrt::Windows::Foundation::Rect{0.0f, 0.0f, 0.0f, 0.0f});
                // Last in the list, so the other pills keep their numbers whether these show or not.
                for (size_t i = 0; i < at.size(); ++i) {
                    auto& pill = g_widgetPills[i];
                    pill.shown = at[i] >= 0.0 && rects.size() < kLiquidMaxPills;
                    if (pill.shown) {
                        double from = at[i] + (centred ? appsToGo : 0.0);
                        auto wr = makeRawDipPill(from, topIn, from + pill.width, bottom);
                        if (circlePill) wr.r = static_cast<float>(pillH * 0.5 * scale);
                        rects.push_back(wr);
                        pill.left = std::round((at[i] - base.X - (g_widgetOnTray ? trayShift : 0.0)) * scale) / scale;
                        widgetLefts.push_back(pill.left);
                        if (g_widgetStats) {
                            int kind = pill.bit == WIDGET_CPU ? 0 : (pill.bit == WIDGET_RAM ? 1 : (pill.bit == WIDGET_NET ? 2 : (pill.bit == WIDGET_GPU ? 3 : (pill.bit == WIDGET_DISK ? 4 : -1))));
                            if (kind >= 0) {
                                size_t off = kStatRects + static_cast<size_t>(kind) * 4;
                                g_widgetStats[off + 0] = rc.left + static_cast<LONG>(std::lround(wr.x));
                                g_widgetStats[off + 1] = rc.top + static_cast<LONG>(std::lround(wr.y));
                                g_widgetStats[off + 2] = rc.left + static_cast<LONG>(std::lround(wr.x + wr.w));
                                g_widgetStats[off + 3] = rc.top + static_cast<LONG>(std::lround(wr.y + wr.h));
                            }
                        }
                    } else if (g_widgetStats) {
                        int kind = pill.bit == WIDGET_CPU ? 0 : (pill.bit == WIDGET_RAM ? 1 : (pill.bit == WIDGET_NET ? 2 : (pill.bit == WIDGET_GPU ? 3 : (pill.bit == WIDGET_DISK ? 4 : -1))));
                        if (kind >= 0) {
                            size_t off = kStatRects + static_cast<size_t>(kind) * 4;
                            g_widgetStats[off + 0] = 0;
                            g_widgetStats[off + 1] = 0;
                            g_widgetStats[off + 2] = 0;
                            g_widgetStats[off + 3] = 0;
                        }
                    }
                    SyncWidgetPill(pill, theme, topIn - base.Y, pillH);
                }
            }
        } catch (...) {
        }
        if (!overlay) return;
    }

    {
        std::lock_guard<std::mutex> lock(g_liquidMutex);
        if (g_liquidPublishedParams && rects == g_liquidLast) return;
        g_liquidLast = rects;
        g_liquidPublishedParams = true;
    }
    if (UsesNativeGlassPills(cfg.style)) {
        if (g_liquidD3dActive || g_liquidDdaExcluded) {
            g_liquidD3dActive = false;
            SetTaskbarDdaExcluded(false);
            WriteLiquidShared({});
        }
        size_t trayBegin = 0, trayEnd = 0;
        if (trayInApps && (appsOwnPill || !hasAppsPill)) {
            trayBegin = hasAppsPill ? 1 : 0;
            trayEnd = (std::min)(rects.size(), trayBegin + (hasTraySingle ? 1 : 0) + splitTrayPills.size());
        }
        SyncNativePillOverlay(rects, scale, winW, winH, cfg, appsOwnPill ? firstAppEl : nullptr,
                              appsOwnPill ? lastAppEl : nullptr, vertical, edgeMaxLeft, edgeCut, trayBegin, trayEnd,
                              trayEnd > trayBegin ? trayShift : 0.0, trayEnd > trayBegin && traySliding, widgetLefts);
    } else {
        ClearNativePillOverlay();
        g_liquidD3dActive = !rects.empty();
        SetTaskbarDdaExcluded(!rects.empty());
        WriteLiquidShared(rects);
    }
}

// Re-reads the veil and blur, so a slider drag reaches the shader without rebuilding the pills.
static void RefreshLiquidParams(GlassConfig const& cfg) {
    std::lock_guard<std::mutex> lock(g_liquidMutex);
    g_liquidTint = ComputeGlassDarkAlpha(cfg, true);
    g_liquidBlur = static_cast<float>(cfg.taskbarBlur);
    g_liquidStyle = static_cast<uint32_t>(cfg.style);
    g_liquidDark = IsEffectiveDark(cfg, true) ? 1u : 0u;
    g_liquidPublishedParams = false;
}

static void TrackLiquidPill(xaml::DependencyObject const& obj) {
    if (IsAuxiliaryHostProcess()) return;
    auto fe = obj.try_as<xaml::FrameworkElement>();
    if (!fe) return;
    RefreshLiquidParams(ReadGlassConfig());
    {
        std::lock_guard<std::mutex> lock(g_liquidMutex);
        for (auto const& p : g_liquidPills) {
            if (auto e = p.el.get(); e && e == fe) return;
        }
    }
    try {
        // Layout moves reach puwbar at once; render shifts and late layouts at the latest a quarter second later.
        auto token = fe.LayoutUpdated([](winrt::Windows::Foundation::IInspectable const&, winrt::Windows::Foundation::IInspectable const&) {
            ScheduleLiquidPublish();
        });
        {
            std::lock_guard<std::mutex> lock(g_liquidMutex);
            g_liquidPills.push_back(LiquidPill{winrt::make_weak(fe), token});
        }
        if (!g_liquidTimer) {
            g_liquidTimer = xaml::DispatcherTimer{};
            g_liquidTimer.Interval(std::chrono::milliseconds{250});
            g_liquidTickToken = g_liquidTimer.Tick([](winrt::Windows::Foundation::IInspectable const&, winrt::Windows::Foundation::IInspectable const&) {
                PublishLiquidPills();
            });
        }
        g_liquidTimer.Start();
        if (fe.Name() == L"RootGrid") {
            int n = media::VisualTreeHelper::GetChildrenCount(fe);
            for (int i = 0; i < n; ++i) {
                auto ch = media::VisualTreeHelper::GetChild(fe, i);
                if (auto rfe = ch.try_as<xaml::FrameworkElement>()) {
                    if (rfe.Name() == L"TaskbarFrameRepeater") {
                        TrackLiquidPill(rfe);
                        break;
                    }
                }
            }
        }
    } catch (...) {
    }
}

// Forgets every pill. On layout reloads that stay in Liquid Glass, keeps the D3D11 swapchain and cached
// backdrop alive so toggling Merge/Split never tears down or fades the glass back in.
static void ClearLiquidPills(bool shutdownEngine = true) {
    if (IsAuxiliaryHostProcess()) return;
    std::vector<LiquidPill> pills;
    {
        std::lock_guard<std::mutex> lock(g_liquidMutex);
        pills.swap(g_liquidPills);
        g_liquidLast.clear();
        g_liquidPublishedParams = false;
    }
    // Handlers are revoked so the tap DLL can unload safely after exit.
    for (auto const& p : pills) {
        try {
            if (auto fe = p.el.get()) fe.LayoutUpdated(p.layoutToken);
        } catch (...) {
        }
    }
    if (!shutdownEngine) return;
    ClearNativePillOverlay();
    ClearWidgets();
    if (g_liquidRenderHooked) {
        g_liquidRenderHooked = false;
        g_liquidRenderFrames = 0;
        try { media::CompositionTarget::Rendering(g_liquidRenderToken); } catch (...) {}
    }
    try {
        if (g_liquidTimer) {
            g_liquidTimer.Stop();
            g_liquidTimer.Tick(g_liquidTickToken);
        }
    } catch (...) {
    }
    g_liquidTimer = nullptr;
    g_liquidD3dActive = false;
    SetTaskbarDdaExcluded(false);
    WriteLiquidShared({});
    CloseLiquidView();
}

static double PillRadius(int style) {
    return (style == STYLE_WIN11) ? 8.0 : 12.0;
}

// Reads Windows 11 Taskbar alignment setting: 0 = Left/Top, 1 (default) = Center.
static bool IsTaskbarAlignedStart() {
    DWORD val = 1;
    DWORD size = sizeof(val);
    if (RegGetValueW(
            HKEY_CURRENT_USER,
            L"Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced",
            L"TaskbarAl",
            RRF_RT_REG_DWORD,
            nullptr,
            &val,
            &size) == ERROR_SUCCESS) {
        return val == 0;
    }
    return false;
}

static TaskbarEdge GetTaskbarEdge() {
    HWND tray = FindWindowW(L"Shell_TrayWnd", nullptr);
    if (!tray) return TaskbarEdge::Bottom;
    RECT rc{};
    if (!GetWindowRect(tray, &rc)) return TaskbarEdge::Bottom;
    int w = rc.right - rc.left;
    int h = rc.bottom - rc.top;
    HMONITOR mon = MonitorFromWindow(tray, MONITOR_DEFAULTTONEAREST);
    MONITORINFO mi{};
    mi.cbSize = sizeof(mi);
    if (mon && GetMonitorInfoW(mon, &mi)) {
        if (h > w) {
            int midX = (mi.rcMonitor.left + mi.rcMonitor.right) / 2;
            return ((rc.left + rc.right) / 2 < midX) ? TaskbarEdge::Left : TaskbarEdge::Right;
        }
        int midY = (mi.rcMonitor.top + mi.rcMonitor.bottom) / 2;
        return ((rc.top + rc.bottom) / 2 < midY) ? TaskbarEdge::Top : TaskbarEdge::Bottom;
    }
    return (h > w) ? TaskbarEdge::Left : TaskbarEdge::Bottom;
}

// Places `el` with a render shift along one axis. Deliberately not animated: in a merged dock the pill resizes at once,
// so a tray that glides while the pill jumps lags behind it and its chevron and icons ride over the last app icons.
static void SetRenderShift(xaml::UIElement const& el, bool vertical, double shift, bool publish = true) {
    try {
        StopShiftSlide(el);
        auto tt = el.RenderTransform().try_as<media::TranslateTransform>();
        if (!tt) {
            tt = media::TranslateTransform{};
            el.RenderTransform(tt);
        }
        if (vertical) {
            tt.X(0.0);
            tt.Y(shift);
        } else {
            tt.X(shift);
            tt.Y(0.0);
        }
        MirrorTrayFollow(el, tt.X(), tt.Y());
    } catch (...) {
    }
    if (publish) ScheduleLiquidPublish();
}

// Quick Settings, Notifications/Calendar, Start and Search live in their own UWP host processes, not in Explorer.
static bool IsAuxiliaryHostProcess() {
    return GetModuleHandleW(L"ShellExperienceHost.exe") != nullptr
        || GetModuleHandleW(L"ShellHost.exe") != nullptr
        || GetModuleHandleW(L"StartMenuExperienceHost.exe") != nullptr
        || GetModuleHandleW(L"SearchHost.exe") != nullptr;
}

// ---------- The taskbars on the other monitors ----------
//
// Every monitor with its own taskbar gets glass pills, drawn in that taskbar's own tree. The main taskbar keeps
// the things that only make sense on it: the merged dock and the split tray (SyncMergedDockShift), the widgets,
// and Liquid Glass, whose shader puwbar.exe draws under the main monitor alone — on the other monitors that
// style draws a frosted pill instead, so no taskbar is ever left bare. Their trays stay one pill, in Windows'
// own place. Everything here runs on the taskbar's own thread, as PublishLiquidPills does for the main one.

// The styles that draw glass on the other monitors' taskbars: the native pill styles, and Liquid Glass, whose
// shader covers the main monitor alone (there those draw a frosted pill instead).
static bool StylesOtherTaskbars(int style) {
    return UsesNativeGlassPills(style) || style == STYLE_LIQUID_GLASS;
}

struct OtherTaskbarPills {
    // Identity of the taskbar's XamlRoot, so its RootGrid and SystemTrayFrameGrid land in one entry whatever
    // order the two arrive in, and a rebuilt tree (a new XamlRoot) gets a fresh entry of its own.
    void* xamlRootAbi = nullptr;
    winrt::Windows::UI::Core::CoreDispatcher dispatcher{nullptr};
    winrt::weak_ref<xaml::FrameworkElement> rootGrid;
    winrt::weak_ref<xaml::FrameworkElement> trayGrid;
    winrt::weak_ref<controls::Panel> pillHost;
    controls::Canvas pillCanvas{nullptr};
    std::vector<NativePill> pills;
    std::vector<LiquidPillRect> lastRects;
    int pillStyle = -1;
    bool pillDark = false;
};
static std::mutex g_otherMutex;
static std::vector<OtherTaskbarPills> g_otherTaskbars;

// Registers the RootGrid or SystemTrayFrameGrid of a taskbar that is not the main one, so SyncOtherTaskbars draws
// its pills on the next publish. Called from ApplyStyleIfMatch, on the element's own thread.
static void RegisterOtherTaskbarGrid(xaml::FrameworkElement const& grid, bool tray) {
    if (IsAuxiliaryHostProcess()) return;
    if (!StylesOtherTaskbars(ReadGlassConfig().style)) return;
    try {
        auto root = grid.XamlRoot();
        if (!root) return;
        void* rootAbi = winrt::get_abi(root);
        auto disp = grid.Dispatcher();
        {
            std::lock_guard<std::mutex> lock(g_otherMutex);
            for (auto& o : g_otherTaskbars) {
                if (o.xamlRootAbi != rootAbi) continue;
                if (!o.dispatcher && disp) o.dispatcher = disp;
                if (tray) {
                    o.trayGrid = winrt::make_weak(grid);
                } else {
                    o.rootGrid = winrt::make_weak(grid);
                }
                return;
            }
            OtherTaskbarPills o;
            o.xamlRootAbi = rootAbi;
            o.dispatcher = disp;
            if (tray) {
                o.trayGrid = winrt::make_weak(grid);
            } else {
                o.rootGrid = winrt::make_weak(grid);
            }
            g_otherTaskbars.push_back(o);
        }
    } catch (...) {
        return;
    }
    // The native background of this taskbar is already collapsed when its RootGrid shows up, so the pills are due
    // on the next frame rather than at the next timer tick.
    ScheduleLiquidPublish();
}

// The window of this taskbar on one of the other monitors, matched to the XAML tree by its size, the way
// IsMainTaskbarElement tells the main taskbar from an equal one. Returns false until Windows has laid the window
// out, so the pills wait for the next publish.
static bool OtherTaskbarWindowGeometry(xaml::FrameworkElement const& el, double& winW, double& winH, double& scale) {
    auto root = el.XamlRoot();
    if (!root) return false;
    auto size = root.Size();
    if (size.Width <= 2.0 || size.Height <= 2.0) return false;
    bool found = false;
    double best = 8.0;
    HWND prev = nullptr;
    while (true) {
        HWND tray = FindWindowExW(nullptr, prev, L"Shell_SecondaryTrayWnd", nullptr);
        if (!tray) break;
        prev = tray;
        RECT rc{};
        if (!GetWindowRect(tray, &rc)) continue;
        UINT dpi = GetDpiForWindow(tray);
        if (dpi == 0) continue;
        double s = static_cast<double>(dpi) / 96.0;
        double w = (rc.right - rc.left) / s;
        double h = (rc.bottom - rc.top) / s;
        double diff = std::abs(w - size.Width) + std::abs(h - size.Height);
        if (diff < best) {
            best = diff;
            winW = w;
            winH = h;
            scale = s;
            found = true;
        }
    }
    return found;
}

// The canvas the pills sit on, inserted at the back of the taskbar's own tree, as EnsureNativePillHost does for
// the main one. Without it there are no pills, and the caller keeps the native background in place.
static void EnsureOtherPillHost(OtherTaskbarPills& o, double winW, double winH, xaml::FrameworkElement const& rootGrid) {
    if (o.pillCanvas && o.pillHost.get()) return;
    controls::Panel bestPanel{nullptr};
    if (auto panel = rootGrid.try_as<controls::Panel>()) {
        bestPanel = panel;
    }
    if (!bestPanel) {
        xaml::DependencyObject cur = rootGrid;
        for (int depth = 0; cur && depth < 8; ++depth) {
            try {
                cur = media::VisualTreeHelper::GetParent(cur);
                if (!cur) break;
                if (auto panel = cur.try_as<controls::Panel>()) {
                    if (panel.ActualWidth() >= winW - 2.0 && panel.ActualHeight() >= winH - 2.0) {
                        bestPanel = panel;
                        break;
                    }
                }
            } catch (...) {
                break;
            }
        }
    }
    if (!bestPanel) return;
    try {
        controls::Canvas canvas;
        canvas.IsHitTestVisible(false);
        canvas.Width(winW);
        canvas.Height(winH);
        canvas.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        canvas.VerticalAlignment(xaml::VerticalAlignment::Stretch);
        controls::Grid::SetRowSpan(canvas, 64);
        controls::Grid::SetColumnSpan(canvas, 64);
        bestPanel.Children().InsertAt(0, canvas);
        o.pillHost = winrt::make_weak(bestPanel);
        o.pillCanvas = canvas;
    } catch (...) {
    }
}

// Draws one other monitor's taskbar pills: the apps' and the tray's, in Windows' own places. The slide extents are
// left alone (MeasureAppsBounds is called without one: they are kept for the main taskbar), so the pills of this
// one follow the icons' live place on every publish instead of riding a composition binding. Returns false when
// the tree is gone and the entry can be dropped.
static bool PublishOtherTaskbar(OtherTaskbarPills& o, GlassConfig const& cfg) {
    auto rootGrid = o.rootGrid.get();
    auto trayGrid = o.trayGrid.get();
    if (!rootGrid && !trayGrid) return false;
    try {
        xaml::FrameworkElement anchor = rootGrid ? rootGrid : trayGrid;
        double winW = 0.0, winH = 0.0, scale = 0.0;
        if (!OtherTaskbarWindowGeometry(anchor, winW, winH, scale)) return true;
        TaskbarEdge edge = GetTaskbarEdge();
        bool vertical = (edge == TaskbarEdge::Left || edge == TaskbarEdge::Right);
        double topIn = (edge == TaskbarEdge::Top ? 4.0 : 3.0);
        double botIn = (edge == TaskbarEdge::Top ? 2.0 : 4.0);
        // Liquid Glass leaves the main taskbar's pills clear for its shader; on the other monitors there is no
        // shader, so their pills take the frosted look instead.
        int pillStyle = (cfg.style == STYLE_LIQUID_GLASS) ? STYLE_FROSTED_GLASS : cfg.style;
        float radiusPx = static_cast<float>(PillRadius(pillStyle) * scale);
        double sideIn = vertical ? 0.0 : 2.0;
        auto makeRawDipPill = [&](double x0, double y0, double x1, double y1) -> LiquidPillRect {
            return LiquidPillRect{
                static_cast<float>(std::round(x0 * scale)),
                static_cast<float>(std::round(y0 * scale)),
                static_cast<float>(std::round((x1 - x0) * scale)),
                static_cast<float>(std::round((y1 - y0) * scale)),
                radiusPx};
        };
        auto makeDipPill = [&](double x0, double y0, double x1, double y1) -> LiquidPillRect {
            return makeRawDipPill(x0 + sideIn, y0, x1 - sideIn, y1);
        };
        std::vector<LiquidPillRect> rects;
        if (rootGrid) {
            winrt::Windows::Foundation::Rect appsRect{};
            std::vector<winrt::Windows::Foundation::Rect> extraRects;
            if (MeasureAppsBounds(rootGrid, winW, winH, appsRect, extraRects, nullptr, nullptr, nullptr, false, nullptr)) {
                double x0 = 0.0, y0 = 0.0, x1 = 0.0, y1 = 0.0;
                if (!vertical) {
                    x0 = (std::max)(2.0, static_cast<double>(appsRect.X) - 4.0);
                    x1 = (std::min)(winW - 2.0, static_cast<double>(appsRect.X + appsRect.Width) + 4.0);
                    y0 = topIn;
                    y1 = (std::max)(y0 + 8.0, winH - botIn);
                } else {
                    x0 = 2.0;
                    x1 = (std::max)(x0 + 8.0, winW - 2.0);
                    y0 = (std::max)(2.0, static_cast<double>(appsRect.Y) - 4.0);
                    y1 = (std::min)(winH - 2.0, static_cast<double>(appsRect.Y + appsRect.Height) + 4.0);
                }
                if (x1 - x0 > 4.0 && y1 - y0 > 4.0) {
                    rects.push_back(makeDipPill(x0, y0, x1, y1));
                }
            }
            for (auto const& er : extraRects) {
                if (rects.size() >= kLiquidMaxPills) break;
                if (!vertical) {
                    rects.push_back(makeDipPill((std::max)(2.0, static_cast<double>(er.X) - 2.0), topIn,
                        (std::min)(winW - 2.0, static_cast<double>(er.X + er.Width) + 2.0), (std::max)(topIn + 8.0, winH - botIn)));
                } else {
                    rects.push_back(makeDipPill(2.0, (std::max)(2.0, static_cast<double>(er.Y) - 2.0),
                        (std::max)(10.0, winW - 2.0), (std::min)(winH - 2.0, static_cast<double>(er.Y + er.Height) + 2.0)));
                }
            }
        }
        if (trayGrid) {
            double tw = trayGrid.ActualWidth();
            double th = trayGrid.ActualHeight();
            if (tw > 2.0 && th > 2.0) {
                auto tb = LiveBoundsToRoot(trayGrid,
                    winrt::Windows::Foundation::Rect{0.0f, 0.0f, static_cast<float>(tw), static_cast<float>(th)});
                double x0 = 0.0, y0 = 0.0, x1 = 0.0, y1 = 0.0;
                if (!vertical) {
                    x0 = (std::max)(2.0, static_cast<double>(tb.X) - 4.0);
                    x1 = (std::min)(winW - 2.0, static_cast<double>(tb.X + tb.Width) + 4.0);
                    y0 = topIn;
                    y1 = (std::max)(y0 + 8.0, winH - botIn);
                } else {
                    x0 = 2.0;
                    x1 = (std::max)(x0 + 8.0, winW - 2.0);
                    y0 = (std::max)(2.0, static_cast<double>(tb.Y) - 4.0);
                    y1 = (std::min)(winH - 2.0, static_cast<double>(tb.Y + tb.Height) + 4.0);
                }
                if (x1 - x0 > 4.0 && y1 - y0 > 4.0 && rects.size() < kLiquidMaxPills) {
                    rects.push_back(makeDipPill(x0, y0, x1, y1));
                }
            }
        }
        bool dark = IsEffectiveDark(cfg, true);
        bool restyle = (o.pillStyle != pillStyle || o.pillDark != dark);
        if (!restyle && rects == o.lastRects && o.pillCanvas) return true;
        EnsureOtherPillHost(o, winW, winH, rootGrid ? rootGrid : trayGrid);
        // Without a canvas there is nothing to draw on: keep the old rects so the next publish tries again.
        if (!o.pillCanvas) return true;
        o.lastRects = rects;
        o.pillStyle = pillStyle;
        o.pillDark = dark;
        o.pillCanvas.Width(winW);
        o.pillCanvas.Height(winH);
        winrt::Windows::Foundation::Rect baseRect{0.0f, 0.0f, 0.0f, 0.0f};
        if (auto host = o.pillHost.get()) {
            try {
                baseRect = LiveBoundsToRoot(host, baseRect);
            } catch (...) {
            }
        }
        while (o.pills.size() < rects.size()) {
            NativePill pill;
            pill.root.IsHitTestVisible(false);
            pill.shadow.Stretch(media::Stretch::Fill);
            pill.glass.BackgroundSizing(controls::BackgroundSizing::InnerBorderEdge);
            // The shadow comes after the glass: the blur reads what is drawn before it and would smear the shadow inside.
            pill.root.Children().Append(pill.glass);
            pill.root.Children().Append(pill.shadow);
            StyleNativePillBorder(pill.glass, pillStyle, dark);
            o.pillCanvas.Children().Append(pill.root);
            pill.layer = o.pillCanvas;
            o.pills.push_back(pill);
        }
        if (restyle) {
            for (auto const& pill : o.pills) {
                StyleNativePillBorder(pill.glass, pillStyle, dark);
            }
        }
        for (size_t i = 0; i < o.pills.size(); ++i) {
            auto& pill = o.pills[i];
            auto const& b = pill.root;
            if (i < rects.size()) {
                auto const& r = rects[i];
                double rad = r.r / scale;
                b.Visibility(xaml::Visibility::Visible);
                controls::Canvas::SetLeft(b, r.x / scale - baseRect.X);
                controls::Canvas::SetTop(b, r.y / scale - baseRect.Y);
                pill.glass.Width((std::max)(0.0, static_cast<double>(r.w) / scale));
                pill.glass.Height((std::max)(0.0, static_cast<double>(r.h) / scale));
                pill.glass.CornerRadius(xaml::CornerRadius{rad, rad, rad, rad});
                PaintPillShadow(pill, i, rects, scale);
            } else {
                b.Visibility(xaml::Visibility::Collapsed);
            }
        }
        return true;
    } catch (...) {
        return true;
    }
}

// Publishes a single secondary taskbar entry on its owning XAML thread. Drops the entry when its tree is gone.
static void PublishOtherTaskbarEntry(void* rootAbi, GlassConfig cfg) {
    OtherTaskbarPills o;
    bool found = false;
    {
        std::lock_guard<std::mutex> lock(g_otherMutex);
        for (auto const& e : g_otherTaskbars) {
            if (e.xamlRootAbi == rootAbi) {
                o = e;
                found = true;
                break;
            }
        }
    }
    if (!found) return;
    bool alive = PublishOtherTaskbar(o, cfg);
    {
        std::lock_guard<std::mutex> lock(g_otherMutex);
        for (size_t i = 0; i < g_otherTaskbars.size(); ++i) {
            if (g_otherTaskbars[i].xamlRootAbi != rootAbi) continue;
            if (!alive) {
                g_otherTaskbars.erase(g_otherTaskbars.begin() + static_cast<ptrdiff_t>(i));
            } else {
                g_otherTaskbars[i] = o;
            }
            break;
        }
    }
}

// Publishes every other monitor's taskbar, dispatching onto each taskbar's own UI thread when needed. Entries
// whose tree is gone (a monitor unplugged, a rebuilt taskbar) are dropped.
static void SyncOtherTaskbars(GlassConfig const& cfg) {
    if (IsAuxiliaryHostProcess()) return;
    if (cfg.stop || !StylesOtherTaskbars(cfg.style)) return;
    std::vector<std::pair<void*, winrt::Windows::UI::Core::CoreDispatcher>> targets;
    {
        std::lock_guard<std::mutex> lock(g_otherMutex);
        targets.reserve(g_otherTaskbars.size());
        for (auto const& o : g_otherTaskbars) {
            targets.emplace_back(o.xamlRootAbi, o.dispatcher);
        }
    }
    for (auto const& [abi, disp] : targets) {
        try {
            if (disp && !disp.HasThreadAccess()) {
                disp.RunAsync(
                    winrt::Windows::UI::Core::CoreDispatcherPriority::Normal,
                    [abi, cfg]() { PublishOtherTaskbarEntry(abi, cfg); });
            } else {
                PublishOtherTaskbarEntry(abi, cfg);
            }
        } catch (...) {
        }
    }
}

// Removes the other monitors' pill canvases and forgets their pills, dispatching onto each taskbar's own UI
// thread when needed. The native backgrounds come back through the saved properties, as the main taskbar's do
// (RestoreAllOnUiThread). A reload that keeps the style leaves the entries alone, so their canvases are reused.
static void ClearOtherTaskbarPills() {
    std::vector<OtherTaskbarPills> overlays;
    {
        std::lock_guard<std::mutex> lock(g_otherMutex);
        overlays.swap(g_otherTaskbars);
    }
    for (auto& o : overlays) {
        auto remove = [canvas = o.pillCanvas, hostWeak = o.pillHost]() {
            try {
                if (canvas) {
                    if (auto host = hostWeak.get()) {
                        uint32_t idx = 0;
                        if (host.Children().IndexOf(canvas, idx)) {
                            host.Children().RemoveAt(idx);
                        }
                    }
                }
            } catch (...) {
            }
        };
        try {
            if (o.dispatcher && !o.dispatcher.HasThreadAccess()) {
                o.dispatcher.RunAsync(
                    winrt::Windows::UI::Core::CoreDispatcherPriority::Normal,
                    remove);
            } else {
                remove();
            }
        } catch (...) {
        }
    }
}

class PuwBarTap : public IObjectWithSite, public IVisualTreeServiceCallback2 {
public:
    PuwBarTap() {
        g_dllRefCount.fetch_add(1, std::memory_order_relaxed);
    }

    ~PuwBarTap() {
        StopWatcher();
        g_dllRefCount.fetch_sub(1, std::memory_order_relaxed);
    }

    // IUnknown
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID riid, void** ppv) override {
        if (!ppv) return E_POINTER;
        *ppv = nullptr;
        if (riid == __uuidof(IUnknown) || riid == __uuidof(IObjectWithSite)) {
            *ppv = static_cast<IObjectWithSite*>(this);
        } else if (riid == __uuidof(IVisualTreeServiceCallback) || riid == __uuidof(IVisualTreeServiceCallback2)) {
            *ppv = static_cast<IVisualTreeServiceCallback2*>(this);
        } else {
            return E_NOINTERFACE;
        }
        AddRef();
        return S_OK;
    }

    ULONG STDMETHODCALLTYPE AddRef() override {
        return static_cast<ULONG>(m_ref.fetch_add(1, std::memory_order_relaxed) + 1);
    }

    ULONG STDMETHODCALLTYPE Release() override {
        long count = m_ref.fetch_sub(1, std::memory_order_acq_rel) - 1;
        if (count == 0) {
            delete this;
        }
        return static_cast<ULONG>(count);
    }

    // IObjectWithSite
    HRESULT STDMETHODCALLTYPE SetSite(IUnknown* pUnkSite) override {
        IVisualTreeService3* vtsToAdvise = nullptr;
        {
            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            if (!pUnkSite) {
                DetachLocked();
                return S_OK;
            }
            DetachLocked();
            m_site = pUnkSite;
            m_site->AddRef();

            pUnkSite->QueryInterface(__uuidof(IXamlDiagnostics), reinterpret_cast<void**>(&m_diag));
            pUnkSite->QueryInterface(__uuidof(IVisualTreeService3), reinterpret_cast<void**>(&m_vts));
            if (m_vts) {
                vtsToAdvise = m_vts;
                vtsToAdvise->AddRef();
            }
        }
        if (vtsToAdvise) {
            HRESULT hr = vtsToAdvise->AdviseVisualTreeChange(this);
            vtsToAdvise->Release();
            {
                std::lock_guard<std::recursive_mutex> lock(m_mutex);
                m_advised = SUCCEEDED(hr);
                m_adoptTrees.store(!IsAuxiliaryHostProcess() && !HasTaskbarFrameLocked());
            }
        }

        StartWatcher();
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE GetSite(REFIID riid, void** ppvSite) override {
        std::lock_guard<std::recursive_mutex> lock(m_mutex);
        if (!ppvSite) return E_POINTER;
        *ppvSite = nullptr;
        if (!m_site) return E_FAIL;
        return m_site->QueryInterface(riid, ppvSite);
    }

    // IVisualTreeServiceCallback
    HRESULT STDMETHODCALLTYPE OnVisualTreeChange(
        ParentChildRelation relation,
        VisualElement element,
        VisualMutationType mutationType) override {
        try {
            if (mutationType == Remove) {
                std::lock_guard<std::recursive_mutex> lock(m_mutex);
                m_meta.erase(element.Handle);
                return S_OK;
            }
            if (mutationType != Add) {
                return S_OK;
            }

            ElementMeta meta;
            meta.parent = relation.Parent;
            if (element.Type) meta.type = element.Type;
            if (element.Name) meta.name = element.Name;

            std::wstring parentType;
            bool inMainTaskbarBackground = false;
            bool hasDispatcher = false;
            bool const adopt = m_adoptTrees.load();
            IXamlDiagnostics* diag = nullptr;
            {
                std::lock_guard<std::recursive_mutex> lock(m_mutex);
                m_meta[element.Handle] = meta;
                auto it = m_meta.find(relation.Parent);
                if (it != m_meta.end()) {
                    parentType = it->second.type;
                }
                inMainTaskbarBackground = HasAncestorNameLocked(relation.Parent, L"BackgroundControl");
                hasDispatcher = (m_dispatcher != nullptr);
                std::wstring effectiveParentPreview = inMainTaskbarBackground ? L"Taskbar.BackgroundControl" : parentType;
                if (!IsInteresting(meta.type, meta.name, effectiveParentPreview) && hasDispatcher && !adopt) {
                    return S_OK;
                }
                diag = m_diag;
                if (diag) diag->AddRef();
            }

            if (!diag) return S_OK;

            IInspectable* raw = nullptr;
            HRESULT hr = diag->GetIInspectableFromHandle(element.Handle, &raw);
            diag->Release();
            if (FAILED(hr) || !raw) return S_OK;

            winrt::Windows::Foundation::IInspectable insp{raw, winrt::take_ownership_from_abi};
            if (auto depObj = insp.try_as<xaml::DependencyObject>()) {
                CaptureDispatcher(depObj);
                if (adopt) ScheduleAdoptTree(depObj);
                std::wstring effectiveParent = inMainTaskbarBackground ? L"Taskbar.BackgroundControl" : parentType;
                if (IsInteresting(meta.type, meta.name, effectiveParent)) {
                    {
                        std::lock_guard<std::recursive_mutex> lock(m_mutex);
                        m_tracked.push_back(TrackedElement{
                            winrt::make_weak(depObj),
                            meta.type,
                            meta.name,
                            effectiveParent,
                        });
                    }
                    auto dispatcher = depObj.Dispatcher();
                    auto typeCopy = meta.type;
                    auto nameCopy = meta.name;
                    auto parentTypeCopy = effectiveParent;
                    AddRef();
                    if (dispatcher && !dispatcher.HasThreadAccess()) {
                        dispatcher.RunAsync(
                            winrt::Windows::UI::Core::CoreDispatcherPriority::High,
                            [this, depObj, typeCopy, nameCopy, parentTypeCopy]() {
                                ApplyStyleIfMatch(depObj, typeCopy, nameCopy, parentTypeCopy);
                                Release();
                            });
                    } else {
                        ApplyStyleIfMatch(depObj, typeCopy, nameCopy, parentTypeCopy);
                        Release();
                    }
                }
            }
        } catch (...) {
        }
        return S_OK;
    }

    // IVisualTreeServiceCallback2
    HRESULT STDMETHODCALLTYPE OnElementStateChanged(
        InstanceHandle,
        VisualElementState,
        LPCWSTR) override {
        return S_OK;
    }

private:
    bool HasTaskbarFrameLocked() const {
        return std::any_of(m_meta.begin(), m_meta.end(), [](auto const& e) { return e.second.type == L"Taskbar.TaskbarFrame"; });
    }

    // Once a XAML thread older than the taskbar's has ended, Windows no longer lists the taskbar to a tap that attaches
    // later: attaching succeeds but reports nothing, until Explorer restarts. Elements added afterwards are still
    // reported, so the first one leads to the tree it sits in. Queued: its branch may not be in the tree yet.
    void ScheduleAdoptTree(xaml::DependencyObject const& obj) {
        try {
            auto dispatcher = obj.Dispatcher();
            if (!dispatcher) return;
            AddRef();
            try {
                dispatcher.RunAsync(
                    winrt::Windows::UI::Core::CoreDispatcherPriority::Normal,
                    [this, weak = winrt::make_weak(obj)]() {
                        if (auto el = weak.get()) AdoptTree(el);
                        Release();
                    });
            } catch (...) {
                Release();
            }
        } catch (...) {
        }
    }

    void AdoptTree(xaml::DependencyObject const& obj) {
        try {
            xaml::DependencyObject root = obj;
            while (auto parent = media::VisualTreeHelper::GetParent(root)) root = parent;
            std::vector<std::pair<xaml::DependencyObject, TrackedElement>> found;
            {
                std::lock_guard<std::recursive_mutex> lock(m_mutex);
                for (auto const& r : m_adoptedRoots) {
                    if (auto known = r.get(); known && known == root) return;
                }
                m_adoptedRoots.push_back(winrt::make_weak(root));
            }
            // Styling adds elements, so everything is collected before anything is styled.
            CollectInteresting(root, L"", false, found);
            for (auto const& [el, t] : found) {
                {
                    std::lock_guard<std::recursive_mutex> lock(m_mutex);
                    bool known = std::any_of(m_tracked.begin(), m_tracked.end(), [&el = el](TrackedElement const& k) {
                        auto cur = k.target.get();
                        return cur && cur == el;
                    });
                    if (known) continue;
                    m_tracked.push_back(t);
                }
                ApplyStyleIfMatch(el, t.type, t.name, t.parentType);
            }
        } catch (...) {
        }
    }

    static void CollectInteresting(
        xaml::DependencyObject const& node,
        std::wstring const& parentType,
        bool inTaskbarBackground,
        std::vector<std::pair<xaml::DependencyObject, TrackedElement>>& found) {
        std::wstring type(winrt::get_class_name(node));
        std::wstring name;
        if (auto fe = node.try_as<xaml::FrameworkElement>()) name = fe.Name();
        std::wstring effectiveParent = inTaskbarBackground ? L"Taskbar.BackgroundControl" : parentType;
        if (IsInteresting(type, name, effectiveParent)) {
            found.emplace_back(node, TrackedElement{winrt::make_weak(node), type, name, effectiveParent});
        }
        inTaskbarBackground = inTaskbarBackground || name == L"BackgroundControl";
        int count = media::VisualTreeHelper::GetChildrenCount(node);
        for (int i = 0; i < count; ++i) {
            CollectInteresting(media::VisualTreeHelper::GetChild(node, i), type, inTaskbarBackground, found);
        }
    }

    void CaptureDispatcher(xaml::DependencyObject const& obj) {
        try {
            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            if (!m_dispatcher) {
                m_dispatcher = obj.Dispatcher();
            }
        } catch (...) {
        }
    }

    bool HasAncestorNameLocked(InstanceHandle h, std::wstring const& targetName) const {
        InstanceHandle cur = h;
        for (int depth = 0; depth < 24 && cur != 0; ++depth) {
            auto it = m_meta.find(cur);
            if (it == m_meta.end()) break;
            if (it->second.name == targetName) return true;
            cur = it->second.parent;
        }
        return false;
    }

    static bool IsInteresting(
        std::wstring const& type,
        std::wstring const& name,
        std::wstring const& parentType) {
        return type == L"Taskbar.TaskbarFrame"
            || (name == L"RootGrid" && parentType == L"Taskbar.TaskbarFrame")
            || (type == L"Taskbar.ExperienceToggleButton" && name == L"LaunchListButton")
            || (type == L"Taskbar.TaskbarBackground" && name == L"BackgroundControl")
            || ((name == L"BackgroundFill" || name == L"BackgroundStroke")
                && parentType == L"Taskbar.BackgroundControl")
            || name == L"ScreenEdgeStroke"
            || name == L"HoverFlyoutBackgroundControl"
            || name == L"HoverFlyoutBackground"
            || type == L"SystemTray.SystemTrayFrame"
            || name == L"SystemTrayFrameGrid"
            || name == L"OverflowFlyoutBackgroundBorder"
            || type == L"Windows.UI.Xaml.Controls.FlyoutPresenter"
            || type == L"Windows.UI.Xaml.Controls.MenuFlyoutPresenter"
            || type == L"Windows.UI.Xaml.Controls.ToolTip"
            || name == L"SwitchAreaGrid"
            || name == L"NotificationCenterGrid"
            || name == L"CalendarCenterGrid"
            || name == L"ControlCenterRegion"
            || name == L"MediaTransportControlsRegion"
            || name == L"JumpListRestyledAcrylic"
            || name == L"SystemItemsAcrylic"
            || name == L"JumpListAcrylic"
            || name == L"AcrylicBorder"
            || name == L"AppBorder"
            || name == L"AccentAppBorder"
            || name == L"RunningIndicator"
            || name == L"LeftOverflowButtonDivider"
            || name == L"RightOverflowButtonDivider"
            || (name == L"ExperienceToggleButtonRootPanel"
                && parentType == L"Taskbar.AugmentedEntryPointButton");
    }

    void SaveAndSet(
        xaml::DependencyObject const& obj,
        xaml::DependencyProperty const& prop,
        winrt::Windows::Foundation::IInspectable const& value) {
        try {
            auto local = obj.ReadLocalValue(prop);
            SavedProp saved;
            saved.target = winrt::make_weak(obj);
            saved.prop = prop;
            saved.wasUnset = (local == xaml::DependencyProperty::UnsetValue());
            {
                TaskbarEdge edge = GetTaskbarEdge();
                saved.vertical = (edge == TaskbarEdge::Left || edge == TaskbarEdge::Right);
            }
            if (!saved.wasUnset) {
                saved.original = local;
            }
            {
                std::lock_guard<std::recursive_mutex> lock(m_mutex);
                m_saved.push_back(std::move(saved));
            }
            obj.SetValue(prop, value);
        } catch (...) {
        }
    }

    // Records the original Explorer value at most once per (object, property), regardless of orientation.
    // Checking across all orientations prevents a later edge switch from mistaking PuwBar's own previous
    // override (e.g. horizontal Margin(250,0,250,0)) for an Explorer original; properties first touched after
    // an edge change (e.g. Height when moving to vertical) are still captured once and restored on exit.
    void SaveOnceAndSet(
        xaml::DependencyObject const& obj,
        xaml::DependencyProperty const& prop,
        winrt::Windows::Foundation::IInspectable const& value) {
        try {
            bool alreadySaved = false;
            void* objAbi = winrt::get_abi(obj);
            void* propAbi = winrt::get_abi(prop);
            {
                std::lock_guard<std::recursive_mutex> lock(m_mutex);
                for (auto const& s : m_saved) {
                    if (winrt::get_abi(s.prop) == propAbi) {
                        if (auto existing = s.target.get()) {
                            if (winrt::get_abi(existing) == objAbi) {
                                alreadySaved = true;
                                break;
                            }
                        }
                    }
                }
            }
            if (!alreadySaved) {
                SaveAndSet(obj, prop, value);
            } else {
                obj.SetValue(prop, value);
            }
        } catch (...) {
        }
    }

    void StyleNativeAcrylicInPlace(media::AcrylicBrush const& ac) {
        try {
            {
                std::lock_guard<std::recursive_mutex> lock(m_mutex);
                m_savedAcrylics.push_back(SavedAcrylic{
                    winrt::make_weak(ac),
                    ac.TintColor(),
                    ac.TintOpacity(),
                    ac.TintLuminosityOpacity(),
                });
            }
            ac.AlwaysUseFallback(false);
            double const veil = std::clamp<double>(ComputeGlassDarkAlpha(ReadGlassConfig(), false), 0.0, 0.78);
            ac.TintColor(winrt::Windows::UI::Color{255, 12, 14, 18});
            ac.TintOpacity(veil);
            ac.TintLuminosityOpacity(0.10);
        } catch (...) {
        }
    }

    void LockGlassBackground(xaml::DependencyObject const& obj, xaml::DependencyProperty const& prop) {
        try {
            auto token = obj.RegisterPropertyChangedCallback(
                prop,
                [](xaml::DependencyObject const& sender, xaml::DependencyProperty const& dp) {
                    try {
                        auto cur = sender.GetValue(dp);
                        if (!cur || cur.try_as<media::AcrylicBrush>() || cur.try_as<media::SolidColorBrush>()) {
                            sender.SetValue(dp, MakePuwGlass(sender));
                        }
                    } catch (...) {
                    }
                });
            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            m_propCallbacks.push_back({winrt::make_weak(obj), prop, token});
        } catch (...) {
        }
    }

    void ApplyLayoutProps(
        xaml::DependencyObject const& obj,
        std::wstring const& type,
        std::wstring const& name,
        std::wstring const& parentType,
        bool save) {
        TaskbarEdge edge = GetTaskbarEdge();
        bool vertical = (edge == TaskbarEdge::Left || edge == TaskbarEdge::Right);
        bool startAligned = IsTaskbarAlignedStart();

        auto setProp = [&](xaml::DependencyProperty const& prop, winrt::Windows::Foundation::IInspectable const& val) {
            if (save) {
                SaveAndSet(obj, prop, val);
            } else {
                SaveOnceAndSet(obj, prop, val);
            }
        };

        if (type == L"Taskbar.TaskbarFrame"
            || (name == L"RootGrid" && parentType == L"Taskbar.TaskbarFrame")
            || (type == L"Taskbar.ExperienceToggleButton" && name == L"LaunchListButton")
            || name == L"SystemTrayFrameGrid"
            || (name == L"ExperienceToggleButtonRootPanel" && parentType == L"Taskbar.AugmentedEntryPointButton")) {
            return;
        }

        if (name == L"RunningIndicator") {
            if (edge == TaskbarEdge::Right) {
                setProp(xaml::FrameworkElement::HorizontalAlignmentProperty(), winrt::box_value(xaml::HorizontalAlignment::Right));
                setProp(xaml::FrameworkElement::MarginProperty(), winrt::box_value(xaml::Thickness{1.0, 1.0, 1.0, 1.0}));
            } else if (edge == TaskbarEdge::Left) {
                setProp(xaml::FrameworkElement::HorizontalAlignmentProperty(), winrt::box_value(xaml::HorizontalAlignment::Left));
                setProp(xaml::FrameworkElement::MarginProperty(), winrt::box_value(xaml::Thickness{1.0, 1.0, 1.0, 1.0}));
            } else {
                setProp(xaml::FrameworkElement::HorizontalAlignmentProperty(), winrt::box_value(xaml::HorizontalAlignment::Center));
                setProp(xaml::FrameworkElement::MarginProperty(), winrt::box_value(xaml::Thickness{1.0, 1.0, 1.0, 1.0}));
            }
            return;
        }

        if (name == L"ExperienceToggleButtonRootPanel"
            && parentType == L"Taskbar.AugmentedEntryPointButton") {
            if (ReadGlassConfig().style == STYLE_CLEAR) return;
            bool reflectMode = (ReadGlassConfig().style == STYLE_ICON_REFLECT) && (edge == TaskbarEdge::Bottom || edge == TaskbarEdge::Top);
            xaml::Thickness margin = vertical
                ? (edge == TaskbarEdge::Right ? xaml::Thickness{2.0, 8.0, 4.0, 0.0} : xaml::Thickness{4.0, 8.0, 2.0, 0.0})
                : (reflectMode
                    ? xaml::Thickness{8.0, 0.0, 0.0, 6.0}
                    : (edge == TaskbarEdge::Top ? xaml::Thickness{8.0, 4.0, 0.0, 2.0} : xaml::Thickness{8.0, 2.0, 0.0, 4.0}));
            xaml::Thickness pad = vertical
                ? xaml::Thickness{0.0, 4.0, 0.0, 4.0}
                : xaml::Thickness{6.0, 0.0, 6.0, 0.0};
            setProp(xaml::FrameworkElement::MarginProperty(), winrt::box_value(margin));
            if (obj.try_as<controls::Grid>()) {
                setProp(controls::Grid::PaddingProperty(), winrt::box_value(pad));
            }
        }
    }

    struct ClockSpanInfo {
        bool found = false;
        float left = 1e9f;
        float right = -1.0f;
        float dateTop = 0.0f;
        float dateHeight = 0.0f;
    };

    // Finds exact bounds of TimeInnerTextBlock & DateInnerTextBlock (verified from Windows 11 SystemTray.dll,
    // nested ~16-18 levels deep inside SystemTrayFrameGrid -> OmniButtonRight -> ClockButton -> DateTimeIconContent).
    static void ScanSystemTrayClock(
        xaml::DependencyObject const& node,
        xaml::UIElement const& trayRootEl,
        float midlineBottomY,
        ClockSpanInfo& info,
        bool namedOnly,
        int depth = 0) {
        if (!node || depth > 32) return;
        try {
            if (node.try_as<controls::TextBlock>()) {
                if (auto fe = node.try_as<xaml::FrameworkElement>()) {
                    double aw = fe.ActualWidth();
                    double ah = fe.ActualHeight();
                    if (fe.Visibility() == xaml::Visibility::Visible && aw >= 12.0 && ah >= 6.0) {
                        auto nm = fe.Name();
                        auto pt = fe.TransformToVisual(trayRootEl).TransformPoint(winrt::Windows::Foundation::Point{0.0f, 0.0f});
                        float bottom = pt.Y + static_cast<float>(ah);
                        bool named = (nm == L"DateInnerTextBlock" || nm == L"TimeInnerTextBlock");
                        bool isClockPart = named || (!namedOnly && bottom > midlineBottomY);
                        if (isClockPart) {
                            float l = pt.X - 3.0f;
                            float r = pt.X + static_cast<float>(aw) + 3.0f;
                            if (l < info.left) info.left = l;
                            if (r > info.right) info.right = r;
                            if (nm == L"DateInnerTextBlock" || bottom > info.dateTop + info.dateHeight) {
                                info.dateTop = pt.Y;
                                info.dateHeight = static_cast<float>(ah);
                                info.found = true;
                            }
                        }
                    }
                }
            }
            int count = media::VisualTreeHelper::GetChildrenCount(node);
            for (int i = 0; i < count; ++i) {
                ScanSystemTrayClock(
                    media::VisualTreeHelper::GetChild(node, i),
                    trayRootEl,
                    midlineBottomY,
                    info,
                    namedOnly,
                    depth + 1);
            }
        } catch (...) {
        }
    }

    struct ReflectionBand {
        comp::CompositionVisualSurface surface{nullptr};
        comp::SpriteVisual sprite{nullptr};
    };

    // Floor reflection tuning (Leopard-dock style): the mirror is spread from the icon base down
    // to the bottom of the taskbar frame, flattened to fit that space like a glass floor.
    static constexpr float kReflMinScaleY = 0.30f;
    static constexpr float kReflMaxScaleY = 0.85f;
    static constexpr float kReflIconGap = 1.0f;  // thin air gap between icon base and its reflection
    static constexpr float kReflDateGap = 0.8f;  // clock date line has no indicator below it

    static ReflectionBand CreateReflectionBand(
        comp::Compositor const& compositor,
        comp::Visual const& sourceVisual) {
        constexpr float maskEndY = 0.05f; // fade runs almost to the floor (screen bottom)
        auto visSurface = compositor.CreateVisualSurface();
        visSurface.SourceVisual(sourceVisual);

        auto surfBrush = compositor.CreateSurfaceBrush(visSurface);
        surfBrush.Stretch(comp::CompositionStretch::Fill);
        surfBrush.BitmapInterpolationMode(comp::CompositionBitmapInterpolationMode::Linear);

        // No blur: on 18-24px icons it dissolves the mirror; the gradient fade gives the softness.
        auto gradMask = compositor.CreateLinearGradientBrush();
        gradMask.MappingMode(comp::CompositionMappingMode::Relative);
        gradMask.StartPoint(num::float2{0.5f, 1.0f});
        gradMask.EndPoint(num::float2{0.5f, maskEndY});
        gradMask.ColorStops().Append(compositor.CreateColorGradientStop(0.0f, winrt::Windows::UI::Color{138, 255, 255, 255}));
        gradMask.ColorStops().Append(compositor.CreateColorGradientStop(0.45f, winrt::Windows::UI::Color{58, 255, 255, 255}));
        gradMask.ColorStops().Append(compositor.CreateColorGradientStop(1.0f, winrt::Windows::UI::Color{0, 255, 255, 255}));

        auto maskBrush = compositor.CreateMaskBrush();
        maskBrush.Source(surfBrush);
        maskBrush.Mask(gradMask);

        auto sprite = compositor.CreateSpriteVisual();
        sprite.Brush(maskBrush);
        return ReflectionBand{visSurface, sprite};
    }

    static void PlaceBand(
        ReflectionBand const& band,
        float basePtX,
        float basePtY,
        float xStart,
        float width,
        float sliceTop,
        float sliceH,
        float gapPx,
        float floorY) {
        if (width <= 1.0f || sliceH <= 2.0f) {
            band.sprite.IsVisible(false);
            return;
        }
        band.sprite.IsVisible(true);
        band.surface.SourceOffset(num::float2{xStart, sliceTop});
        band.surface.SourceSize(num::float2{width, sliceH});
        band.sprite.Size(num::float2{width, sliceH});
        float topOfRefl = basePtY + sliceTop + sliceH + gapPx;
        float scaleY = (floorY - topOfRefl) / sliceH;
        scaleY = std::clamp(scaleY, kReflMinScaleY, kReflMaxScaleY);
        band.sprite.Scale(num::float3{1.0f, -scaleY, 1.0f});
        band.sprite.Offset(num::float3{basePtX + xStart, topOfRefl + sliceH * scaleY, 0.0f});
    }

    static bool UpdateStripReflectionGeometry(
        xaml::FrameworkElement const& stripFe,
        xaml::UIElement const& stripEl,
        xaml::UIElement const& frameEl,
        ReflectionBand const& leftBand,
        ReflectionBand const& clockBand,
        ReflectionBand const& rightBand,
        bool isSystemTray) {
        try {
            float rw = static_cast<float>(stripFe.ActualWidth());
            float rh = static_cast<float>(stripFe.ActualHeight());
            if (rw < 8.0f || rh < 24.0f) return false;

            auto pt = stripFe.TransformToVisual(frameEl).TransformPoint(winrt::Windows::Foundation::Point{0.0f, 0.0f});
            // Glass floor ends at the bottom of the taskbar frame (screen bottom on a bottom taskbar).
            float floorY = 1e6f;
            if (auto frameFe = frameEl.try_as<xaml::FrameworkElement>()) {
                floorY = static_cast<float>(frameFe.ActualHeight());
            }

            if (!isSystemTray) {
                float iconTop = (rh - 24.0f) * 0.5f;
                if (iconTop < 0.0f) iconTop = 0.0f;
                PlaceBand(leftBand, pt.X, pt.Y, 0.0f, rw, iconTop, 24.0f, kReflIconGap, floorY);
                return true;
            }

            // Tray icons are 16px; a taller slice mirrors blank rows and pushes the reflection away.
            float iconSliceH = 16.0f;
            float iconTop = (rh - iconSliceH) * 0.5f;
            if (iconTop < 0.0f) iconTop = 0.0f;

            // Trust the named clock TextBlocks first. The "below the midline" heuristic can grab tray
            // glyphs (e.g. the ^ chevron) while a restyle is mid-layout, swallowing the icon band.
            ClockSpanInfo clk;
            ScanSystemTrayClock(stripFe, stripEl, iconTop + iconSliceH + 1.0f, clk, true);
            if (!clk.found) {
                clk = ClockSpanInfo{};
                ScanSystemTrayClock(stripFe, stripEl, iconTop + iconSliceH + 1.0f, clk, false);
            }
            if (clk.found && clk.right > clk.left && clk.dateHeight > 4.0f) {
                float cL = (clk.left < 0.0f) ? 0.0f : clk.left;
                float cR = (clk.right > rw) ? rw : clk.right;
                PlaceBand(leftBand, pt.X, pt.Y, 0.0f, cL, iconTop, iconSliceH, kReflIconGap, floorY);

                // Reflect only the bottom date line (DateInnerTextBlock) right beneath its baseline with clean air gap.
                PlaceBand(clockBand, pt.X, pt.Y, cL, cR - cL, clk.dateTop, clk.dateHeight, kReflDateGap, floorY);

                PlaceBand(rightBand, pt.X, pt.Y, cR, rw - cR, iconTop, iconSliceH, kReflIconGap, floorY);
                return true;
            }

            PlaceBand(leftBand, pt.X, pt.Y, 0.0f, rw, iconTop, iconSliceH, kReflIconGap, floorY);
            if (clockBand.sprite) clockBand.sprite.IsVisible(false);
            if (rightBand.sprite) rightBand.sprite.IsVisible(false);
            return false;
        } catch (...) {
            return false;
        }
    }

    void AttachStripReflection(xaml::DependencyObject const& stripObj, bool isSystemTray = false) {
        TaskbarEdge edge = GetTaskbarEdge();
        if (edge != TaskbarEdge::Bottom && edge != TaskbarEdge::Top) return;
        try {
            auto stripFe = stripObj.try_as<xaml::FrameworkElement>();
            auto stripEl = stripObj.try_as<xaml::UIElement>();
            if (!stripFe || !stripEl) return;

            auto frameObj = media::VisualTreeHelper::GetParent(stripObj);
            if (!frameObj) return;
            auto frameEl = frameObj.try_as<xaml::UIElement>();
            if (!frameEl) return;

            auto sourceVisual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(stripEl);
            auto hostVisual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(frameEl);
            if (!sourceVisual || !hostVisual) return;
            auto compositor = hostVisual.Compositor();
            if (!compositor) return;

            if (!isSystemTray) {
                auto band = CreateReflectionBand(compositor, sourceVisual);
                ReflectionBand empty{};
                UpdateStripReflectionGeometry(stripFe, stripEl, frameEl, band, empty, empty, false);

                auto weakStrip = winrt::make_weak(stripFe);
                auto weakStripEl = winrt::make_weak(stripEl);
                auto weakFrame = winrt::make_weak(frameEl);
                auto token = stripFe.SizeChanged(
                    [weakStrip, weakStripEl, weakFrame, band](
                        winrt::Windows::Foundation::IInspectable const&,
                        xaml::SizeChangedEventArgs const&) {
                        if (auto st = weakStrip.get()) {
                            if (auto se = weakStripEl.get()) {
                                if (auto fr = weakFrame.get()) {
                                    ReflectionBand empty{};
                                    UpdateStripReflectionGeometry(st, se, fr, band, empty, empty, false);
                                }
                            }
                        }
                    });

                xaml::Hosting::ElementCompositionPreview::SetElementChildVisual(frameEl, band.sprite);

                std::lock_guard<std::recursive_mutex> lock(m_mutex);
                m_sizeCallbacks.push_back({weakStrip, token});
                m_childVisualTargets.push_back(SavedChildVisual{weakFrame, band.sprite, {}, {}, false});
                return;
            }

            // System Tray: 3 independent baseline bands inside a single ContainerVisual
            auto container = compositor.CreateContainerVisual();
            auto leftBand = CreateReflectionBand(compositor, sourceVisual);
            auto clockBand = CreateReflectionBand(compositor, sourceVisual);
            auto rightBand = CreateReflectionBand(compositor, sourceVisual);
            container.Children().InsertAtTop(leftBand.sprite);
            container.Children().InsertAtTop(clockBand.sprite);
            container.Children().InsertAtTop(rightBand.sprite);

            bool readyNow = UpdateStripReflectionGeometry(stripFe, stripEl, frameEl, leftBand, clockBand, rightBand, true);

            auto weakStrip = winrt::make_weak(stripFe);
            auto weakStripEl = winrt::make_weak(stripEl);
            auto weakFrame = winrt::make_weak(frameEl);
            auto token = stripFe.SizeChanged(
                [weakStrip, weakStripEl, weakFrame, leftBand, clockBand, rightBand](
                    winrt::Windows::Foundation::IInspectable const&,
                    xaml::SizeChangedEventArgs const&) {
                    if (auto st = weakStrip.get()) {
                        if (auto se = weakStripEl.get()) {
                            if (auto fr = weakFrame.get()) {
                                UpdateStripReflectionGeometry(st, se, fr, leftBand, clockBand, rightBand, true);
                            }
                        }
                    }
                });

            // Re-measure on the next layout passes: DateInnerTextBlock (~17 levels deep) may not be laid
            // out yet, and on a style reload the tray margins change without resizing it (no SizeChanged).
            // Capped at 90 ticks, and stops early once the clock was found on a few passes in a row, so
            // idle CPU stays strictly 0%.
            winrt::event_token savedLayoutTok{};
            {
                auto tries = std::make_shared<int>(0);
                auto stable = std::make_shared<int>(readyNow ? 1 : 0);
                auto layoutTok = std::make_shared<winrt::event_token>();
                *layoutTok = stripFe.LayoutUpdated(
                    [weakStrip, weakStripEl, weakFrame, container, leftBand, clockBand, rightBand, tries, stable, layoutTok](
                        winrt::Windows::Foundation::IInspectable const&,
                        winrt::Windows::Foundation::IInspectable const&) {
                        auto st = weakStrip.get();
                        auto se = weakStripEl.get();
                        auto fr = weakFrame.get();
                        if (!st || !se || !fr) return;
                        try {
                            if (!container.IsVisible()) {
                                st.LayoutUpdated(*layoutTok);
                                return;
                            }
                        } catch (...) {
                            return;
                        }
                        bool done = UpdateStripReflectionGeometry(st, se, fr, leftBand, clockBand, rightBand, true);                        *stable = done ? *stable + 1 : 0;
                        if (*stable >= 4 || ++(*tries) >= 90) {
                            try { st.LayoutUpdated(*layoutTok); } catch (...) {}
                        }
                    });
                savedLayoutTok = *layoutTok;
            }

            xaml::Hosting::ElementCompositionPreview::SetElementChildVisual(frameEl, container);

            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            m_sizeCallbacks.push_back({weakStrip, token});
            m_childVisualTargets.push_back(SavedChildVisual{weakFrame, container, weakStrip, savedLayoutTok, true});
        } catch (...) {
        }
    }

    // Positions TaskbarFrame and SystemTrayFrame side-by-side (or stacked vertically) as one joined pill
    // when MergeTray is enabled, using RenderTransform only so Explorer's native layout stays untouched.
    void UpdateMergedDockLayout() {
        SyncMergedDockShift(ReadGlassConfig());
        ScheduleLiquidPublish();
    }

    // Cuts a main-taskbar container's hit area to the glass band; PublishLiquidPills keeps the band current.
    void ClipToGlassBand(xaml::FrameworkElement const& fe) {
        if (!fe || !UsesOverlayPills(ReadGlassConfig().style)) return;
        for (auto const& c : g_glassHitClips) {
            if (auto e = c.el.get(); e && e == fe) return;
        }
        media::RectangleGeometry geom;
        geom.Rect(winrt::Windows::Foundation::Rect{-10000.0f, -10000.0f, 30000.0f, 30000.0f});
        SaveAndSet(fe, xaml::UIElement::ClipProperty(), geom);
        g_glassHitClips.push_back({winrt::make_weak(fe), geom});
        ScheduleLiquidPublish();
    }

    void RestoreSplitTrayHoverCorners() {
        std::vector<SavedHoverCorner> saved;
        {
            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            saved.swap(m_savedHoverCorners);
        }
        for (auto it = saved.rbegin(); it != saved.rend(); ++it) {
            try {
                if (auto obj = it->target.get()) {
                    auto orig = it->original;
                    bool isGrid = it->isGrid;
                    RunOnObjectThread(obj, [obj, orig, isGrid]() {
                        try {
                            if (isGrid) {
                                if (auto g = obj.try_as<controls::Grid>()) g.CornerRadius(orig);
                            } else {
                                if (auto b = obj.try_as<controls::Border>()) b.CornerRadius(orig);
                            }
                        } catch (...) {
                        }
                    });
                }
            } catch (...) {
            }
        }
    }

    void RoundSplitTrayHoverCorners(xaml::DependencyObject const& root, GlassConfig const& cfg) {
        if (!root || !UsesOverlayPills(cfg.style) || (cfg.trayLayout & TRAY_SPLIT) == 0) {
            RestoreSplitTrayHoverCorners();
            if (!root) return;
            std::function<void(xaml::DependencyObject const&, int)> resetWalk =
                [&](xaml::DependencyObject const& node, int depth) {
                    if (!node || depth > 24) return;
                    try {
                        if (auto fe = node.try_as<xaml::FrameworkElement>()) {
                            std::wstring cname(fe.Name());
                            if (cname == L"OverflowFlyoutList" || cname == L"OverflowFlyoutBackgroundBorder") return;
                            if (cname == L"BackgroundBorder") {
                                if (auto b = node.try_as<controls::Border>()) {
                                    if (b.CornerRadius().TopLeft > 5.0) {
                                        b.ClearValue(controls::Border::CornerRadiusProperty());
                                        if (b.CornerRadius().TopLeft < 0.5) {
                                            b.CornerRadius(xaml::CornerRadius{4.0, 4.0, 4.0, 4.0});
                                        }
                                    }
                                }
                            } else if (cname == L"ContentGrid" || cname == L"ContainerGrid") {
                                if (auto g = node.try_as<controls::Grid>()) {
                                    if (g.CornerRadius().TopLeft > 5.0) {
                                        g.ClearValue(controls::Grid::CornerRadiusProperty());
                                    }
                                }
                            }
                        }
                        int cnt = media::VisualTreeHelper::GetChildrenCount(node);
                        for (int i = 0; i < cnt; ++i) {
                            resetWalk(media::VisualTreeHelper::GetChild(node, i), depth + 1);
                        }
                    } catch (...) {
                    }
                };
            resetWalk(root, 0);
            return;
        }
        double cr = (std::max)(4.0, PillRadius(cfg.style) - 1.0);
        xaml::CornerRadius want{cr, cr, cr, cr};
        auto rememberOnce = [&](xaml::DependencyObject const& node, xaml::CornerRadius const& orig, bool isGrid) {
            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            for (auto const& s : m_savedHoverCorners) {
                if (auto existing = s.target.get(); existing && existing == node) return;
            }
            m_savedHoverCorners.push_back(SavedHoverCorner{winrt::make_weak(node), orig, isGrid});
        };
        std::function<void(xaml::DependencyObject const&, int)> walk =
            [&](xaml::DependencyObject const& node, int depth) {
                if (!node || depth > 24) return;
                try {
                    if (auto fe = node.try_as<xaml::FrameworkElement>()) {
                        std::wstring cname(fe.Name());
                        if (cname == L"OverflowFlyoutList" || cname == L"OverflowFlyoutBackgroundBorder") return;
                        if (cname == L"BackgroundBorder") {
                            if (auto b = node.try_as<controls::Border>()) {
                                auto cur = b.CornerRadius();
                                if (std::abs(cur.TopLeft - cr) > 0.25 || std::abs(cur.BottomRight - cr) > 0.25) {
                                    rememberOnce(node, cur, false);
                                    b.CornerRadius(want);
                                }
                            }
                        } else if (cname == L"ContentGrid" || cname == L"ContainerGrid") {
                            if (auto g = node.try_as<controls::Grid>()) {
                                auto cur = g.CornerRadius();
                                if (std::abs(cur.TopLeft - cr) > 0.25 || std::abs(cur.BottomRight - cr) > 0.25) {
                                    rememberOnce(node, cur, true);
                                    g.CornerRadius(want);
                                }
                            }
                        }
                    }
                    int cnt = media::VisualTreeHelper::GetChildrenCount(node);
                    for (int i = 0; i < cnt; ++i) {
                        walk(media::VisualTreeHelper::GetChild(node, i), depth + 1);
                    }
                } catch (...) {
                }
            };
        walk(root, 0);
    }

    void ApplyStyleIfMatch(
        xaml::DependencyObject const& obj,
        std::wstring const& type,
        std::wstring const& name,
        std::wstring const& parentType) {
        // Exit already asked for the native look: elements created from now on (flyouts, a restarted host) stay native.
        if (ReadGlassConfig().stop) return;
        // 1. TaskbarFrame: track reference for MergeTray shift; keep native Explorer layout untouched.
        if (type == L"Taskbar.TaskbarFrame") {
            if (!OnOtherTaskbar(obj)) {
                g_overlayTaskFrame = winrt::make_weak(obj);
                std::lock_guard<std::recursive_mutex> lock(m_mutex);
                m_taskbarFrame = winrt::make_weak(obj);
            }
            // Only now is PuwBar really attached: Windows reports success even when the tap never sees the taskbar.
            if (HANDLE ready = OpenEventW(EVENT_MODIFY_STATE, FALSE, L"Local\\PuwBar.TapReady")) {
                SetEvent(ready);
                CloseHandle(ready);
            }
            UpdateMergedDockLayout();
            return;
        }

        if (type == L"SystemTray.SystemTrayFrame") {
            if (OnOtherTaskbar(obj)) return;
            g_overlayTrayFrame = winrt::make_weak(obj);
            {
                std::lock_guard<std::recursive_mutex> lock(m_mutex);
                m_trayFrame = winrt::make_weak(obj);
            }
            UpdateMergedDockLayout();
            return;
        }

        // 2. RootGrid inside TaskbarFrame: measure real button bounds for D3D11 overlay (or strip reflection).
        if (name == L"RootGrid" && parentType == L"Taskbar.TaskbarFrame") {
            GlassConfig cfg = ReadGlassConfig();
            if (OnOtherTaskbar(obj)) {
                if (cfg.style == STYLE_ICON_REFLECT) AttachStripReflection(obj);
                if (auto fe = obj.try_as<xaml::FrameworkElement>()) RegisterOtherTaskbarGrid(fe, false);
                return;
            }
            if (auto fe = obj.try_as<xaml::FrameworkElement>()) {
                if (IsMainTaskbarElement(fe)) {
                    g_overlayRootGrid = winrt::make_weak(fe);
                    {
                        // Reloads and teardown must run on the thread that owns the taskbar: Explorer has other XAML
                        // threads, and from those the pill layer cannot be removed and stays over every later style.
                        std::lock_guard<std::recursive_mutex> lock(m_mutex);
                        m_dispatcher = fe.Dispatcher();
                    }
                    ClipToGlassBand(fe);
                }
                try {
                    auto tok = fe.SizeChanged([this](winrt::Windows::Foundation::IInspectable const&, xaml::SizeChangedEventArgs const&) {
                        UpdateMergedDockLayout();
                    });
                    std::lock_guard<std::recursive_mutex> lock(m_mutex);
                    m_sizeCallbacks.push_back({winrt::make_weak(fe), tok});
                } catch (...) {}
            }
            if (TracksTaskbar(cfg)) {
                TrackLiquidPill(obj);
            }
            UpdateMergedDockLayout();
            if (cfg.style == STYLE_ICON_REFLECT) {
                AttachStripReflection(obj);
            }
            return;
        }

        // 3. Hide the full-width background & stroke of every styled taskbar (never collapse HoverFlyoutBackgroundControl!)
        if ((type == L"Taskbar.TaskbarBackground" && name == L"BackgroundControl")
            || ((name == L"BackgroundFill" || name == L"BackgroundStroke")
                && parentType == L"Taskbar.BackgroundControl")
            || name == L"ScreenEdgeStroke") {
            if (name == L"BackgroundFill" && !OnOtherTaskbar(obj)) {
                if (auto sh = obj.try_as<shapes::Shape>()) {
                    g_nativeBackgroundFill = winrt::make_weak(sh);
                }
            }
            auto collapse = [this, weak = winrt::make_weak(obj)]() {
                if (auto part = weak.get()) {
                    SaveAndSet(part, xaml::UIElement::VisibilityProperty(), winrt::box_value(xaml::Visibility::Collapsed));
                }
            };
            // The hold waits for the shader window, which covers the main monitor alone; the other taskbars' glass
            // is drawn in their own trees and needs no waiting.
            if (g_firstStyling && UsesD3dOverlay(ReadGlassConfig().style) && !OnOtherTaskbar(obj) && LiquidGlassPending()) {
                HoldBackground(collapse);
            } else {
                collapse();
            }
            return;
        }

        if (type == L"Taskbar.ExperienceToggleButton" && name == L"LaunchListButton") {
            return;
        }

        // 3c. Replace thumbnail hover preview background with PuwBar frosted glass (when enabled)
        if (name == L"HoverFlyoutBackgroundControl") {
            if ((ReadGlassConfig().surfaces & SURF_THUMBNAIL) != 0) {
                SaveAndSet(obj, xaml::UIElement::VisibilityProperty(), winrt::box_value(xaml::Visibility::Collapsed));
            }
            return;
        }

        if (name == L"HoverFlyoutBackground") {
            if ((ReadGlassConfig().surfaces & SURF_THUMBNAIL) != 0) {
                SaveAndSet(obj, controls::Border::BackgroundProperty(), MakePuwGlass(obj));
                SaveAndSet(obj, controls::Border::BackgroundSizingProperty(), winrt::box_value(controls::BackgroundSizing::InnerBorderEdge));
                SaveAndSet(obj, controls::Border::CornerRadiusProperty(), winrt::box_value(xaml::CornerRadius{12.0, 12.0, 12.0, 12.0}));
                SaveAndSet(obj, controls::Border::BorderBrushProperty(), MakePuwBorder());
                SaveAndSet(obj, controls::Border::BorderThicknessProperty(), winrt::box_value(xaml::Thickness{1.0, 1.0, 1.0, 1.0}));
                SoftenFlyoutShadow(obj, 0.0f);
            }
            return;
        }

        // 4. SystemTrayFrameGrid: measure tray bounds for D3D11 overlay (or strip reflection).
        if (name == L"SystemTrayFrameGrid") {
            GlassConfig cfg = ReadGlassConfig();
            if (OnOtherTaskbar(obj)) {
                if (cfg.style == STYLE_ICON_REFLECT) AttachStripReflection(obj, true);
                if (auto fe = obj.try_as<xaml::FrameworkElement>()) RegisterOtherTaskbarGrid(fe, true);
                return;
            }
            if (auto fe = obj.try_as<xaml::FrameworkElement>()) {
                if (IsMainTaskbarElement(fe)) {
                    g_overlayTrayGrid = winrt::make_weak(fe);
                    ClipToGlassBand(fe);
                }
                try {
                    auto tok = fe.SizeChanged([this](winrt::Windows::Foundation::IInspectable const&, xaml::SizeChangedEventArgs const&) {
                        if (auto tg = m_trayGrid.get()) RoundSplitTrayHoverCorners(tg, ReadGlassConfig());
                        UpdateMergedDockLayout();
                    });
                    std::lock_guard<std::recursive_mutex> lock(m_mutex);
                    m_trayGrid = winrt::make_weak(fe);
                    m_sizeCallbacks.push_back({winrt::make_weak(fe), tok});
                } catch (...) {}
            }
            if (TracksTaskbar(cfg)) {
                TrackLiquidPill(obj);
            }
            RoundSplitTrayHoverCorners(obj, cfg);
            UpdateMergedDockLayout();
            if (cfg.style == STYLE_ICON_REFLECT) {
                AttachStripReflection(obj, true);
            }
            return;
        }

        // 5. Matching glass background (12px blur + 65% dark-smoke veil) for tray overflow & taskbar '...' flyouts
        if (name == L"OverflowFlyoutBackgroundBorder") {
            SaveAndSet(obj, controls::Border::BackgroundProperty(), MakePuwGlass(obj));
            SaveAndSet(obj, controls::Border::BackgroundSizingProperty(), winrt::box_value(controls::BackgroundSizing::InnerBorderEdge));
            SaveAndSet(obj, controls::Border::CornerRadiusProperty(), winrt::box_value(xaml::CornerRadius{12.0, 12.0, 12.0, 12.0}));
            SaveAndSet(obj, controls::Border::BorderBrushProperty(), MakePuwBorder());
            SaveAndSet(obj, controls::Border::BorderThicknessProperty(), winrt::box_value(xaml::Thickness{1.0, 1.0, 1.0, 1.0}));
            SoftenFlyoutShadow(obj, 0.0f);
            AlignOverflowPopupToChevron();
            if (auto fe = obj.try_as<xaml::FrameworkElement>()) {
                try {
                    auto ltok = fe.LayoutUpdated([](winrt::Windows::Foundation::IInspectable const&, winrt::Windows::Foundation::IInspectable const&) {
                        AlignOverflowPopupToChevron();
                    });
                    auto stok = fe.SizeChanged([](winrt::Windows::Foundation::IInspectable const&, xaml::SizeChangedEventArgs const&) {
                        AlignOverflowPopupToChevron();
                    });
                    std::lock_guard<std::recursive_mutex> lock(m_mutex);
                    m_layoutCallbacks.push_back({winrt::make_weak(fe), ltok});
                    m_sizeCallbacks.push_back({winrt::make_weak(fe), stok});
                } catch (...) {
                }
            }
            return;
        }

        if (type == L"Windows.UI.Xaml.Controls.FlyoutPresenter") {
            SaveAndSet(obj, controls::Control::BackgroundProperty(), MakePuwGlass(obj));
            SaveAndSet(obj, controls::Control::CornerRadiusProperty(), winrt::box_value(xaml::CornerRadius{12.0, 12.0, 12.0, 12.0}));
            SaveAndSet(obj, controls::Control::BorderBrushProperty(), MakePuwBorder());
            SaveAndSet(obj, controls::Control::BorderThicknessProperty(), winrt::box_value(xaml::Thickness{1.0, 1.0, 1.0, 1.0}));
            SaveAndSet(obj, controls::Control::PaddingProperty(), winrt::box_value(xaml::Thickness{2.0, 4.0, 2.0, 4.0}));
            SoftenFlyoutShadow(obj);
            return;
        }

        // 5b. Context menus (system tray right-click, Start button Win+X): keep the native AcrylicBrush and tune
        // it in place. Nothing else works here: the composition glass as the menu's Background makes the items
        // unclickable (confirmed on a freshly restarted Explorer), and placed behind the menu it finds nothing to
        // blur (tried with the plain and the host backdrop, with and without a native acrylic to enable it). So
        // this menu has the native blur and a fixed tint, without the per-pixel auto contrast.
        if (type == L"Windows.UI.Xaml.Controls.MenuFlyoutPresenter") {
            try {
                if (auto ctrl = obj.try_as<controls::Control>()) {
                    if (auto ac = ctrl.Background().try_as<media::AcrylicBrush>()) {
                        StyleNativeAcrylicInPlace(ac);
                    }
                }
            } catch (...) {
            }
            SaveAndSet(obj, controls::Control::CornerRadiusProperty(), winrt::box_value(xaml::CornerRadius{12.0, 12.0, 12.0, 12.0}));
            SaveAndSet(obj, controls::Control::BorderBrushProperty(), MakePuwBorder());
            SaveAndSet(obj, controls::Control::BorderThicknessProperty(), winrt::box_value(xaml::Thickness{1.0, 1.0, 1.0, 1.0}));
            return;
        }

        // 5c. Matching glass background for taskbar & tray hover tooltips (when enabled)
        if (type == L"Windows.UI.Xaml.Controls.ToolTip") {
            if ((ReadGlassConfig().surfaces & SURF_TOOLTIP) != 0) {
                SaveAndSet(obj, controls::Control::BackgroundProperty(), MakePuwGlass(obj));
                SaveAndSet(obj, controls::Control::CornerRadiusProperty(), winrt::box_value(xaml::CornerRadius{8.0, 8.0, 8.0, 8.0}));
                SaveAndSet(obj, controls::Control::BorderBrushProperty(), MakePuwBorder());
                SaveAndSet(obj, controls::Control::BorderThicknessProperty(), winrt::box_value(xaml::Thickness{1.0, 1.0, 1.0, 1.0}));
            }
            return;
        }

        // 5d. Glass for Notification Center, Calendar & Quick Settings (individually toggleable; locked against VisualState resets)
        if (name == L"NotificationCenterGrid"
            || name == L"CalendarCenterGrid"
            || name == L"ControlCenterRegion"
            || name == L"MediaTransportControlsRegion") {
            uint32_t surfaces = ReadGlassConfig().surfaces;
            bool enabled = (name == L"NotificationCenterGrid") ? ((surfaces & SURF_NOTIFICATIONS) != 0)
                : (name == L"CalendarCenterGrid") ? ((surfaces & SURF_CALENDAR) != 0)
                : ((surfaces & SURF_CONTROL_CENTER) != 0);
            if (enabled && (name == L"CalendarCenterGrid" || name == L"ControlCenterRegion")) {
                // A glass brush directly on these grids interferes with child hit-testing (Calendar)
                // or initial L2 subpage ToggleSwitch layout (Control Center Wi-Fi / Bluetooth).
                InstallGlassUnderlay(obj);
            } else if (enabled) {
                SaveAndSet(obj, controls::Panel::BackgroundProperty(), MakePuwGlass(obj));
                LockGlassBackground(obj, controls::Panel::BackgroundProperty());
                if (obj.try_as<controls::Grid>()) {
                    SaveAndSet(obj, controls::Grid::BackgroundSizingProperty(), winrt::box_value(controls::BackgroundSizing::InnerBorderEdge));
                    SaveAndSet(obj, controls::Grid::CornerRadiusProperty(), winrt::box_value(xaml::CornerRadius{12.0, 12.0, 12.0, 12.0}));
                    SaveAndSet(obj, controls::Grid::BorderBrushProperty(), MakePuwBorder());
                    SaveAndSet(obj, controls::Grid::BorderThicknessProperty(), winrt::box_value(xaml::Thickness{1.0, 1.0, 1.0, 1.0}));
                }
                SoftenFlyoutShadow(obj);
            }
            return;
        }

        if (name == L"SwitchAreaGrid" && GetModuleHandleW(L"ShellHost.exe") != nullptr) {
            if ((ReadGlassConfig().surfaces & SURF_CONTROL_CENTER) != 0) {
                try {
                    auto parent = media::VisualTreeHelper::GetParent(obj);
                    if (parent) {
                        bool inHeaderToggle = false;
                        xaml::DependencyObject cur = parent;
                        for (int d = 0; cur && d < 4; ++d) {
                            if (auto fe = cur.try_as<xaml::FrameworkElement>(); fe && fe.Name() == L"HeaderToggleSwitch") {
                                inHeaderToggle = true;
                                break;
                            }
                            cur = media::VisualTreeHelper::GetParent(cur);
                        }
                        if (inHeaderToggle) {
                            SaveAndSet(parent, xaml::FrameworkElement::MinWidthProperty(), winrt::box_value(0.0));
                            if (auto pfe = parent.try_as<xaml::FrameworkElement>()) {
                                pfe.InvalidateMeasure();
                                pfe.UpdateLayout();
                            }
                        }
                    }
                } catch (...) {}
            }
            return;
        }

        // 5e. Taskbar Jump Lists: use PuwGlassBrush (never falls back to opaque fbA=255 on focus loss/slide-down)
        //     on JumpListRestyledAcrylic, and make stacked inner acrylic borders transparent so 24%/45%/62% matches exactly.
        if (name == L"JumpListRestyledAcrylic") {
            if ((ReadGlassConfig().surfaces & SURF_JUMP_LIST) != 0) {
                SaveAndSet(obj, controls::Border::BackgroundProperty(), MakePuwGlass(obj));
                LockGlassBackground(obj, controls::Border::BackgroundProperty());
                SaveAndSet(obj, controls::Border::BackgroundSizingProperty(), winrt::box_value(controls::BackgroundSizing::InnerBorderEdge));
                SaveAndSet(obj, controls::Border::CornerRadiusProperty(), winrt::box_value(xaml::CornerRadius{12.0, 12.0, 12.0, 12.0}));
                SaveAndSet(obj, controls::Border::BorderBrushProperty(), MakePuwBorder());
                SaveAndSet(obj, controls::Border::BorderThicknessProperty(), winrt::box_value(xaml::Thickness{1.0, 1.0, 1.0, 1.0}));
                SoftenFlyoutShadow(obj);
            }
            return;
        }

        if (name == L"SystemItemsAcrylic" || name == L"JumpListAcrylic") {
            if ((ReadGlassConfig().surfaces & SURF_JUMP_LIST) != 0) {
                SaveAndSet(obj, controls::Border::BackgroundProperty(), media::SolidColorBrush(winrt::Windows::UI::Color{0, 0, 0, 0}));
            }
            return;
        }

        // 5f. Start Menu: frosted glass on AcrylicBorder (keeps native two-tone AcrylicOverlay intact)
        if (name == L"AcrylicBorder" && GetModuleHandleW(L"StartMenuExperienceHost.exe") != nullptr) {
            if ((ReadGlassConfig().surfaces & SURF_START_MENU) != 0) {
                SaveAndSet(obj, controls::Border::BackgroundProperty(), MakePuwGlass(obj));
                LockGlassBackground(obj, controls::Border::BackgroundProperty());
                SaveAndSet(obj, controls::Border::BackgroundSizingProperty(), winrt::box_value(controls::BackgroundSizing::InnerBorderEdge));
                SaveAndSet(obj, controls::Border::CornerRadiusProperty(), winrt::box_value(xaml::CornerRadius{12.0, 12.0, 12.0, 12.0}));
                SaveAndSet(obj, controls::Border::BorderBrushProperty(), MakePuwBorder());
                SaveAndSet(obj, controls::Border::BorderThicknessProperty(), winrt::box_value(xaml::Thickness{1.0, 1.0, 1.0, 1.0}));
                SoftenFlyoutShadow(obj);
            }
            return;
        }

        // 5g. Search (SearchHost.exe): frosted glass on AppBorder & AccentAppBorder
        if ((name == L"AppBorder" || name == L"AccentAppBorder")
            && GetModuleHandleW(L"SearchHost.exe") != nullptr) {
            if ((ReadGlassConfig().surfaces & SURF_SEARCH) != 0 && obj.try_as<controls::Border>()) {
                SaveAndSet(obj, controls::Border::BackgroundProperty(), MakePuwGlass(obj));
                LockGlassBackground(obj, controls::Border::BackgroundProperty());
                SaveAndSet(obj, controls::Border::BackgroundSizingProperty(), winrt::box_value(controls::BackgroundSizing::InnerBorderEdge));
                SaveAndSet(obj, controls::Border::CornerRadiusProperty(), winrt::box_value(xaml::CornerRadius{12.0, 12.0, 12.0, 12.0}));
                SaveAndSet(obj, controls::Border::BorderBrushProperty(), MakePuwBorder());
                SaveAndSet(obj, controls::Border::BorderThicknessProperty(), winrt::box_value(xaml::Thickness{1.0, 1.0, 1.0, 1.0}));
                SoftenFlyoutShadow(obj);
            }
            return;
        }

        // The two hairlines around the overflow ("...") button: inside a floating pill they only read as stray marks.
        if (name == L"LeftOverflowButtonDivider" || name == L"RightOverflowButtonDivider") {
            SaveAndSet(obj, xaml::UIElement::VisibilityProperty(), winrt::box_value(xaml::Visibility::Collapsed));
            try {
                auto token = obj.RegisterPropertyChangedCallback(
                    xaml::UIElement::VisibilityProperty(),
                    [](xaml::DependencyObject const& sender, xaml::DependencyProperty const& dp) {
                        try {
                            auto cur = winrt::unbox_value_or<xaml::Visibility>(sender.GetValue(dp), xaml::Visibility::Collapsed);
                            if (cur != xaml::Visibility::Collapsed) {
                                sender.SetValue(dp, winrt::box_value(xaml::Visibility::Collapsed));
                            }
                        } catch (...) {
                        }
                    });
                std::lock_guard<std::recursive_mutex> lock(m_mutex);
                m_propCallbacks.push_back({winrt::make_weak(obj), xaml::UIElement::VisibilityProperty(), token});
            } catch (...) {
            }
            return;
        }

        if (name == L"RunningIndicator") {
            ApplyLayoutProps(obj, type, name, parentType, true);
            // Keep right-edge indicator locked on Right even when VisualStateManager updates active app state.
            try {
                auto token = obj.RegisterPropertyChangedCallback(
                    xaml::FrameworkElement::HorizontalAlignmentProperty(),
                    [](xaml::DependencyObject const& sender, xaml::DependencyProperty const& dp) {
                        try {
                            if (GetTaskbarEdge() == TaskbarEdge::Right) {
                                auto cur = winrt::unbox_value_or<xaml::HorizontalAlignment>(
                                    sender.GetValue(dp), xaml::HorizontalAlignment::Center);
                                if (cur != xaml::HorizontalAlignment::Right) {
                                    sender.SetValue(dp, winrt::box_value(xaml::HorizontalAlignment::Right));
                                }
                            }
                        } catch (...) {
                        }
                    });
                std::lock_guard<std::recursive_mutex> lock(m_mutex);
                m_propCallbacks.push_back({winrt::make_weak(obj), xaml::FrameworkElement::HorizontalAlignmentProperty(), token});
            } catch (...) {
            }
            return;
        }

        // 6. Widgets button: drawn by D3D11 overlay when active (reflection only in STYLE_ICON_REFLECT).
        if (name == L"ExperienceToggleButtonRootPanel"
            && parentType == L"Taskbar.AugmentedEntryPointButton") {
            if (ReadGlassConfig().style == STYLE_ICON_REFLECT) {
                AttachStripReflection(obj, false);
            }
            return;
        }
    }

    template <typename Fn>
    static void RunOnObjectThread(xaml::DependencyObject const& obj, Fn&& fn) {
        try {
            auto disp = obj.Dispatcher();
            if (disp && !disp.HasThreadAccess()) {
                disp.RunAsync(
                    winrt::Windows::UI::Core::CoreDispatcherPriority::High,
                    [f = std::forward<Fn>(fn)]() mutable {
                        try { f(); } catch (...) {}
                    });
            } else {
                fn();
            }
        } catch (...) {
        }
    }

    // Keeps a panel's own fill transparent when the shell's visual states put its native brush back.
    void LockTransparentBackground(xaml::DependencyObject const& obj) {
        try {
            auto token = obj.RegisterPropertyChangedCallback(
                controls::Panel::BackgroundProperty(),
                [](xaml::DependencyObject const& sender, xaml::DependencyProperty const& dp) {
                    try {
                        auto cur = sender.GetValue(dp).try_as<media::SolidColorBrush>();
                        if (!cur || cur.Color().A != 0) {
                            sender.SetValue(dp, media::SolidColorBrush(winrt::Windows::UI::Color{0, 0, 0, 0}));
                        }
                    } catch (...) {
                    }
                });
            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            m_propCallbacks.push_back({winrt::make_weak(obj), controls::Panel::BackgroundProperty(), token});
        } catch (...) {
        }
    }

    // Glass for a panel whose own Background must stay input-neutral: a hit-test-invisible Border placed behind the
    // panel's content paints the glass, and the panel itself only keeps a transparent fill.
    void InstallGlassUnderlay(xaml::DependencyObject const& obj) {
        auto grid = obj.try_as<controls::Grid>();
        if (!grid) return;
        {
            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            void* gridAbi = winrt::get_abi(grid);
            for (auto const& u : m_underlays) {
                if (auto existing = u.grid.get()) {
                    if (winrt::get_abi(existing) == gridAbi && u.border.get()) {
                        return;
                    }
                }
            }
        }
        try {
            SaveAndSet(obj, controls::Panel::BackgroundProperty(), media::SolidColorBrush(winrt::Windows::UI::Color{0, 0, 0, 0}));
            SaveAndSet(obj, controls::Grid::CornerRadiusProperty(), winrt::box_value(xaml::CornerRadius{12.0, 12.0, 12.0, 12.0}));
            SaveAndSet(obj, controls::Grid::BorderThicknessProperty(), winrt::box_value(xaml::Thickness{0.0, 0.0, 0.0, 0.0}));
            LockTransparentBackground(obj);
            controls::Border under;
            under.IsHitTestVisible(false);
            under.BackgroundSizing(controls::BackgroundSizing::InnerBorderEdge);
            under.CornerRadius(xaml::CornerRadius{12.0, 12.0, 12.0, 12.0});
            under.BorderBrush(MakePuwBorder());
            under.BorderThickness(xaml::Thickness{1.0, 1.0, 1.0, 1.0});
            controls::Grid::SetRowSpan(under, 64);
            controls::Grid::SetColumnSpan(under, 64);
            grid.Children().InsertAt(0, under);
            under.Background(MakePuwGlass(under));
            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            m_underlays.push_back({winrt::make_weak(grid), winrt::make_weak(under)});
        } catch (...) {
        }
        SoftenFlyoutShadow(obj);
    }

    // Native shell flyouts cast a deep ThemeShadow (Z ~32-64) that is clipped flat by the flyout
    // host window at the taskbar edge; behind see-through glass that clip reads as a hard cut line.
    // Cap the Z of the nearest shadow-casting ancestor so the shadow stays inside the host window.
    // `maxZ` is the highest elevation left: 16 is soft enough to read as a shadow and low enough that its blur stays above
    // the taskbar edge; the overflow flyout hugs its host window, so it gets 0 (any shadow there shows as a flat strip).
    void SoftenFlyoutShadow(xaml::DependencyObject const& obj, float maxZ = 16.0f) {
        // Some hosts (e.g. Start's #StartDropShadow) cast the shadow from a sibling, so each
        // ancestor's direct children are checked too.
        const float kMaxFlyoutShadowZ = maxZ;
        auto cap = [&](xaml::DependencyObject const& o) {
            auto el = o.try_as<xaml::UIElement>();
            if (!el || !el.Shadow()) return;
            auto t = el.Translation();
            if (t.z <= kMaxFlyoutShadowZ) return;
            {
                std::lock_guard<std::recursive_mutex> lock(m_mutex);
                m_savedTranslations.push_back({winrt::make_weak(el), t});
            }
            el.Translation(num::float3{t.x, t.y, kMaxFlyoutShadowZ});
        };
        xaml::DependencyObject node = obj;
        for (int depth = 0; node && depth < 10; ++depth) {
            try {
                cap(node);
                int n = media::VisualTreeHelper::GetChildrenCount(node);
                for (int i = 0; i < n; ++i) {
                    cap(media::VisualTreeHelper::GetChild(node, i));
                }
                node = media::VisualTreeHelper::GetParent(node);
            } catch (...) {
                return;
            }
        }
    }

    // Layout properties that Explorer assigns afresh when the taskbar changes between vertical and horizontal.
    static bool IsOrientationLayoutProperty(xaml::DependencyProperty const& p) {
        return p == xaml::FrameworkElement::WidthProperty()
            || p == xaml::FrameworkElement::HeightProperty()
            || p == xaml::FrameworkElement::MinWidthProperty()
            || p == xaml::FrameworkElement::MaxWidthProperty()
            || p == xaml::FrameworkElement::MarginProperty()
            || p == xaml::FrameworkElement::HorizontalAlignmentProperty()
            || p == xaml::FrameworkElement::VerticalAlignmentProperty()
            || p == xaml::UIElement::RenderTransformProperty()
            || p == controls::Grid::PaddingProperty()
            || p == controls::Control::PaddingProperty()
            || p == controls::StackPanel::PaddingProperty();
    }

    void RestoreAllOnUiThread(bool forExit = true) {
        g_heldBackgrounds.clear();
        g_firstStyling = forExit; // PuwBar started again in this Explorer styles from the stock look once more
        std::vector<SavedPropCallback> callbacks;
        std::vector<SavedSizeCallback> sizeCallbacks;
        std::vector<SavedSizeCallback> layoutCallbacks;
        std::vector<SavedChildVisual> childVisuals;
        std::vector<SavedAcrylic> acrylics;
        std::vector<SavedProp> items;
        std::vector<SavedTranslation> translations;
        std::vector<GlassUnderlay> underlays;
        xaml::DependencyObject taskFrameToClear{nullptr};
        xaml::DependencyObject trayFrameToClear{nullptr};
        xaml::FrameworkElement trayGridToClear{nullptr};
        {
            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            taskFrameToClear = m_taskbarFrame.get();
            trayFrameToClear = m_trayFrame.get();
            trayGridToClear = m_trayGrid.get();
            // Clear merged-dock weak refs immediately so any late SizeChanged event becomes a no-op.
            m_taskbarFrame = {};
            m_trayFrame = {};
            m_trayGrid = {};
            acrylics.swap(m_savedAcrylics);
            translations.swap(m_savedTranslations);
            underlays.swap(m_underlays);
            callbacks.swap(m_propCallbacks);
            sizeCallbacks.swap(m_sizeCallbacks);
            layoutCallbacks.swap(m_layoutCallbacks);
            childVisuals.swap(m_childVisualTargets);
            items.swap(m_saved);
        }
        // Outside the lock: removing elements calls back into OnVisualTreeChange, which takes it on other threads too.
        g_glassHitClips.clear();
        int curStyle = ReadGlassConfig().style;
        if (forExit) {
            g_nativeBackgroundFill = {};
        }
        if (forExit || !UsesNativeGlassPills(curStyle)) {
            ClearNativePillOverlay();
        }
        // The other taskbars' glass also covers Liquid Glass (as frosted pills), so it survives a reload that
        // keeps that style, like the native pills do.
        if (forExit || !StylesOtherTaskbars(curStyle)) {
            ClearOtherTaskbarPills();
        }
        ClearLiquidPills(forExit || !UsesOverlayPills(curStyle));
        // A reload that keeps the dock merged (another glass, split switched) leaves the frames where they are: the
        // re-apply moves them only if their place changed. Unmerging slides them back; leaving puts them back at once.
        GlassConfig reloadCfg = ReadGlassConfig();
        bool keepDock = !forExit && !reloadCfg.stop && (reloadCfg.trayLayout & TRAY_MERGED) != 0;
        for (auto const& frameObj : {taskFrameToClear, trayFrameToClear}) {
            if (!frameObj || keepDock) continue;
            try {
                RunOnObjectThread(frameObj, [frameObj, forExit]() {
                    if (!forExit) {
                        TaskbarEdge e = GetTaskbarEdge();
                        ApplyShiftIfChanged(frameObj.try_as<xaml::UIElement>(),
                                            e == TaskbarEdge::Left || e == TaskbarEdge::Right, 0.0, 0.0, kDockSlideMs);
                    } else {
                        ZeroRenderShift(frameObj, forExit);
                    }
                });
            } catch (...) {}
        }
        if (trayGridToClear) {
            try {
                RunOnObjectThread(trayGridToClear, [trayGridToClear]() {
                    try {
                        int n = media::VisualTreeHelper::GetChildrenCount(trayGridToClear);
                        for (int i = 0; i < n; ++i) {
                            auto c = media::VisualTreeHelper::GetChild(trayGridToClear, i);
                            if (auto fe = c.try_as<xaml::FrameworkElement>()) {
                                auto nm = fe.Name();
                                if (nm == L"NotifyIconStack" || nm == L"NotificationAreaIcons" || nm == L"ShowDesktopStack" || nm == L"NonActivatableStack") {
                                    fe.ClearValue(xaml::FrameworkElement::MarginProperty());
                                }
                            }
                        }
                    } catch (...) {}
                });
            } catch (...) {}
        }
        for (auto& sc : sizeCallbacks) {
            try {
                if (auto fe = sc.target.get()) {
                    auto token = sc.token;
                    RunOnObjectThread(fe, [fe, token]() {
                        fe.SizeChanged(token);
                    });
                }
            } catch (...) {
            }
        }
        for (auto& lc : layoutCallbacks) {
            try {
                if (auto fe = lc.target.get()) {
                    auto token = lc.token;
                    RunOnObjectThread(fe, [fe, token]() {
                        fe.LayoutUpdated(token);
                    });
                }
            } catch (...) {
            }
        }
        for (auto& u : underlays) {
            try {
                auto grid = u.grid.get();
                auto border = u.border.get();
                if (grid && border) {
                    RunOnObjectThread(grid, [grid, border]() {
                        uint32_t index = 0;
                        if (grid.Children().IndexOf(border, index)) grid.Children().RemoveAt(index);
                    });
                }
            } catch (...) {
            }
        }
        for (auto& cv : childVisuals) {
            try {
                if (cv.hasLayoutToken) {
                    if (auto st = cv.layoutStrip.get()) {
                        auto tok = cv.layoutToken;
                        RunOnObjectThread(st, [st, tok]() {
                            try { st.LayoutUpdated(tok); } catch (...) {}
                        });
                    }
                }
                auto vis = cv.visual;
                if (auto el = cv.target.get()) {
                    RunOnObjectThread(el, [el, vis]() {
                        if (vis) {
                            try { vis.IsVisible(false); } catch (...) {}
                            try {
                                if (auto c = vis.try_as<comp::ContainerVisual>()) {
                                    c.Children().RemoveAll();
                                }
                            } catch (...) {}
                        }
                        xaml::Hosting::ElementCompositionPreview::SetElementChildVisual(el, nullptr);
                    });
                } else if (vis) {
                    try { vis.IsVisible(false); } catch (...) {}
                }
            } catch (...) {
            }
        }
        for (auto& cb : callbacks) {
            try {
                if (auto obj = cb.target.get()) {
                    auto prop = cb.prop;
                    auto token = cb.token;
                    RunOnObjectThread(obj, [obj, prop, token]() {
                        obj.UnregisterPropertyChangedCallback(prop, token);
                    });
                }
            } catch (...) {
            }
        }
        for (auto it = acrylics.rbegin(); it != acrylics.rend(); ++it) {
            try {
                if (auto ac = it->brush.get()) {
                    auto tintColor = it->tintColor;
                    auto tintOpacity = it->tintOpacity;
                    auto tintLum = it->tintLum;
                    RunOnObjectThread(ac, [ac, tintColor, tintOpacity, tintLum]() {
                        ac.TintColor(tintColor);
                        ac.TintOpacity(tintOpacity);
                        ac.TintLuminosityOpacity(tintLum);
                    });
                }
            } catch (...) {
            }
        }
        for (auto& t : translations) {
            try {
                if (auto el = t.el.get()) {
                    auto original = t.original;
                    RunOnObjectThread(el, [el, original]() {
                        try { el.Translation(original); } catch (...) {}
                    });
                }
            } catch (...) {
            }
        }
        RestoreSplitTrayHoverCorners();
        TaskbarEdge nowEdge = GetTaskbarEdge();
        bool nowVertical = (nowEdge == TaskbarEdge::Left || nowEdge == TaskbarEdge::Right);
        bool orientationSwitched = m_orientationSwitched.load();
        // Pass 1: if the taskbar ever switched orientation while PuwBar was running (or a layout property was
        // recorded in the other orientation), clear orientation layout overrides EXCEPT TaskbarFrame's
        // Width/Height (clearing Width on a vertical TaskbarFrame wipes Explorer's native Width=48 and
        // collapses TaskbarFrame to 0x0 until Explorer restarts; TaskbarFrame is explicitly reset in Pass 3).
        for (auto it = items.rbegin(); it != items.rend(); ++it) {
            if (!IsOrientationLayoutProperty(it->prop)) continue;
            if (!orientationSwitched && it->vertical == nowVertical) continue;
            try {
                if (auto obj = it->target.get()) {
                    bool isFrameSize = (winrt::get_class_name(obj) == L"Taskbar.TaskbarFrame")
                        && (it->prop == xaml::FrameworkElement::WidthProperty()
                            || it->prop == xaml::FrameworkElement::HeightProperty());
                    if (isFrameSize) continue;
                    auto prop = it->prop;
                    RunOnObjectThread(obj, [obj, prop]() {
                        obj.ClearValue(prop);
                    });
                }
            } catch (...) {
            }
        }
        // Pass 2: restore all non-layout properties, plus layout originals when the taskbar stayed in one orientation.
        for (auto it = items.rbegin(); it != items.rend(); ++it) {
            if (IsOrientationLayoutProperty(it->prop) && (orientationSwitched || it->vertical != nowVertical)) continue;
            try {
                if (auto obj = it->target.get()) {
                    auto prop = it->prop;
                    auto original = it->original;
                    bool wasUnset = it->wasUnset;
                    RunOnObjectThread(obj, [obj, prop, original, wasUnset]() {
                        if (wasUnset) {
                            obj.ClearValue(prop);
                        } else if (original) {
                            obj.SetValue(prop, original);
                        }
                    });
                }
            } catch (...) {
            }
        }
        // Only Explorer owns the taskbar window. From a UWP host these calls are synchronous cross-process
        // messages to Explorer's taskbar thread and can stall the host's UI (Notifications/Calendar stop reacting).
        if (IsAuxiliaryHostProcess()) return;
        if (!forExit) return;
        if (HWND tray = FindWindowW(L"Shell_TrayWnd", nullptr)) {
            SetWindowPos(
                tray,
                nullptr,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
            RedrawWindow(tray, nullptr, nullptr, RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN);
        }
        if (orientationSwitched) {
            m_orientationSwitched.store(false);
            SendNotifyMessageW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0,
                reinterpret_cast<LPARAM>(L"TraySettings"));
        }
        if (forExit) {
            // Tell PuwBar's exit that the native taskbar is back, so it stops waiting and cleans the flyout hosts.
            if (HANDLE done = OpenEventW(EVENT_MODIFY_STATE, FALSE, L"Local\\PuwBar.RestoredEvent")) {
                SetEvent(done);
                CloseHandle(done);
            }
        }
    }

    // Tint, blur and tone only change what the glass brushes paint; nothing about layout. Refreshing the brushes in
    // place keeps a slider drag from restoring and re-applying the whole taskbar on every pixel (which made it jump).
    // Styles that bake the tone into other objects (Windows 11 acrylic) and layout/surface changes still reload fully.
    bool TrySoftRefresh(GlassConfig const& cfg) {
        bool forced = m_forceFullReload.exchange(false);
        bool eligible = m_hasLastCfg && !forced && !cfg.stop && cfg.style != STYLE_WIN11
            && cfg.style == m_lastCfg.style && cfg.surfaces == m_lastCfg.surfaces
            && cfg.trayLayout == m_lastCfg.trayLayout
            // The other styles only start or stop following the taskbar on a full reload.
            && (cfg.widgets == m_lastCfg.widgets || UsesOverlayPills(cfg.style))
            && m_lastCfg.style != STYLE_WIN11;
        m_lastCfg = cfg;
        m_hasLastCfg = true;
        if (!eligible) return false;
        std::vector<winrt::weak_ref<media::XamlCompositionBrushBase>> brushes;
        {
            std::lock_guard<std::mutex> lock(g_glassBrushesMutex);
            g_glassBrushes.erase(std::remove_if(g_glassBrushes.begin(), g_glassBrushes.end(), [](auto const& w) { return !w.get(); }), g_glassBrushes.end());
            brushes = g_glassBrushes;
        }
        for (auto& w : brushes) {
            try {
                if (auto brush = w.get()) {
                    RunOnObjectThread(brush, [brush, cfg]() {
                        winrt::get_self<PuwGlassBrush>(brush.as<media::IXamlCompositionBrushBaseOverrides>())->Refresh(cfg);
                    });
                }
            } catch (...) {
            }
        }
        return true;
    }

    void ReloadStyleOnUiThread() {
        GlassConfig reloadCfg = ReadGlassConfig();
        if (TrySoftRefresh(reloadCfg)) {
            RefreshLiquidParams(reloadCfg);
            PublishLiquidPills();
            return;
        }
        struct BatchGuard {
            ~BatchGuard() { g_liquidBatching = false; }
        } batchGuard;
        g_liquidBatching = true;

        RestoreAllOnUiThread(false);
        std::vector<TrackedElement> alive;
        {
            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            alive.reserve(m_tracked.size());
            for (auto& t : m_tracked) {
                if (t.target.get()) alive.push_back(t);
            }
            m_tracked = alive;
        }
        for (auto& t : alive) {
            try {
                if (auto obj = t.target.get()) {
                    auto typeCopy = t.type;
                    auto nameCopy = t.name;
                    auto parentCopy = t.parentType;
                    AddRef();
                    RunOnObjectThread(obj, [this, obj, typeCopy, nameCopy, parentCopy]() {
                        ApplyStyleIfMatch(obj, typeCopy, nameCopy, parentCopy);
                        Release();
                    });
                }
            } catch (...) {
            }
        }
        // The first styled element of this thread leads to the taskbar's root; one of another thread must not be touched.
        xaml::UIElement content{nullptr};
        for (auto& t : alive) {
            try {
                auto fe = t.target.get().try_as<xaml::FrameworkElement>();
                if (!fe || !fe.Dispatcher().HasThreadAccess()) continue;
                if (auto root = fe.XamlRoot()) content = root.Content();
                break;
            } catch (...) {
            }
        }
        auto updateRootLayout = [&]() {
            try {
                if (content) content.UpdateLayout();
            } catch (...) {
            }
        };
        updateRootLayout();
        UpdateMergedDockLayout();
        updateRootLayout();
        g_liquidBatching = false;
        auto reloadEndCfg = ReadGlassConfig();
        if (!TracksTaskbar(reloadEndCfg)) {
            ClearLiquidPills(true);
        } else {
            {
                std::lock_guard<std::mutex> lock(g_liquidMutex);
                g_liquidPublishedParams = false;
            }
            ScheduleLiquidPublish();
        }
    }

    void DispatchReload() {
        winrt::Windows::UI::Core::CoreDispatcher dispatcher{nullptr};
        {
            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            dispatcher = m_dispatcher;
        }
        if (dispatcher) {
            try {
                AddRef();
                dispatcher.RunAsync(
                    winrt::Windows::UI::Core::CoreDispatcherPriority::Normal,
                    [this]() {
                        ReloadStyleOnUiThread();
                        Release();
                    });
            } catch (...) {
                Release();
            }
        }
    }

    void RequestRestoreAndUnadvise() {
        winrt::Windows::UI::Core::CoreDispatcher dispatcher{nullptr};
        {
            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            dispatcher = m_dispatcher;
            if (m_vts && m_advised) {
                m_vts->UnadviseVisualTreeChange(this);
                m_advised = false;
            }
        }
        if (dispatcher) {
            try {
                AddRef();
                dispatcher.RunAsync(
                    winrt::Windows::UI::Core::CoreDispatcherPriority::Normal,
                    [this]() {
                        RestoreAllOnUiThread();
                        Release();
                    });
            } catch (...) {
                Release();
            }
        }
    }

    void SyncAlignmentOnUiThread() {
        std::vector<TrackedElement> targets;
        {
            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            for (auto& t : m_tracked) {
                if (t.type == L"Taskbar.TaskbarFrame"
                    || (t.name == L"RootGrid" && t.parentType == L"Taskbar.TaskbarFrame")
                    || (t.type == L"Taskbar.ExperienceToggleButton" && t.name == L"LaunchListButton")
                    || t.name == L"SystemTrayFrameGrid"
                    || t.name == L"RunningIndicator"
                    || (t.name == L"ExperienceToggleButtonRootPanel"
                        && t.parentType == L"Taskbar.AugmentedEntryPointButton")) {
                    targets.push_back(t);
                }
            }
        }
        for (auto& t : targets) {
            try {
                if (auto obj = t.target.get()) {
                    ApplyLayoutProps(obj, t.type, t.name, t.parentType, false);
                }
            } catch (...) {
            }
        }
        UpdateMergedDockLayout();
    }

    // After the taskbar changes edge a 48x48 white square stays at its start corner: the stock window's own surface,
    // revealed because PuwBar makes the taskbar background transparent. Repainting does not clear it; hiding and showing
    // the window does, but doing that while Explorer is still relaying out leaves the XAML island hidden (blank taskbar).
    // Cloaking and uncloaking at the DWM level changes no window state, so Explorer does not react. Runs once the moves
    // have settled; a newer move cancels an older pending refresh.
    void ScheduleCloakRefresh() {
        unsigned gen = ++m_refreshGen;
        AddRef();
        std::thread([this, gen]() {
            Sleep(250);
            if (gen == m_refreshGen.load()) {
                if (HWND tray = FindWindowW(L"Shell_TrayWnd", nullptr)) {
                    BOOL on = TRUE;
                    DwmSetWindowAttribute(tray, DWMWA_CLOAK, &on, sizeof(on));
                    on = FALSE;
                    DwmSetWindowAttribute(tray, DWMWA_CLOAK, &on, sizeof(on));
                }
            }
            Release();
        }).detach();
    }

    void DispatchSyncAlignment() {
        winrt::Windows::UI::Core::CoreDispatcher dispatcher{nullptr};
        {
            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            dispatcher = m_dispatcher;
        }
        if (dispatcher) {
            try {
                AddRef();
                dispatcher.RunAsync(
                    winrt::Windows::UI::Core::CoreDispatcherPriority::Normal,
                    [this]() {
                        SyncAlignmentOnUiThread();
                        Release();
                    });
            } catch (...) {
                Release();
            }
        }
    }

    static std::string Utf8(std::wstring const& w) {
        if (w.empty()) return {};
        int n = WideCharToMultiByte(CP_UTF8, 0, w.data(), static_cast<int>(w.size()), nullptr, 0, nullptr, nullptr);
        std::string out(static_cast<size_t>(n), '\0');
        WideCharToMultiByte(CP_UTF8, 0, w.data(), static_cast<int>(w.size()), out.data(), n, nullptr, nullptr);
        return out;
    }

    // One line per visual-tree node: class, name, size, position inside the taskbar window, margin, alignment, visibility.
    static void DumpNode(xaml::DependencyObject const& node, xaml::UIElement const& root, int depth, int& budget, std::string& out) {
        if (!node || depth > 40 || budget <= 0) return;
        --budget;
        try {
            std::string line(static_cast<size_t>(depth) * 2, ' ');
            line += Utf8(std::wstring(winrt::get_class_name(node)));
            if (auto fe = node.try_as<xaml::FrameworkElement>()) {
                auto nm = fe.Name();
                if (!nm.empty()) line += "#" + Utf8(std::wstring(nm));
                float x = 0.0f, y = 0.0f;
                try {
                    auto pt = fe.TransformToVisual(root).TransformPoint(winrt::Windows::Foundation::Point{0.0f, 0.0f});
                    x = pt.X;
                    y = pt.Y;
                } catch (...) {
                }
                auto m = fe.Margin();
                char buf[320];
                snprintf(buf, sizeof(buf), "  size=%.1fx%.1f at=(%.1f,%.1f) margin=(%.1f,%.1f,%.1f,%.1f) halign=%d valign=%d visibility=%d",
                    fe.ActualWidth(), fe.ActualHeight(), x, y, m.Left, m.Top, m.Right, m.Bottom,
                    static_cast<int>(fe.HorizontalAlignment()), static_cast<int>(fe.VerticalAlignment()), static_cast<int>(fe.Visibility()));
                line += buf;
                // What can move an element without changing its layout slot: an explicit width, a translation or a
                // render transform (the vertical taskbar's icon panels sit 0 or 4px off depending on hover history).
                char extra[200];
                float tx = 0.0f, ty = 0.0f;
                std::string rt = "none";
                if (auto el = node.try_as<xaml::UIElement>()) {
                    try {
                        auto tr = el.Translation();
                        tx = tr.x;
                        ty = tr.y;
                    } catch (...) {
                    }
                    try {
                        if (auto t = el.RenderTransform()) {
                            rt = Utf8(std::wstring(winrt::get_class_name(t)));
                            if (auto tt = t.try_as<media::TranslateTransform>()) {
                                rt += "(" + std::to_string(tt.X()) + "," + std::to_string(tt.Y()) + ")";
                            }
                        }
                    } catch (...) {
                    }
                }
                int hit = -1;
                if (auto el2 = node.try_as<xaml::UIElement>()) hit = el2.IsHitTestVisible() ? 1 : 0;
                snprintf(extra, sizeof(extra), " hit=%d width=%.1f translation=(%.1f,%.1f) rendertransform=", hit, fe.Width(), tx, ty);
                line += extra;
                line += rt;
            }
            out += line;
            out += "\n";
        } catch (...) {
        }
        int count = media::VisualTreeHelper::GetChildrenCount(node);
        for (int i = 0; i < count; ++i) {
            DumpNode(media::VisualTreeHelper::GetChild(node, i), root, depth + 1, budget, out);
        }
    }

    // Writes the taskbar's XAML tree to %TEMP%\puwbar_diag_tap.txt for puwbar.exe to fold into its report.
    void DumpTreeOnUiThread(std::wstring const& fileName) {
        // Every tracked element that is still alive, grouped by the root of its visual tree: after a taskbar position
        // change Windows replaces the frame, and this shows which tree PuwBar still holds and which one it never saw.
        struct Alive {
            std::wstring type;
            std::wstring name;
            xaml::DependencyObject obj{nullptr};
        };
        std::vector<Alive> alive;
        size_t total = 0;
        {
            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            total = m_tracked.size();
            for (auto& t : m_tracked) {
                if (auto obj = t.target.get()) alive.push_back(Alive{t.type, t.name, obj});
            }
        }
        std::string out = "tracked elements: " + std::to_string(total) + ", still alive: " + std::to_string(alive.size()) + "\n";
        std::vector<xaml::UIElement> roots;
        std::vector<std::string> kinds;
        for (auto& e : alive) {
            xaml::UIElement root{nullptr};
            try {
                xaml::DependencyObject cur = e.obj;
                while (cur) {
                    if (auto ui = cur.try_as<xaml::UIElement>()) root = ui;
                    cur = media::VisualTreeHelper::GetParent(cur);
                }
            } catch (...) {
            }
            std::string label = Utf8(e.type) + (e.name.empty() ? "" : "#" + Utf8(e.name));
            if (!root) {
                out += "  detached: " + label + "\n";
                continue;
            }
            size_t k = 0;
            while (k < roots.size() && winrt::get_abi(roots[k]) != winrt::get_abi(root)) ++k;
            if (k == roots.size()) {
                roots.push_back(root);
                kinds.emplace_back();
            }
            kinds[k] += "    " + label + "\n";
        }
        int index = 0;
        for (auto& root : roots) {
            out += "\n--- visual tree " + std::to_string(index) + ": tracked elements under it ---\n" + kinds[static_cast<size_t>(index)];
            out += "--- tree " + std::to_string(index) + " ---\n";
            ++index;
            int budget = 4000;
            DumpNode(root, root, 0, budget, out);
        }
        wchar_t tmp[MAX_PATH]{};
        DWORD len = GetTempPathW(MAX_PATH, tmp);
        if (len == 0 || len >= MAX_PATH) return;
        std::wstring path = std::wstring(tmp, len) + fileName;
        HANDLE h = CreateFileW(path.c_str(), GENERIC_WRITE, FILE_SHARE_READ, nullptr, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
        if (h == INVALID_HANDLE_VALUE) return;
        DWORD written = 0;
        WriteFile(h, out.data(), static_cast<DWORD>(out.size()), &written, nullptr);
        CloseHandle(h);
    }

    void DispatchDiag(std::wstring fileName = L"puwbar_diag_tap.txt") {
        winrt::Windows::UI::Core::CoreDispatcher dispatcher{nullptr};
        {
            std::lock_guard<std::recursive_mutex> lock(m_mutex);
            dispatcher = m_dispatcher;
        }
        if (dispatcher) {
            try {
                AddRef();
                dispatcher.RunAsync(
                    winrt::Windows::UI::Core::CoreDispatcherPriority::Normal,
                    [this, fileName]() {
                        DumpTreeOnUiThread(fileName);
                        Release();
                    });
            } catch (...) {
                Release();
            }
        }
    }

    void StartWatcher() {
        StopWatcher();
        m_stopWatcher.store(false);
        // Inside auxiliary UWP hosts (Quick Settings, Notifications/Calendar, Start Menu),
        // only poll the shared dark-tint toggle file so live tray toggles apply without restarting hosts.
        if (IsAuxiliaryHostProcess()) {
            AddRef();
            m_watcher = std::thread([this]() {
                GlassConfig initCfg = ReadGlassConfig();
                uint64_t lastPacked = initCfg.packed();
                bool lastDark = IsEffectiveDark(initCfg);
                while (!m_stopWatcher.load()) {
                    Sleep(200);
                    if (m_stopWatcher.load()) break;
                    GlassConfig cur = ReadGlassConfig();
                    if (cur.stop) {
                        RequestRestoreAndUnadvise();
                        break;
                    }
                    bool curDark = IsEffectiveDark(cur);
                    if (cur.packed() != lastPacked || curDark != lastDark) {
                        lastPacked = cur.packed();
                        lastDark = curDark;
                        DispatchReload();
                    }
                }
                Release();
            });
            return;
        }
        AddRef();
        m_watcher = std::thread([this]() {
            HANDLE stopEv = OpenEventW(SYNCHRONIZE, FALSE, L"Local\\PuwBar.StopEvent");
            HANDLE reloadEv = OpenEventW(SYNCHRONIZE, FALSE, L"Local\\PuwBar.ReloadEvent");
            HANDLE diagEv = OpenEventW(SYNCHRONIZE, FALSE, L"Local\\PuwBar.DiagEvent");
            HANDLE alignEv = CreateEventW(nullptr, FALSE, FALSE, nullptr);
            HKEY advKey = nullptr;
            bool watchingReg = false;
            if (alignEv && RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    L"Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced",
                    0,
                    KEY_NOTIFY,
                    &advKey) == ERROR_SUCCESS) {
                watchingReg = (RegNotifyChangeKeyValue(advKey, FALSE, REG_NOTIFY_CHANGE_LAST_SET, alignEv, TRUE) == ERROR_SUCCESS);
            }

            HANDLE handles[5]{};
            int stopIdx = -1, reloadIdx = -1, alignIdx = -1, posIdx = -1, diagIdx = -1;
            DWORD count = 0;
            if (stopEv) { stopIdx = static_cast<int>(count); handles[count++] = stopEv; }
            if (reloadEv) { reloadIdx = static_cast<int>(count); handles[count++] = reloadEv; }
            if (diagEv) { diagIdx = static_cast<int>(count); handles[count++] = diagEv; }
            if (watchingReg) { alignIdx = static_cast<int>(count); handles[count++] = alignEv; }

            HANDLE posEv = CreateEventW(nullptr, FALSE, FALSE, nullptr);
            HKEY stuckKey = nullptr;
            if (posEv && RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    L"Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StuckRects3",
                    0,
                    KEY_NOTIFY,
                    &stuckKey) == ERROR_SUCCESS) {
                if (RegNotifyChangeKeyValue(stuckKey, FALSE, REG_NOTIFY_CHANGE_LAST_SET, posEv, TRUE) == ERROR_SUCCESS) {
                    posIdx = static_cast<int>(count);
                    handles[count++] = posEv;
                }
            }

            TaskbarEdge lastEdge = GetTaskbarEdge();
            bool lastSysDark = IsWindowsDarkTheme();
            if (count > 0) {
                while (!m_stopWatcher.load()) {
                    DWORD wait = WaitForMultipleObjects(count, handles, FALSE, 300);
                    if (stopIdx >= 0 && wait == WAIT_OBJECT_0 + static_cast<DWORD>(stopIdx)) {
                        RequestRestoreAndUnadvise();
                        break;
                    }
                    if (reloadIdx >= 0 && wait == WAIT_OBJECT_0 + static_cast<DWORD>(reloadIdx)) {
                        lastSysDark = IsWindowsDarkTheme();
                        DispatchReload();
                    }
                    if (diagIdx >= 0 && wait == WAIT_OBJECT_0 + static_cast<DWORD>(diagIdx)) {
                        DispatchDiag();
                    }
                    if (alignIdx >= 0 && wait == WAIT_OBJECT_0 + static_cast<DWORD>(alignIdx)) {
                        DispatchSyncAlignment();
                        if (advKey && alignEv) {
                            RegNotifyChangeKeyValue(advKey, FALSE, REG_NOTIFY_CHANGE_LAST_SET, alignEv, TRUE);
                        }
                    }
                    if (posIdx >= 0 && wait == WAIT_OBJECT_0 + static_cast<DWORD>(posIdx)) {
                        Sleep(120);
                        TaskbarEdge cur = GetTaskbarEdge();
                        bool orientChanged = (cur == TaskbarEdge::Left || cur == TaskbarEdge::Right)
                            != (lastEdge == TaskbarEdge::Left || lastEdge == TaskbarEdge::Right);
                        if (orientChanged) {
                            m_orientationSwitched.store(true);
                            m_forceFullReload.store(true);
                        }
                        lastEdge = cur;
                        if (orientChanged) {
                            DispatchReload();
                        } else {
                            DispatchSyncAlignment();
                        }
                        ScheduleCloakRefresh();
                        if (stuckKey && posEv) {
                            RegNotifyChangeKeyValue(stuckKey, FALSE, REG_NOTIFY_CHANGE_LAST_SET, posEv, TRUE);
                        }
                    }
                    if (wait == WAIT_TIMEOUT) {
                        TaskbarEdge cur = GetTaskbarEdge();
                        if (cur != lastEdge) {
                            bool orientChanged = (cur == TaskbarEdge::Left || cur == TaskbarEdge::Right)
                                != (lastEdge == TaskbarEdge::Left || lastEdge == TaskbarEdge::Right);
                            if (orientChanged) {
                                m_orientationSwitched.store(true);
                            m_forceFullReload.store(true);
                            }
                            lastEdge = cur;
                            if (orientChanged) {
                                DispatchReload();
                            } else {
                                DispatchSyncAlignment();
                            }
                            ScheduleCloakRefresh();
                        }
                        bool curSysDark = IsWindowsDarkTheme();
                        if (curSysDark != lastSysDark) {
                            lastSysDark = curSysDark;
                            GlassConfig c = ReadGlassConfig();
                            if (c.theme == THEME_SYSTEM || c.popupTheme == THEME_SYSTEM) {
                                DispatchReload();
                            }
                        }
                    }
                }
            }
            if (stuckKey) RegCloseKey(stuckKey);
            if (posEv) CloseHandle(posEv);
            if (advKey) RegCloseKey(advKey);
            if (alignEv) CloseHandle(alignEv);
            if (stopEv) CloseHandle(stopEv);
            if (reloadEv) CloseHandle(reloadEv);
            if (diagEv) CloseHandle(diagEv);
            Release();
        });
    }

    void StopWatcher() {
        m_stopWatcher.store(true);
        if (m_watcher.joinable()) {
            m_watcher.detach();
        }
    }

    void DetachLocked() {
        if (m_vts) {
            if (m_advised) {
                m_vts->UnadviseVisualTreeChange(this);
                m_advised = false;
            }
            m_vts->Release();
            m_vts = nullptr;
        }
        if (m_diag) {
            m_diag->Release();
            m_diag = nullptr;
        }
        if (m_site) {
            m_site->Release();
            m_site = nullptr;
        }
        m_meta.clear();
        m_tracked.clear();
    }

    std::atomic<long> m_ref{1};

    std::recursive_mutex m_mutex;
    IUnknown* m_site = nullptr;
    IXamlDiagnostics* m_diag = nullptr;
    IVisualTreeService3* m_vts = nullptr;
    bool m_advised = false;
    winrt::Windows::UI::Core::CoreDispatcher m_dispatcher{nullptr};
    std::unordered_map<InstanceHandle, ElementMeta> m_meta;
    std::vector<TrackedElement> m_tracked;
    std::atomic<bool> m_adoptTrees{false}; // the taskbar was not listed on attach (ScheduleAdoptTree)
    std::vector<winrt::weak_ref<xaml::DependencyObject>> m_adoptedRoots;
    std::vector<SavedProp> m_saved;
    std::vector<SavedPropCallback> m_propCallbacks;
    std::vector<SavedSizeCallback> m_sizeCallbacks;
    std::vector<SavedSizeCallback> m_layoutCallbacks;
    std::vector<SavedAcrylic> m_savedAcrylics;
    struct SavedChildVisual {
        winrt::weak_ref<xaml::UIElement> target;
        comp::Visual visual{nullptr};
        winrt::weak_ref<xaml::FrameworkElement> layoutStrip;
        winrt::event_token layoutToken{};
        bool hasLayoutToken = false;
    };
    std::vector<SavedChildVisual> m_childVisualTargets;
    std::vector<SavedTranslation> m_savedTranslations;
    struct SavedHoverCorner {
        winrt::weak_ref<xaml::DependencyObject> target;
        xaml::CornerRadius original{};
        bool isGrid = false;
    };
    std::vector<SavedHoverCorner> m_savedHoverCorners;
    struct GlassUnderlay {
        winrt::weak_ref<controls::Grid> grid;
        winrt::weak_ref<controls::Border> border;
    };
    std::vector<GlassUnderlay> m_underlays;
    winrt::weak_ref<xaml::DependencyObject> m_taskbarFrame;
    winrt::weak_ref<xaml::DependencyObject> m_trayFrame;
    winrt::weak_ref<xaml::FrameworkElement> m_trayGrid;
    std::atomic<bool> m_stopWatcher{false};
    GlassConfig m_lastCfg;
    bool m_hasLastCfg = false;
    std::atomic<bool> m_orientationSwitched{false};
    std::atomic<bool> m_forceFullReload{false}; // taskbar edge changed: layout must be rebuilt, not just brushes
    std::thread m_watcher;
    std::atomic<unsigned> m_refreshGen{0};
};

class PuwBarClassFactory : public IClassFactory {
public:
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID riid, void** ppv) override {
        if (!ppv) return E_POINTER;
        *ppv = nullptr;
        if (riid == __uuidof(IUnknown) || riid == __uuidof(IClassFactory)) {
            *ppv = static_cast<IClassFactory*>(this);
            AddRef();
            return S_OK;
        }
        return E_NOINTERFACE;
    }

    ULONG STDMETHODCALLTYPE AddRef() override {
        return static_cast<ULONG>(m_ref.fetch_add(1, std::memory_order_relaxed) + 1);
    }

    ULONG STDMETHODCALLTYPE Release() override {
        long count = m_ref.fetch_sub(1, std::memory_order_acq_rel) - 1;
        if (count == 0) delete this;
        return static_cast<ULONG>(count);
    }

    HRESULT STDMETHODCALLTYPE CreateInstance(IUnknown* pUnkOuter, REFIID riid, void** ppv) override {
        if (pUnkOuter) return CLASS_E_NOAGGREGATION;
        auto* tap = new (std::nothrow) PuwBarTap();
        if (!tap) return E_OUTOFMEMORY;
        HRESULT hr = tap->QueryInterface(riid, ppv);
        tap->Release();
        return hr;
    }

    HRESULT STDMETHODCALLTYPE LockServer(BOOL fLock) override {
        if (fLock) g_dllRefCount.fetch_add(1, std::memory_order_relaxed);
        else g_dllRefCount.fetch_sub(1, std::memory_order_relaxed);
        return S_OK;
    }

private:
    std::atomic<long> m_ref{1};
};

extern "C" HRESULT __stdcall DllGetClassObject(REFCLSID rclsid, REFIID riid, void** ppv) {
    if (rclsid != CLSID_PuwBarTap) return CLASS_E_CLASSNOTAVAILABLE;
    auto* factory = new (std::nothrow) PuwBarClassFactory();
    if (!factory) return E_OUTOFMEMORY;
    HRESULT hr = factory->QueryInterface(riid, ppv);
    factory->Release();
    return hr;
}

extern "C" HRESULT __stdcall DllCanUnloadNow() {
    return g_dllRefCount.load(std::memory_order_acquire) == 0 ? S_OK : S_FALSE;
}

BOOL APIENTRY DllMain(HMODULE hMod, DWORD reason, LPVOID) {
    if (reason == DLL_PROCESS_ATTACH) {
        g_hModule = hMod;
    }
    return TRUE;
}
