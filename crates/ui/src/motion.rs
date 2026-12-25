//! Camera moves are edited as a draft. Rehearsal uses the application's real
//! presentation renderer and returns to the same draft on exit.
use super::{
    chrome::{ACCENT, glyph, rgb, surface},
    icons::Icon,
    *,
};
use e6_editor::catalog::{ULTRA, inside, looping_camera_step, story_key};
use e6_scene::{CameraStep, Easing, Point, geom::rotate_about};
use egui::{Color32, Context, Rect, Stroke, Ui, vec2};

pub(super) fn has_shader_script(source: &str) -> bool {
    source
        .lines()
        .any(|line| line.split_whitespace().next() == Some("shader"))
}

pub(super) fn code_action(source: &str) -> Option<&'static str> {
    if has_shader_script(source) {
        Some("Edit shader")
    } else if source
        .lines()
        .any(|line| matches!(line.split_whitespace().next(), Some("survey" | "flight")))
    {
        Some("Edit instruments")
    } else {
        None
    }
}

impl Chrome {
    pub(super) fn edit_motion(&mut self, source: &Element, view: &BoardView<'_>) {
        if source.kind == ElementKind::Frame {
            self.open_scene(source.id);
            if self.button_editor.is_some() {
                return;
            }
        }
        self.open_motion(source, view.elements, None, false);
    }

    pub fn open_motion(
        &mut self,
        source: &Element,
        elements: &[Element],
        code: Option<&str>,
        force_timeline: bool,
    ) -> bool {
        let frames = visible_frames(elements);
        let Some(target) = frames
            .iter()
            .find(|f| {
                if source.kind == ElementKind::Frame {
                    f.id == source.id
                } else {
                    source.frame.as_deref() == Some(&format!("el_{}", f.id.raw()))
                }
            })
            .or_else(|| frames.first())
        else {
            return false;
        };
        let mut moves = source.button.clone();
        if moves.is_empty() {
            let mut first = CameraStep::fit(target.id);
            if source.kind == ElementKind::Frame
                && let Some(key) = story_key(source)
                && (key.starts_with(ULTRA) || key.starts_with("story:art"))
            {
                let index = frames
                    .iter()
                    .filter(|f| story_key(f).as_ref() == Some(&key))
                    .take_while(|f| f.id != source.id)
                    .count();
                first = looping_camera_step(index, source.id, key.starts_with("story:art"));
                if key.starts_with("story:art") {
                    first.easing = Easing::Linear;
                    first.duration_ms = 5000;
                }
            }
            moves.push(first);
        }
        let text = code.unwrap_or(&source.script);
        self.studio = (code.is_some() || !text.is_empty()).then(|| {
            let code = code.is_some() || (!force_timeline && code_action(text).is_some());
            crate::timeline::Studio::new(&moves, text, code)
        });
        self.motion_original = Some((source.script.clone(), source.button.clone()));
        self.button_editor = Some((source.id, moves));
        self.motion_index = 0;
        true
    }

