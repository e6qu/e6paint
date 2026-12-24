//! Shader thumbnails come from the edited lesson programs. The large preview
//! always belongs to the practice document and the last successful run.
use super::*;

fn thumbnail(ui: &mut Ui, lesson: &Lesson, rect: Rect) -> Result<(), String> {
    let key = egui::Id::unique("shader lesson swatch").with(lesson.title);
    let tex = if let Some(texture) = ui.data(|d| d.get_temp::<egui::TextureHandle>(key)) {
        texture
    } else {
        let asset = lesson.shader_preview()?;
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [asset.width as usize, asset.height as usize],
            &asset.rgba,
        );
        let texture = ui
            .ctx()
            .load_texture(lesson.title, image, egui::TextureOptions::LINEAR);
        ui.data_mut(|d| d.insert_temp(key, texture.clone()));
        texture
    };
    ui.painter()
        .rect_filled(rect, 9., Color32::from_rgb(37, 38, 83));
    let crop = ((1. - tex.aspect_ratio() * rect.height() / rect.width()) * 0.5).max(0.);
    egui::Image::new(&tex)
        .uv(Rect::from_min_max(
            egui::pos2(0., crop),
            egui::pos2(1., 1. - crop),
        ))
        .corner_radius(9.)
        .paint_at(ui, rect);
    Ok(())
}

