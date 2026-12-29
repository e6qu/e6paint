//! Live previews use the insertion geometry, including the selected palette.
use super::{
    chrome::{ACCENT, glyph, rgb, surface},
    icons::Icon,
    *,
};
use e6_editor::catalog::{Preset, Scheme};
use e6_scene::{Aabb, Point, geom::rotate_about};
use egui::{Align2, Color32, Context, FontId, Rect, Sense, Stroke, Ui, vec2};

/// Cut at every vertex so edges cannot change order within a band.
/// Paired crossings fill concave paths and leave interior rings clear.
pub(crate) fn contour_mesh(
    e: &Element,
    project: impl Fn(Point) -> egui::Pos2,
    fill: Color32,
) -> egui::Mesh {
    let mut mesh = egui::Mesh::default();
    for part in e.contours() {
        let mut ys = part.iter().flatten().map(|p| p.y).collect::<Vec<_>>();
        ys.sort_unstable_by(f32::total_cmp);
        ys.dedup();
        let edges = part
            .iter()
            .flat_map(|r| r.iter().zip(r.iter().cycle().skip(1)))
            .filter(|(a, b)| a.y != b.y)
            .collect::<Vec<_>>();
        let mut spans = Vec::new();
        for band in ys.windows(2) {
            let (top, bottom) = (band[0], band[1]);
            spans.clear();
            for &(a, b) in &edges {
                if a.y.min(b.y) > top || a.y.max(b.y) < bottom {
                    continue;
                }
                let x = |y| a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y));
                spans.push([x(top), x(bottom)]);
            }
            spans.sort_unstable_by(|a, b| (a[0] + a[1]).total_cmp(&(b[0] + b[1])));
            for pair in spans.as_chunks::<2>().0 {
                let base = mesh.vertices.len() as u32;
                for (x, y) in [
                    (pair[0][0], top),
                    (pair[1][0], top),
                    (pair[1][1], bottom),
                    (pair[0][1], bottom),
                ] {
                    mesh.colored_vertex(project(e.contour_point(Point::new(x, y))), fill);
                }
                mesh.add_triangle(base, base + 1, base + 2);
                mesh.add_triangle(base, base + 2, base + 3);
            }
        }
    }
    mesh
}

struct Cover {
    layout: e6_editor::catalog::Layout,
    pages: Vec<(Aabb, Option<e6_editor::animation::Timeline>)>,
}

impl Cover {
    fn new(t: Preset, scheme: Scheme) -> Result<Self, String> {
        let layout = t.build(scheme);
        let mut pages = vec![];
        for frame in layout
            .elements
            .iter()
            .filter(|e| e6_editor::catalog::story_key(e).is_some())
        {
            let clip = if frame.script.is_empty() {
                None
            } else {
                Some(e6_editor::animation::compile(&frame.script)?)
            };
            pages.push((frame.bounds, clip));
        }
        Ok(Self { layout, pages })
    }
}

// Scrub under the pointer without starting another clock or touching the board.
fn preview(ui: &Ui, r: Rect, t: Preset, scheme: Scheme, scrub: Option<f32>) -> usize {
    if !ui.is_rect_visible(r) {
        return 0;
    }
    let key = egui::Id::unique("template preview").with((t.title(), scheme.name()));
    let data = ui.ctx().data_mut(|cache| {
        cache
            .get_temp_mut_or_insert_with(key, || std::sync::Arc::new(Cover::new(t, scheme)))
            .clone()
    });
    let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let cover = match data.as_ref() {
        Ok(c) => c,
        Err(e) => {
            painter.text(
                r.center(),
                Align2::CENTER_CENTER,
                e,
                FontId::proportional(12.),
                ui.visuals().error_fg_color,
            );
            return 0;
        }
    };
    let count = cover.pages.len();
    let at = scrub.unwrap_or(0.) * count as f32;
    let page = (at as usize).min(count.saturating_sub(1));
    let current = cover.pages.get(page);
    let bounds = current.map_or_else(
        || Aabb::from_min_size(Point::ZERO, cover.layout.size),
        |p| p.0,
    );
    let sample = current.and_then(|(_, clip)| clip.as_ref()).map(|clip| {
        let fraction = if scrub.is_some() {
            at - page as f32
        } else if matches!(t, Preset::LaunchSequence | Preset::Planets) || clip.mode.recursive() {
            0.
        } else {
            1.
        };
        let ms = (fraction * clip.duration() as f32) as u32;
        (clip, ms)
    });
    paint_stage(ui, key, r, bounds, &cover.layout.elements, sample);
    if let Some(frac) = scrub
        && count > 0
    {
        let size = bounds.size();
        let k = (r.width() / size.width).min(r.height() / size.height);
        let crop = Rect::from_center_size(r.center(), vec2(size.width, size.height) * k);
        painter.rect_filled(
            Rect::from_min_size(
                crop.left_bottom() - vec2(0., 3.),
                vec2(frac * crop.width(), 3.),
            ),
            0.,
            ACCENT,
        );
    }
    count
}