    pub fn animation_source(&self) -> Option<&str> {
        self.studio.as_ref().map(|s| s.source.as_str())
    }
    pub fn check_motion_save(&self, source: Option<&Element>) -> Result<(), &'static str> {
        let source = source.ok_or("The animation owner is no longer available.")?;
        if source.hidden || source.locked {
            return Err("Show and unlock the animation owner before saving.");
        }
        let (script, steps) = self
            .motion_original
            .as_ref()
            .ok_or("Reopen the animation to save it.")?;
        if *script != source.script || *steps != source.button {
            return Err(
                "The saved action changed. Copy your draft and reopen the editor to review the current action.",
            );
        }
        Ok(())
    }

    pub fn close_motion(&mut self) {
        self.studio = None;
        self.button_editor = None;
        self.motion_original = None;
    }

    pub(super) fn button_dialog(
        &mut self,
        ctx: &Context,
        view: &BoardView<'_>,
        cmd: &mut HudCommand,
    ) {
        let Some((id, _)) = &self.button_editor else {
            return;
        };
        let id = *id;
        let source = view.elements.iter().find(|e| e.id == id);
        let save_error = if view.read_only {
            Some("Read-only board")
        } else {
            self.check_motion_save(source).err()
        };
        if let Some(studio) = self.studio.as_mut() {
            if studio.dialog(ctx, id, view, cmd, self.controls.reduced_motion, save_error) {
                self.close_motion();
            }
            return;
        }
        let Some((id, moves)) = &mut self.button_editor else {
            return;
        };
        let frames = visible_frames(view.elements);
        let slide = source.is_some_and(|e| e.kind == ElementKind::Frame);
        let index = &mut self.motion_index;
        let size = ctx.content_rect().size();
        let width = (size.x - 60.).clamp(228., 810.);
        let narrow = width < 655.;
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("camera-actions"))
            .frame(surface(ctx, 16))
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.set_max_height((size.y - 56.).max(200.));
                ui.horizontal(|ui| {
                    ui.heading(if slide {
                        "Slide motion"
                    } else {
                        "Presentation button"
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = glyph(ui, Icon::Close, "Cancel", false, 30.).clicked();
                        let one = moves
                            .first()
                            .is_some_and(|s| moves.iter().all(|other| other.target == s.target));
                        ui.add_enabled_ui(one, |ui| {
                            if glyph(ui, Icon::Code, "Edit animation code", false, 30.).clicked() {
                                self.studio = Some(crate::timeline::Studio::new(moves, "", true));
                            }
                            if glyph(ui, Icon::Timeline, "Animation timeline", false, 30.).clicked()
                            {
                                self.studio = Some(crate::timeline::Studio::new(moves, "", false));
                            }
                        })
                        .response
                        .on_disabled_hover_text(
                            "Use one destination per timeline. Link other slides with Next.",
                        );
                        if !narrow && let Some(e) = source {
                            ui.add(
                                egui::Label::new(egui::RichText::new(layer_name(e)).weak())
                                    .truncate(),
                            );
                        }
                    });
                });
                ui.separator();
                let height = (size.y - 174.).clamp(150., 429.);
                let default = if slide {
                    Some(*id)
                } else {
                    frames.first().map(|f| f.id)
                };
                if narrow {
                    egui::ScrollArea::vertical()
                        .max_height((size.y - 160.).max(130.))
                        .show(ui, |ui| {
                            edit_list(ui, moves, index, &frames, default, 126.);
                            ui.separator();
                            inspector(ui, moves.get_mut(*index), &frames, slide, view);
                        });
                } else {
                    ui.horizontal_top(|ui| {
                        ui.set_max_height(height);
                        ui.vertical(|ui| {
                            ui.set_width(218.);
                            edit_list(ui, moves, index, &frames, default, height - 88.);
                        });
                        ui.separator();
                        ui.vertical(|ui| {
                            ui.set_width(width - 250.);
                            egui::ScrollArea::vertical()
                                .max_height(height)
                                .show(ui, |ui| {
                                    inspector(ui, moves.get_mut(*index), &frames, slide, view)
                                });
                        });
                    });
                }
                ui.separator();
                let valid = source.is_some_and(|e| !e.hidden && !e.locked)
                    && moves
                        .iter()
                        .all(|s| frames.iter().any(|f| f.id == s.target));
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(valid && !moves.is_empty(), |ui| {
                        if glyph(ui, Icon::Play, "Preview moves", false, 34.).clicked() {
                            *cmd = HudCommand::PreviewMoves;
                        }
                    });
                    if !moves.is_empty() {
                        ui.menu_button("Transition", |ui| {
                            for (name, ms, zoom, turn, x) in [
                                ("Cut", 0, 1., 0., 0.),
                                ("Glide", 760, 1., 0., 0.),
                                ("Push in", 900, 1.3, 0., 0.),
                                ("Pull back", 1000, 0.82, 0., 0.),
                                ("Pan right", 900, 1.15, 0., 0.12),
                                ("Spin", 1600, 1., 360., 0.),
                                ("Skew", 850, 1., 0., 0.),
                            ] {
                                if ui.button(name).clicked()
                                    && let Some(s) = moves.get_mut(*index)
                                {
                                    *s = CameraStep::fit(s.target);
                                    s.duration_ms = ms;
                                    s.rotation = turn;
                                    s.zoom = zoom;
                                    s.translation.x = x;
                                    if name == "Skew" {
                                        s.shear = 0.35;
                                    }
                                    ui.close();
                                }
                            }
                        });
                    }
                    if !narrow {
                        ui.weak(if self.controls.reduced_motion {
                            "Reduced motion · instant preview"
                        } else {
                            "Preview full screen · Esc returns to editing"
                        });
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let label = match (moves.is_empty(), slide) {
                            (true, _) => "Remove action",
                            (_, true) => "Save motion",
                            _ => "Save button",
                        };
                        let save = egui::Button::new(
                            egui::RichText::new(label).strong().color(Color32::WHITE),
                        )
                        .fill(ACCENT)
                        .min_size(vec2(118., 34.));
                        if ui
                            .add_enabled(valid && save_error.is_none(), save)
                            .clicked()
                        {
                            *cmd = HudCommand::SaveButton;
                        }
                    });
                });
                if let Some(message) = save_error {
                    ui.colored_label(ui.visuals().error_fg_color, message);
                }
                if !valid {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        "Check the source and all destinations before saving.",
                    );
                }
            });
        if close || modal.should_close() {
            self.close_motion();
        }
    }
}

