struct FrostedDock {
    scale: f32,
}

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var<uniform> dock: FrostedDock;

fn panel(point: vec2f, center: vec2f, half_size: vec2f) -> bool {
    let corner = max(abs(point - center) - half_size + vec2f(26.), vec2f(0.));
    return dot(corner, corner) < 676.;
}

@fragment
fn fragment(@builtin(position) pos: vec4f, @location(0) uv: vec2f) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(scene));
    let p = vec2f(pos.x, size.y - pos.y) / dock.scale;
    let original = textureLoad(scene, vec2i(pos.xy), 0);
    // Dock coordinates are measured from the lower left, in logical UI pixels.
    let console = panel(p, vec2f(372., 89.), vec2f(360., 77.));
    let rail = panel(p, vec2f(68., 330.), vec2f(56., 158.));
    let office = panel(p, vec2f(164., 206.), vec2f(34., 34.))
        || panel(p, vec2f(291., 202.), vec2f(87., 30.))
        || panel(p, vec2f(442., 202.), vec2f(58., 30.))
        || panel(p, vec2f(619., 202.), vec2f(113., 30.));
    if !console && !rail && !office {
        return original;
    }
    // A fixed spiral keeps the diffusion stable as the map scrolls underneath.
    var color = original;
    var offset = vec2f(1., 0.);
    let turn = mat2x2f(-0.73737, 0.67549, -0.67549, -0.73737);
    for (var i = 1; i <= 20; i++) {
        offset = turn * offset;
        let delta = offset * sqrt(f32(i)) * (3.2 * dock.scale);
        color += textureSampleLevel(scene, source_sampler, uv + delta / size, 0.);
    }
    let height = select(select((p.y - 172.) / 316., (p.y - 172.) / 60., office), (p.y - 12.) / 154., console);
    let sheen = mix(vec3f(0.01, 0.04, 0.06), vec3f(0.28, 0.52, 0.55), height);
    return vec4f(mix(color.rgb / 21., sheen, 0.48), original.a);
}
