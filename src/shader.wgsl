struct Frame {
    view_projection: mat4x4f,
    light_position: vec4f,
    light_intensity: f32,
}

struct Object {
    pose: mat4x4f,
    emissive: u32,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(1) @binding(0) var<uniform> object: Object;
@group(1) @binding(1) var color_texture: texture_2d<f32>;
@group(1) @binding(2) var color_sampler: sampler;

struct VertexOut {
    @builtin(position) clip: vec4f,
    @location(0) position: vec4f,
    @location(1) normal: vec4f,
    @location(2) uv: vec2f,
}

// image = 0：沿短弧（0..π）看到的像；image = 1：绕过对拓点（π..2π）看到的像。
@vertex
fn vertex(
    @builtin(instance_index) image: u32,
    @location(0) v: vec3f,
    @location(1) n: vec3f,
    @location(2) uv: vec2f,
) -> VertexOut {
    // 指数映射：切向量 v → S³ 上的点；法线按其微分的逆转置变换。
    let r = length(v);
    let u = select(vec3f(0), v / r, r > 0);
    let r_over_sin = select(1.0, r / sin(r), r > 0);
    let position = vec4f(sin(r) * u, cos(r));
    let n_radial = dot(n, u);
    let normal = n_radial * vec4f(cos(r) * u, -sin(r)) + r_over_sin * vec4f(n - n_radial * u, 0);

    var out: VertexOut;
    out.position = object.pose * position;
    out.normal = object.pose * normal;
    out.uv = uv;
    // 从反方向出发的测地线，等价于看向对拓点 -p。
    out.clip = frame.view_projection * out.position * select(1.0, -1.0, image == 1);
    return out;
}

@fragment
fn fragment(in: VertexOut) -> @location(0) vec4f {
    let color = textureSample(color_texture, color_sampler, in.uv);
    if object.emissive != 0 {
        return color;
    }
    // 光源方向是 light 在 p 处切空间上的投影，其长度恰为 sin d。
    let p = normalize(in.position);
    let to_light = frame.light_position - dot(frame.light_position, p) * p;
    let sin_d = length(to_light);
    let cos_incidence = max(dot(normalize(in.normal), to_light / sin_d), 0.0);
    return vec4f(color.rgb * frame.light_intensity * cos_incidence / (sin_d * sin_d), 1);
}
