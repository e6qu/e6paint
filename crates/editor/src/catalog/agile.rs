use super::*;

impl Layout {
    fn heading(&mut self, label: &str, title: &str) {
        let p = self.paint;
        self.add(Kind::Rect, rect(48., 45., 12., 76.), p.accent);
        self.label(rect(74., 37., 1070., 28.), label, 18., p.ink, false);
        self.label(rect(72., 65., 1070., 63.), title, 42., p.ink, true);
    }

    pub(super) fn agile(&mut self, preset: Preset) {
        let p = self.paint;
        self.frame(preset.title());
        let (tag, title, columns, cards): (_, _, &[_], &[&[&str]]) = match preset {
            Preset::Standup => (
                "DAILY STANDUP    /    15 MINUTES",
                "What needs our attention today?",
                &["Yesterday", "Today", "Blocked"],
                &[
                    &["Shipped search filters", "Tested the mobile flow"],
                    &["Review sign-up copy", "Pair on onboarding"],
                    &["Need a test account", "Waiting for translations"],
                ],
            ),
            Preset::Retrospective => (
                "TEAM RETROSPECTIVE   /   SPRINT 12",
                "What should we carry forward?",
                &["Keep doing", "Stop doing", "Try next"],
                &[
                    &["Pairing on tricky fixes", "Short demo Fridays"],
                    &["Late scope changes", "Unclear handoffs"],
                    &["Test earlier with users", "Mina to host a pilot"],
                ],
            ),
            Preset::SprintPlanning => (
                "SPRINT 13   /   CAPACITY  16 POINTS",
                "Goal · Make sign-up easier",
                &[
                    "Ready to plan",
                    "Committed · 13 pts",
                    "Risks & dependencies",
                ],
                &[
                    &["Welcome email   ·   3 pts", "Social sign-in   ·   8 pts"],
                    &[
                        "Shorter form   ·   5 pts\nSam",
                        "Guest checkout   ·   8 pts\nAlex",
                    ],
                    &["Waiting on legal copy", "Test on older phones"],
                ],
            ),
            _ => (
                "PRODUCT TEAM   /   THIS WEEK",
                "Delivery board",
                &["Backlog", "In progress", "In review", "Done"],
                &[
                    &["Export presets", "Help center", "Mobile search"],
                    &["Filter by owner", "Invite by link"],
                    &["Weekly digest"],
                    &["Board history", "Quick replies"],
                ],
            ),
        };
        self.heading(tag, title);
        let width = (1120. / columns.len() as f32) - 16.;
        let mut headers = Vec::new();
        for (i, (name, items)) in columns.iter().zip(cards.iter()).enumerate() {
            let x = 48. + i as f32 * (width + 16.);
            let color = p.fills[i % 4];
            let h = self.add(Kind::Rect, rect(x, 158., width, 58.), color);
            headers.push(h.id);
            h.provenance = Some(format!("template:lane:{i}"));
            h.diagram.form = Form::Rounded;
            h.diagram.typography.align = TextAlign::Left;
            h.diagram.label_color = Some(0xff191f40);
            h.text = (*name).into();
            h.font_size = 23.;
            h.diagram.typography.bold = true;
            for (j, &text) in items.iter().enumerate() {
                let b = rect(x + 4., 245. + 130. * j as f32, width - 8., 110.);
                let card = self.add(
                    Kind::Sticky,
                    b,
                    if preset == Preset::Retrospective {
                        color
                    } else {
                        0xffffffff
                    },
                );
                card.diagram.label_color = Some(0xff191f40);
                card.stroke_width = 1.6;
                card.stroke_color = if preset == Preset::Retrospective {
                    color
                } else {
                    0xffd5d9ec
                };
                card.diagram.form = Form::Rounded;
                card.text = text.into();
                card.font_size = 23.;
                card.diagram.typography.align = TextAlign::Left;
            }
        }
        if preset != Preset::Kanban {
            let caption = if preset == Preset::Standup {
                "AFTER THE CALL     /     Pair up to clear the blockers."
            } else if preset == Preset::Retrospective {
                "CHECK-IN     /     Review the experiment at our next retro."
            } else {
                "NEXT STEP     /     Confirm owners and split the guest checkout story."
            };
            self.label(rect(44., 568., 1100., 52.), caption, 22., p.ink, false);
        }
        // Append ornaments after cards so existing catalog links retain their ordinals.
        for (i, items) in cards.iter().enumerate() {
            let x = 48. + i as f32 * (width + 16.);
            let badge = self.add(
                Kind::Ellipse,
                rect(x + width - 49., 170., 34., 34.),
                0xff191f40,
            );
            badge.provenance = Some(format!("template:count:{i}"));
            badge.diagram.counter_for = headers.get(i).copied();
            badge.text = items.len().to_string();
            badge.font_size = 16.;
            badge.diagram.label_color = Some(0xffffffff);
        }
        self.emblem();
    }

