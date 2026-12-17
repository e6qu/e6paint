//! Shader Lab is ordinary editable animation source. The studio inserts
//! exactly the same fragments as the gallery.
use super::*;

pub struct ShaderExample {
    pub title: &'static str,
    pub body: &'static str,
    pub technique: &'static str,
    pub description: &'static str,
    functions: &'static str,
    pub accent: u32,
    turn: i8,
}

impl ShaderExample {
    pub fn swatch(&self) -> Result<e6_scene::ImageAsset, String> {
        crate::animation::Shader::swatch(self.body, self.accent)
    }
}

pub const SHADERS: &[ShaderExample] = &[
    ShaderExample {
        title: "Silk",
        technique: "DOMAIN WARP",
        description: "Bend one wave with another. Raise the crest to a power to catch the light.",
        functions: "sin   /   cos   /   pow",
        accent: 0xffd1abff,
        turn: 4,
        body: "float x = p.x;
float y = p.y;
float t = time * 0.65;
float bend = sin(x * 2.4 + t) * 0.4;
float v = y + bend + 0.21 * sin(y * 4.0 - x * 2.0 + t);
float w = 6.2 * v + 0.65 * cos(x * 4.0 + v * 3.0 - t);
float fold = 0.5 + 0.5 * sin(w + t);
float rim = pow(fold, 18.0);
float sheen = pow(fold, 4.0);
float hue = 0.5 + 0.5 * cos(v * 3.0 + x * 2.0 + t);
float red = 0.04 + sheen * hue + rim * 0.26;
float green = 0.04 + fold * 0.12 + rim * 0.62;
float blue = 0.16 + fold * 0.58 + sheen * 0.42;
return vec3(red, green, blue);",
    },
    ShaderExample {
        title: "Eclipse",
        technique: "RADIAL LIGHT",
        description: "Measure distance from the centre. Let the glow fall off as the rim expands.",
        functions: "length   /   atan   /   exp",
        accent: 0xffff9556,
        turn: -5,
        body: "float x = p.x - 0.06;
float y = p.y;
float d = length(x, y);
float a = atan(y, x);
float t = time * 0.42;
float rays = sin(17.0 * a + t) * sin(31.0 * a - t);
float flare = 0.5 + 0.5 * cos(a - t);
float radius = 0.52 + 0.08 * sin(t);
float edge = abs(d - radius);
float body = smoothstep(radius - 0.02, radius, d);
float halo = exp(-edge * (7.0 + rays + 3.0 * cos(a * 5.0 + t)));
float glow = body * halo * (0.25 + flare + 0.22 * rays);
float fire = exp(-edge * 95.0) * (0.4 + flare);
float red = 0.06 + glow * 2.0 + fire;
float green = 0.035 + glow * 0.54 + fire;
float blue = 0.08 + glow * 0.13 + fire * 0.55;
return vec3(red, green, blue);",
    },
    ShaderExample {
        title: "Isobaths",
        technique: "DEPTH CONTOURS",
        description: "Divide a moving field into depth bands. Trace the same level inside each band.",
        functions: "fract   /   floor   /   smoothstep",
        accent: 0xff76e3be,
        turn: 3,
        body: "float x = p.x * 4.0;
float y = p.y * 4.0;
float phase = progress * 2.0 * pi;
float u = x + sin(y + phase);
float v = y + cos(x - phase);
float h = 0.5 + 0.25 * sin(u + phase) + 0.25 * cos(v - phase);
float contour = fract(h * 9.0);
float line = 1.0 - smoothstep(0.015, 0.13, abs(contour - 0.5));
float shelf = floor(h * 9.0) / 9.0;
float beach = smoothstep(0.76, 0.94, h);
float red = 0.03 + beach + line * 0.68;
float green = 0.14 + 0.74 * shelf + line * 0.25;
float blue = 0.27 + 0.49 * shelf - beach * 0.31;
return vec4(red, green, blue, 0.65 + shelf * 0.35);",
    },
    ShaderExample {
        title: "Fire",
        technique: "TURBULENCE",
        description: "Push noise upward at three scales. The hottest folds turn from amber to white.",
        functions: "fbm   /   noise   /   exp",
        accent: 0xffff9755,
        turn: 0,
        body: "float y = uv.y;
float t = time * 1.45;
float drift = fbm(p.x * 2.4, y * 4.0 - t);
float x = p.x + (drift - 0.5) * (y + 0.22);
float ash = fbm(x * 5.2, y * 4.0 - t * 1.8);
float curl = fbm(x * 12.0, y * 8.0 - t * 3.2);
float fuel = 0.82 - y - abs(x) * 0.57;
float heat = fuel + ash - 0.5 + (curl - 0.5) * 0.6;
float flame = smoothstep(-0.02, 0.38, heat);
float ember = noise(p.x * 79.0 + drift, y * 39.0 - t * 8.0);
float sparks = smoothstep(0.92, 0.99, ember);
float glow = 0.3 * exp(-abs(heat) * 5.0);
float red = 0.04 + glow + 2.5 * flame + sparks;
float green = 0.02 + flame * heat * 1.9 + sparks * 0.45;
float blue = 0.07 + smoothstep(0.42, 0.91, heat);
return vec3(red, green, blue);",
    },
    ShaderExample {
        title: "Ink",
        technique: "FLUID SIMULATION",
        description: "Two jets stir dye into water. Follow the curls where the currents meet.",
        functions: "dyeA   /   dyeB   /   flowX",
        accent: 0xff70ecff,
        turn: 6,
        body: "float x = uv.x;
float y = uv.y;
float a = dyeA(x, y);
float b = dyeB(x, y);
float speed = length(flowX(x, y), flowY(x, y));
float cyan = pow(a, 0.64);
float coral = pow(b, 0.64);
float edge = sin((a + b) * 45.0) * 0.10;
float glint = min(speed * 0.16, 0.3) + edge;
float red = 0.032 + coral * 1.6 + cyan * glint;
float green = 0.048 + cyan + b * 0.48 + edge;
float blue = 0.11 + cyan * 1.5 + coral * (0.19 + glint);
return vec3(red, green, blue);",
    },
    ShaderExample {
        title: "Fog",
        technique: "VALLEY MIST",
        description: "Let a moving cloud drift between the ridges. Height controls its density.",
        functions: "fbm   /   exp   /   smoothstep",
        accent: 0xffffc5b8,
        turn: 0,
        body: "float x = uv.x;
float y = uv.y;
float t = time * 0.07;
float d = length(x - 0.68, y - 0.73);
float moon = 1.0 - smoothstep(0.084, 0.089, d);
float halo = 0.6 * exp(-d * 4.0);
float far = fbm(x * 4.0 + 1.0, 3.0) * 0.38;
float near = fbm(x * 6.0, 5.0) * 0.45;
float ridge = smoothstep(0.34, 0.345, y - far);
float trees = smoothstep(0.1, 0.106, y - near);
float mist = fbm(x * 3.0 + t, y * 11.0 + t * 0.4);
float bank = exp(-abs(y - 0.41) * 7.0);
float haze = bank * smoothstep(0.21, 0.69, mist);
float light = (1.0 - y + halo) * ridge;
float veil = (light + 0.19) * trees + haze;
float red = 0.035 + 0.75 * veil + moon;
float green = 0.05 + 0.58 * veil + moon;
float blue = 0.12 + 0.33 * veil + y * 0.21 + moon * 0.65;
return vec3(red, green, blue);",
    },
    ShaderExample {
        title: "Terrain",
        technique: "HEIGHT FIELD",
        description: "Compare nearby heights to light the slopes. Trace the coast at sea level.",
        functions: "fbm   /   clamp   /   mix",
        accent: 0xffb8de75,
        turn: -6,
        body: "float x = p.x + (progress - 0.5) * 0.25;
float y = p.y;
float r = length(x, y);
float u = x * 2.5 + 6.7;
float v = y * 2.5 + 2.4;
float n = fbm(u, v);
float h = n - r * 0.61 - 0.12;
float slope = n - fbm(u - 0.04, v + 0.04);
float light = clamp(0.72 + slope * 6.0, 0.18, 1.24);
float land = smoothstep(-0.006, 0.006, h);
float reef = exp(-abs(h) * 7.0);
float surf = 0.5 + 0.5 * cos(h * 120.0 - time * 3.0);
float foam = reef * reef * surf * 0.36;
float sand = 1.0 - smoothstep(0.01, 0.075, h);
float rock = smoothstep(0.22, 0.48, h);
float red = light * (0.12 + sand + rock * 0.8);
float green = light * (0.46 + sand * 0.5 + rock * 0.46);
float blue = light * (0.25 + sand * 0.5 + rock * 0.8);
return vec3(mix(0.02 + foam, red, land),
  mix(0.18 + 0.65 * reef + foam, green, land),
  mix(0.31 + 0.5 * reef, blue, land));",
    },
    ShaderExample {
        title: "Aurora",
        technique: "LIGHT CURTAINS",
        description: "Bend columns of light in the wind. Fade from green to violet with altitude.",
        functions: "noise   /   fbm   /   sin",
        accent: 0xff81ffca,
        turn: 0,
        body: "float x = uv.x;
float y = uv.y;
float t = time * 0.25;
float wind = fbm(x * 2.1 + t, y * 0.5 + 4.0);
float u = x * 6.0 + y * 1.3 + wind * 1.7;
float h = y - 0.38 - 0.11 * sin(u + t) - 0.22 * wind;
float rays = noise(u * 18.0, t);
float beam = smoothstep(-0.07, 0.01, h);
float glow = beam * exp(-abs(h) * 5.0) * (0.7 + rays);
float violet = smoothstep(0.04, 0.25, h);
float night = noise(x * 119.0, y * 119.0);
float stars = smoothstep(0.936, 0.99, night);
float hills = fbm(x * 6.0, 4.0) * 0.32;
float sky = smoothstep(0.0, 0.005, y - hills);
float red = 0.03 + glow * violet + stars;
float green = 0.08 + glow * (1.0 - violet) + stars;
float blue = 0.21 + glow * (0.58 + violet) + stars;
return vec3(red * sky, green * sky, blue * sky);",
    },
    ShaderExample {
        title: "Dissolve",
        technique: "ALPHA MASK",
        description: "Sweep a threshold through the grain. A bright edge follows the cut.",
        functions: "base   /   progress   /   vec4",
        accent: 0xffc798ff,
        turn: 3,
        body: "float t = 0.5 - 0.5 * cos(2.0 * pi * progress);
float grain = fbm(p.x * 3.5, p.y * 3.5);
float gate = uv.x + grain * 0.71 - t * 1.8;
float edge = exp(-abs(gate) * 26.0);
float alpha = smoothstep(-0.08, 0.0, gate);
float wave = 0.55 + 0.35 * cos(8.0 * grain + p.y);
float red = base.r * wave + edge * 1.8;
float green = base.g * wave + edge * 0.9;
float blue = base.b * wave + edge * 0.35;
return vec4(red, green, blue, alpha);",
    },
    ShaderExample {
        title: "Caustics",
        technique: "WATER LIGHT",
        description: "Cross two wave patterns. Bright threads form where the waves focus the light.",
        functions: "sin   /   abs   /   exp",
        accent: 0xff65edfc,
        turn: 0,
        body: "float x = p.x * 13.0;
float y = p.y * 13.0;
float t = time * 0.73;
float u = x + sin(y + t) + 1.4 * cos(x * 0.4 - t);
float v = y + cos(x - t) + 1.4 * sin(y * 0.5 + t);
float a = sin(u + 0.8 * cos(v + t));
float b = cos(v + 0.9 * sin(u - t));
float line = abs(a + b + 0.35 * sin(x - y + t));
float focus = exp(-line * 10.0);
float pool = 0.5 + 0.5 * sin(u * 0.4 + v * 0.5);
float light = 0.21 * pool + 0.32 * exp(-line * 2.0);
return vec3(focus * 0.87, 0.26 + light + focus,
  0.48 + light * 0.78 + focus);",
    },
    ShaderExample {
        title: "Chrome",
        technique: "SPHERE REFLECTION",
        description: "Recover depth from a circle. Use the surface normal to bend a moving horizon.",
        functions: "sqrt   /   mix   /   pow",
        accent: 0xffa6dcff,
        turn: 0,
        body: "float x = p.x;
float y = p.y;
float d = length(x, y);
float z = sqrt(max(0.0, 0.64 - d * d));
float t = time * 0.6;
float rx = 3.125 * x * z;
float ry = 3.125 * y * z;
float horizon = ry + 0.22 * sin(rx * 4.0 + t) - 0.06;
float sky = smoothstep(-0.02, 0.02, horizon);
float white = exp(-abs(horizon) * 12.0);
float ground = 0.5 + 0.5 * cos(ry * 12.0 + 1.0);
float floorLight = (1.0 - sky) * ground * 0.36;
float strip = 0.5 + 0.5 * cos(8.0 * rx + t);
float lamp = smoothstep(0.88, 0.92, strip) * sky;
float rim = pow(1.0 - z, 5.0);
float shine = white + lamp + rim + floorLight;
float ball = 1.0 - smoothstep(0.792, 0.8, d);
float red = mix(0.09, 0.22, sky) + shine;
float green = 0.06 + 0.36 * sky + shine;
float blue = 0.09 + 0.56 * sky + shine;
return vec4(red, green, blue, ball);",
    },
    ShaderExample {
        title: "Metaballs",
        technique: "IMPLICIT SURFACES",
        description: "Add the strength of three moving fields. A single outline joins them as they meet.",
        functions: "length   /   smoothstep   /   exp",
        accent: 0xffffc755,
        turn: -3,
        body: "float x = p.x;
float y = p.y;
float t = time * 0.84;
float a = length(x - 0.51 * cos(t), y - 0.47 * sin(t));
float b = length(x + 0.54 * cos(t * 1.5), y + 0.32);
float c = length(x + 0.38, y - 0.51 * cos(t));
float f = 0.14 / (a * a + 0.025);
float g = 0.1 / (b * b + 0.025);
float h = 0.08 / (c * c + 0.025);
float field = f + g + h;
float mask = smoothstep(1.23, 1.28, field);
float rim = exp(-abs(field - 1.26) * 12.0);
float color = 0.5 + 0.5 * sin(y * 3.0 + field * 0.6);
float red = 0.09 + mask * 0.9 + rim;
float green = 0.04 + mask * color * 0.73 + rim;
float blue = 0.18 + mask * (0.66 - 0.7 * color) + rim;
return vec3(red, green, blue);",
    },
    ShaderExample {
        title: "Kaleido",
        technique: "RADIAL SYMMETRY",
        description: "Fold the angle into mirrored wedges. One moving motif draws the entire rosette.",
        functions: "atan   /   mod   /   abs",
        accent: 0xffe3a9ff,
        turn: 5,
        body: "float r = length(p.x, p.y);
float t = time * 0.33;
float sector = pi / 5.0;
float a = mod(atan(p.y, p.x) + t, sector);
float fold = abs(a - sector * 0.5);
float x = r * cos(fold);
float y = r * sin(fold);
float u = 4.0 * x + sin(t);
float v = 7.0 * y + cos(t);
float petal = length(fract(u) - 0.5, fract(v) - 0.5);
float line = abs(petal - 0.32);
float gold = exp(-line * 32.0);
float hue = 0.5 + 0.5 * cos(r * 16.0 - t);
float gem = smoothstep(0.2, 0.45, petal);
return vec3(0.16 + hue * gem + gold,
  0.03 + gold * 0.77 + (1.0 - hue) * gem * 0.52,
  0.22 + gem * 0.62 + gold * 0.24);",
    },
    ShaderExample {
        title: "Warp",
        technique: "STAR FLIGHT",
        description: "Divide the view into radial lanes. Offset each trail in time to fly through the stars.",
        functions: "atan   /   log   /   fract",
        accent: 0xff94bfff,
        turn: 4,
        body: "float d = max(0.002, length(p.x, p.y));
float angle = atan(p.y, p.x) / (2.0 * pi);
float lane = angle * 216.0;
float seed = noise(floor(lane), 7.0);
float phase = log(d) * 0.45 - time * 0.63;
float pulse = fract(phase + seed * 12.0);
float width = abs(fract(lane) - 0.5);
float ray = exp(-width * 9.0) * exp(-pulse * 8.0);
float stars = ray * smoothstep(0.08, 0.68, d) * 2.4;
float core = exp(-d * 4.0);
float halo = core * (0.2 + seed * 0.14);
return vec3(0.025 + stars * seed + halo,
  0.03 + stars * 0.8 + halo, 0.1 + stars + halo * 2.0);",
    },
    ShaderExample {
        title: "Radar",
        technique: "SWEEP AND DECAY",
        description: "Rotate the beam. A fading trail records when the sweep last crossed each echo.",
        functions: "atan   /   mod   /   exp",
        accent: 0xff73f7ad,
        turn: 0,
        body: "float x = p.x;
float y = p.y;
float r = length(x, y);
float t = time * 1.8;
float a = mod(t - atan(y, x), 2.0 * pi);
float sweep = exp(-a * 2.0) + exp(-a * 70.0);
float ring = abs(fract(r * 4.5 + 0.5) - 0.5);
float axis = min(abs(x), abs(y));
float grid = exp(-ring * 51.0) + exp(-axis * 180.0);
float u = length(x - 0.34, y - 0.47);
float v = length(x + 0.47, y + 0.12);
float w = length(x - 0.23, y + 0.69);
float dot = min(min(u, v), w);
float echo = exp(-dot * 46.0) * (0.35 + exp(-a * 0.4));
float mask = 1.0 - smoothstep(0.88, 0.9, r);
float light = mask * (0.08 + 0.24 * grid + 0.57 * sweep);
return vec3(0.02 + echo, 0.05 + light + echo,
  0.07 + 0.62 * light + echo * 0.35);",
    },
    ShaderExample {
        title: "Circuit",
        technique: "TRUCHET TILES",
        description: "Flip quarter circles in a grid. Pulses run along the paths that appear between tiles.",
        functions: "floor   /   fract   /   noise",
        accent: 0xffffb87c,
        turn: 0,
        body: "float x = uv.x * 7.0;
float y = uv.y * 7.0;
float seed = noise(floor(x), floor(y));
float u = fract(x);
float v = abs(fract(y) - step(0.5, seed));
float a = length(u, v);
float b = length(1.0 - u, 1.0 - v);
float d = abs(min(a, b) - 0.5);
float wire = 1.0 - smoothstep(0.068, 0.089, d);
float rim = exp(-abs(d - 0.14) * 98.0);
float phase = (x + y) * 1.8 - time * 2.8;
float pulse = pow(0.5 + 0.5 * cos(phase), 7.0);
float light = pulse * (wire + 0.3 * rim);
return vec3(0.05 + 0.86 * wire + light,
  0.08 + 0.26 * wire + 0.47 * rim + light,
  0.16 + 0.58 * rim + light);",
    },
    ShaderExample {
        title: "Halftone",
        technique: "PRINT SCREEN",
        description: "Sample a wave once per cell. Vary the dot size to suggest a continuous shade.",
        functions: "floor   /   fract   /   mix",
        accent: 0xffff98bc,
        turn: 0,
        body: "float x = (p.x + 0.4 * p.y) * 13.0;
float y = (p.y - 0.4 * p.x) * 13.0;
float u = floor(x) * 0.24;
float v = floor(y) * 0.21;
float t = time * 0.9;
float ink = 0.5 + 0.5 * sin(u + sin(v + t) * 2.7 - t);
float d = length(fract(x) - 0.5, fract(y) - 0.5);
float paper = smoothstep(-0.04, 0.04, d - ink * 0.62);
float shade = 0.5 + 0.5 * cos(v + t);
return vec3(mix(shade * 0.9, 1.0, paper),
  mix(0.025, 0.89, paper), mix(0.21, 0.66, paper));",
    },
    ShaderExample {
        title: "Rain",
        technique: "NIGHT CITY",
        description: "Give each column its own fall speed. Stretch drops into streaks above a neon skyline.",
        functions: "floor   /   noise   /   step",
        accent: 0xffb5aeff,
        turn: 0,
        body: "float x = uv.x;
float y = uv.y;
float t = time * 0.66;
float u = (x + 0.16 * y) * 67.0;
float speed = noise(floor(u), 8.0);
float v = y * 4.0 + t * (2.0 + speed * 5.0);
float drop = exp(-fract(v + speed * 9.0) * 6.0);
float line = exp(-abs(fract(u) - 0.5) * 8.0);
float rain = drop * line * speed;
float tower = floor(x * 14.0);
float top = 0.14 + noise(tower, 3.0) * 0.44;
float sky = smoothstep(top, top + 0.004, y);
float window = noise(floor(x * 67.0), floor(y * 49.0));
float lit = step(0.74, window) * step(0.52, fract(y * 49.0));
float city = lit * (1.0 - sky) * 0.48;
float glow = sky * exp(-abs(y - 0.35) * 3.6);
float red = 0.045 + rain + city + glow * 0.72;
float green = 0.03 + rain + city * 0.54 + glow * 0.16;
float blue = 0.14 + rain + city * 0.48 + sky * 0.27;
return vec3(red, green, blue);",
    },
    ShaderExample {
        title: "Arcs",
        technique: "ELECTRIC FIELD",
        description: "Displace a line with several scales of noise. Layer a bright core over a wider glow.",
        functions: "fbm   /   abs   /   exp",
        accent: 0xff83dfff,
        turn: 0,
        body: "float x = p.x;
float y = p.y;
float t = time * 1.9;
float bend = fbm(x * 3.0, t) - 0.5;
float fine = fbm(x * 14.0, t * 1.4) - 0.5;
float split = fbm(x * 7.0, t + 3.0) - 0.5;
float span = 1.0 - min(1.0, x * x);
float wire = span * (bend + 0.34 * fine);
float d = abs(y - wire);
float side = abs(y - wire - span * split);
float spark = exp(-side * 98.0) * 0.58;
float core = exp(-d * 72.0) + spark;
float glow = exp(-d * 9.0) + exp(-side * 14.0) * 0.5;
return vec3(0.03 + core + glow * 0.22,
  0.02 + core * 1.3 + glow * 0.54,
  0.12 + core * 2.0 + glow * 0.86);",
    },
    ShaderExample {
        title: "Tunnel",
        technique: "INVERSE DEPTH",
        description: "Map distance to its reciprocal. The grid appears to race past a moving vanishing point.",
        functions: "atan   /   fract   /   max",
        accent: 0xfffa92de,
        turn: -4,
        body: "float t = time * 0.7;
float x = p.x - 0.19 * cos(t);
float y = p.y - 0.17 * sin(t);
float r = max(0.03, length(x, y));
float z = 1.0 / r;
float turn = atan(y, x) + t * 0.27 + 0.15 * sin(z + t);
float u = turn * 9.0 / pi;
float v = z * 1.5 + t * 2.0;
float ray = abs(fract(u + 0.5) - 0.5);
float ring = abs(fract(v + 0.5) - 0.5);
float edge = min(ray, ring);
float neon = exp(-edge * 16.0);
float hue = 0.5 + 0.5 * sin(turn * 3.0 + z - t);
float fade = smoothstep(0.06, 0.68, r);
float grid = fade * (0.12 + neon);
return vec3(0.02 + hue * grid, 0.02 + (1.0 - hue) * grid,
  0.1 + grid);",
    },
];

