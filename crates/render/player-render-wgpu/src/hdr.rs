use crate::types::{HdrPrimaries, HdrTransfer};

/// WGSL transfer, gamut and tone mapping used by desktop video compositors.
/// `map_hdr_color(code, params)` returns linear RGB in display-white units.
pub const HDR_COLOR_WGSL: &str = r#"
fn pq_eotf(v: vec3<f32>) -> vec3<f32> {
    let p = pow(v, vec3<f32>(32.0 / 2523.0));
    return (10000.0 / 203.0) * pow(max(p - 3424.0 / 4096.0, vec3<f32>(0.0)) /
        (2413.0 / 128.0 - (2392.0 / 128.0) * p), vec3<f32>(16384.0 / 2610.0));
}

fn hlg_eotf(v: vec3<f32>, weights: vec3<f32>) -> vec3<f32> {
    let scene = select(v*v / 3.0, (exp((v - 0.55991073) / 0.17883277) + 0.28466892) / 12.0, v > vec3<f32>(0.5));
    return scene * pow(max(dot(scene, weights), 0.0), 0.2) * (1000.0 / 203.0);
}

fn map_hdr_color(code: vec3<f32>, hdr: vec4<f32>) -> vec4<f32> {
    var weights = vec3<f32>(0.2627, 0.6780, 0.0593);
    if hdr.y == 1.0 { weights = vec3<f32>(0.2126, 0.7152, 0.0722); }
    if hdr.y == 2.0 { weights = vec3<f32>(0.2290, 0.6917, 0.0793); }
    var rgb = pq_eotf(code);
    if hdr.x == 1.0 { rgb = hlg_eotf(code, weights); }
    if hdr.y == 0.0 {
        // Linear BT.2020 to BT.709, both D65. WGSL matrices are column-major.
        rgb = mat3x3<f32>(vec3<f32>(1.66049,-0.12455,-0.01815),
            vec3<f32>(-0.58764,1.13290,-0.10058), vec3<f32>(-0.07285,-0.00835,1.11873)) * rgb;
    } else if hdr.y == 2.0 {
        rgb = mat3x3<f32>(vec3<f32>(1.22494,-0.04206,-0.01964),
            vec3<f32>(-0.22494,1.04206,-0.07864), vec3<f32>(0.0,0.0,1.09828)) * rgb;
    }
    // Preserve dark and mid-range values, then roll highlights into the available headroom.
    let peak = max(max(rgb.r, rgb.g), rgb.b);
    let knee = min(1.0, 0.75 * hdr.z);
    if peak > knee {
        let shoulder = hdr.z - knee;
        rgb *= (knee + shoulder * (1.0 - exp(-(peak-knee)/shoulder))) / peak;
    }
    return vec4<f32>(rgb * hdr.w, 1.0);
}
"#;

pub(super) fn video_shader() -> String {
    [
        crate::shaders::RGBA_VIDEO_SHADER,
        HDR_COLOR_WGSL,
        r#"
@group(1) @binding(0) var<uniform> hdr: vec4<f32>;

@fragment
fn fs_hdr(input: VertexOutput) -> @location(0) vec4<f32> {
    return map_hdr_color(textureSample(video_texture, video_sampler, input.uv).rgb, hdr);
}
"#,
    ]
    .concat()
}

/// A compositor may expose PQ explicitly even when the OS provides no panel luminance data.
pub fn output_space(
    info: &wgpu::DisplayHdrInfo,
    linear: bool,
    pq: bool,
) -> wgpu::SurfaceColorSpace {
    use wgpu::SurfaceColorSpace::*;
    let reported_hdr = info
        .headroom
        .and_then(|h| h.potential.or(h.current))
        .map(|v| v > 1.0)
        .or_else(|| info.coarse.and_then(|c| c.high_dynamic_range))
        .or_else(|| info.tone_map_headroom().map(|v| v > 1.0));
    match (reported_hdr, linear, pq) {
        (Some(false), _, _) => Auto,
        (Some(true), true, _) => ExtendedSrgbLinear,
        (_, _, true) => Bt2100Pq,
        _ => Auto,
    }
}

