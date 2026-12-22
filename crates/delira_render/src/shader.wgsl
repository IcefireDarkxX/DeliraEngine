struct Camera {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    cam_pos: vec4<f32>,
    light_dir: vec4<f32>,
    light_color: vec4<f32>,
    ambient: vec4<f32>,
    shadow_params: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: Camera;

struct Draw {
    model: mat4x4<f32>,
    color: vec4<f32>,
    params: vec4<f32>,
};

@group(1) @binding(0)
var<uniform> draw: Draw;

@group(2) @binding(0)
var shadow_map: texture_depth_2d;

@group(2) @binding(1)
var shadow_sampler: sampler_comparison;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    let world = draw.model * vec4<f32>(input.position, 1.0);
    out.clip_position = camera.view_proj * world;
    out.world_pos = world.xyz;
    out.world_normal = normalize((draw.model * vec4<f32>(input.normal, 0.0)).xyz);
    out.uv = input.uv;
    return out;
}

@vertex
fn vs_shadow(input: VertexInput) -> @builtin(position) vec4<f32> {
    return camera.light_view_proj * draw.model * vec4<f32>(input.position, 1.0);
}

fn distribution_ggx(n_dot_h: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / (3.14159265 * d * d + 0.000001);
}

fn geometry_schlick(n_dot_v: f32, roughness: f32) -> f32 {
    let k = (roughness + 1.0) * (roughness + 1.0) / 8.0;
    return n_dot_v / (n_dot_v * (1.0 - k) + k + 0.000001);
}

fn shadow_factor(world_pos: vec3<f32>) -> f32 {
    let light_clip = camera.light_view_proj * vec4<f32>(world_pos, 1.0);
    let ndc = light_clip.xyz / light_clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if (uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || ndc.z > 1.0 || ndc.z < 0.0) {
        return 1.0;
    }
    let texel = camera.shadow_params.x;
    let r = i32(camera.shadow_params.y);
    let bias = camera.shadow_params.z;
    let depth_ref = ndc.z - bias;
    var sum = 0.0;
    var count = 0.0;
    for (var dx = -3; dx <= 3; dx = dx + 1) {
        for (var dy = -3; dy <= 3; dy = dy + 1) {
            if (dx >= -r && dx <= r && dy >= -r && dy <= r) {
                let offset = vec2<f32>(f32(dx), f32(dy)) * texel;
                sum = sum + textureSampleCompareLevel(shadow_map, shadow_sampler, uv + offset, depth_ref);
                count = count + 1.0;
            }
        }
    }
    return sum / max(count, 1.0);
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let roughness = clamp(draw.params.x, 0.04, 1.0);
    let metallic = clamp(draw.params.y, 0.0, 1.0);
    let base = mix(vec3<f32>(0.04), draw.color.rgb, metallic);
    let n = normalize(input.world_normal);
    let l = normalize(camera.light_dir.xyz);
    let v = normalize(camera.cam_pos.xyz - input.world_pos);
    let h = normalize(v + l);
    let n_dot_l = max(dot(n, l), 0.0);
    let n_dot_v = max(dot(n, v), 0.0);
    let n_dot_h = max(dot(n, h), 0.0);
    let v_dot_h = max(dot(v, h), 0.0);
    let distribution = distribution_ggx(n_dot_h, roughness);
    let geometry = geometry_schlick(n_dot_l, roughness) * geometry_schlick(n_dot_v, roughness);
    let f0 = base;
    let fresnel = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - v_dot_h, 5.0);
    let specular = distribution * geometry * fresnel / (4.0 * n_dot_v * n_dot_l + 0.000001);
    let kd = (vec3<f32>(1.0) - fresnel) * (1.0 - metallic);
    let diffuse = kd * draw.color.rgb / 3.14159265;
    let radiance = camera.light_color.rgb;
    let ambient = draw.color.rgb * camera.ambient.rgb;
    let shadow = shadow_factor(input.world_pos);
    let color = ambient + (diffuse + specular) * radiance * n_dot_l * shadow;
    let mapped = color / (color + vec3<f32>(1.0));
    let gamma = pow(max(mapped, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(gamma, draw.color.a);
}