pub(super) fn paint_stage(
    ui: &Ui,
    key: egui::Id,
    r: Rect,
    bounds: Aabb,
    elements: &[Element],
    current: Option<(&e6_editor::animation::Timeline, u32)>,
) {
    let painter = ui.painter();
    let size = bounds.size();
    let scale = (r.width() / size.width).min(r.height() / size.height);
    let center = bounds.center();
    let crop = Rect::from_center_size(r.center(), vec2(size.width, size.height) * scale);
    let painter = painter.with_clip_rect(crop.intersect(painter.clip_rect()));
    let mut sample = std::borrow::Cow::Borrowed(elements);
    let mut camera = e6_editor::animation::Key::ZERO;
    if let Some((clip, ms)) = current {
        let mut objects = sample
            .iter()
            .filter(|e| bounds.contains(e.bounds.center()))
            .cloned()
            .collect::<Vec<_>>();
        if let Err(message) = sample_preview(ui, key, clip, ms, bounds, &mut objects) {
            painter.text(
                r.center(),
                Align2::CENTER_CENTER,
                message,
                FontId::proportional(12.),
                ui.visuals().error_fg_color,
            );
            return;
        }
        sample = std::borrow::Cow::Owned(objects);
        camera = clip.camera(ms);
    }
    let fill_id = key.with("fill previews");
    let mut fills = ui
        .data_mut(|d| d.remove_temp::<e6_editor::animation::FillCache>(fill_id))
        .unwrap_or_default();
    let ms = current.map_or(0, |(_, ms)| ms);
    let sample = match fills.layers(&sample, ms, 192) {
        Ok(display) => display,
        Err(message) => {
            painter.text(
                r.center(),
                Align2::CENTER_CENTER,
                message,
                FontId::proportional(12.),
                ui.visuals().error_fg_color,
            );
            return;
        }
    };
    ui.data_mut(|d| d.insert_temp(fill_id, fills));
    let zoom = scale * camera.scale;
    let px = |p: Point| {
        let v = vec2(
            p.x - center.x - camera.offset.x * size.width,
            p.y - center.y - camera.offset.y * size.height,
        ) * zoom;
        r.center() + egui::emath::Rot2::from_angle(camera.turn.to_radians()) * v
    };
    for e in sample.iter() {
        preview_element(&painter, e, zoom, &px);
    }
    if let Some((clip, _)) = current
        && let Some(portal) = clip.portal(bounds)
    {
        let zoom_ratio = portal.size().width / size.width;
        for depth in 1..=3 {
            let k = zoom_ratio.powi(depth);
            let origin = portal.center();
            for e in sample.iter() {
                preview_element(&painter, e, zoom * k, &|p| {
                    px(Point::new(
                        origin.x + (p.x - center.x) * k,
                        origin.y + (p.y - center.y) * k,
                    ))
                });
            }
        }
    }
}

/// Draw the sampled, unrotated scene with the inverse camera footprint.
/// No extra clock or hit target competes with the presentation.
pub fn scene_inset(
    ctx: &Context,
    stage: Aabb,
    elements: Result<&[Element], &str>,
    corners: [Point; 4],
    dark: bool,
) {
    draw_inset(ctx, ctx.content_rect(), stage, elements, corners, dark)
}

pub fn inset_in(
    ctx: &Context,
    view: Rect,
    stage: Aabb,
    elements: &[e6_scene::Element],
    corners: [Point; 4],
) {
    draw_inset(ctx, view, stage, Ok(elements), corners, false)
}

