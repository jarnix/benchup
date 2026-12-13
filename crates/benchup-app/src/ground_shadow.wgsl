struct Uniform {
    matrix: mat4x4<f32>,
    pivot_and_floor: vec4<f32>,
    scale_and_opacity: vec4<f32>,
    section: vec4<f32>,
}

@group(0) @binding(0) var<uniform> settings: Uniform;

struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) point: vec2<f32>,
    @location(1) xy: vec2<f32>,
    @location(2) @interpolate(flat) inner: vec2<f32>,
    @location(3) @interpolate(flat) opacity: f32,
}

@vertex
fn vertex_main(
    @builtin(vertex_index) index: u32,
    @location(0) center_and_scale: vec4<f32>,
    @location(1) axes: vec4<f32>,
    @location(2) inner: vec2<f32>,
) -> Vertex {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0),
        vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
    );
    let point = corners[index];
    let scale = select(vec3<f32>(1.0), settings.scale_and_opacity.xyz, center_and_scale.w != 0.0);
    let pivot = settings.pivot_and_floor.xyz;
    let center = pivot + (center_and_scale.xyz - pivot) * scale;
    let x = axes.xy * scale.xy;
    let y = axes.zw * scale.xy;
    let xy = center.xy + point.x * x + point.y * y;
    let floor = settings.pivot_and_floor.w;
    let height = max(center.z - floor, 0.0);
    let radius = max(length(x), length(y));
    let strength = settings.scale_and_opacity.w * exp2(-height / max(radius, 0.001));
    let opacity = select(0.0, strength, center.z <= settings.section.z);
    return Vertex(settings.matrix * vec4<f32>(xy, floor, 1.0), point, xy, inner, opacity);
}

@fragment
fn fragment_main(vertex: Vertex) -> @location(0) vec4<f32> {
    if any(vertex.xy > settings.section.xy) {
        discard;
    }
    let coverage = vec2<f32>(1.0) - smoothstep(vertex.inner, vec2<f32>(1.0), abs(vertex.point));
    return vec4<f32>(0.0, 0.0, 0.0, vertex.opacity * coverage.x * coverage.y);
}
