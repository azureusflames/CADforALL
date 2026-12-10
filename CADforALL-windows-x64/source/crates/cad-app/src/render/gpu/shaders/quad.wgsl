struct VsIn {
    @location(0) a: vec3<f32>,
    @location(1) kind: f32,
    @location(2) b: vec3<f32>,
    @location(3) pad: f32,
    @location(4) color: vec4<f32>,
    @location(5) params: vec4<f32>,
};
struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    // x: signed distance (px or unit), y: half width (px), z: kind
    @location(1) aa: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // world position + clip flag (QuadVertex::_pad = 1: cut by the section view)
    @location(3) world: vec3<f32>,
    @location(4) clipf: f32,
};

fn clip_near(p: vec4<f32>, q: vec4<f32>) -> vec4<f32> {
    let eps = 1e-4;
    if (p.w >= eps) {
        return p;
    }
    let t = (eps - p.w) / (q.w - p.w);
    return mix(p, q, t);
}

fn pull_to_eye(p: vec3<f32>, px: f32) -> vec3<f32> {
    let fwd = u.forward.xyz;
    if (u.eye.w > 0.5) {
        // orthographic: constant world size per pixel
        return p - fwd * (px * u.forward.w);
    }
    let to_eye = u.eye.xyz - p;
    let depth = max(dot(-to_eye, fwd), 0.0);
    let dist = length(to_eye);
    if (dist < 1e-6 || depth <= 0.0) {
        return p;
    }
    let pull = min(px * u.forward.w * depth, depth * 0.5);
    return p + to_eye / dist * pull;
}

@vertex
fn vs_main(v: VsIn) -> VsOut {
    var o: VsOut;
    let half_vp = u.viewport.xy * 0.5;
    // Depth bias: pull the geometry towards the viewer by `params.w` pixels'
    // worth of world distance at its depth. Unlike a constant NDC offset this
    // stays the same on screen at every zoom distance and covers tessellation
    // chord error and sloped faces under the line's width (ISSUES #9).
    let pa_w = pull_to_eye(v.a, v.params.w);
    let pb_w = pull_to_eye(v.b, v.params.w);
    var ca = u.view_proj * vec4<f32>(pa_w, 1.0);
    var cb = u.view_proj * vec4<f32>(pb_w, 1.0);
    o.color = v.color;
    o.world = v.a;
    o.clipf = v.pad;
    if (v.kind < 0.5) {
        let pa = clip_near(ca, cb);
        let pb = clip_near(cb, ca);
        let sa = pa.xy / pa.w * half_vp;
        let sb = pb.xy / pb.w * half_vp;
        var dir = sb - sa;
        if (length(dir) < 1e-6) {
            dir = vec2<f32>(1.0, 0.0);
        }
        dir = normalize(dir);
        let nrm = vec2<f32>(-dir.y, dir.x);
        let end_b = v.params.x > 0.5;
        var base = pa;
        if (end_b) {
            base = pb;
            o.world = v.b;
        }
        let hw = v.params.z * 0.5 + 1.0;
        let along = select(-1.0, 1.0, end_b) * v.params.z * 0.5;
        let off = nrm * v.params.y * hw + dir * along;
        base = vec4<f32>(base.xy + off / half_vp * base.w, base.z, base.w);
        o.clip = base;
        o.aa = vec3<f32>(v.params.y * hw, v.params.z * 0.5, 0.0);
        o.uv = vec2<f32>(0.0, 0.0);
    } else {
        let w = max(ca.w, 1e-4);
        let off = v.params.xy * (v.params.z * 0.5 + 1.0);
        o.clip = vec4<f32>(ca.xy + off / half_vp * w, ca.z, w);
        o.aa = vec3<f32>(0.0, v.params.z * 0.5, 1.0);
        o.uv = v.params.xy * (v.params.z * 0.5 + 1.0);
    }
    return o;
}

@fragment
fn fs_main(i: VsOut) -> @location(0) vec4<f32> {
    if (i.clipf > 0.5 && section_clipped(i.world)) {
        discard;
    }
    var cov = 1.0;
    if (i.aa.z < 0.5) {
        cov = clamp(i.aa.y + 0.5 - abs(i.aa.x), 0.0, 1.0);
    } else {
        let r = length(i.uv);
        cov = clamp(i.aa.y + 0.5 - r, 0.0, 1.0);
    }
    if (cov <= 0.0) {
        discard;
    }
    let a = i.color.a * cov;
    return vec4<f32>(i.color.rgb * a, a);
}
