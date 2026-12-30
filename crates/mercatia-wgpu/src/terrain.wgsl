struct Uniforms {
    translation: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    forward: vec4<f32>,
    projection: vec4<f32>,
}
@group(0) @binding(0) var<uniform> camera: Uniforms;
@group(0) @binding(1) var imagery: texture_2d<f32>;
@group(0) @binding(2) var tile_sampler: sampler;
struct Vertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) distance: f32,
}
@vertex fn vs_main(@location(0) local: vec3<f32>, @location(1) uv: vec2<f32>) -> Vertex {
    let relative = local + camera.translation.xyz;
    let x = dot(relative, camera.right.xyz);
    let y = dot(relative, camera.up.xyz);
    let z = dot(relative, camera.forward.xyz);
    var out: Vertex;
    // Reversed infinite depth improves precision near the ground.
    out.clip = vec4<f32>(x / camera.projection.x, y / camera.projection.y, camera.projection.z, z);
    out.uv = uv;
    out.distance = z;
    return out;
}
@fragment fn fs_main(in: Vertex) -> @location(0) vec4<f32> {
    if in.distance > camera.projection.w { discard; }
    return textureSample(imagery, tile_sampler, in.uv);
}
