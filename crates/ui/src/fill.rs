//! Edit a compound's operands and each shape's ordered fill stack.
use super::{
    HudCommand,
    chrome::{bar, surface},
    gallery::preview_element,
    layer_name,
    timeline::script_editor,
};
use e6_editor::{
    animation::{
        FillCache,
        gradient::{Direction, Gradient},
    },
    catalog::SHADERS,
};
use e6_scene::{
    Element, ElementId, FillStyle, Form, Point, Size,
    appearance::{Appearance, Basis, Blend, BooleanOp, Outline, ShaderLayer, Transform},
};
use egui::{Align2, Color32, Context, Ui, vec2};

pub struct FillEditor {
    pub id: ElementId,
    pub draft: Appearance,
    pub error: Option<String>,
    original: Appearance,
    operand: Vec<usize>,
    layer: usize,
    line: bool,
    path: bool,
    line_width: f32,
    preview_ms: u32,
    cache: FillCache,
}

#[derive(Default)]
pub struct FillEditorAction {
    pub apply: bool,
    pub edit_on_board: bool,
    pub close: bool,
}

impl FillEditor {
    pub fn new(id: ElementId, draft: Appearance, line_width: f32) -> Self {
        Self {
            id,
            original: draft.clone(),
            draft,
            error: None,
            operand: Vec::new(),
            layer: 0,
            line: false,
            path: false,
            line_width,
            preview_ms: 0,
            cache: FillCache::default(),
        }
    }

    pub fn select_layer(
        &mut self,
        line: bool,
        operand: Vec<usize>,
        index: usize,
    ) -> Result<(), String> {
        let mut current = &self.draft;
        for &i in &operand {
            current = &current
                .compound
                .as_ref()
                .and_then(|c| c.operands.get(i))
                .ok_or("Missing paint operand")?
                .appearance;
        }
        let stack = if line {
            &current.line_layers
        } else {
            &current.layers
        };
        if index >= stack.len() {
            return Err("Missing paint layer".into());
        }
        self.line = line;
        self.operand = operand;
        self.layer = index;
        Ok(())
    }

    pub fn path_mode(&mut self) {
        self.path = true;
        self.line = true;
    }

    pub fn line_tab(&mut self) {
        self.line = true;
    }