fn draw_inset(
    ctx: &Context,
    view: Rect,
    stage: Aabb,
    elements: Result<&[Element], &str>,
    corners: [Point; 4],
    dark: bool,
) {
    let size = stage.size();
    let w = if view.width() < 680. {
        110.
    } else {
        (view.width() * 0.19).min(255.)
    };
    let k = (w / size.width).min(view.height() * 0.23 / size.height);
    let offset = if view.width() < 1050. { 72. } else { 18. };
    let rect = Align2::RIGHT_TOP.anchor_size(
        view.right_top() + vec2(-18., offset),
        vec2(size.width * k, size.height * k),
    );
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Middle,
        egui::Id::unique("scene inset"),
    ));
    painter.rect_filled(rect.expand(4.), 5., Color32::from_black_alpha(202));
    let [r, g, b] = e6_render::paper(dark);
    painter.rect_filled(rect, 1., Color32::from_rgb(r, g, b));
    let px = |p: Point| rect.min + vec2(p.x - stage.min.x, p.y - stage.min.y) * k;
    let cropped = painter.with_clip_rect(rect);
    let elements = match elements {
        Ok(elements) => elements,
        Err(message) => {
            let ink = ctx.global_style().visuals.error_fg_color;
            let text = cropped.layout(
                message.to_owned(),
                FontId::proportional(12.),
                ink,
                rect.width() - 12.,
            );
            cropped.galley(rect.min + vec2(6., 6.), text, ink);
            return;
        }
    };
    for e in elements {
        preview_element(&cropped, e, k, &px);
    }
    let footprint = corners.map(px);
    for (width, ink) in [
        (3.5, Color32::from_black_alpha(150)),
        (1.7, Color32::from_rgb(255, 195, 66)),
    ] {
        cropped.add(egui::Shape::closed_line(
            footprint.to_vec(),
            Stroke::new(width, ink),
        ));
    }
}

pub(super) fn shaded_preview(
    polygon: &[Point],
    b: Aabb,
    style: e6_render::lighting::Ramp,
    project: &dyn Fn(Point) -> egui::Pos2,
) -> egui::Mesh {
    use e6_render::lighting::Axis;
    let mut mesh = egui::Mesh::default();
    let center = b.center();
    if style.axis == Axis::Radius {
        for ring in style.stops.windows(2) {
            for i in 0..polygon.len() {
                let n = mesh.vertices.len() as u32;
                for &(k, c) in ring {
                    for p in [polygon[i], polygon[(i + 1) % polygon.len()]] {
                        mesh.colored_vertex(
                            project(Point::new(
                                center.x + (p.x - center.x) * k,
                                center.y + (p.y - center.y) * k,
                            )),
                            rgb(c),
                        );
                    }
                }
                mesh.add_triangle(n, n + 1, n + 2);
                mesh.add_triangle(n + 1, n + 3, n + 2);
            }
        }
        return mesh;
    }
    let at = |p: Point| {
        if style.axis == Axis::Across {
            (p.x - b.min.x) / b.size().width
        } else {
            (p.y - b.min.y) / b.size().height
        }
    };
    // Cut the convex path at every stop before interpolating vertex colors.
    for pair in style.stops.windows(2) {
        let mut points = polygon.to_vec();
        for (t, dir) in [(pair[0].0, 1.), (pair[1].0, -1.)] {
            let mut section = vec![];
            for i in 0..points.len() {
                let (p, q) = (points[i], points[(i + 1) % points.len()]);
                let (u, v) = ((at(p) - t) * dir, (at(q) - t) * dir);
                if u >= 0. {
                    section.push(p);
                }
                if (u >= 0.) != (v >= 0.) {
                    let f = u / (u - v);
                    section.push(Point::new(p.x + (q.x - p.x) * f, p.y + (q.y - p.y) * f));
                }
            }
            points = section;
        }
        let start = mesh.vertices.len() as u32;
        for (i, p) in points.into_iter().enumerate() {
            let f = ((at(p) - pair[0].0) / (pair[1].0 - pair[0].0)).clamp(0., 1.);
            mesh.colored_vertex(project(p), rgb(pair[0].1).lerp_to_gamma(rgb(pair[1].1), f));
            if i >= 2 {
                mesh.add_triangle(start, start + i as u32 - 1, start + i as u32);
            }
        }
    }
    mesh
}