fn visible_frames(elements: &[Element]) -> Vec<&Element> {
    let mut frames: Vec<_> = elements
        .iter()
        .filter(|e| e.kind == ElementKind::Frame && !e.hidden)
        .collect();
    frames.sort_by_key(|e| e.diagram.order.unwrap_or(u32::MAX));
    frames
}

fn edit_list(
    ui: &mut Ui,
    moves: &mut Vec<CameraStep>,
    index: &mut usize,
    frames: &[&Element],
    default: Option<ElementId>,
    height: f32,
) {
    let seconds = moves.iter().map(|s| s.duration_ms).sum::<u32>() as f32 / 1000.;
    ui.horizontal(|ui| {
        ui.strong("Moves");
        ui.weak(format!("{} / 32", moves.len()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.monospace(format!("{seconds:.2} s"));
        });
    });
    ui.add_space(6.);
    *index = (*index).min(moves.len().saturating_sub(1));
    ui.push_id("move list", |ui| {
        egui::ScrollArea::vertical()
            .max_height(height.max(52.))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (i, s) in moves.iter().enumerate() {
                    let name = frames
                        .iter()
                        .find(|f| f.id == s.target)
                        .map_or_else(|| "Missing frame".into(), |f| layer_name(f));
                    let row = move_row(ui, i, *index == i, &name, s);
                    if row.clicked() {
                        *index = i;
                    }
                    if *index == i
                        && ui
                            .data_mut(|d| d.remove_temp::<bool>(egui::Id::unique("reveal motion")))
                            .is_some()
                    {
                        row.scroll_to_me(None);
                    }
                }
            });
    });
    ui.add_space(6.);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.;
        let len = moves.len();
        let mut icon = |enabled, icon, label| {
            ui.add_enabled_ui(enabled, |ui| glyph(ui, icon, label, false, 34.).clicked())
                .inner
        };
        if icon(len < 32 && default.is_some(), Icon::Plus, "Add move") {
            if let Some(target) = moves.get(*index).map(|s| s.target).or(default) {
                *index = (*index + 1).min(len);
                moves.insert(*index, CameraStep::fit(target));
            }
        } else if icon(len > 0 && len < 32, Icon::Duplicate, "Duplicate move") {
            let copy = moves[*index];
            *index += 1;
            moves.insert(*index, copy);
        } else if icon(*index > 0, Icon::Up, "Move earlier") {
            moves.swap(*index, *index - 1);
            *index -= 1;
        } else if icon(*index + 1 < len, Icon::Down, "Move later") {
            moves.swap(*index, *index + 1);
            *index += 1;
        } else if icon(len > 0, Icon::Trash, "Delete step") {
            moves.remove(*index);
            *index = (*index).min(moves.len().saturating_sub(1));
        } else {
            return;
        }
        ui.data_mut(|d| d.insert_temp(egui::Id::unique("reveal motion"), true));
    });
}

