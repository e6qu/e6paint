//! Evaluate the WGSL transfer curves once per world. Per-pixel lookups keep
//! the orbital view, landing and sunset on the same optical model.
use super::*;
use crate::animation::shader::program::Program;

pub(super) struct Light {
    pub sky: Ink,
    pub limb: f32,
    pub cloud: f32,
    pub sun: f32,
    pub daylight: f32,
    pub path: f32,
}

pub(super) struct Atmosphere(Vec<Light>);

impl Atmosphere {
    pub fn new(b: &Body) -> Result<Self, String> {
        // Illustrative scattering weights, not surface pressures. Tenuous
        // exospheres have no visible daytime sky at this exposure.
        let base = match b.name {
            "Earth" => [0.39, 0.68, 0.88, 1.],
            "Venus" => [1., 0.70, 0.34, 1.],
            "Titan" => [1., 0.60, 0.17, 1.],
            "Mars" => [0.98, 0.63, 0.43, 0.72],
            "Pluto" | "Triton" => [0.31, 0.57, 0.97, 0.15],
            _ => [0.; 4],
        };
        let shader = Program::compile(include_str!("atmosphere.wgsl"))?;
        let mut scratch = shader.scratch();
        let flux = b.system.au.powi(-2) as f32;
        let mut table = Vec::with_capacity(N);
        for i in 0..N {
            let mut sample = |row| {
                shader.run(
                    &mut scratch,
                    [0., 0., i as f32 / (N - 1) as f32, row],
                    [0.; 2],
                    base,
                    [flux, 0., 0., 0.],
                )
            };
            let [r, g, b, limb] = sample(0.)?;
            let [cloud, sun, daylight, path] = sample(1.)?;
            table.push(Light {
                sky: [r, g, b].map(|x| (255. * x) as u8),
                limb,
                cloud,
                sun,
                daylight,
                path,
            });
        }
        Ok(Self(table))
    }

    pub fn at(&self, x: f32) -> &Light {
        &self.0[(x.clamp(0., 1.) * (N - 1) as f32) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scattering_and_solar_exposure_follow_the_body() -> Result<(), String> {
        let earth = Atmosphere::new(&BODIES[0])?;
        let moon = Atmosphere::new(&BODIES[1])?;
        let pluto = Atmosphere::new(&BODIES[15])?;
        assert_eq!(moon.at(1.).limb, 0.);
        assert!(pluto.at(1.).limb > 0. && pluto.at(1.).limb < earth.at(1.).limb);
        assert!(pluto.at(1.).daylight < earth.at(1.).daylight);
        assert!(earth.at(0.).sun > earth.at(1.).sun);
        assert!(earth.at(0.).cloud < earth.at(1.).cloud);
        Ok(())
    }
}
