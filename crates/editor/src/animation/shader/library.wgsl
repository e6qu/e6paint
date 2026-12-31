fn rotate2d(v: vec2f, angle: f32) -> vec2f {
    let c = cos(angle);
    let s = sin(angle);
    return vec2f(c*v.x - s*v.y, s*v.x + c*v.y);
}

fn pulse(t: f32) -> f32 {
    return 0.5 - 0.5*cos(6.2831853*t);
}

fn cosinePalette(t: f32, phase: vec3f) -> vec3f {
    return vec3f(0.5) + 0.5*cos(6.2831853*(vec3f(t) + phase));
}