pub(super) fn skew_control(ui: &mut Ui, shear: &mut f32) {
    ui.add(
        egui::DragValue::new(shear)
            .prefix("Shear  ")
            .speed(0.01)
            .range(-2.0..=2.),
    )
    .on_hover_text("Horizontal skew after rotation · zero keeps the view straight");
}

fn inspector(
    ui: &mut Ui,
    step: Option<&mut CameraStep>,
    frames: &[&Element],
    slide: bool,
    view: &BoardView<'_>,
) {
    let Some(s) = step else {
        ui.label("Add a move to begin or save to remove this action.");
        return;
    };
    ui.horizontal(|ui| {
        let label = ui.strong("Destination");
        let name = frames.iter().position(|f| f.id == s.target).map_or_else(
            || "Missing frame".to_owned(),
            |i| format!("{}   {}", i + 1, layer_name(frames[i])),
        );
        if slide {
            ui.add_sized(
                [ui.available_width() - 42., 32.],
                egui::Label::new(name).truncate(),
            );
        } else {
            egui::ComboBox::from_id_salt("target")
                .width(ui.available_width() - 42.)
                .truncate()
                .selected_text(name)
                .show_ui(ui, |ui| {
                    for (i, f) in frames.iter().enumerate() {
                        ui.selectable_value(
                            &mut s.target,
                            f.id,
                            format!("{}   {}", i + 1, layer_name(f)),
                        );
                    }
                })
                .response
                .labelled_by(label.id);
        }
        if glyph(ui, Icon::Fit, "Reset framing", false, 30.).clicked() {
            s.zoom = 1.;
            s.rotation = 0.;
            s.shear = 0.;
            s.translation = Point::ZERO;
        }
    });
    if let Some(f) = frames.iter().find(|f| f.id == s.target) {
        framing(ui, f, s, view.elements, None);
    }
    ui.weak("Click to center. Drag a corner to zoom and turn.");
    ui.add_space(6.);
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::DragValue::new(&mut s.zoom)
                .speed(0.02)
                .range(0.01..=64.)
                .prefix("Zoom  ")
                .suffix("×"),
        );
        ui.add(
            egui::DragValue::new(&mut s.rotation)
                .speed(1.)
                .range(-720.0..=720.)
                .prefix("Turn  ")
                .suffix("°"),
        );
        skew_control(ui, &mut s.shear);
        for (axis, n) in [("X  ", &mut s.translation.x), ("Y  ", &mut s.translation.y)] {
            ui.add(
                egui::DragValue::new(n)
                    .speed(0.005)
                    .range(-2.0..=2.)
                    .prefix(axis),
            )
            .on_hover_text("Offset as a fraction of frame size");
        }
    });
    ui.add_space(4.);
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::DragValue::new(&mut s.duration_ms)
                .range(0..=10000)
                .speed(10.)
                .prefix("Time  ")
                .suffix(" ms"),
        )
        .on_hover_text("Set to zero for an instant cut");
        for (name, curve) in [
            ("Smooth", Easing::Smooth),
            ("Linear", Easing::Linear),
            ("Ease in", Easing::EaseIn),
            ("Ease out", Easing::EaseOut),
        ] {
            ui.selectable_value(&mut s.easing, curve, name);
        }
    });
}