    pub fn matches_saved(&self, saved: Option<&Appearance>) -> bool {
        saved.map_or(self.original == Appearance::default(), |saved| {
            *saved == self.original
        })
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        size: Size,
        rehearsal: bool,
        can_author: bool,
        sample: impl Fn(&Appearance, u32) -> Result<(Element, u32), String>,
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
                    ui.heading(if self.line {
                        "Stroke effects"
                    } else if rehearsal {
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
                            self.editor_panel(ui, controls, height, size);
                        });
                        ui.vertical(|ui| {
                            self.preview(ui, 242., rehearsal, &sample);
                        });
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("narrow fill studio")
                        .max_height(height)
                        .show(ui, |ui| {
                            self.preview(ui, width, rehearsal, &sample);
                            self.controls(ui, width, size);
                        });
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    action.apply = ui
                        .button(if rehearsal {
                            "Run code"
                        } else if self.line {
                            "Save effects"
                        } else {
                            "Save fill"
                        })
                        .clicked();
                    if rehearsal && can_author {
                        action.edit_on_board = ui.button("Edit saved fill").clicked();
                    }
                    if let Some(error) = &self.error {
                        ui.colored_label(ui.visuals().error_fg_color, error);
                    }
                });
            });
        action.close |= modal.should_close();
        action
    }

    fn editor_panel(&mut self, ui: &mut Ui, width: f32, height: f32, size: Size) {
        egui::ScrollArea::vertical()
            .id_salt("fill controls")
            .max_height(height)
            .show(ui, |ui| {
                self.controls(ui, width, size);
            });
    }

    fn controls(&mut self, ui: &mut Ui, width: f32, size: Size) {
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
        let Some((appearance, operand)) = selected(&mut self.draft, &self.operand, size.into())
        else {
            ui.label("Select an operand to edit it.");
            return;
        };
        let line_width = operand
            .as_ref()
            .map_or(self.line_width, |o| o.outline.width);
        if let Some(operand) = operand {
            operand.controls(ui, !appearance.has_geometry());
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
            let previous = self.line;
            if !self.path {
                ui.selectable_value(&mut self.line, false, "Fill");
            }
            ui.selectable_value(&mut self.line, true, "Line");
            if self.line != previous {
                self.layer = 0;
            }
        });
        if self.line && self.operand.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for p in e6_editor::animation::ink::PRESETS {
                    use crate::icons::Icon;
                    let icon = match p.id {
                        "fire" => Icon::Flame,
                        "glow" => Icon::Glow,
                        "neon" => Icon::Pulse,
                        "electric" => Icon::Bolt,
                        _ => Icon::Effects,
                    };
                    if super::chrome::glyph(ui, icon, p.name, false, 34.).clicked() {
                        self.layer = appearance.line_layers.len();
                        appearance.halo = Some(p.radius);
                        appearance.line_layers.push(ShaderLayer {
                            name: p.name.into(),
                            source: p.source.into(),
                            blend: if self.layer == 0 {
                                Blend::Replace
                            } else {
                                Blend::Over
                            },
                            opacity: 1.,
                            enabled: true,
                            start_ms: 0,
                            end_ms: 10000,
                        });
                        self.error = None;
                    }
                }
            });
            if !appearance.line_layers.is_empty() {
                ui.horizontal(|ui| {
                    let mut r = appearance.halo.unwrap_or(0.);
                    if ui
                        .add(
                            egui::DragValue::new(&mut r)
                                .prefix("Reach ")
                                .suffix(" px")
                                .range(0.0..=512.0),
                        )
                        .changed()
                    {
                        appearance.halo = (r > 0.).then_some(r);
                    }
                    ui.weak("input.a fades from the stroke to its edge");
                });
            }
        }
        if self.line && line_width == 0. && appearance.halo.is_none() {
            ui.label(if self.operand.is_empty() {
                "Set a width in Line style to see line paint."
            } else {
                "Increase the operand outline width to see line paint."
            });
            if appearance.line_layers.is_empty() {
                return;
            }
        }
        let layers = if self.line {
            &mut appearance.line_layers
        } else {
            &mut appearance.layers
        };
        ui.horizontal(|ui| {
            if ui.button("+ Gradient").clicked() {
                self.layer = layers.len();
                layers.push(ShaderLayer {
                    name: "Gradient".into(),
                    source: Gradient::default().source(),
                    blend: Blend::Replace,
                    opacity: 1.,
                    enabled: true,
                    start_ms: 0,
                    end_ms: 10000,
                });
                self.error = None;
            }
            ui.menu_button("+ Shader", |ui| {
                let mut add = |ui: &mut Ui, name: &str, source: &str| {
                    if ui.button(name).clicked() {
                        let blend = if layers.is_empty() && appearance.compound.is_none() {
                            Blend::Replace
                        } else {
                            Blend::Over
                        };
                        self.layer = layers.len();
                        layers.push(ShaderLayer {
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
        if layers.is_empty() {
            ui.weak("Add a gradient or shader to this stack.");
            return;
        }
        self.layer = self.layer.min(layers.len() - 1);
        for (index, layer) in layers.iter_mut().enumerate() {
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
                layers.swap(at, at - 1);
                self.layer -= 1;
            }
            if ui
                .add_enabled(at + 1 < layers.len(), egui::Button::new("Move down"))
                .clicked()
            {
                layers.swap(self.layer, self.layer + 1);
                self.layer += 1;
            }
            if ui.button("Remove shader").clicked() {
                layers.remove(self.layer);
            }
        });
        let Some(layer) = layers.get_mut(self.layer) else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            ui.label("Name");
            ui.add(
                egui::TextEdit::singleline(&mut layer.name)
                    .desired_width(140.)
                    .char_limit(96),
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
        if let Some(mut ramp) = Gradient::read(&layer.source) {
            let previous = ramp;
            ui.horizontal_wrapped(|ui| {
                for (value, label) in [
                    (Direction::Across, "Across"),
                    (Direction::Down, "Down"),
                    (Direction::Diagonal, "Diagonal"),
                    (Direction::Radial, "Radial"),
                ] {
                    ui.selectable_value(&mut ramp.direction, value, label);
                }
            });
            for (label, color) in [("From", &mut ramp.from), ("To", &mut ramp.to)] {
                ui.push_id(label, |ui| {
                    ui.strong(label);
                    if let Some(c) = super::diagram::custom_color(ui, *color) {
                        *color = c;
                    }
                });
            }
            if ui.button("Convert to shader").clicked() {
                layer.source = ramp.shader();
            } else if ramp != previous {
                layer.source = ramp.source();
            }
            return;
        }
        ui.push_id((&self.operand, self.line, self.layer), |ui| {
            if script_editor(ui, &mut layer.source, &[], None, width - 16., 8).changed() {
                self.error = None;
            }
        });
    }

    fn preview(
        &mut self,
        ui: &mut Ui,
        width: f32,
        rehearsal: bool,
        sample: &impl Fn(&Appearance, u32) -> Result<(Element, u32), String>,
    ) {
        ui.set_width(width);
        let mut prepared = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong("Preview");
            if rehearsal {
                let sampled = sample(&self.draft, 0);
                if let Ok((_, ms)) = &sampled {
                    ui.monospace(format!("{ms} ms"));
                }
                prepared = Some(sampled);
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
        let (element, time) = match prepared.unwrap_or_else(|| sample(&self.draft, self.preview_ms))
        {
            Ok(prepared) => prepared,
            Err(message) => {
                ui.colored_label(ui.visuals().error_fg_color, message);
                return;
            }
        };
        match self.cache.layers(std::slice::from_ref(&element), time, 192) {
            Ok(layers) => {
                let Some(preview_bounds) = layers
                    .iter()
                    .filter_map(|e| e6_scene::Aabb::from_points(&e.rotated_corners()))
                    .reduce(e6_scene::Aabb::union)
                else {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        "The preview has invalid bounds",
                    );
                    return;
                };
                let size = preview_bounds.size();
                let k =
                    ((rect.width() - 20.) / size.width).min((rect.height() - 20.) / size.height);
                let center = preview_bounds.center();
                for layer in layers.iter() {
                    preview_element(&painter, layer, k, &|p| {
                        rect.center() + vec2(p.x - center.x, p.y - center.y) * k
                    });
                }
            }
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
    name: &'a mut String,
    form: &'a mut Form,
    color: &'a mut u32,
    fill_style: &'a mut FillStyle,
    hatch_light: &'a mut Option<bool>,
    outline: &'a mut Outline,
    paint: &'a mut bool,
    transform: &'a mut Transform,
    parent: Basis,
}

impl OperandFields<'_> {
    fn controls(self, ui: &mut Ui, primitive: bool) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Operand");
            ui.add(
                egui::TextEdit::singleline(self.name)
                    .desired_width(130.)
                    .char_limit(128),
            );
            if primitive {
                egui::ComboBox::from_id_salt("operand form")
                    .selected_text(format!("{:?}", self.form))
                    .show_ui(ui, |ui| {
                        for (form, label) in Form::ALL {
                            ui.selectable_value(self.form, form, label);
                        }
                    });
            }
            ui.checkbox(self.paint, "Show operand paint");
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Fill");
            color_edit(ui, self.color);
            egui::ComboBox::from_id_salt("operand fill style")
                .selected_text(format!("{:?}", self.fill_style))
                .show_ui(ui, |ui| {
                    for (style, name) in FillStyle::ALL {
                        ui.selectable_value(self.fill_style, style, name);
                    }
                });
            if matches!(self.fill_style, FillStyle::Hatch | FillStyle::Crosshatch) {
                let name = match *self.hatch_light {
                    None => "Auto ink",
                    Some(true) => "Light ink",
                    Some(false) => "Dark ink",
                };
                egui::ComboBox::from_id_salt("operand hatch ink")
                    .selected_text(name)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(self.hatch_light, None, "Auto ink");
                        ui.selectable_value(self.hatch_light, Some(true), "Light ink");
                        ui.selectable_value(self.hatch_light, Some(false), "Dark ink");
                    });
            }
            ui.label("Outline");
            color_edit(ui, &mut self.outline.color);
            let size = self.parent.compose(*self.transform).size();
            let side = size.width.min(size.height);
            let mut width = self.outline.width * side;
            if ui
                .add(
                    egui::DragValue::new(&mut width)
                        .range(0. ..=1024.)
                        .clamp_existing_to_range(false)
                        .suffix(" px"),
                )
                .changed()
            {
                self.outline.width = width / side;
            }
        });
        if self.outline.width > 0. {
            super::diagram::pattern_options(ui, &mut self.outline.pattern);
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Position");
            for (value, label) in [
                (&mut self.transform.origin.x, "X "),
                (&mut self.transform.origin.y, "Y "),
            ] {
                ui.add(
                    egui::DragValue::new(value)
                        .speed(0.005)
                        .range(-4.0..=4.0)
                        .clamp_existing_to_range(false)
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
                            .range(0.000001..=4.0)
                            .clamp_existing_to_range(false)
                            .prefix(label),
                    )
                    .changed()
                    && old > 0.
                {
                    *axis = Point::new(axis.x * length / old, axis.y * length / old);
                }
            }
            let old = self.transform.angle(self.parent).to_degrees();
            let mut angle = old;
            if ui
                .add(
                    egui::DragValue::new(&mut angle)
                        .speed(0.5)
                        .range(-360. ..=360.)
                        .suffix("°"),
                )
                .changed()
            {
                self.transform.turn(self.parent, (angle - old).to_radians());
            }
        });
    }
}