pub(super) fn sample_preview(
    ui: &Ui,
    key: egui::Id,
    clip: &e6_editor::animation::Timeline,
    ms: u32,
    bounds: Aabb,
    elements: &mut [Element],
) -> Result<(), String> {
    let nodes = elements
        .iter()
        .any(|e| e.diagram.anchors != [None; 2])
        .then(|| {
            elements
                .iter()
                .filter(|e| e.is_node())
                .map(|e| e.id)
                .collect::<std::collections::BTreeSet<_>>()
        });
    if clip.has_shaders() {
        let id = key.with("shader samples");
        let mut cache = ui
            .data_mut(|d| d.get_temp::<e6_editor::animation::ShaderCache>(id))
            .unwrap_or_default();
        clip.transform_cached(ms, bounds, elements, &mut cache, 192)?;
        ui.data_mut(|d| d.insert_temp(id, cache));
    } else {
        clip.transform(ms, bounds, elements)?;
    }
    if let Some(nodes) = nodes {
        e6_scene::diagram::resolve_connector_ports(elements, None, |e| nodes.contains(&e.id));
    }
    Ok(())
}

pub(super) fn preview_image(
    painter: &egui::Painter,
    e: &Element,
    project: &dyn Fn(Point) -> egui::Pos2,
) -> bool {
    let Some(asset) = &e.image else {
        return false;
    };
    if e.kind != ElementKind::Image || !asset.encoded.is_empty() {
        return false;
    }
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [asset.width as usize, asset.height as usize],
        &asset.rgba,
    );
    let tex = painter
        .ctx()
        .load_texture("Fragment preview", image, egui::TextureOptions::LINEAR);
    let mut mesh = egui::Mesh::with_texture(tex.id());
    let b = e.bounds;
    let corners = [
        b.min,
        Point::new(b.max.x, b.min.y),
        Point::new(b.min.x, b.max.y),
        b.max,
    ];
    let uv = Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.));
    mesh.add_rect_with_uv(uv, uv, Color32::WHITE);
    for (v, q) in mesh.vertices.iter_mut().zip(corners) {
        v.pos = project(rotate_about(e.reflect_local(q), b.center(), e.rotation));
    }
    painter.add(mesh);
    true
}

pub(super) fn preview_element(
    painter: &egui::Painter,
    e: &Element,
    scale: f32,
    px: &dyn Fn(Point) -> egui::Pos2,
) {
    if !e.paints_on_canvas() {
        return;
    }

    if preview_image(painter, e, px) {
        return;
    }
    let b = e.bounds;
    let project = |p| px(rotate_about(e.reflect_local(p), b.center(), e.rotation));
    let area = Rect::from_points(&e.rotated_corners().map(px));
    if area.width().max(area.height()) < 0.6 {
        return;
    }
    if matches!(e.kind, ElementKind::Stroke | ElementKind::Connector) {
        painter.add(egui::Shape::line(
            e.path().iter().copied().map(project).collect(),
            Stroke::new(1., rgb(e.stroke_color)),
        ));
        return;
    }
    if e.kind == ElementKind::Sticky {
        e6_render::sticky::paint(
            e,
            area.width().min(area.height()) >= 72.,
            |points, color| {
                painter.add(egui::Shape::convex_polygon(
                    points.iter().copied().map(project).collect(),
                    rgb(color),
                    Stroke::NONE,
                ));
            },
        );
    } else if !e.contours().is_empty() {
        if e.color >> 24 != 0 {
            painter.add(contour_mesh(e, project, rgb(e.color)));
        }
        if e.stroke_width > 0. {
            for ring in e.contours().iter().flatten() {
                let points = ring.iter().map(|p| project(e.contour_point(*p))).collect();
                painter.add(crate::contour::stroke_mesh(
                    points,
                    Stroke::new(0.65, rgb(e.stroke_color)),
                    painter.pixels_per_point().recip(),
                ));
            }
        }
    } else if e.kind != ElementKind::Text
        && (e.color >> 24 > 0 || e.stroke_width > 0. && e.stroke_color >> 24 > 0)
    {
        let polygon = e.diagram.form.polygon(b);
        let fill = if let Some(ramp) = e6_render::lighting::ramp(e) {
            painter.add(shaded_preview(&polygon, b, ramp, &project));
            if e.stroke_width == 0. && e.text.is_empty() {
                return;
            }
            Color32::TRANSPARENT
        } else {
            rgb(e.color)
        };
        let points = polygon.into_iter().map(project).collect();
        let stroke = if e.stroke_width > 0. {
            Stroke::new(0.65, rgb(e.stroke_color))
        } else {
            Stroke::NONE
        };
        painter.add(egui::Shape::convex_polygon(points, fill, stroke));
    }
    if e.text.is_empty() || e.kind == ElementKind::Frame || area.width() < 5. {
        return;
    }
    let size = e.font_size * scale;
    let ink = rgb(e
        .diagram
        .label_color
        .unwrap_or(if e.kind == ElementKind::Text {
            e.color
        } else {
            0xff23253a
        }));
    if size >= 5.
        && size * e.text.chars().count() as f32 * 0.56 < area.width()
        && !e.text.contains('\n')
    {
        painter
            .with_clip_rect(area.intersect(painter.clip_rect()))
            .text(
                area.center(),
                Align2::CENTER_CENTER,
                &e.text,
                FontId::proportional(size),
                ink,
            );
    } else if size >= 1. {
        let w = (size * e.text.chars().count() as f32 * 0.42).min(area.width() * 0.72);
        painter.rect_filled(
            Rect::from_center_size(area.center(), vec2(w, size * 0.65)),
            1.,
            ink.gamma_multiply(0.66),
        );
    }
}

