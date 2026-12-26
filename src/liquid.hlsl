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
    float pulse_age;
    float2 pulse_pos;
    float solid;
    float _pad1;
    float4 pills[16];
    float4 radii[4];
    float4 motion[4];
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

int nearestPill(float2 p) {
    float d = 1e5;
    int best = 0;
    [loop]
    for (int i = 0; i < 16; ++i) {
        if (i >= (int)count) {
            break;
        }
        float di = sdPill(p, i);
        if (di < d) {
            d = di;
            best = i;
        }
    }
    return best;
}

float luminance(float3 c) {
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}

float3 saturateColor(float3 c, float sat) {
    float luma = luminance(c);
    return saturate(lerp(float3(luma, luma, luma), c, sat));
}

float3 frostAt(float2 px) {
    return bgTex.SampleLevel(bgSamp, clamp(px / canvas_size, 0.001, 0.999), 0).rgb;
}

float3 clearAt(float2 px) {
    return rawTex.SampleLevel(bgSamp, clamp(px / canvas_size, 0.001, 0.999), 0).rgb;
}

// Light on the Liquid Glass rim. It comes from the brighter of the two long edges and leans the way the pill moves,
// lights the edges facing it and, weaker, the ones opposite. The two ends are not compared: a bright backdrop at one end
// of a long pill would dim the rim at the other. The end walls get the same steady light. The highlight travels but
// never gets brighter: only the pointer adds light.
float rimLight(float2 p, float2 nrm, int pill, bool vertical) {
    float2 h = pills[pill].zw * 0.5;
    float2 centre = pills[pill].xy + h;
    float2 across = vertical ? float2(1.0, 0.0) : float2(0.0, 1.0);
    float side = 0.0;
    [unroll]
    for (int i = 0; i < 3; ++i) {
        float2 off = across * h * (0.5 + 0.2 * i);
        side += luminance(frostAt(centre + off)) - luminance(frostAt(centre - off));
    }
    float2 travel = across.yx * motion[pill >> 2][pill & 3];
    float2 light = normalize(float2(-0.35, -0.62) + across * side * 0.6 + travel);
    float facing = dot(nrm, light);
    float lobe = facing * facing * (facing > 0.0 ? 1.0 : 0.5);
    float2 at = (p - centre) / h;
    float along = vertical ? at.y : at.x;
    float lean = 0.5 + 0.5 * clamp(along * (vertical ? light.y : light.x) * 1.4, -1.0, 1.0);
    float rim = min(lerp(0.2, 1.35, lobe) * lerp(0.65, 1.2, lean), 1.2);
    float end_wall = vertical ? nrm.y * nrm.y : nrm.x * nrm.x;
    return lerp(rim, 0.75, end_wall);
}

float4 glass_px(VSOut inp) {
    float2 p = inp.uv * canvas_size;
    float sdf = sdAll(p);
    float pill_aa = max(fwidth(sdf), 0.75);
    float mask = saturate(0.5 - sdf);
    int st = (int)(style_id + 0.5);

    // Liquid Glass: the larger the pill, the thicker the glass. It bends more and drops a stronger shadow.
    int pill = 0;
    float thick = 1.0;
    float shadow = 0.0;
    if (st == 6 && sdf < 14.0 * scale) {
        pill = nearestPill(p);
        float large = smoothstep(40.0, 150.0, sqrt(pills[pill].z * pills[pill].w) / scale);
        thick = lerp(0.7, 1.3, large);
        if (solid < 0.5 && mask < 1.0) {
            float away = max(sdAll(p - float2(0.0, 0.75 * thick * scale)), 0.0);
            shadow = lerp(0.14, 0.46, large) * exp(-away / (1.2 * thick * scale)) * lerp(1.0, 0.6, luminance(frostAt(p)));
        }
    }
    if (mask <= 0.0001) {
        return float4(0.0, 0.0, 0.0, shadow);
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
        // Liquid Glass: curved meniscus refraction, RGB prism, saturation lift, light-following rim & inner halo.
        float meniscus = saturate(max(-sdf, 0.0) / (22.0 * thick * scale));
        float height = sqrt(max(0.0, 1.0 - (1.0 - meniscus) * (1.0 - meniscus)));
        float rim_f = 1.0 - height;
        float bend = pow(rim_f, 1.85);
        float2 refr = nrm * bend * 24.0 * thick * scale;
        float2 q = p - refr;

        // Dispersion: red bends less and blue more, in proportion to the refraction itself.
        float2 prism = refr * 0.18;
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
        // Windows' transparency effects are off: a plain surface in the taskbar's own theme.
        if (solid > 0.5) {
            col = (solid > 1.5) ? float3(0.93, 0.93, 0.93) : float3(0.13, 0.13, 0.13);
        }

        float3 rim_src = frostAt(p + nrm * 3.0 * scale);
        float3 rim_col = lerp(float3(1.0, 1.0, 1.0), saturateColor(rim_src, 1.65), 0.35);
        // The backdrop colours the rim without making it brighter.
        rim_col = saturate(rim_col * 0.9 / luminance(rim_col));
        float rim_on = 0.35;
        if (solid < 0.5 && sdf > -5.5 * scale) {
            rim_on = rimLight(p, nrm, pill, vertical);
        }
        float halo = smoothstep(-5.5 * scale, -0.5 * scale, sdf);
        col = lerp(col, rim_col, saturate(halo * halo * (1.0 - fresnel) * (0.06 + 0.02 * top_bias) * rim_on));
        col = lerp(col, rim_col, saturate(fresnel * (0.26 + 0.04 * top_bias) * rim_on));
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
        // 1. Cursor-reactive specular rim (crisp thin rim, slightly brighter within 1-icon width)
        if (cursor_alpha > 0.005) {
            float2 d_rim = (p - cursor_pos) / (26.0 * scale);
            float rim_spot = exp(-dot(d_rim, d_rim) * 1.50) * cursor_alpha;
            float spot_rim = (st == 6) ? fresnel : crisp_rim;
            col = lerp(col, float3(1.0, 1.0, 1.0), spot_rim * rim_spot * (is_dark > 0.5 ? 0.88 : 0.95));
        }

        // 2. Click press pulse (tight 1-icon light wave over 240ms)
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

    return float4(col * mask, mask + (1.0 - mask) * shadow);
}

float4 ps_main(VSOut inp) : SV_TARGET {
    return glass_px(inp) * reveal;
}