/// Fit both the slide and the rotated crop. Freeze the scale during a drag
/// so moving the viewfinder cannot move its own reference frame.
pub(super) fn framing(
    ui: &mut Ui,
    frame: &Element,
    s: &mut CameraStep,
    elements: &[Element],
    object: Option<&Element>,
) {
    let w = ui.available_width();
    let (area, response) = ui.allocate_exact_size(
        vec2(w, (w * 0.49).clamp(130., 264.)),
        egui::Sense::click_and_drag(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Camera framing"));
    let p = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
    p.rect_filled(area, 9., Color32::from_rgb(35, 37, 58));
    let b = frame.bounds;
    let size = b.size();
    let origin = object.map_or(b.center(), |e| e.bounds.center());
    let angle = |s: &CameraStep| {
        object.map_or(-s.rotation.to_radians(), |e| {
            e.rotation + s.rotation.to_radians()
        })
    };
    let dimensions = |s: &CameraStep| {
        object.map_or(vec2(size.width, size.height) / s.zoom, |e| {
            let shape = e.bounds.size();
            vec2(shape.width, shape.height) * s.zoom
        })
    };
    let (sin, cos) = angle(s).sin_cos();
    let mut shape = dimensions(s);
    shape.x += s.shear.abs() * shape.y;
    let footprint = vec2(
        cos.abs() * shape.x
            + sin.abs() * shape.y
            + 2. * (origin.x - b.center().x + s.translation.x * size.width).abs(),
        sin.abs() * shape.x
            + cos.abs() * shape.y
            + 2. * (origin.y - b.center().y + s.translation.y * size.height).abs(),
    );
    let fit = 0.76 * (w / size.width).min(area.height() / size.height);
    let scale = fit
        .min((w - 20.) / footprint.x)
        .min((area.height() - 20.) / footprint.y);
    let scale_key = response.id.with("frame scale");
    let k = if response.dragged() && !response.drag_started() {
        ui.data(|d| d.get_temp::<f32>(scale_key)).unwrap_or(scale)
    } else {
        ui.data_mut(|d| d.insert_temp(scale_key, scale));
        scale
    };
    let extent = vec2(size.width * k, size.height * k);
    let project = |q: Point| area.center() + vec2(q.x - b.center().x, q.y - b.center().y) * k;
    for e in elements.iter().filter(|e| {
        !e.hidden
            && (e.id == frame.id || inside(b, e.bounds) || object.is_some_and(|o| o.id == e.id))
    }) {
        if e.is_line() {
            p.add(egui::Shape::line(
                e.path().iter().copied().map(project).collect(),
                Stroke::new(1., rgb(e.color)),
            ));
            continue;
        }
        let center = e.bounds.center();
        let width = e.bounds.size().width * k;
        if width < 0.7 {
            continue;
        }
        if super::gallery::preview_image(&p, e, &project) {
            continue;
        }
        if e.kind != ElementKind::Text && e.color >> 24 > 0 {
            let points = e
                .diagram
                .form
                .polygon(e.bounds)
                .into_iter()
                .map(|q| project(rotate_about(q, center, e.rotation)))
                .collect();
            p.add(egui::Shape::convex_polygon(
                points,
                rgb(e.color),
                Stroke::NONE,
            ));
        }
        let font = (e.font_size * k).min(24.);
        if e.kind != ElementKind::Frame && !e.text.is_empty() && font >= 4. {
            let bounds = Rect::from_two_pos(project(e.bounds.min), project(e.bounds.max));
            let ink = rgb(e.label_ink());
            let text = p.layout(e.text.clone(), egui::FontId::proportional(font), ink, width);
            p.with_clip_rect(p.clip_rect().intersect(bounds)).galley(
                bounds.center() - text.size() * 0.5,
                text,
                ink,
            );
        }
    }
    let center_of = |s: &CameraStep| {
        project(origin) + vec2(s.translation.x * extent.x, s.translation.y * extent.y)
    };
    let corners = |s: &CameraStep| {
        let center = center_of(s);
        let rotation = egui::emath::Rot2::from_angle(angle(s));
        let crop = Rect::from_center_size(center, dimensions(s) * k);
        [
            crop.left_top(),
            crop.right_top(),
            crop.right_bottom(),
            crop.left_bottom(),
        ]
        .map(|pt| {
            let v = pt - center;
            center + rotation * vec2(v.x - s.shear * v.y, v.y)
        })
    };
    let near_handle = |point: egui::Pos2| corners(s).iter().any(|pt| pt.distance(point) < 13.);
    let grip = response.hover_pos().is_some_and(near_handle);
    let response = response.on_hover_cursor(if grip {
        egui::CursorIcon::Grab
    } else {
        egui::CursorIcon::Crosshair
    });
    let key = response.id.with("initial camera");
    if response.drag_started()
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        ui.data_mut(|d| d.insert_temp(key, (origin, *s, near_handle(origin))));
    }
    if response.clicked()
        && let Some(point) = response.interact_pointer_pos()
        && !grip
    {
        let d = point - project(origin);
        s.translation = Point::new(
            (d.x / extent.x).clamp(-2., 2.),
            (d.y / extent.y).clamp(-2., 2.),
        );
    } else if response.dragged()
        && let Some(point) = response.interact_pointer_pos()
        && let Some((origin, start, handle)) =
            ui.data(|d| d.get_temp::<(egui::Pos2, CameraStep, bool)>(key))
    {
        if handle {
            let pivot = center_of(&start);
            let a = origin - pivot;
            let b = point - pivot;
            let angle = (a.x * b.y - a.y * b.x).atan2(a.dot(b)).to_degrees();
            if object.is_some() {
                s.rotation = (start.rotation + angle).clamp(-36000., 36000.);
                s.zoom = (start.zoom * b.length() / a.length().max(1.)).clamp(0.01, 64.);
            } else {
                s.rotation = (start.rotation - angle).clamp(-720., 720.);
                s.zoom = (start.zoom * a.length() / b.length().max(1.)).clamp(0.01, 64.);
            }
        } else {
            let d = point - origin;
            s.translation.x = (start.translation.x + d.x / extent.x).clamp(-2., 2.);
            s.translation.y = (start.translation.y + d.y / extent.y).clamp(-2., 2.);
        }
    }
    let center = center_of(s);
    let outline = corners(s);
    p.add(egui::Shape::closed_line(
        outline.to_vec(),
        Stroke::new(4., Color32::from_black_alpha(100)),
    ));
    p.add(egui::Shape::closed_line(
        outline.to_vec(),
        Stroke::new(1.7, Color32::WHITE),
    ));
    for pt in outline {
        p.circle_filled(pt, 4., ACCENT);
        p.circle_stroke(pt, 4., Stroke::new(1.4, Color32::WHITE));
    }
    p.circle_filled(center, 6., ACCENT);
    p.circle_stroke(center, 6., Stroke::new(2., Color32::WHITE));
}

fn move_row(
    ui: &mut Ui,
    index: usize,
    selected: bool,
    name: &str,
    s: &CameraStep,
) -> egui::Response {
    use egui::{Align2, FontId};
    let (r, row) = ui.allocate_exact_size(vec2(ui.available_width(), 57.), egui::Sense::click());
    row.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            format!("Move {} to {name}", index + 1),
        )
    });
    let p = ui.painter();
    let ink = ui.visuals().strong_text_color();
    let tint = if selected {
        ACCENT.gamma_multiply(0.16)
    } else if row.hovered() {
        ui.visuals().widgets.hovered.weak_bg_fill
    } else {
        ui.visuals().faint_bg_color
    };
    p.rect_filled(r, 8., tint);
    if selected || row.has_focus() {
        p.rect_stroke(r, 8., Stroke::new(1.3, ACCENT), egui::StrokeKind::Inside);
    }
    let badge = r.left_center() + vec2(20., 0.);
    p.circle_filled(
        badge,
        12.,
        if selected {
            ACCENT
        } else {
            ui.visuals().window_fill
        },
    );
    p.text(
        badge,
        Align2::CENTER_CENTER,
        (index + 1).to_string(),
        FontId::monospace(12.),
        if selected { Color32::WHITE } else { ink },
    );
    let clip = r.shrink(5.).intersect(ui.clip_rect());
    let title = p.layout(
        name.to_owned(),
        FontId::proportional(14.),
        ink,
        r.width() - 50.,
    );
    let text = p.with_clip_rect(clip);
    text.with_clip_rect(clip.intersect(Rect::from_min_size(r.min, vec2(r.width(), 27.))))
        .galley(r.min + vec2(41., 8.), title, ink);
    text.text(
        r.min + vec2(41., 35.),
        Align2::LEFT_CENTER,
        format!(
            "{:.2}×   {:.0}°   {:.2} s",
            s.zoom,
            s.rotation,
            s.duration_ms as f32 / 1000.
        ),
        FontId::monospace(11.5),
        ui.visuals().text_color(),
    );
    row.on_hover_text(name)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}
