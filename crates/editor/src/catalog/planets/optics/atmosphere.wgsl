// uv.x samples elevation toward the horizon, cloud column or solar radius.
// base = linear display tint and scattering weight. inputColor.x = flux at 1 AU units.
fn shade(uv: vec2f, base: vec4f, inputColor: vec4f) -> vec4f {
    let x = uv.x;
    let air = base.a;
    let flux = inputColor.x;
    // Compress irradiance for the camera while keeping the Sun visible.
    let exposure = pow(flux, 0.125);
    let daylight = min(1.0, exposure);
    let path = x*x*(0.24 + 0.76*x);
    let cloud = 1.0 - exp(-3.2*x*x);
    let limb = air*pow(x, 5.0);
    let sun = 0.45 + 0.55*sqrt(max(0.0, 1.0 - x*x));
    if uv.y < 0.5 {
        let sky = mix(vec3f(0.006, 0.010, 0.023), base.rgb, path*air*daylight);
        return vec4f(sky, limb);
    }
    return vec4f(cloud, sun, daylight, path);
}
