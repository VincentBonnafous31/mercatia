struct Vertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) @interpolate(flat) object: u32,
}

@vertex fn vs_main(@location(0) uv: vec2<f32>, @location(1) color: vec4<f32>,
    @location(2) object: u32) -> Vertex {
    return Vertex(vec4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0),
        vec4(color.rgb * color.a, color.a), object);
}

struct Fragment {
    @location(0) color: vec4<f32>,
    @location(1) object: u32,
}

@fragment fn fs_main(vertex: Vertex) -> Fragment {
    return Fragment(vertex.color, vertex.object);
}
