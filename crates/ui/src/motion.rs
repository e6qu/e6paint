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

impl Chrome {
    pub(super) fn edit_motion(&mut self, source: &Element, view: &BoardView<'_>) {
        let frames = visible_frames(view);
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
            return;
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
        self.button_editor = Some((source.id, moves));
        self.motion_index = 0;
    }

    pub(super) fn button_dialog(
        &mut self,
        ctx: &Context,
        view: &BoardView<'_>,
        cmd: &mut HudCommand,
    ) {
        let Some((id, moves)) = &mut self.button_editor else {
            return;
        };
        let frames = visible_frames(view);
        let source = view.elements.iter().find(|e| e.id == *id);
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
                    if !narrow {
                        ui.weak(if self.controls.reduced_motion {
                            "Reduced motion · instant preview"
                        } else {
                            "Preview full screen · Esc returns to editing"
                        });
                    } else {
                        ui.weak("Preview");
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
                        if ui.add_enabled(valid, save).clicked() {
                            *cmd = HudCommand::SaveButton;
                        }
                    });
                });
                if !valid {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        "Check the source and all destinations before saving.",
                    );
                }
            });
        if close || modal.should_close() {
            self.button_editor = None;
        }
    }
}

fn visible_frames<'a>(view: &'a BoardView<'_>) -> Vec<&'a Element> {
    let mut frames: Vec<_> = view
        .elements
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
            s.translation = Point::ZERO;
        }
    });
    if let Some(f) = frames.iter().find(|f| f.id == s.target) {
        framing(ui, f, s, view.elements);
    }
    ui.weak("Click to center. Drag a corner to zoom and turn.");
    ui.add_space(6.);
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::DragValue::new(&mut s.zoom)
                .speed(0.02)
                .range(0.1..=16.)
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
fn framing(ui: &mut Ui, frame: &Element, s: &mut CameraStep, elements: &[Element]) {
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
    let (sin, cos) = s.rotation.to_radians().sin_cos();
    let footprint = vec2(
        (cos.abs() * size.width + sin.abs() * size.height) / s.zoom
            + 2. * s.translation.x.abs() * size.width,
        (sin.abs() * size.width + cos.abs() * size.height) / s.zoom
            + 2. * s.translation.y.abs() * size.height,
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
    for e in elements
        .iter()
        .filter(|e| !e.hidden && (e.id == frame.id || inside(b, e.bounds)))
    {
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
        area.center() + vec2(s.translation.x * extent.x, s.translation.y * extent.y)
    };
    let corners = |s: &CameraStep| {
        let center = center_of(s);
        let rotation = egui::emath::Rot2::from_angle(-s.rotation.to_radians());
        let crop = Rect::from_center_size(center, extent / s.zoom);
        [
            crop.left_top(),
            crop.right_top(),
            crop.right_bottom(),
            crop.left_bottom(),
        ]
        .map(|pt| center + rotation * (pt - center))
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
        let d = point - area.center();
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
            s.rotation = (start.rotation - angle).clamp(-720., 720.);
            s.zoom = (start.zoom * a.length() / b.length().max(1.)).clamp(0.1, 16.);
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
