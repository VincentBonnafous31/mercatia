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

@group(1) @binding(0) var overlay: texture_2d<f32>;
@group(1) @binding(1) var overlay_sampler: sampler;
struct OverlayUniforms {
    uv: vec4<f32>,
    highlights: vec4<u32>,
    region: vec4<f32>,
}
@group(1) @binding(2) var<uniform> overlay_uniforms: OverlayUniforms;
@group(1) @binding(3) var overlay_ids: texture_2d<u32>;

@fragment fn fs_overlay(in: Vertex) -> @location(0) vec4<f32> {
    if in.distance > camera.projection.w { discard; }
    if any(in.uv < overlay_uniforms.region.xy) || any(in.uv >= overlay_uniforms.region.zw) { discard; }
    let uv = overlay_uniforms.uv.xy + in.uv * overlay_uniforms.uv.zw;
    var color = textureSample(overlay, overlay_sampler, uv);
    let dims = vec2<i32>(textureDimensions(overlay_ids));
    let pixel = clamp(vec2<i32>(floor(uv * vec2<f32>(dims))), vec2(0), dims - vec2(1));
    let object = textureLoad(overlay_ids, pixel, 0).x;
    // At polar edges, bilinear filtering can attenuate the colour of an
    // opaque texel across a strongly compressed row. Retain the covered texel.
    if overlay_uniforms.highlights.z != 0u {
        if object != 0u {
            color = textureLoad(overlay, pixel, 0);
        } else if color.a >= 0.5 {
            color = vec4(color.rgb / color.a, 1.0);
        }
    }
    if object != 0u {
        if object == overlay_uniforms.highlights.y { return vec4(vec3(1.0, 0.32, 0.75) * color.a, color.a); }
        if object == overlay_uniforms.highlights.x { return vec4(vec3(1.0, 1.0, 0.45) * color.a, color.a); }
    }
    return color;
}