/// Shader inputs for the negotiated native output. The last two values are headroom and white scale.
pub fn parameters(
    transfer: HdrTransfer,
    primaries: HdrPrimaries,
    info: &wgpu::DisplayHdrInfo,
    space: wgpu::SurfaceColorSpace,
) -> [f32; 4] {
    let (headroom, white) = match space {
        wgpu::SurfaceColorSpace::ExtendedSrgbLinear => {
            // DXGI scRGB uses 80-nit units. Apple EDR uses relative white.
            let scale = info
                .luminance
                .and_then(|l| l.sdr_white_nits)
                .filter(|v| v.is_finite() && *v > 0.0)
                .map_or(1.0, |n| n / 80.0);
            (info.tone_map_headroom().unwrap_or(1.0).max(1.0), scale)
        }
        wgpu::SurfaceColorSpace::Bt2100Pq => {
            // The final encoder uses 203-nit diffuse white and a nominal 1000-nit target if unspecified.
            let peak = info
                .luminance
                .and_then(|l| l.max_nits)
                .filter(|n| n.is_finite() && *n > 0.0)
                .unwrap_or(1000.0);
            ((peak / 203.0).max(1.0), 1.0)
        }
        _ => (1.0, 1.0),
    };
    [
        match transfer {
            HdrTransfer::Pq => 0.,
            HdrTransfer::Hlg => 1.,
        },
        match primaries {
            HdrPrimaries::Bt2020 => 0.,
            HdrPrimaries::Bt709 => 1.,
            HdrPrimaries::DisplayP3 => 2.,
        },
        headroom,
        white,
    ]
}

pub(super) fn pack_hdr_rgb10(rgba64: &[u8]) -> Vec<u8> {
    let mut packed = Vec::with_capacity(rgba64.len() / 2);
    for &[r0, r1, g0, g1, b0, b1, _, _] in rgba64.as_chunks::<8>().0 {
        let red = u32::from(u16::from_ne_bytes([r0, r1]) >> 6);
        let green = u32::from(u16::from_ne_bytes([g0, g1]) >> 6);
        let blue = u32::from(u16::from_ne_bytes([b0, b1]) >> 6);
        let pixel = (3 << 30) | (blue << 20) | (green << 10) | red;
        packed.extend_from_slice(&pixel.to_le_bytes());
    }
    packed
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::{DisplayCoarseRange, DisplayHdrInfo, DisplayHeadroom, SurfaceColorSpace::*};

    #[test]
    fn ten_bit_upload_fallback_preserves_channel_order_and_precision() {
        let input = [0x0040u16, 0x8080, 0xffc0, 0]
            .map(u16::to_ne_bytes)
            .concat();
        let expected = ((3u32 << 30) | (1023 << 20) | (514 << 10) | 1).to_le_bytes();
        assert_eq!(pack_hdr_rgb10(&input), expected);
    }

    #[test]
    fn negotiate_from_the_current_monitor_and_supported_format_pair() {
        let mut info = DisplayHdrInfo::default();
        assert_eq!(output_space(&info, true, false), Auto);
        assert_eq!(output_space(&info, false, true), Bt2100Pq);
        info.coarse = Some(DisplayCoarseRange {
            high_dynamic_range: Some(false),
            ..Default::default()
        });
        assert_eq!(output_space(&info, true, true), Auto);
        info.headroom = Some(DisplayHeadroom {
            current: Some(1.0),
            potential: Some(2.0),
            ..Default::default()
        });
        assert_eq!(output_space(&info, true, true), ExtendedSrgbLinear);
        assert_eq!(output_space(&info, false, true), Bt2100Pq);
        assert_eq!(output_space(&info, false, false), Auto);
        assert_eq!(
            parameters(
                HdrTransfer::Pq,
                HdrPrimaries::Bt2020,
                &info,
                ExtendedSrgbLinear
            )[2],
            1.0
        );
        info.headroom.as_mut().unwrap().current = Some(1.7);
        assert_eq!(
            parameters(
                HdrTransfer::Pq,
                HdrPrimaries::Bt2020,
                &info,
                ExtendedSrgbLinear
            )[2],
            1.7
        );
        assert_eq!(
            parameters(HdrTransfer::Pq, HdrPrimaries::Bt2020, &info, Auto)[2],
            1.0
        );
    }
}