    fn emblem(&mut self) {
        let p = self.paint;
        for i in 0..3 {
            let e = self.add(
                Kind::Rect,
                rect(957. + 57. * i as f32, 43., 64., 69.),
                p.fills[i],
            );
            e.diagram.form = [Form::Rounded, Form::Ellipse, Form::Hexagon][i];
            e.rotation = [-0.18, 0., 0.19][i];
            e.stroke_width = 3.;
            e.stroke_color = p.paper;
        }
    }

    pub(super) fn process(&mut self, preset: Preset) {
        use Form::{Diamond, Ellipse, Rounded};
        use Side::{East, North, South, West};
        self.frame(preset.title());
        let [a, b, c, d] = self.paint.fills;
        let ink = self.paint.ink;
        let paper = self.paint.paper;
        if preset == Preset::Bpmn {
            self.heading("FINANCE   /   BPMN", "Invoice approval");
            let start = self.node(rect(55., 351., 44., 44.), Ellipse, "", paper);
            let task = self.node(rect(186., 329., 162., 88.), Rounded, "Check\ninvoice", a);
            let gate = self.node(rect(458., 322., 102., 102.), Diamond, "×", c);
            self.label(rect(439., 249., 156., 45.), "Approved?", 23., ink, true);
            let pay = self.node(rect(720., 226., 184., 86.), Rounded, "Pay supplier", b);
            let reject = self.node(rect(720., 442., 184., 86.), Rounded, "Return invoice", d);
            let close = self.node(rect(1050., 247., 44., 44.), Ellipse, "", paper);
            let stop = self.node(rect(1050., 463., 44., 44.), Ellipse, "", paper);
            for e in &mut self.elements {
                if e.id == close.id || e.id == stop.id {
                    e.stroke_width = 6.;
                }
                if e.id == gate.id {
                    e.font_size = 34.;
                }
            }
            self.edge(&start, East, &task, West, "", Route::Straight);
            self.edge(&task, East, &gate, West, "", Route::Straight);
            self.edge(&gate, East, &pay, West, "Yes", Route::Elbow);
            self.edge(&gate, South, &reject, West, "No", Route::Elbow);
            self.edge(&pay, East, &close, West, "", Route::Straight);
            self.edge(&reject, East, &stop, West, "", Route::Straight);
            self.label(
                rect(47., 566., 1080., 50.),
                "Start event     /     Task     /     Exclusive gateway     /     End event",
                20.,
                ink,
                false,
            );
        } else {
            self.heading("EDITORIAL   /   WORKFLOW", "From draft to publication");
            let draft = self.node(rect(54., 260., 164., 92.), Rounded, "Draft", a);
            let review = self.node(rect(308., 260., 170., 92.), Rounded, "Peer review", b);
            let decision = self.node(rect(568., 225., 196., 162.), Diamond, "Ready?", c);
            let release = self.node(rect(869., 260., 232., 92.), Rounded, "Publish", b);
            let revise = self.node(rect(552., 480., 228., 92.), Rounded, "Revise draft", d);
            for (source, target, label) in [
                (&draft, &review, ""),
                (&review, &decision, ""),
                (&decision, &release, "Yes"),
            ] {
                self.edge(source, East, target, West, label, Route::Straight);
            }
            self.edge(&decision, South, &revise, North, "No", Route::Straight);
            self.edge(&revise, West, &review, South, "", Route::Elbow);
        }
        self.emblem();
    }
}
