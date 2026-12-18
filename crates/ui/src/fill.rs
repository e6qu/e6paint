//! Edit a compound's operands and each shape's ordered fill stack.
use super::{
    HudCommand,
    chrome::{bar, surface},
    gallery::preview_image,
    layer_name,
    timeline::script_editor,
};
use e6_editor::{animation::FillCache, catalog::SHADERS};
use e6_scene::{
    Element, ElementId, Form, Point,
    appearance::{Appearance, Blend, BooleanOp, ShaderLayer, Transform},
};
use egui::{Align2, Color32, Context, Ui, vec2};

pub struct FillEditor {
    pub id: ElementId,
    pub draft: Appearance,
    pub error: Option<String>,
    operand: Vec<usize>,
    layer: usize,
    preview_ms: u32,
    cache: FillCache,
}

#[derive(Default)]
pub struct FillEditorAction {
    pub apply: bool,
    pub close: bool,
}

impl FillEditor {
    pub fn new(id: ElementId, draft: Appearance) -> Self {
        Self {
            id,
            draft,
            error: None,
            operand: Vec::new(),
            layer: 0,
            preview_ms: 0,
            cache: FillCache::default(),
        }
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        shape: &Element,
        ms: u32,
        rehearsal: bool,
    ) -> FillEditorAction {
        let viewport = ctx.content_rect().size();
        let width = (viewport.x - 42.).clamp(230., 840.);
        let wide = width >= 620.;
        let mut action = FillEditorAction::default();
        let modal = egui::Modal::new(egui::Id::unique("shape fill editor"))
            .frame(surface(ctx, 14))
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.heading(if rehearsal {
                        "Fill shaders"
                    } else {
                        "Shape fill"
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        action.close = ui
                            .button(if rehearsal { "Done" } else { "Cancel" })
                            .clicked();
                    });
                });
                if rehearsal {
                    ui.label(
                        "Run changes at the paused playhead. Edits apply to this playback session.",
                    );
                }
                ui.separator();
                let controls = if wide { width - 260. } else { width };
                let height = (viewport.y - 164.).max(125.);
                if wide {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            self.editor_panel(ui, controls, height);
                        });
                        ui.vertical(|ui| {
                            self.preview(ui, shape, 242., ms, rehearsal);
                        });
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("narrow fill studio")
                        .max_height(height)
                        .show(ui, |ui| {
                            self.preview(ui, shape, width, ms, rehearsal);
                            self.controls(ui, width);
                        });
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    action.apply = ui
                        .button(if rehearsal { "Run code" } else { "Save fill" })
                        .clicked();
                    if let Some(error) = &self.error {
                        ui.colored_label(ui.visuals().error_fg_color, error);
                    }
                });
            });
        action.close |= modal.should_close();
        action
    }

    fn editor_panel(&mut self, ui: &mut Ui, width: f32, height: f32) {
        egui::ScrollArea::vertical()
            .id_salt("fill controls")
            .max_height(height)
            .show(ui, |ui| {
                self.controls(ui, width);
            });
    }

    fn controls(&mut self, ui: &mut Ui, width: f32) {
        ui.set_width(width);
        if self.draft.compound.is_some() {
            ui.strong("Shapes");
            if let Some(path) = tree(
                ui,
                &self.draft,
                &mut Vec::new(),
                &self.operand,
                "Compound fill",
            ) {
                self.operand = path;
                self.layer = 0;
            }
            ui.separator();
        }
        let Some((appearance, operand)) = selected(&mut self.draft, &self.operand) else {
            ui.label("Select an operand to edit it.");
            return;
        };
        if let Some(operand) = operand {
            operand.controls(ui, appearance.compound.is_none());
        }
        if let Some(compound) = &mut appearance.compound {
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("boolean operation")
                    .selected_text(
                        BooleanOp::ALL
                            .iter()
                            .find(|(op, _)| *op == compound.operation)
                            .map_or("Operation", |(_, label)| *label),
                    )
                    .show_ui(ui, |ui| {
                        for (op, label) in BooleanOp::ALL {
                            ui.selectable_value(&mut compound.operation, op, label);
                        }
                    });
                if ui.button("Swap operands").clicked() {
                    compound.operands.swap(0, 1);
                }
            });
        }
        ui.horizontal(|ui| {
            ui.strong("Fill stack");
            ui.menu_button("+ Shader", |ui| {
                let mut add = |ui: &mut Ui, name: &str, source: &str| {
                    if ui.button(name).clicked() {
                        let blend = if appearance.layers.is_empty() && appearance.compound.is_none()
                        {
                            Blend::Replace
                        } else {
                            Blend::Over
                        };
                        self.layer = appearance.layers.len();
                        appearance.layers.push(ShaderLayer {
                            name: name.into(),
                            source: source.into(),
                            blend,
                            opacity: 1.,
                            enabled: true,
                            start_ms: 0,
                            end_ms: 10000,
                        });
                        self.error = None;
                        ui.close();
                    }
                };
                add(ui, "New shader", "return vec4(uv.x, uv.y, 0.5, 1.0);");
                egui::ScrollArea::vertical()
                    .max_height(240.)
                    .show(ui, |ui| {
                        for example in SHADERS {
                            add(ui, example.title, example.body);
                        }
                    });
            });
        });
        if appearance.layers.is_empty() {
            ui.weak("Add a shader to paint this shape.");
            return;
        }
        self.layer = self.layer.min(appearance.layers.len() - 1);
        for (index, layer) in appearance.layers.iter_mut().enumerate() {
            ui.push_id(index, |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut layer.enabled, "")
                        .on_hover_text("Enable shader");
                    if ui
                        .selectable_label(index == self.layer, &layer.name)
                        .clicked()
                    {
                        self.layer = index;
                        self.error = None;
                    }
                })
            });
        }
        let at = self.layer;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(at > 0, egui::Button::new("Move up"))
                .clicked()
            {
                appearance.layers.swap(at, at - 1);
                self.layer -= 1;
            }
            if ui
                .add_enabled(
                    at + 1 < appearance.layers.len(),
                    egui::Button::new("Move down"),
                )
                .clicked()
            {
                appearance.layers.swap(self.layer, self.layer + 1);
                self.layer += 1;
            }
            if ui.button("Remove shader").clicked() {
                appearance.layers.remove(self.layer);
            }
        });
        let Some(layer) = appearance.layers.get_mut(self.layer) else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            ui.label("Name");
            ui.add(
                egui::TextEdit::singleline(&mut layer.name)
                    .desired_width(140.)
                    .char_limit(48),
            );
            egui::ComboBox::from_id_salt("fill blend")
                .selected_text(blend_name(layer.blend))
                .show_ui(ui, |ui| {
                    for blend in [Blend::Over, Blend::Replace, Blend::Mask] {
                        ui.selectable_value(&mut layer.blend, blend, blend_name(blend));
                    }
                });
        });
        ui.add(egui::Slider::new(&mut layer.opacity, 0.0..=1.).text("Opacity"));
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::DragValue::new(&mut layer.start_ms)
                    .speed(50.)
                    .range(0..=599999)
                    .prefix("Start ")
                    .suffix(" ms"),
            );
            ui.add(
                egui::DragValue::new(&mut layer.end_ms)
                    .speed(50.)
                    .range(1..=600000)
                    .prefix("End ")
                    .suffix(" ms"),
            );
        });
        ui.push_id((&self.operand, self.layer), |ui| {
            if script_editor(ui, &mut layer.source, &[], None, width - 16., 8).changed() {
                self.error = None;
            }
        });
    }

    fn preview(&mut self, ui: &mut Ui, shape: &Element, width: f32, ms: u32, rehearsal: bool) {
        ui.set_width(width);
        ui.horizontal_wrapped(|ui| {
            ui.strong("Preview");
            if rehearsal {
                ui.monospace(format!("{ms} ms"));
            } else {
                ui.add(
                    egui::DragValue::new(&mut self.preview_ms)
                        .speed(100.)
                        .range(0..=600000)
                        .suffix(" ms"),
                );
            }
        });
        let height = if ui.ctx().content_rect().width() < 662. {
            156.
        } else {
            242.
        };
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
        let background = ui.visuals().extreme_bg_color;
        ui.painter().rect_filled(rect, 5., background);
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        for y in 0..(rect.height() / 12.).ceil() as usize {
            for x in 0..(rect.width() / 12.).ceil() as usize {
                if (x + y) % 2 == 0 {
                    painter.rect_filled(
                        egui::Rect::from_min_size(
                            rect.min + vec2(x as f32 * 12., y as f32 * 12.),
                            vec2(12., 12.),
                        ),
                        0.,
                        ui.visuals().faint_bg_color,
                    );
                }
            }
        }
        let mut element = shape.clone();
        if let Err(message) = self.draft.check() {
            ui.colored_label(ui.visuals().error_fg_color, message);
            return;
        }
        let mut draft = self.draft.clone();
        element.bounds = draft.fit_bounds(element.bounds, element.rotation);
        element.appearance = Some(std::sync::Arc::new(draft));
        match self
            .cache
            .image(&element, if rehearsal { ms } else { self.preview_ms }, 192)
        {
            Ok(Some(image)) => {
                element.kind = e6_scene::ElementKind::Image;
                element.image = Some(image);
                let preview_bounds = e6_scene::Aabb::from_points(&element.rotated_corners())
                    .unwrap_or(element.bounds);
                let size = preview_bounds.size();
                let k =
                    ((rect.width() - 20.) / size.width).min((rect.height() - 20.) / size.height);
                let center = preview_bounds.center();
                preview_image(&painter, &element, &|p| {
                    rect.center() + vec2(p.x - center.x, p.y - center.y) * k
                });
            }
            Ok(None) => {}
            Err(message) => {
                ui.colored_label(ui.visuals().error_fg_color, message);
            }
        }
    }
}

