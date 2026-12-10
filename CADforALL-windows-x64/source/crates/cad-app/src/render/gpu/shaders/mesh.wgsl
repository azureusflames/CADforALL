struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
};
struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
};

@vertex
fn vs_main(v: VsIn) -> VsOut {
    var o: VsOut;
    o.clip = u.view_proj * vec4<f32>(v.pos, 1.0);
    o.world = v.pos;
    o.normal = v.normal;
    o.color = v.color;
    return o;
}

@fragment
fn fs_main(i: VsOut) -> @location(0) vec4<f32> {
    // lit geometry (bodies, caps, highlights) is cut by the section view;
    // unlit planes / regions are not
    if (length(i.normal) > 0.5 && section_clipped(i.world)) {
        discard;
    }
    var col = i.color.rgb;
    if (length(i.normal) > 0.5) {
        var n = normalize(i.normal);
        var v = normalize(u.eye.xyz - i.world);
        if (u.eye.w > 0.5) {
            v = -u.forward.xyz;
        }
        if (dot(n, v) < 0.0) {
            n = -n;
        }
        let l = normalize(u.light_dir.xyz);
        let diff = max(dot(n, l), 0.0);
        let fill = max(dot(n, v), 0.0) * 0.25;
        let h = normalize(l + v);
        let spec = pow(max(dot(n, h), 0.0), max(u.lighting.w, 1.0)) * u.lighting.z;
        col = col * (u.lighting.x + u.lighting.y * diff + fill) + vec3<f32>(spec);
    }
    let a = i.color.a;
    return vec4<f32>(col * a, a);
}