impl LessonView<'_> {
    pub(super) fn shader_gallery(
        &self,
        ui: &mut Ui,
        area: Rect,
        tint: Color32,
    ) -> Option<LessonAction> {
        use LessonAction::*;
        let width = (area.width() - 32.).clamp(180., 960.);
        let small = width < 600.;
        let columns = if width < 265. {
            1
        } else if small {
            2
        } else {
            3
        };
        let gap = if small { 10. } else { 18. };
        let w = (width - (columns - 1) as f32 * gap) / columns as f32;
        let mut action = None;
        let body = &mut region(
            ui,
            "shader gallery",
            Rect::from_center_size(area.center(), vec2(width + 8., area.height())),
        );
        let scroll = egui::ScrollArea::vertical().id_salt("shader lessons");
        scroll.show(body, |ui| {
            ui.set_width(width);
            ui.add_space(if small { 4. } else { 22. });
            ui.label(RichText::new("Paint with shaders").strong().size(if small {
                24.
            } else {
                32.
            }));
            ui.label(concat!(
                "A shader chooses a color for every pixel. ",
                "Pick an effect to see how it works, then change one line."
            ));
            ui.add_space(8.);
            ui.horizontal_wrapped(|ui| {
                let number = self.current + 1 - self.range.start;
                if primary(ui, &format!("Open lesson {number}")).clicked() {
                    action = Some(StartShader {
                        lesson: self.current + 1,
                    });
                }
                if self.scene.frames.is_empty() {
                    if ui.button("Draw my own").clicked() {
                        action = Some(Frame { fill: 0xff252653 });
                    }
                } else if ui.button("Edit scene").clicked() {
                    action = Some(Build { frame: 1 });
                }
            });
            ui.weak(if self.scene.frames.is_empty() {
                "Start with a practice rectangle. Your board stays untouched."
            } else {
                "Each lesson keeps its own draft and uses your practice shape."
            });
            if let Some(Err(message)) = self.feedback {
                ui.colored_label(ui.visuals().error_fg_color, message);
            }
            ui.add_space(gap);
            for row in self.range.clone().step_by(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for n in row..(row + columns).min(self.range.end) {
                        if self.shader_tile(ui, n, w, tint) {
                            action = Some(StartShader { lesson: n + 1 });
                        }
                    }
                });
                ui.add_space(gap);
            }
        });
        action
    }

    fn shader_tile(&self, ui: &mut Ui, n: usize, w: f32, tint: Color32) -> bool {
        let lesson = &self.lessons[n];
        let selected = n == self.current;
        let number = n - self.range.start + 1;
        let h = w * 0.49;
        let (r, hit) = ui.allocate_exact_size(vec2(w, h + 35.), egui::Sense::click());
        hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, lesson.title));
        let image = Rect::from_min_size(r.min + vec2(4., 4.), vec2(w - 8., h - 8.));
        if let Err(message) = thumbnail(ui, lesson, image) {
            ui.painter().text(
                image.center(),
                Align2::CENTER_CENTER,
                message,
                FontId::default(),
                ui.visuals().error_fg_color,
            );
        }
        let active = hit.has_focus() || hit.hovered();
        if selected || active {
            ui.painter().rect_stroke(
                image.expand(3.),
                11.,
                Stroke::new(if active { 3. } else { 2. }, tint),
                egui::StrokeKind::Inside,
            );
        }
        let mark = if self.completed[n] {
            "✓".into()
        } else {
            format!("{number:02}")
        };
        let origin = r.left_bottom() + vec2(4., -17.);
        ui.painter().text(
            origin,
            Align2::LEFT_CENTER,
            mark,
            FontId::monospace(13.),
            tint,
        );
        ui.painter().text(
            origin + vec2(23., 0.),
            Align2::LEFT_CENTER,
            lesson.title,
            FontId::proportional(if w < 175. { 13. } else { 16. }),
            ui.visuals().text_color(),
        );
        hit.on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(lesson.intro)
            .clicked()
    }

    pub(super) fn shader_actions(&self, ui: &mut Ui, run: bool) -> Option<LessonAction> {
        use LessonAction::*;
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            let compact = ui.available_width() < 325.;
            ui.spacing_mut().item_spacing.x = 4.;
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(if compact { "Run" } else { "Run shader" })
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(ACCENT)
                    .min_size(vec2(if compact { 52. } else { 118. }, 36.)),
                )
                .on_hover_text("Ctrl/Cmd + Enter")
                .clicked()
                || run
            {
                action = Some(Run {
                    source: self.draft.clone(),
                });
            }
            if ui
                .button(if compact { "Scene" } else { "Edit scene" })
                .clicked()
            {
                action = Some(Build { frame: 1 });
            }
            if !self.last_run.is_empty()
                && *self.draft == self.last_run
                && ui
                    .button("Keep on board")
                    .on_hover_text("Copy this scene and its script to the board")
                    .clicked()
            {
                action = Some(Keep);
            }
        });
        action
    }

    pub(super) fn shader_exercise(
        self,
        ui: &mut Ui,
        editor_id: egui::Id,
        run: bool,
        tint: Color32,
        narrow: bool,
    ) -> Option<LessonAction> {
        use LessonAction::*;
        let lesson = &self.lessons[self.current];
        let example = self.scene.remap(lesson.example)?;
        let edit = self.scene.remap(lesson.edit)?;
        let mut action = None;
        let width = ui.available_width();
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = if narrow { 5. } else { 8. };
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(lesson.title)
                    .strong()
                    .size(if narrow { 20. } else { 24. }),
            );
            if ui.button("All shaders").clicked() {
                action = Some(Category {
                    category: TutorialCategory::Shaders,
                });
            }
        });
        ui.label(RichText::new(lesson.intro).size(15.));
        ui.add_space(3.);
        for (i, (code, explanation)) in lesson.steps.iter().enumerate() {
            ui.horizontal_top(|ui| {
                ui.label(
                    RichText::new(format!("{:02}", i + 1))
                        .monospace()
                        .color(tint)
                        .strong(),
                );
                let mut line = egui::text::LayoutJob::default();
                line.append(
                    code,
                    0.,
                    egui::TextFormat::simple(FontId::monospace(14.), tint),
                );
                line.append(
                    &format!(" {explanation}"),
                    0.,
                    egui::TextFormat::simple(FontId::proportional(14.), ui.visuals().text_color()),
                );
                ui.add(egui::Label::new(line).wrap());
            });
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.strong("Your turn");
            ui.label(RichText::new(lesson.location).color(tint));
        });
        ui.label(lesson.task);
        ui.add(egui::Label::new(RichText::new(&edit).monospace().color(tint)).wrap());
        ui.horizontal_wrapped(|ui| {
            if self.draft.is_empty() {
                if primary(ui, "Try example").clicked() {
                    action = Some(Run {
                        source: example.clone(),
                    });
                }
            } else if *self.draft == example {
                if ui
                    .button("Insert edit")
                    .on_hover_text("Insert the suggested change, then run to check it")
                    .clicked()
                    && let Some(suggestion) = self.scene.remap(&lesson.suggested_source())
                {
                    *self.draft = suggestion;
                    if narrow {
                        ui.scroll_to_cursor(Some(Align::Min));
                    }
                    action = Some(Edited);
                }
            } else if ui.button("Copy edit").clicked() {
                ui.ctx().copy_text(edit);
            }
            if !self.draft.is_empty() && *self.draft != example {
                ui.menu_button("Restore example", |ui| {
                    ui.label("Replace this draft with the starting code?");
                    if ui.button("Replace draft").clicked() {
                        action = Some(Run {
                            source: example.clone(),
                        });
                        ui.close();
                    }
                });
            }
        });
        egui::Frame::new()
            .fill(CODE_BACKGROUND)
            .corner_radius(9.)
            .show(ui, |ui| {
                ui.set_width(width);
                egui::ScrollArea::vertical()
                    .id_salt(("shader source", self.current))
                    .max_height(225.)
                    .show(ui, |ui| {
                        if script_editor(
                            ui,
                            self.draft,
                            self.elements,
                            Some(editor_id),
                            width,
                            example.lines().count(),
                        )
                        .changed()
                        {
                            action = Some(Edited);
                        }
                    });
            });
        let current = !self.last_run.is_empty()
            && self.draft == self.last_run
            && !matches!(action, Some(Edited));
        if !narrow && let Some(command) = self.shader_actions(ui, run) {
            action = Some(command);
        }
        if let Some(Err(message)) = self.feedback {
            ui.colored_label(ui.visuals().error_fg_color, message);
        } else if !current {
            ui.weak("Run the draft to update the preview and check your edit.");
        } else if matches!(self.feedback, Some(Ok(true))) {
            ui.label(RichText::new("✓ Goal reached").color(tint).strong());
            ui.label(lesson.watch);
            if self.current + 1 < self.range.end {
                if ui
                    .button(format!(
                        "Next   →   {}",
                        self.lessons[self.current + 1].title
                    ))
                    .clicked()
                {
                    action = Some(StartShader {
                        lesson: self.current + 2,
                    });
                }
            } else if ui.button("Back to shader lessons").clicked() {
                action = Some(Category {
                    category: TutorialCategory::Shaders,
                });
            }
        } else if *self.draft != example {
            ui.label("The code runs. Check which values reach the return line and try the suggested edit.");
        }
        if self.reduced {
            ui.weak("Reduced motion is on. Drag the slider to explore time.");
        }
        ui.collapsing("How to read the script", |ui| {
            ui.label("frame picks the scene. The shader line names your shape and sets the start and end in milliseconds.");
            ui.label("A float holds one number per pixel. Each calculation ends with a semicolon. return gives the pixel its color. The final end closes the shader.");
            ui.monospace(&lesson.syntax);
            ui.label("Use Fill style → Gradients & shaders on a board shape to paint it outside playback.");
        });
        if self.scene.shapes.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                ui.weak("Example shape");
                for (i, e) in self.scene.shapes.iter().enumerate() {
                    if ui
                        .selectable_label(i == 0, e.reference())
                        .on_hover_text("Change the starting example without overwriting the draft")
                        .clicked()
                    {
                        action = Some(ExampleTarget { id: e.id });
                    }
                }
            });
        }
        action
    }
}

