@group(0) @binding(0) var scene: texture_2d<f32>;
@vertex
fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}
@fragment
fn output(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let code = max(textureLoad(scene, vec2<i32>(p.xy), 0).rgb, vec3<f32>(0.0));
    let linear = select(code / 12.92, pow((code + 0.055) / 1.055, vec3<f32>(2.4)), code > vec3<f32>(0.04045));