fn blend_name(blend: Blend) -> &'static str {
    match blend {
        Blend::Over => "Over",
        Blend::Replace => "Replace",
        Blend::Mask => "Mask",
    }
}

struct OperandFields<'a> {
    form: &'a mut Form,
    color: &'a mut u32,
    paint: &'a mut bool,
    transform: &'a mut Transform,
}

impl OperandFields<'_> {
    fn controls(self, ui: &mut Ui, primitive: bool) {
        ui.horizontal_wrapped(|ui| {
            if primitive {
                egui::ComboBox::from_id_salt("operand form")
                    .selected_text(format!("{:?}", self.form))
                    .show_ui(ui, |ui| {
                        for (form, label) in Form::ALL {
                            ui.selectable_value(self.form, form, label);
                        }
                    });
            }
            let [a, r, g, b] = self.color.to_be_bytes();
            let mut color = Color32::from_rgba_unmultiplied(r, g, b, a);
            if ui.color_edit_button_srgba(&mut color).changed() {
                let [r, g, b, a] = color.to_srgba_unmultiplied();
                *self.color = u32::from_be_bytes([a, r, g, b]);
            }
            ui.checkbox(self.paint, "Show operand fill");
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Position");
            for (value, label) in [
                (&mut self.transform.origin.x, "X "),
                (&mut self.transform.origin.y, "Y "),
            ] {
                ui.add(
                    egui::DragValue::new(value)
                        .speed(0.005)
                        .range(-1.0..=1.0)
                        .prefix(label),
                );
            }
            for (axis, label) in [
                (&mut self.transform.x_axis, "Width "),
                (&mut self.transform.y_axis, "Height "),
            ] {
                let old = axis.x.hypot(axis.y);
                let mut length = old;
                if ui
                    .add(
                        egui::DragValue::new(&mut length)
                            .speed(0.005)
                            .range(0.01..=2.0)
                            .prefix(label),
                    )
                    .changed()
                    && old > 0.
                {
                    *axis = Point::new(axis.x * length / old, axis.y * length / old);
                }
            }
        });
    }
}

