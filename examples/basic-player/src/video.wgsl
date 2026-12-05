// WGPUI scene colors use the sRGB transfer function, including values above white.
struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vertex(@builtin(vertex_index) i: u32) -> Vertex {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return Vertex(vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0), uv);
}

@group(0) @binding(0) var sdr_frame: texture_2d<f32>;
@group(0) @binding(1) var hdr_frame: texture_2d<u32>;
@group(0) @binding(2) var<uniform> color: vec4<f32>;

fn texel(uv: vec2<f32>, dims: vec2<u32>) -> vec2<u32> {
    return min(vec2<u32>(uv * vec2<f32>(dims)), dims - 1u);
}

@fragment
fn sdr(v: Vertex) -> @location(0) vec4<f32> {
    return textureLoad(sdr_frame, texel(v.uv, textureDimensions(sdr_frame)), 0);
}

@fragment
fn hdr_to_scene(v: Vertex) -> @location(0) vec4<f32> {
    let code = vec3<f32>(textureLoad(hdr_frame, texel(v.uv, textureDimensions(hdr_frame)), 0).rgb) / 65535.0;
    let linear = max(map_hdr_color(code, color).rgb, vec3<f32>(0.0));
    let encoded = select(12.92 * linear, 1.055 * pow(linear, vec3<f32>(1.0 / 2.4)) - 0.055, linear > vec3<f32>(0.0031308));
    return vec4<f32>(encoded, 1.0);
}
