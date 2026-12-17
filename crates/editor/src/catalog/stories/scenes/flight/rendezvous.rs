//! Station-relative, compressed approach. Coordinates are schematic.
use super::*;

const PORT: f32 = 644.;
const SCALE: f32 = 0.88;

impl Shot<'_> {
    pub(super) fn rendezvous(&mut self) {
        self.limb();
        self.station();
        // Keep the port face on the station axis and the open cover on
        // its hinge throughout approach, hold and contact.
        let poses = [
            (0, 470.),
            (9500, 344.),
            (20000, 154.),
            (24000, 115.),
            (31200, 115.),
            (41900, 31.),
            (49500, 0.),
            (72000, 0.),
        ]
        .map(|(t, gap)| {
            (
                t,
                SCALE,
                90.,
                PORT - PIVOT.0 - (PIVOT.1 - 66.8) * SCALE - gap,
                270. - PIVOT.1,
            )
        });
        let crew = self.pivot();
        self.dragon();
        self.animate(crew, &poses);
        let lid = self.dot(310., 72., 1., 0);
        self.cap();
        self.animate(
            lid,
            &poses.map(|(t, k, _, x, y)| (t, k, -23., x + 10. + 202. * k, y + 202. - 10. * k)),
        );
        self.label(
            [42., 37., 416., 32.],
            "DEMO-2     /     31 MAY 2020",
            16.,
            CYAN,
        );
        let title = self.label([39., 67., 478., 77.], "Rendezvous", 48., WHITE);
        let sub = self.label(
            [43., 144., 425., 33.],
            "THE NEXT MORNING     /     04",
            16.,
            SILVER,
        );
        self.script.push_str(&format!(
            "text {title} 49500 Soft capture\ntext {sub} 49500 10:16 EDT     /     HARMONY\ntext {title} 61000 Hard capture\ntext {sub} 61000 10:27 EDT     /     HARMONY\n"
        ));
        self.label(
            [43., 483., 624., 44.],
            "INTERNATIONAL SPACE STATION     /     FORWARD PORT",
            16.,
            WHITE,
        );
        // The published time is for completion. The individual hook
        // sequence is unknown, so display a single end-state diagram.
        let ring = self.dot(131., 275., 148., STEEL);
        self.dot(131., 275., 143., INK);
        self.dot(131., 275., 102., SILVER);
        self.dot(131., 275., 98., HULL);
        for n in 0..12 {
            let a = (n as f32 * 30.).to_radians();
            self.shape(
                [126. + 61. * a.cos(), 268. + 61. * a.sin(), 10., 14.],
                Form::Rounded,
                CYAN,
                a.to_degrees() + 90.,
            );
        }
        self.label([107., 249., 65., 52.], "12", 36., WHITE);
        self.label([226., 239., 322., 39.], "HOOKS CLOSED", 23., CYAN);
        self.label([226., 278., 346., 34.], "11 MIN AFTER CONTACT", 15., ICE);
        self.reveal(ring, 61000);
        for (t, name, copy) in [
            (
                0,
                "Overnight",
                "It’s the next morning. After a series of orbit changes, Dragon has caught up with the station.",
            ),
            (
                9500,
                "Relative motion",
                "Keep an eye on the open nosecone. Dragon and the station are both orbiting Earth. The small motion here is their speed relative to each other.",
            ),
            (
                20000,
                "Harmony",
                "Follow the silver collar at the left of the station. This adapter connects Dragon to the forward end of Harmony.",
            ),
            (
                26000,
                "Approach hold",
                "Watch the gap stop shrinking. The flight plan called for a final check about twenty metres out.",
            ),
            (
                36300,
                "Final approach",
                "Dragon flies the last stretch automatically. The crew monitors the closing distance and alignment.",
            ),
            (
                49500,
                "Contact",
                "The rings meet. This first connection is called soft capture. It steadies Dragon against the station.",
            ),
            (
                61000,
                "Hard capture",
                "Eleven minutes later all twelve hooks are closed. Before opening the hatches, the crews still need to check for leaks.",
            ),
        ] {
            self.script
                .push_str(&format!("cue {t} {name}\ncaption {t} {copy}\n"));
        }
        self.script.push_str("caption 57400\ncaption 69100\n");
        self.direct(&[
            (0, 1., 500., 281.25, false),
            (9500, 5., 285., 268., true),
            (20000, 5., 474., 268., false),
            (20200, 5., 658., 270., true),
            (25500, 4., 603., 270., false),
            (31100, 4.1, 590., 270., false),
            (36300, 6., 605., 270., false),
            (41900, 10., 624., 270., false),
            (49500, 10., 639., 266., false),
            (55000, 9.5, 638., 266., false),
            (58500, 1., 500., 281.25, false),
            (72000, 1., 500., 281.25, false),
        ]);
    }

    fn limb(&mut self) {
        for j in 0..73 {
            let x = (j * 307 % 974) as f32;
            let y = (j * 37 + j * j * 13) % 418;
            if x > 460. || y > 190 {
                self.dot(x, y as f32, if j % 9 == 0 { 2.1 } else { 1.1 }, SILVER);
            }
        }
        for (y, c) in [
            (380., 0xff0a2545),
            (389., 0xff10416d),
            (395., BLUE),
            (400., CYAN),
            (403., 0xff176194),
        ] {
            self.shape([0., y, 1000., 562. - y], Form::Ellipse, c, 0.);
            let middle = (562. + y) * 0.5;
            self.bar(0., middle, 1000., 562.5 - middle, c);
        }
        let clouds = self.next();
        for j in 0..22 {
            let x = 100. + (j * 103 % 710) as f32;
            let y = 469. + (j * 53 % 78) as f32;
            self.shape([x, y, 115., 11.], Form::Ellipse, 0x5577d8ff, -6.);
            self.light(FillStyle::Glow);
        }
        self.animate(clouds, &[(0, 1., 0., -48., 0.), (72000, 1., 0., 48., 0.)]);
    }

    fn station(&mut self) {
        self.shell(776., 58., 18., 424., STEEL);
        for i in 0..26 {
            self.shape(
                [774., 61. + i as f32 * 16., 22., 1.4],
                Form::Rectangle,
                ICE,
                if i % 2 == 0 { 43. } else { -43. },
            );
        }
        for y in [65., 124., 416., 475.] {
            self.shell(771., y - 13., 28., 26., SILVER);
            self.bar(635., y - 1., 300., 2., ICE);
            for x in [624., 807.] {
                for off in [-23., 3.] {
                    self.bar(x, y + off, 139., 20., 0xffdc9646);
                    for i in 0..16 {
                        let u = x + 1. + i as f32 * 8.6;
                        self.bar(
                            u,
                            y + off + 1.,
                            8.,
                            18.,
                            if i % 4 == 0 { 0xff944e2d } else { 0xff69394a },
                        );
                    }
                    self.bar(x, y + off + 9., 139., 1., 0xffb56537);
                }
            }
        }
        for y in [165., 342.] {
            for j in 0..5 {
                self.bar(791. + j as f32 * 23., y, 22., 34., SILVER);
                self.light(FillStyle::Shade);
            }
        }
        for (x, y, w, h) in [
            (687., 212., 24., 115.),
            (697., 255., 160., 30.),
            (854., 261., 91., 18.),
            (667., 256., 44., 28.),
        ] {
            self.bar(x, y, w, h, ICE);
            self.light(FillStyle::Shade);
            for dx in [0., w - 4.] {
                self.bar(x + dx, y, 4., h, STEEL);
            }
            self.bar(x + 1., y + h * 0.68, w - 2., 1., WHITE);
        }
        for x in [716., 739., 763., 805., 828., 842.] {
            self.bar(x, 255., 1.2, 30., SILVER);
            self.bar(x + 1.2, 255., 0.4, 30., STEEL);
            self.bar(x + 3., 259., 7., 1.2, FIRE);
        }
        self.bar(651., 261., 16., 18., HULL);
        self.light(FillStyle::Shade);
        for (x, w, h, c) in [
            (644., 1.3, 7., ICE),
            (645.3, 1., 9., HULL),
            (646.3, 3., 10., SILVER),
            (649.3, 1.3, 13., WHITE),
            (650.6, 2., 14., STEEL),
            (662., 2., 17., SILVER),
        ] {
            self.bar(x, 270. - h * 0.5, w, h, c);
            self.light(FillStyle::Shade);
        }
        for y in [263.8, 266.4, 273.6, 276.2] {
            self.bar(651., y, 10., 0.52, STEEL);
            self.bar(654., y, 1.1, 0.52, SILVER);
        }
        for y in [266.5, 270., 273.5] {
            self.dot(647.8, y, 0.78, INK);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn docking_faces_hold_approach_and_meet_without_overlap() -> Result<(), String> {
        let layout = Preset::LaunchSequence.build(Scheme::Iris);
        let stage = layout
            .elements
            .iter()
            .rfind(|e| e.kind == Kind::Frame)
            .ok_or("missing rendezvous")?;
        let clip = crate::animation::compile(&stage.script)?;
        let base = stage.bounds.min;
        let part = |x: f32, y: f32| {
            layout
                .elements
                .iter()
                .find(|e| {
                    (e.bounds.min.x - base.x - x).abs() < 0.001
                        && (e.bounds.min.y - base.y - y).abs() < 0.001
                })
                .cloned()
                .ok_or("missing docking geometry")
        };
        let ring = part(644., 266.5)?;
        let originals = [part(319.5, 273.5)?, part(316., 66.8)?];
        let mut last = f32::INFINITY;
        for t in (0..=clip.duration()).step_by(100) {
            let mut pose = originals.clone();
            clip.transform(t, stage.bounds, &mut pose)?;
            let face = pose[1].bounds;
            let gap = ring.bounds.min.x - face.center().x - face.size().height * 0.5;
            assert!((face.center().y - ring.bounds.center().y).abs() < 0.001);
            assert!(gap >= -0.001 && gap <= last + 0.001);
            if (24000..=31200).contains(&t) {
                assert!((gap - 115.).abs() < 0.001);
            }
            if t >= 49500 {
                assert!(gap.abs() < 0.001);
            }
            last = gap;
        }
        Ok(())
    }
}
