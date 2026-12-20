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
