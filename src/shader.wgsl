// 着色器在单位 S³ 上计算，所有长度都已除以宇宙半径。
struct Frame {
    view_projection: mat4x4f,
    camera_position: vec4f,
    light_position: vec4f,
    light_intensity: f32,
    near: f32,
}

struct Object {
    pose: mat4x4f,
    interior: vec4f,
    scale: f32,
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
    let r = object.scale * length(v);
    let u = select(vec3f(0), object.scale * v / r, r > 0);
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

fn hash(cell: vec3i) -> f32 {
    var h = bitcast<vec3u>(cell) * vec3u(1597334677u, 3812015801u, 2798796415u);
    var n = (h.x ^ h.y ^ h.z) * 1597334677u;
    n = (n ^ (n >> 15u)) * 2246822519u;
    return f32(n >> 16u) / 65535.0;
}

// 三线性插值的值噪声，范围 [0, 1]。
fn noise(p: vec3f) -> f32 {
    let cell = vec3i(floor(p));
    let t = smoothstep(vec3f(0), vec3f(1), fract(p));
    var sum = 0.0;
    for (var i = 0; i < 8; i++) {
        let corner = vec3i(i & 1, (i >> 1u) & 1, i >> 2u);
        let weight = mix(1 - t, t, vec3f(corner));
        sum += weight.x * weight.y * weight.z * hash(cell + corner);
    }
    return sum;
}

// 填充物紧贴眼前，所以取视线上距离 near 处的点着色，颗粒固定在物体上。
// 实心内部没有光，这里直接显示填充色。
fn interior(position: vec4f) -> vec4f {
    let eye = frame.camera_position;
    let direction = normalize(position - dot(position, eye) * eye);
    let point = transpose(object.pose) * (cos(frame.near) * eye + sin(frame.near) * direction);
    var grain = 0.0;
    var frequency = 1.0 / frame.near;
    for (var octave = 0; octave < 5; octave++) {
        grain += noise(point.xyz * frequency) / 5;
        frequency *= 2.5;
    }
    return vec4f(object.interior.rgb * (0.5 + grain), 1);
}

@fragment
fn fragment(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let color = textureSample(color_texture, color_sampler, in.uv);
    // 看到封闭网格的背面，说明视线从内部出发。
    if !front {
        if object.interior.a == 0 {
            discard;
        }
        return interior(in.position);
    }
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