fn selected<'a>(
    appearance: &'a mut Appearance,
    path: &[usize],
) -> Option<(&'a mut Appearance, Option<OperandFields<'a>>)> {
    let Some((&index, rest)) = path.split_first() else {
        return Some((appearance, None));
    };
    let operand = appearance.compound.as_mut()?.operands.get_mut(index)?;
    if rest.is_empty() {
        Some((
            &mut operand.appearance,
            Some(OperandFields {
                form: &mut operand.form,
                color: &mut operand.color,
                paint: &mut operand.paint,
                transform: &mut operand.transform,
            }),
        ))
    } else {
        selected(&mut operand.appearance, rest)
    }
}

fn tree(
    ui: &mut Ui,
    appearance: &Appearance,
    path: &mut Vec<usize>,
    current: &[usize],
    label: &str,
) -> Option<Vec<usize>> {
    let mut clicked = None;
    if ui.selectable_label(path == current, label).clicked() {
        clicked = Some(path.clone());
    }
    if let Some(compound) = &appearance.compound {
        for (i, operand) in compound.operands.iter().enumerate() {
            path.push(i);
            ui.indent(ui.make_persistent_id(path.as_slice()), |ui| {
                let prefix = if i == 0 { "A" } else { "B" };
                if let Some(p) = tree(
                    ui,
                    &operand.appearance,
                    path,
                    current,
                    &format!("{prefix}  {}", operand.name),
                ) {
                    clicked = Some(p);
                }
            });
            path.pop();
        }
    }
    clicked
}

pub fn presentation_fills(ctx: &Context, shapes: &[&Element], animated: bool) -> HudCommand {
    let mut command = HudCommand::None;
    let y = if animated && ctx.content_rect().width() < 940. {
        62.
    } else {
        14.
    };
    bar(
        ctx,
        "presentation fill code",
        Align2::LEFT_TOP,
        vec2(12., y),
        |ui| {
            ui.set_min_width(92.);
            if let [shape] = shapes {
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("Fill shaders").strong())
                            .min_size(vec2(92., 30.)),
                    )
                    .clicked()
                {
                    command = HudCommand::EditFill(shape.id);
                }
            } else {
                ui.menu_button("Fill shaders", |ui| {
                    for shape in shapes {
                        if ui
                            .button(if shape.text.is_empty() {
                                shape.reference()
                            } else {
                                layer_name(shape)
                            })
                            .clicked()
                        {
                            command = HudCommand::EditFill(shape.id);
                            ui.close();
                        }
                    }
                });
            }
        },
    );
    command
}
