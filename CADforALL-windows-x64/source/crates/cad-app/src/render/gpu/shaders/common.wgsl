struct Uniforms {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    forward: vec4<f32>,
    light_dir: vec4<f32>,
    viewport: vec4<f32>,
    lighting: vec4<f32>,
    bg_top: vec4<f32>,
    bg_bottom: vec4<f32>,
    section: array<vec4<f32>, 3>,
    section_info: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: Uniforms;

// Live section view: true if world point p is cut away. Same rule as
// cad_inspect::section::SectionSpec::removes (mode 0: any plane removes,
// mode 1: all planes remove).
fn section_clipped(p: vec3<f32>) -> bool {
    let n = i32(u.section_info.x + 0.5);
    if (n <= 0) {
        return false;
    }
    var any_removed = false;
    var all_removed = true;
    for (var i = 0; i < 3; i = i + 1) {
        if (i < n) {
            let d = dot(u.section[i].xyz, p) - u.section[i].w;
            if (d > u.section_info.z) {
                any_removed = true;
            } else {
                all_removed = false;
            }
        }
    }
    if (u.section_info.y > 0.5) {
        return all_removed;
    }
    return any_removed;
}