impl Layout {
    pub(super) fn shader_lab(&mut self) {
        const COLUMNS: usize = 5;
        let paper = 0xff0a0c19;
        let ink = 0xfffaf9f2;
        self.size = Size::new(
            COLUMNS as f32 * 1080. - 80.,
            SHADERS.len().div_ceil(COLUMNS) as f32 * 642.5 - 80.,
        );
        let mut previous: Option<usize> = None;
        for (i, example) in SHADERS.iter().enumerate() {
            let ShaderExample {
                title,
                body: program,
                technique,
                description,
                functions,
                accent,
                turn,
            } = *example;
            let frame = self.elements.len();
            let b = rect(
                (i % COLUMNS) as f32 * 1080.,
                (i / COLUMNS) as f32 * 642.5,
                1000.,
                562.5,
            );
            self.slide("story:shaders", b, title, paper);
            if let Some(prev) = previous {
                self.elements[prev]
                    .script
                    .push_str(&format!("next {}\n", frame + 1));
            }
            previous = Some(frame);
            if title == "Dissolve" {
                self.disc(b, (714., 281.), 334., 0xffffac54);
                for stripe in 0..10 {
                    let y = stripe as f32 * 17.;
                    self.add(
                        Kind::Rect,
                        rect(b.min.x + 540., b.min.y + 283. + y, 348., 3. + stripe as f32),
                        paper,
                    )
                    .stroke_width = 0.;
                }
            }
            let panel = self.add(
                Kind::Rect,
                rect(b.min.x + 429., b.min.y, 571., 562.5),
                accent,
            );
            panel.stroke_width = 0.;
            panel.diagram.fill_style = e6_scene::FillStyle::Shade;
            let surface = panel.id.raw();
            self.caption(
                b,
                [32., 30., 380., 40.],
                &format!("SHADER LAB     {:02} / {:02}", i + 1, SHADERS.len()),
                18.,
                accent,
            );
            self.caption(b, [32., 159., 380., 39.], technique, 18., accent);
            self.caption(
                b,
                [25., 198., 400., 97.],
                title,
                if title.len() >= 8 { 68. } else { 78. },
                ink,
            );
            self.caption(b, [31., 303., 372., 110.], description, 23., ink);
            self.caption(b, [32., 482., 390., 42.], functions, 16., accent);
            self.elements[frame].script = format!(
                "frame id={}\nloop mode=once\ncue ms=0 words={title}\nshader id={surface} start=0 end=10000\n{program}\nend\nobject id={surface}\nat ms=0\nat ms=5000 scale=0.90 turn={turn}\nat ms=10000\n",
                frame + 1
            );
        }
    }
}
