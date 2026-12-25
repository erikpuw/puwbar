//! Direct2D + DirectWrite renderer for the PuwBar installer window.

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows_numerics::Vector2;

/// Converts `0x00RRGGBB` (opaque) into `D2D1_COLOR_F`.
pub fn rgb_f(hex: u32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((hex >> 16) & 0xFF) as f32 / 255.0,
        g: ((hex >> 8) & 0xFF) as f32 / 255.0,
        b: (hex & 0xFF) as f32 / 255.0,
        a: 1.0,
    }
}

pub struct D2d {
    factory: ID2D1Factory,
    dw: IDWriteFactory,
    round_stroke: ID2D1StrokeStyle,
    rt: Option<ID2D1HwndRenderTarget>,
    brush: Option<ID2D1SolidColorBrush>,
}

impl D2d {
    pub unsafe fn new() -> Result<Self> {
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let props = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            miterLimit: 10.0,
            dashStyle: D2D1_DASH_STYLE_SOLID,
            dashOffset: 0.0,
        };
        let round_stroke = factory.CreateStrokeStyle(&props, None)?;
        Ok(Self {
            factory,
            dw,
            round_stroke,
            rt: None,
            brush: None,
        })
    }

    unsafe fn ensure_target(&mut self, hwnd: HWND, px_w: u32, px_h: u32, dpi: f32) -> Result<()> {
        if let Some(ref rt) = self.rt {
            let cur = rt.GetPixelSize();
            if cur.width != px_w || cur.height != px_h {
                let _ = rt.Resize(&D2D_SIZE_U {
                    width: px_w,
                    height: px_h,
                });
            }
            rt.SetDpi(dpi, dpi);
            return Ok(());
        }

        let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: dpi,
            dpiY: dpi,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: D2D_SIZE_U {
                width: px_w.max(1),
                height: px_h.max(1),
            },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        let rt = self.factory.CreateHwndRenderTarget(&rt_props, &hwnd_props)?;
        rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE);
        let brush = rt.CreateSolidColorBrush(&rgb_f(0xFFFFFF), None)?;
        self.rt = Some(rt);
        self.brush = Some(brush);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub unsafe fn draw<F>(&mut self, hwnd: HWND, px_w: u32, px_h: u32, dpi: f32, locale: PCWSTR, f: F)
    where
        F: FnOnce(&Canvas<'_>),
    {
        if self.ensure_target(hwnd, px_w, px_h, dpi).is_err() {
            return;
        }
        let (Some(ref rt), Some(ref brush)) = (&self.rt, &self.brush) else {
            return;
        };
        rt.BeginDraw();
        let canvas = Canvas {
            rt,
            dw: &self.dw,
            brush,
            round_stroke: &self.round_stroke,
            locale,
        };
        f(&canvas);
        if rt.EndDraw(None, None).is_err() {
            self.rt = None;
            self.brush = None;
        }
    }
}

pub struct Canvas<'a> {
    rt: &'a ID2D1HwndRenderTarget,
    dw: &'a IDWriteFactory,
    brush: &'a ID2D1SolidColorBrush,
    round_stroke: &'a ID2D1StrokeStyle,
    /// Picks the fallback font and Han glyph shapes.
    locale: PCWSTR,
}

impl Canvas<'_> {
    pub unsafe fn clear(&self, hex: u32) {
        self.rt.Clear(Some(&rgb_f(hex)));
    }

    #[allow(clippy::too_many_arguments)]
    pub unsafe fn round_box(&self, x: f32, y: f32, w: f32, h: f32, rad: f32, fill: u32, border: u32) {
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            radiusX: rad,
            radiusY: rad,
        };
        self.brush.SetColor(&rgb_f(fill));
        self.rt.FillRoundedRectangle(&rr, self.brush);

        let stroke_rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x + 0.5,
                top: y + 0.5,
                right: x + w - 0.5,
                bottom: y + h - 0.5,
            },
            radiusX: (rad - 0.5).max(0.0),
            radiusY: (rad - 0.5).max(0.0),
        };
        self.brush.SetColor(&rgb_f(border));
        self.rt.DrawRoundedRectangle(&stroke_rr, self.brush, 1.0, None);
    }

    pub unsafe fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, hex: u32, width: f32) {
        self.brush.SetColor(&rgb_f(hex));
        self.rt.DrawLine(
            Vector2 { X: x1, Y: y1 },
            Vector2 { X: x2, Y: y2 },
            self.brush,
            width,
            None,
        );
    }

    pub unsafe fn checkmark(&self, x: f32, y: f32, size: f32, hex: u32) {
        self.brush.SetColor(&rgb_f(hex));
        let p0 = Vector2 {
            X: x + size * 0.24,
            Y: y + size * 0.52,
        };
        let p1 = Vector2 {
            X: x + size * 0.43,
            Y: y + size * 0.71,
        };
        let p2 = Vector2 {
            X: x + size * 0.77,
            Y: y + size * 0.31,
        };
        self.rt.DrawLine(p0, p1, self.brush, 2.0, self.round_stroke);
        self.rt.DrawLine(p1, p2, self.brush, 2.0, self.round_stroke);
    }

    /// One Segoe Fluent Icons glyph, centred in the box.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn icon(&self, x: f32, y: f32, w: f32, h: f32, glyph: &str, size: f32, hex: u32) {
        self.text_in(w!("Segoe Fluent Icons"), x, y, w, h, glyph, size, false, hex, 1);
    }

    /// `align`: 0 = left+vcenter, 1 = center+vcenter, 2 = left+top+wrap.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn text(&self, x: f32, y: f32, w: f32, h: f32, s: &str, size: f32, bold: bool, hex: u32, align: u8) {
        self.text_in(w!("Segoe UI"), x, y, w, h, s, size, bold, hex, align);
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn text_in(
        &self,
        family: PCWSTR,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        s: &str,
        size: f32,
        bold: bool,
        hex: u32,
        align: u8,
    ) {
        let weight = if bold {
            DWRITE_FONT_WEIGHT_SEMI_BOLD
        } else {
            DWRITE_FONT_WEIGHT_NORMAL
        };
        let Ok(fmt) = self.dw.CreateTextFormat(
            family,
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            self.locale,
        ) else {
            return;
        };
        match align {
            1 => {
                let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            }
            2 => {
                let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
                let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
                let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            }
            _ => {
                let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
                let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            }
        }
        self.brush.SetColor(&rgb_f(hex));
        let utf16: Vec<u16> = s.encode_utf16().collect();
        let rect = D2D_RECT_F {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        self.rt.DrawText(
            &utf16,
            &fmt,
            &rect,
            self.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
}