fn color_edit(ui: &mut Ui, argb: &mut u32) {
    let [a, r, g, b] = argb.to_be_bytes();
    let mut color = Color32::from_rgba_unmultiplied(r, g, b, a);
    if ui.color_edit_button_srgba(&mut color).changed() {
        let [r, g, b, a] = color.to_srgba_unmultiplied();
        *argb = u32::from_be_bytes([a, r, g, b]);
    }
}

fn selected<'a>(
    appearance: &'a mut Appearance,
    path: &[usize],
    parent: Basis,
) -> Option<(&'a mut Appearance, Option<OperandFields<'a>>)> {
    let Some((&index, rest)) = path.split_first() else {
        return Some((appearance, None));
    };
    let operand = appearance.compound.as_mut()?.operands.get_mut(index)?;
    if rest.is_empty() {
        Some((
            &mut operand.appearance,
            Some(OperandFields {
                name: &mut operand.name,
                form: &mut operand.form,
                color: &mut operand.color,
                fill_style: &mut operand.fill_style,
                hatch_light: &mut operand.hatch_light,
                outline: &mut operand.outline,
                paint: &mut operand.paint,
                transform: &mut operand.transform,
                parent,
            }),
        ))
    } else {
        selected(
            &mut operand.appearance,
            rest,
            parent.compose(operand.transform),
        )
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
