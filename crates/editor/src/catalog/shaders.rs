//! Shader Lab is ordinary editable animation source. The studio inserts
//! exactly the same fragments as the gallery.
use super::*;

pub const SHADERS: [(&str, &str); 9] = [
    (
        "Silk",
        "float x = p.x;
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
    ),
    (
        "Eclipse",
        "float x = p.x - 0.06;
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
    ),
    (
        "Isobaths",
        "float x = p.x * 4.0;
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
    ),
    (
        "Fire",
        "float y = uv.y;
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
    ),
    (
        "Ink",
        "float x = uv.x;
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
    ),
    (
        "Fog",
        "float x = uv.x;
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
    ),
    (
        "Terrain",
        "float x = p.x + (progress - 0.5) * 0.25;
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
    ),
    (
        "Aurora",
        "float x = uv.x;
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
    ),
    (
        "Dissolve",
        "float t = 0.5 - 0.5 * cos(2.0 * pi * progress);
float grain = fbm(p.x * 3.5, p.y * 3.5);
float gate = uv.x + grain * 0.71 - t * 1.8;
float edge = exp(-abs(gate) * 26.0);
float alpha = smoothstep(-0.08, 0.0, gate);
float wave = 0.55 + 0.35 * cos(8.0 * grain + p.y);
float red = base.r * wave + edge * 1.8;
float green = base.g * wave + edge * 0.9;
float blue = base.b * wave + edge * 0.35;
return vec4(red, green, blue, alpha);",
    ),
];

impl Layout {
    pub(super) fn shader_lab(&mut self) {
        let notes = [
            (
                "DOMAIN WARP",
                "Bend one wave with another. Raise the crest to a power to catch the light.",
                "sin   /   cos   /   pow",
            ),
            (
                "RADIAL LIGHT",
                "Measure distance from the centre. Let the glow fall off as the rim expands.",
                "length   /   atan   /   exp",
            ),
            (
                "DEPTH CONTOURS",
                "Divide a moving field into depth bands. Trace the same level inside each band.",
                "fract   /   floor   /   smoothstep",
            ),
            (
                "TURBULENCE",
                "Push noise upward at three scales. The hottest folds turn from amber to white.",
                "fbm   /   noise   /   exp",
            ),
            (
                "FLUID SIMULATION",
                "Two jets stir dye into water. Follow the curls where the currents meet.",
                "dyeA   /   dyeB   /   flowX",
            ),
            (
                "VALLEY MIST",
                "Let a moving cloud drift between the ridges. Height controls its density.",
                "fbm   /   exp   /   smoothstep",
            ),
            (
                "HEIGHT FIELD",
                "Compare nearby heights to light the slopes. Trace the coast at sea level.",
                "fbm   /   clamp   /   mix",
            ),
            (
                "LIGHT CURTAINS",
                "Bend columns of light in the wind. Fade from green to violet with altitude.",
                "noise   /   fbm   /   sin",
            ),
            (
                "ALPHA MASK",
                "Sweep a threshold through the grain. A bright edge follows the cut.",
                "base   /   progress   /   vec4",
            ),
        ];
        let paper = 0xff0a0c19;
        let ink = 0xfffaf9f2;
        self.size = Size::new(3160., 1847.5);
        let mut previous: Option<usize> = None;
        for (i, (title, program)) in SHADERS.iter().enumerate() {
            let frame = self.elements.len();
            let b = rect((i % 3) as f32 * 1080., (i / 3) as f32 * 642.5, 1000., 562.5);
            self.slide("story:shaders", b, title, paper);
            if let Some(prev) = previous {
                self.elements[prev]
                    .script
                    .push_str(&format!("next {}\n", frame + 1));
            }
            previous = Some(frame);
            let accent = [
                0xffd1abff, 0xffff9556, 0xff76e3be, 0xffff9755, 0xff70ecff, 0xffffc5b8, 0xffb8de75,
                0xff81ffca, 0xffc798ff,
            ][i];
            if *title == "Dissolve" {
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
            let (effect, description, functions) = notes[i];
            self.caption(
                b,
                [32., 30., 380., 40.],
                &format!("SHADER LAB     {:02} / {:02}", i + 1, SHADERS.len()),
                18.,
                accent,
            );
            self.caption(b, [32., 159., 380., 39.], effect, 18., accent);
            self.caption(
                b,
                [25., 198., 400., 97.],
                title,
                if title.len() >= 8 { 68. } else { 78. },
                ink,
            );
            self.caption(b, [31., 303., 372., 110.], description, 23., ink);
            self.caption(b, [32., 482., 390., 42.], functions, 16., accent);
            let turn = [4, -5, 3, 0, 6, 0, -6, 0, 3][i];
            self.elements[frame].script = format!(
                "frame id={}\nloop mode=once\ncue ms=0 words={title}\nshader id={surface} start=0 end=10000\n{program}\nend\nobject id={surface}\nat ms=0\nat ms=5000 scale=0.90 turn={turn}\nat ms=10000\n",
                frame + 1
            );
        }
    }
}