/// Sample the rendered shader texture before camera projection. Texel centers
/// use the same bottom-left UV origin as the fragment evaluator.
fn inspect_pixel(objects: &[Element], point: e6_scene::Point) -> Option<(f32, f32, [u8; 4])> {
    let shape = objects
        .iter()
        .rev()
        .find(|e| !e.hidden && e.is_sampled_shape() && e.contains_shape_at(point))?;
    let image = shape.image.as_ref()?;
    let local = shape.to_local(point);
    let extent = shape.bounds.size();
    let x = ((local.x - shape.bounds.min.x) / extent.width * image.width as f32) as u32;
    let y = ((local.y - shape.bounds.min.y) / extent.height * image.height as f32) as u32;
    let x = x.min(image.width.checked_sub(1)?);
    let y = y.min(image.height.checked_sub(1)?);
    let pixel = image
        .rgba
        .as_chunks::<4>()
        .0
        .get((y * image.width + x) as usize)?;
    Some((
        (x as f32 + 0.5) / image.width as f32,
        1. - (y as f32 + 0.5) / image.height as f32,
        *pixel,
    ))
}

pub fn shader_inspector(
    ui: &Ui,
    screen: Rect,
    objects: &[Element],
    point: Option<e6_scene::Point>,
) {
    if screen.width() < 440. || screen.top() < ui.ctx().content_rect().top() + 102. {
        return;
    }
    let p = ui.painter();
    let start = screen.left_top() - vec2(0., 25.);
    let ink = ui.visuals().text_color();
    let Some((u, v, rgba)) = point.and_then(|pt| inspect_pixel(objects, pt)) else {
        p.text(
            start,
            Align2::LEFT_CENTER,
            "Move over the shape to inspect a pixel’s coordinates and color.",
            FontId::proportional(14.),
            ink,
        );
        return;
    };
    let font = FontId::monospace(13.);
    p.text(
        start,
        Align2::LEFT_CENTER,
        format!("uv.x {u:.2}   uv.y {v:.2}"),
        font.clone(),
        ink,
    );
    let gap = ((screen.width() - 172.) / 4.).min(105.);
    for (i, (label, tint)) in [
        ("R", Color32::from_rgb(233, 70, 95)),
        ("G", Color32::from_rgb(0, 164, 119)),
        ("B", Color32::from_rgb(61, 117, 235)),
        ("A", ui.visuals().weak_text_color()),
    ]
    .into_iter()
    .enumerate()
    {
        let value = f32::from(rgba[i]) / 255.;
        let pos = start + vec2(172. + gap * i as f32, 0.);
        p.text(
            pos - vec2(0., 4.),
            Align2::LEFT_CENTER,
            format!("{label} {value:.2}"),
            font.clone(),
            ink,
        );
        let mut bar = Rect::from_min_size(pos + vec2(0., 8.), vec2(gap - 16., 4.));
        p.rect_filled(bar, 2., ui.visuals().widgets.inactive.bg_fill);
        bar.set_width(bar.width() * value);
        p.rect_filled(bar, 2., tint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use e6_scene::{Aabb, ElementKind, ImageAsset, Point};
    use std::sync::Arc;

    #[test]
    fn inspector_reads_the_bottom_left_uv_origin_and_preserves_alpha() {
        let mut shape = Element::new(
            ElementId::from_raw(1),
            ElementKind::Image,
            Aabb {
                min: Point::new(10., 10.),
                max: Point::new(30., 30.),
            },
            0,
        );
        shape.appearance = Some(Arc::default());
        shape.image = Some(ImageAsset {
            width: 2,
            height: 2,
            encoded: Arc::default(),
            rgba: Arc::new(vec![
                10, 20, 30, 255, 0, 0, 0, 255, 64, 22, 44, 0, 10, 55, 60, 127,
            ]),
        });
        let shapes = [shape];
        assert_eq!(
            inspect_pixel(&shapes, Point::new(11., 11.)),
            Some((0.25, 0.75, [10, 20, 30, 255]))
        );
        assert_eq!(
            inspect_pixel(&shapes, Point::new(29., 29.)),
            Some((0.75, 0.25, [10, 55, 60, 127]))
        );
        assert_eq!(
            inspect_pixel(&shapes, Point::new(11., 29.)),
            Some((0.25, 0.25, [64, 22, 44, 0]))
        );
        assert_eq!(inspect_pixel(&shapes, Point::ZERO), None);
    }
}
