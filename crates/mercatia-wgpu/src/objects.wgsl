struct Uniforms {
    translation: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    forward: vec4<f32>,
    projection: vec4<f32>,
    ids: vec4<u32>,
    flags: vec4<u32>,
}
@group(0) @binding(0) var<uniform> camera: Uniforms;
struct Vertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) @interpolate(flat) object: vec2<u32>,
    @location(2) distance: f32,
}
@vertex fn vs_main(@location(0) local: vec3<f32>, @location(1) color: vec4<f32>, @location(2) object: vec2<u32>) -> Vertex {
    let relative = local + camera.translation.xyz;
    let x = dot(relative, camera.right.xyz);
    let y = dot(relative, camera.up.xyz);
    let z = dot(relative, camera.forward.xyz);
    var out: Vertex;
    out.clip = vec4<f32>(x / camera.projection.x, y / camera.projection.y, camera.projection.z, z);
    out.color = color;
    out.object = object;
    out.distance = z;
    return out;
}
@fragment fn fs_main(in: Vertex) -> @location(0) vec4<f32> {
    if in.distance > camera.projection.w { discard; }
    if camera.flags.x != 0u && all(in.object == camera.ids.xy) { return vec4<f32>(1.0, 0.3, 0.7, 1.0); }
    if camera.flags.y != 0u && all(in.object == camera.ids.zw) { return vec4<f32>(1.0, 1.0, 0.55, 1.0); }
    if camera.flags.z != 0u { discard; }
    return in.color;
}
