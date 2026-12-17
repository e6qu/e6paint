//! Shader Lab is ordinary editable animation source. The studio inserts
//! exactly the same fragments as the gallery.
use super::*;

pub const SHADERS: [(&str, &str); 3] = [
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
        ];
        let paper = 0xff0a0c19;
        let ink = 0xfffaf9f2;
        self.size = Size::new(3160., 562.5);
        let mut previous: Option<usize> = None;
        for (i, (title, program)) in SHADERS.iter().enumerate() {
            let frame = self.elements.len();
            let b = rect(i as f32 * 1080., 0., 1000., 562.5);
            self.slide("story:shaders", b, title, paper);
            if let Some(prev) = previous {
                self.elements[prev]
                    .script
                    .push_str(&format!("next {}\n", frame + 1));
            }
            previous = Some(frame);
            let accent = [0xffd1abff, 0xffff9556, 0xff76e3be][i];
            let panel = self.add(Kind::Rect, rect(b.min.x + 429., 0., 571., 562.5), accent);
            panel.stroke_width = 0.;
            panel.diagram.fill_style = e6_scene::FillStyle::Shade;
            let surface = panel.id.raw();
            let (effect, description, functions) = notes[i];
            self.caption(
                b,
                [32., 30., 380., 40.],
                &format!("SHADER LAB     0{} / 03", i + 1),
                18.,
                accent,
            );
            self.caption(b, [32., 159., 380., 39.], effect, 18., accent);
            self.caption(
                b,
                [25., 198., 400., 97.],
                title,
                if i == 2 { 68. } else { 78. },
                ink,
            );
            self.caption(b, [31., 303., 372., 110.], description, 23., ink);
            self.caption(b, [32., 482., 390., 42.], functions, 16., accent);
            let turn = [4, -5, 3][i];
            self.elements[frame].script = format!(
                "frame id={}\nloop mode=once\ncue ms=0 words={title}\nshader id={surface} start=0 end=10000\n{program}\nend\nobject id={surface}\nat ms=0\nat ms=5000 scale=0.90 turn={turn}\nat ms=10000\n",
                frame + 1
            );
        }
    }
}