fn action(ui: &Ui, r: Rect, label: &str) -> egui::Response {
    let response = ui.interact(r, ui.scope_id().with(label), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn tile(ui: &mut Ui, width: f32, t: Preset, scheme: Scheme, reduced: bool, cmd: &mut HudCommand) {
    let h = width * 0.51;
    let (r, _) = ui.allocate_exact_size(vec2(width, h + 40.), Sense::hover());
    let image = Rect::from_min_size(r.min, vec2(width, h));
    let caption = Rect::from_min_max(image.left_bottom(), r.max);
    let story = matches!(t.category(), "Presentations" | "Animation" | "Scenes");
    let touch = ui.ctx().input(|i| i.has_touch_screen());
    let play = Rect::from_center_size(
        caption.right_center() - vec2(20., 0.),
        egui::Vec2::splat(if touch { 40. } else { 32. }),
    );
    let pick = action(ui, image, t.title()).on_hover_text(t.description());
    let name = action(
        ui,
        Rect::from_min_max(
            caption.min,
            caption.max - vec2(if story { 40. } else { 0. }, 0.),
        ),
        &format!("Insert {}", t.title()),
    );
    let hovered = pick.hovered() || name.hovered() || pick.has_focus();
    let border = if hovered {
        Stroke::new(2., ACCENT)
    } else {
        ui.visuals().widgets.noninteractive.bg_stroke
    };
    ui.painter()
        .rect_filled(image, 9., ui.visuals().faint_bg_color);
    let scrub = if story && !touch && !reduced && pick.hovered() {
        pick.hover_pos()
            .map(|pos| ((pos.x - image.left()) / image.width()).clamp(0., 1.))
    } else {
        None
    };
    let count = preview(ui, image.shrink(3.), t, scheme, scrub);
    ui.painter()
        .rect_stroke(r, 9., border, egui::StrokeKind::Inside);
    let title = ui.painter().text(
        caption.left_center() + vec2(11., 0.),
        Align2::LEFT_CENTER,
        t.title(),
        FontId::proportional(14.),
        ui.visuals().strong_text_color(),
    );
    if story && count > 0 && play.left() - title.right() > 62. {
        ui.painter().text(
            play.left_center() - vec2(9., 0.),
            Align2::RIGHT_CENTER,
            "Edit copy",
            FontId::proportional(11.),
            ui.visuals().weak_text_color(),
        );
    }
    if pick.clicked() || name.clicked() {
        *cmd = HudCommand::UseTemplate {
            template: t,
            scheme,
            present: false,
        };
    }
    if story {
        let start =
            action(ui, play, &format!("Play {}", t.title())).on_hover_text("Insert and present");
        let active = start.hovered() || start.has_focus();
        ui.painter().circle_filled(
            play.center(),
            14.,
            if active {
                ACCENT
            } else {
                Color32::from_rgb(233, 231, 255)
            },
        );
        icons::paint(
            ui.painter(),
            play.shrink(6.),
            Icon::Play,
            if active { Color32::WHITE } else { ACCENT },
        );
        if start.clicked() {
            *cmd = HudCommand::UseTemplate {
                template: t,
                scheme,
                present: true,
            };
        }
    }
}

impl Chrome {
    pub(super) fn showcase(&mut self, ui: &mut Ui, compact: bool) {
        ui.horizontal(|ui| {
            if glyph(ui, Icon::Templates, "Browse all templates", false, 34.).clicked() {
                self.panel = Some(DrawerTab::Library);
            }
            for t in [
                Preset::Retrospective,
                Preset::Bpmn,
                Preset::UltraZoom,
                Preset::InfiniteArt,
            ]
            .into_iter()
            .take(if compact { 3 } else { 4 })
            {
                let (r, _) = ui.allocate_exact_size(vec2(49., 32.), Sense::hover());
                let a = action(ui, r, &format!("Browse {}", t.title()))
                    .on_hover_text(format!("{} · Browse templates", t.title()));
                preview(ui, r.shrink(1.), t, self.scheme, None);
                if a.hovered() {
                    ui.painter().rect_stroke(
                        r,
                        4.,
                        Stroke::new(1., ACCENT),
                        egui::StrokeKind::Outside,
                    );
                }
                if a.clicked() {
                    self.category = t.category();
                    self.panel = Some(DrawerTab::Library);
                }
            }
        });
    }

    fn template_field(&mut self, ui: &mut Ui, width: f32) -> bool {
        let id = egui::Id::unique("template search");
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let enter = ui.memory(|m| m.has_focus(id)) && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if !self.template_search.is_empty()
            && glyph(ui, Icon::Close, "Clear filter", false, 26.).clicked()
        {
            self.template_search.clear();
            ui.memory_mut(|m| m.request_focus(id));
        }
        let clear = !self.template_search.is_empty();
        let fill = ui.visuals().widgets.inactive.weak_bg_fill;
        egui::Frame::new()
            .fill(fill)
            .corner_radius(8.)
            .inner_margin(2)
            .show(ui, |ui| {
                ui.allocate_ui_with_layout(
                    vec2(width - if clear { 30. } else { 0. }, 26.),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 2.;
                        if glyph(
                            ui,
                            Icon::Search,
                            "Find a template   Ctrl / Cmd + F",
                            false,
                            26.,
                        )
                        .clicked()
                        {
                            ui.memory_mut(|m| m.request_focus(id));
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.template_search)
                                .id(id)
                                .frame(egui::Frame::NONE)
                                .desired_width(width - if clear { 60. } else { 30. })
                                .hint_text("Find a template"),
                        )
                        .on_hover_text("Enter to insert the first match · Shift+Enter to present");
                    },
                );
            });
        enter
    }

    pub(super) fn gallery(&mut self, ctx: &Context, cmd: &mut HudCommand, account_space: f32) {
        let size = ctx.content_rect().size();
        let width = (size.x - 64.).clamp(210., 992.);
        let cols = ((width + 12.) / 202.).floor().clamp(1., 4.) as usize;
        let card = (width + 12.) / cols as f32 - 12.;
        let compact = width < 830.;
        let short = compact_landscape(size);
        let header_footer = if short {
            132.
        } else if compact {
            232.
        } else {
            186.
        };
        let height = (size.y - header_footer).max(100.).min(if cols == 4 {
            3. * (card * 0.51 + 40.) + 24.
        } else {
            size.y
        });
        // Keep the search target stationary as results shrink to one row.
        let top = ((size.y - height - header_footer) * 0.5).max(8.);
        let mut close = false;
        let id = egui::Id::unique("templates");
        let modal = egui::Modal::new(id)
            .area(egui::Modal::default_area(id).anchor(Align2::CENTER_TOP,vec2(0.,top)).default_size(vec2(width + 38., size.y)))
            .frame(surface(ctx, 18))
            .show(ctx, |ui| {
                ui.set_width(width);
                let mut submit = false;
                ui.horizontal(|ui| {
                    ui.heading("Templates");
                    if super::tutorial::button(ui) {
                        *cmd = HudCommand::Tutorial;
                    }
                    if crate::ai::button(ui).clicked() {
                        *cmd = HudCommand::Ai;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Keep Close clear of the hosted face when the gallery fills the viewport.
                        let inset = if top < 58. && size.x - width < 140. { account_space } else { 0. };
                        if inset > 0. {
                            ui.add_space(inset);
                        }
                        close = glyph(ui, Icon::Close, "Close templates", false, 30.).clicked();
                        if !compact || short {
                            submit = self.template_field(ui, (width - 271. - inset).min(260.));
                        }
                    });
                });
                if compact && !short {
                    ui.horizontal(|ui| {
                        submit = self.template_field(ui, width - 46.);
                    });
                }
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    let categories = e6_editor::catalog::CATEGORIES;
                    if self.category.is_empty() {
                        self.category = "All";
                    }
                    if compact {
                        egui::ComboBox::from_id_salt("gallery category")
                            .width((width - 144.).clamp(64., 155.))
                            .selected_text(self.category)
                            .show_ui(ui, |ui| {
                                for label in categories {
                                    ui.selectable_value(&mut self.category, label, label);
                                }
                            });
                    } else {
                        for label in categories {
                            ui.selectable_value(&mut self.category, label, label);
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = if compact { 2. } else { 6. };
                        for scheme in Scheme::ALL.into_iter().rev() {
                            let selected = scheme == self.scheme;
                            let swatch = scheme.palette();
                            let (r, _) = ui.allocate_exact_size(
                                vec2(if compact { 28. } else { 55. }, 32.),
                                Sense::hover(),
                            );
                            let choice = action(ui, r, scheme.name()).on_hover_text(scheme.name());
                            let p = ui.painter();
                            let strip = r.shrink2(vec2(3., 5.));
                            p.rect_filled(strip, 6., rgb(swatch.accent));
                            let radius = if compact { 3. } else { 5. };
                            for (i, color) in swatch.fills[..3].iter().enumerate() {
                                p.circle_filled(
                                    strip.center() + vec2((i as f32 - 1.) * radius * 1.7, 0.),
                                    radius,
                                    rgb(*color),
                                );
                            }
                            if selected || choice.hovered() || choice.has_focus() {
                                p.rect_stroke(
                                    r,
                                    8.,
                                    Stroke::new(
                                        2.,
                                        if selected {
                                            ui.visuals().strong_text_color()
                                        } else {
                                            ACCENT
                                        },
                                    ),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            if choice.clicked() {
                                self.scheme = scheme;
                            }
                        }
                        if !compact {
                            ui.label(self.scheme.name());
                        }
                    });
                });
                ui.add_space(12.);
                let items: Vec<_> = Preset::ALL
                    .into_iter()
                    .filter(|t| t.matches(&self.template_search))
                    .filter(|t| {
                        self.category.is_empty()
                            || self.category == "All"
                            || self.category == t.category()
                    })
                    .collect();
                if submit && let Some(&template) = items.first() {
                    *cmd = HudCommand::UseTemplate {
                        template,
                        scheme: self.scheme,
                        present: ui.input(|i| i.events.iter().any(|e| matches!(e,
                            egui::Event::Key { key: egui::Key::Enter, pressed:true, modifiers, .. } if modifiers.shift))),
                    };
                }
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .id_salt((self.category, !self.template_search.is_empty()))
                    .max_height(height)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(12., 12.);
                        if items.is_empty() {
                            ui.vertical_centered(|ui| {
                                ui.add_space(28.);
                                ui.strong("No matching templates");
                                if ui.button("Show all templates").clicked() {
                                    self.template_search.clear();
                                    self.category = "All";
                                }
                            });
                        }
                        for row in items.chunks(cols) {
                            ui.horizontal(|ui| {
                                for t in row {
                                    tile(ui, card, *t, self.scheme, self.reduced_motion,cmd);
                                }
                            });
                        }
                    });
                if short { return; }
                ui.add_space(10.);
                ui.horizontal_wrapped(|ui| {
                    if width >= 270. { ui.weak("Objects"); }
                    for (entry, icon, label) in [
                        (
                            LibraryEntry::Sticky,
                            Icon::Tool(Tool::Sticky),
                            "Sticky note",
                        ),
                        (LibraryEntry::Card, Icon::Tool(Tool::Rect), "Card"),
                        (LibraryEntry::Heading, Icon::Tool(Tool::Text), "Heading"),
                        (
                            LibraryEntry::Frame16x9,
                            Icon::Tool(Tool::Frame),
                            "Frame 16:9",
                        ),
                        (LibraryEntry::FlowTrio, Icon::Diagram, "Flow (A -> B)"),
                    ] {
                        if glyph(ui, icon, label, false, 30.).clicked() {
                            *cmd = HudCommand::Panel(PanelAction::Insert(entry));
                        }
                    }
                });
            });
        if close || modal.should_close() || !matches!(cmd, HudCommand::None) {
            self.panel = None;
            self.category = "";
            self.template_search.clear();
        }
    }
}
