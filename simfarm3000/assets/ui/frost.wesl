struct FrostedDock {
    scale: f32,
}

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var<uniform> dock: FrostedDock;

@fragment
fn fragment(@builtin(position) pos: vec4f, @location(0) uv: vec2f) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(scene));
    let p = vec2f(pos.x, size.y - pos.y) / dock.scale;
    let original = textureLoad(scene, vec2i(pos.xy), 0);
    // Dock coordinates are measured from the lower left, in logical UI pixels.
    let corner = max(abs(p - vec2f(349., 67.)) - vec2f(330., 51.), vec2f(0.));
    let console = dot(corner, corner) < 225.;
    let rail = p.x > 8. && p.x < 118. && p.y > 136. && p.y < 464.;
    let office = p.x > 174. && p.x < 689. && p.y > 139. && p.y < 172.;
    if !console && !rail && !office {
        return original;
    }
    // A fixed spiral keeps the diffusion stable as the map scrolls underneath.
    var color = original;
    var offset = vec2f(1., 0.);
    let turn = mat2x2f(-0.73737, 0.67549, -0.67549, -0.73737);
    for (var i = 1; i <= 20; i++) {
        offset = turn * offset;
        let delta = offset * sqrt(f32(i)) * (2.2 * dock.scale);
        color += textureSampleLevel(scene, source_sampler, uv + delta / size, 0.);
    }
    return color / 21.;
}
