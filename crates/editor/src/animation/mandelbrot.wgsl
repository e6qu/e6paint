// Edit the camera, iteration count and palette here.
override depth: f32 = 14.0;
override iterations: i32 = 144;

fn mandelbrot(c: vec2f) -> f32 {
    let q = dot(c - vec2f(0.25, 0.0), c - vec2f(0.25, 0.0));
    if q * (q + c.x - 0.25) <= 0.25 * c.y * c.y {
        return 0.0;
    }
    if length(c + vec2f(1.0, 0.0)) <= 0.25 {
        return 0.0;
    }
    var z = vec2f(0.0);
    for (var i = 1; i <= iterations; i++) {
        z = vec2f(z.x*z.x - z.y*z.y, 2.0*z.x*z.y) + c;
        let r = dot(z, z);
        if r > 16.0 {
            let count = f32(i) + 1.0 - log2(0.5 * log(r));
            return log(1.0 + max(1.0, count)) / 5.3;
        }
    }
    return 0.0;
}

fn sampleZoom(p: vec2f, phase: f32) -> f32 {
    let focus = vec2f(-0.743643887, 0.131825904);
    let initial = vec2f(-0.7, 0.0) + p * 1.12;
    return mandelbrot(focus + (initial - focus) * exp2(-depth * phase));
}

fn shade(p: vec2f, progress: f32) -> vec4f {
    let t = fract(progress);
    var d = sampleZoom(p, t);
    if t > 0.92 {
        d = mix(d, sampleZoom(p, t - 1.0), smoothstep(0.92, 1.0, t));
    }
    let band = 0.5 + 0.5*cos(d*45.0);
    let lit = smoothstep(0.0, 0.12, d);
    let ink = vec3f(0.14, 0.54, 0.7) + band * vec3f(0.82, 0.21, -0.59);
    return vec4f(vec3f(0.035, 0.055, 0.15) + lit * ink, 1.0);
}
