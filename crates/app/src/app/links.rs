//! Only guide names, lesson numbers, catalog coordinates and document handles go into URLs. A history
//! entry also remembers the exact local copy, which is not part of a shared URL.
use super::*;
use e6_editor::catalog::{CATEGORIES, Preset, Scheme};
use e6_scene::CameraStep;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Guide(&'static str),
    Lesson(usize),
    Tutorial(Option<e6_ui::TutorialCategory>),
    Gallery(&'static str, Scheme),
    Welcome,
    Template(Preset, Scheme),
    Board,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Canvas,
    Element(u64),
    Slide(u64),
    Overview(u64),
}

#[derive(Clone, Copy, PartialEq)]
struct Pose {
    x: f32,
    y: f32,
    scale: f32,
    degrees: f32,
    shear: f32,
}

#[derive(Clone, Copy, PartialEq)]
struct Route {
    source: Source,
    target: Target,
    pose: Option<Pose>,
    time: Option<u32>,
}

fn scheme(name: &str) -> Result<Scheme, String> {
    Scheme::ALL
        .into_iter()
        .find(|s| s.name().eq_ignore_ascii_case(name))
        .ok_or_else(|| "Unknown template palette".into())
}

impl Route {
    fn parse(value: &str) -> Result<Self, String> {
        if value.len() > 320 {
            return Err("Board link is too long".into());
        }
        let parts: Vec<_> = value.trim_start_matches('#').split('/').collect();
        let (source, tail) = match parts.as_slice() {
            ["demo", "gallery", category, palette] => {
                let name = CATEGORIES
                    .into_iter()
                    .find(|s| s.eq_ignore_ascii_case(category))
                    .ok_or("Unknown template category")?;
                (Source::Gallery(name, scheme(palette)?), &[][..])
            }
            ["demo", "welcome", tail @ ..] => (Source::Welcome, tail),
            ["demo", name, palette, tail @ ..] => {
                let preset = Preset::ALL
                    .into_iter()
                    .find(|t| t.slug() == *name)
                    .ok_or("Unknown demo template")?;
                (Source::Template(preset, scheme(palette)?), tail)
            }
            ["board", tail @ ..] => (Source::Board, tail),
            _ => return Err("Unknown board link".into()),
        };
        let (target, tail) = match tail {
            [] => (Target::Canvas, &[][..]),
            [kind, id, rest @ ..] => {
                let n = id
                    .parse::<u64>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or("Invalid link number")?;
                let t = match *kind {
                    "element" => Target::Element(n),
                    "slide" => Target::Slide(n),
                    "overview" => Target::Overview(n),
                    _ => return Err("Unknown link destination".into()),
                };
                (t, rest)
            }
            _ => return Err("Incomplete board link".into()),
        };
        let (time, tail) = match tail {
            ["time", ms, rest @ ..] if matches!(target, Target::Slide(_)) => (
                Some(ms.parse::<u32>().map_err(|_| "Invalid playhead time")?),
                rest,
            ),
            _ => (None, tail),
        };
        let pose = match tail {
            [] => None,
            ["at", x, y, z, angle, rest @ ..] if matches!(target, Target::Slide(_)) => {
                let num = |n: &str| {
                    n.parse::<f32>()
                        .ok()
                        .filter(|v| v.is_finite() && v.abs() <= 100000.)
                        .ok_or("Invalid camera coordinates")
                };
                let scale = num(z)?;
                if scale <= 0. {
                    return Err("Invalid camera scale".into());
                }
                Some(Pose {
                    x: num(x)?,
                    y: num(y)?,
                    scale,
                    degrees: num(angle)?,
                    shear: match rest {
                        [] => 0.,
                        [n] if num(n)?.abs() <= 2. => num(n)?,
                        _ => return Err("Invalid camera shear".into()),
                    },
                })
            }
            _ => return Err("Invalid board link".into()),
        };
        Ok(Self {
            source,
            target,
            pose,
            time,
        })
    }

    fn fragment(&self) -> String {
        let mut path = match self.source {
            Source::Gallery(category, palette) => {
                format!("#demo/gallery/{category}/{}", palette.name()).to_ascii_lowercase()
            }
            Source::Template(t, palette) => {
                format!("#demo/{}/{}", t.slug(), palette.name().to_ascii_lowercase())
            }
            Source::Guide(path) => format!("#{path}"),
            Source::Lesson(n) => format!("#demo/lesson/{n}"),
            Source::Tutorial(category) => category.map_or_else(
                || "#demo/tutorial".into(),
                |category| format!("#demo/tutorial/{}", category.slug()),
            ),
            Source::Welcome => "#demo/welcome".into(),
            Source::Board => "#board".into(),
        };
        match self.target {
            Target::Canvas => {}
            Target::Element(n) => path.push_str(&format!("/element/{n}")),
            Target::Slide(n) => path.push_str(&format!("/slide/{n}")),
            Target::Overview(n) => path.push_str(&format!("/overview/{n}")),
        }
        if let Some(ms) = self.time {
            path.push_str(&format!("/time/{ms}"));
        }
        if let Some(p) = self.pose {
            path.push_str(&format!(
                "/at/{:.6}/{:.6}/{}/{:.3}",
                p.x, p.y, p.scale, p.degrees
            ));
            if p.shear != 0. {
                path.push_str(&format!("/{}", p.shear))
            }
        }
        path
    }
}

struct Example {
    source: Source,
    objects: Vec<ElementId>,
    frames: Vec<ElementId>,
    camera_steps: BTreeMap<ElementId, CameraStep>,
}

impl Example {
    fn new(source: Source, objects: Vec<ElementId>, frames: Vec<ElementId>) -> Self {
        // A portable link rebuilds the catalog example, so edits to the local
        // camera still need a pose even when they match the current slide's entry.
        let camera_steps = if let Source::Template(template, palette) = source {
            template
                .build(palette)
                .elements
                .into_iter()
                .filter(|e| e.kind == ElementKind::Frame)
                .zip(&frames)
                .filter_map(|(e, &id)| {
                    let mut step = e.button.last().copied().filter(|s| s.target == e.id)?;
                    step.target = id;
                    Some((id, step))
                })
                .collect()
        } else {
            BTreeMap::new()
        };
        Self {
            source,
            objects,
            frames,
            camera_steps,
        }
    }

    fn number(&self, id: ElementId, frame: bool) -> Option<u64> {
        let ids = if frame { &self.frames } else { &self.objects };
        ids.iter().position(|v| *v == id).map(|i| i as u64 + 1)
    }

    fn destination(&self, target: Target) -> Option<ElementId> {
        let nth =
            |ids: &[ElementId], n: u64| ids.get(usize::try_from(n.checked_sub(1)?).ok()?).copied();
        match target {
            Target::Canvas => self.frames.first().copied(),
            Target::Element(n) => nth(&self.objects, n),
            Target::Slide(n) | Target::Overview(n) => nth(&self.frames, n),
        }
    }
}

#[derive(Default)]
pub(super) struct Links {
    examples: BTreeMap<ElementId, Example>,
    pub(super) waiting_for_room: bool,
    last: Option<(Route, Option<ElementId>)>,
    disabled: bool,
    last_write: Option<Instant>,
}

impl Links {
    pub(super) fn register(
        &mut self,
        template: Preset,
        palette: Scheme,
        objects: Vec<ElementId>,
        frames: &[ElementId],
    ) {
        if let Some(root) = frames.first() {
            self.examples.insert(
                *root,
                Example::new(
                    Source::Template(template, palette),
                    objects,
                    frames.to_vec(),
                ),
            );
        }
    }

    pub(super) fn welcome(&mut self, doc: &BoardDoc, start: usize) {
        let all = doc.elements();
        let elements = &all[start..];
        if let Some(first) = elements.first() {
            self.examples.insert(
                first.id,
                Example::new(
                    Source::Welcome,
                    elements.iter().map(|e| e.id).collect(),
                    elements
                        .iter()
                        .filter(|e| e.kind == ElementKind::Frame)
                        .map(|e| e.id)
                        .collect(),
                ),
            );
        }
    }
}

#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
let changed = true;
let openCopy = copyInAddress();
addEventListener("popstate", () => {
    if (openCopy !== copyInAddress()) {
        location.reload();
        return;
    }
    changed = true;
});
addEventListener("hashchange", () => { changed = true; });
export function readAddress() {
    if (!changed) return;
    changed = false;
    if (!window.e6GuestScope) return location.hash;
    if (!location.hash.startsWith(window.e6GuestScope + "/")) return "";
    return '#' + location.hash.slice(window.e6GuestScope.length + 1);
}
export function copyInAddress() {
    return new URL(location.href).searchParams.get("draft") ?? undefined;
}
export function keepCopy() {
    const id = crypto.randomUUID();
    const url = new URL(location.href);
    url.searchParams.delete("demo");
    url.searchParams.set("draft", id);
    url.hash = "board";
    history.replaceState({...history.state, e6paint: {local: true}}, "", url);
    openCopy = id;
    return id;
}
export function localEntry() {
    return history.state?.e6paint?.local === true;
}
export function entryId() {
    return history.state?.e6paint?.id ?? "";
}
export function localMapping() {
    return history.state?.e6paint?.mapping;
}
export function writeAddress(hash,id,local,push,mapping) {
    const url = new URL(location.href);
    url.hash = window.e6GuestScope
        ? window.e6GuestScope + (hash ? "/" + hash.slice(1) : "")
        : hash;
    const state = {...history.state,e6paint:{id,local,mapping}};
    if (push) history.pushState(state,"",url);
    else history.replaceState(state,"",url);
}
"#)]
extern "C" {
    fn readAddress() -> Option<String>;
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=copyInAddress)]
    pub(super) fn copy_in_address() -> Option<String>;
    #[wasm_bindgen::prelude::wasm_bindgen(catch, js_name=keepCopy)]
    pub(super) fn keep_copy() -> Result<String, wasm_bindgen::JsValue>;
    fn entryId() -> String;
    fn localMapping() -> Option<String>;
    pub(super) fn localEntry() -> bool;
    #[wasm_bindgen::prelude::wasm_bindgen(catch)]
    fn writeAddress(
        hash: &str,
        id: &str,
        local: bool,
        push: bool,
        mapping: Option<String>,
    ) -> Result<(), wasm_bindgen::JsValue>;
}

impl BoardApi {
    fn link_destination(&self) -> Option<(Target, ElementId)> {
        if let Some(i) = self.present {
            let id = self.presentation_frames().get(i)?.id;
            return Some((
                if self.overview {
                    Target::Overview(id.raw())
                } else {
                    Target::Slide(id.raw())
                },
                id,
            ));
        }
        let id = self.selection.iter().next()?;
        (self.selection.len() == 1).then_some((Target::Element(id.raw()), id))
    }

    pub(super) fn document_fragment(&self) -> String {
        self.link_destination()
            .map_or_else(String::new, |(target, _)| {
                Route {
                    source: Source::Board,
                    target,
                    pose: self.link_pose(Source::Board),
                    time: self.link_time(),
                }
                .fragment()
            })
    }

    fn link_time(&self) -> Option<u32> {
        let a = self.animation.as_ref()?;
        if a.running() || !a.saved_slide || !self.preview_fills.is_empty() {
            return None;
        }
        Some(a.ms)
    }

    // Center and zoom are relative to the frame, so the same link fits a
    // different viewport or a template inserted at another world coordinate.
    fn link_pose(&self, source: Source) -> Option<Pose> {
        if self.overview
            || self.auto_play.is_some()
            || self
                .animation
                .as_ref()
                .is_some_and(|a| !a.inspecting || !a.saved_slide)
        {
            return None;
        }
        let index = self.present?;
        let frame = self.presentation_frames().get(index)?.clone();
        let bounds = frame.bounds;
        let fit = self.slide_camera(bounds, self.last_viewport);
        let step = self
            .links
            .examples
            .values()
            .find(|e| e.source == source && e.frames.contains(&frame.id))
            .map_or_else(
                || self.default_camera_step(index, &frame),
                |e| {
                    e.camera_steps
                        .get(&frame.id)
                        .copied()
                        .unwrap_or_else(|| CameraStep::fit(frame.id))
                },
            );
        let normal = self.camera_for_step(bounds, self.last_viewport, step);
        let (camera, angle, shear) = self
            .camera_tween
            .as_ref()
            .map_or((self.camera, self.angle, self.shear), |t| {
                (t.rebase.unwrap_or(t.to), t.to_angle, t.to_shear)
            });
        if self.animation.is_none()
            && (camera.origin.x - normal.origin.x).abs() * camera.zoom < 0.01
            && (camera.origin.y - normal.origin.y).abs() * camera.zoom < 0.01
            && (camera.zoom - normal.zoom).abs() < 0.00001
            && shear == 0.
            && (angle - step.rotation.to_radians()).abs() < 0.00001
        {
            return None;
        }
        let center = Point::new(
            self.last_viewport.width * 0.5,
            self.last_viewport.height * 0.5,
        );
        let at = camera.screen_to_world(center);
        Some(Pose {
            x: (at.x - bounds.center().x) / bounds.size().width,
            y: (at.y - bounds.center().y) / bounds.size().height,
            scale: camera.zoom / fit.zoom,
            degrees: angle.to_degrees(),
            shear,
        })
    }

    fn location_route(&self) -> Option<(Route, Option<ElementId>)> {
        let page = if let Some(course) = self.tutorial.as_ref().filter(|c| c.open) {
            Some(match course.page {
                tutorial::Page::Home => Source::Tutorial(None),
                tutorial::Page::Guide(category) => Source::Tutorial(Some(category)),
                tutorial::Page::Workshop if course.gallery => {
                    Source::Tutorial(Some(e6_ui::TutorialCategory::Shaders))
                }
                tutorial::Page::Workshop => Source::Lesson(course.current + 1),
            })
        } else {
            self.chrome.guide_path().map(Source::Guide)
        };
        if let Some(source) = page {
            return Some((
                Route {
                    source,
                    target: Target::Canvas,
                    pose: None,
                    time: None,
                },
                None,
            ));
        }
        if self.chrome.panel == Some(DrawerTab::Library)
            && self.present.is_none()
            && self.collab.is_none()
        {
            let category = if self.chrome.category.is_empty() {
                "All"
            } else {
                self.chrome.category
            };
            return Some((
                Route {
                    source: Source::Gallery(category, self.chrome.scheme),
                    target: Target::Canvas,
                    pose: None,
                    time: None,
                },
                None,
            ));
        }
        let (mut target, id) = self.link_destination()?;
        let mut source = Source::Board;
        if self.local_copy.is_none() && !self.room_first && self.collab.is_none() {
            if let Some((example, n)) = self
                .links
                .examples
                .values()
                .find_map(|e| Some((e, e.number(id, self.present.is_some())?)))
            {
                source = example.source;
                target = match target {
                    Target::Slide(_) => Target::Slide(n),
                    Target::Overview(_) => Target::Overview(n),
                    Target::Element(_)
                        if example.frames.first() == Some(&id) && source != Source::Welcome =>
                    {
                        Target::Canvas
                    }
                    _ => Target::Element(n),
                };
            } else if self.present.is_none() {
                return None;
            }
        }
        Some((
            Route {
                source,
                target,
                pose: self.link_pose(source),
                time: self.link_time(),
            },
            Some(id),
        ))
    }

    pub(super) fn publish_address(&mut self) {
        if self.recovery == recovery::Gate::Loading
            || self.links.disabled
            || self.links.waiting_for_room
            || self.join_flow.is_some() && self.collab.is_none()
        {
            return;
        }
        let current = self.location_route();
        if self.links.last == current {
            return;
        }
        // A wheel gesture can emit updates much faster than browsers permit
        // history writes. Always publish its final position on a later frame.
        let same_target = self
            .links
            .last
            .zip(current)
            .is_some_and(|((a, id), (b, other))| {
                id == other && a.target == b.target && a.source == b.source
            });
        if same_target
            && self
                .links
                .last_write
                .is_some_and(|t| t.elapsed() < Duration::from_millis(380))
        {
            return;
        }
        let replace = same_target
            || ((self.auto_play.is_some() || self.animation.as_ref().is_some_and(|a| a.running()))
                && self
                    .links
                    .last
                    .is_some_and(|(r, _)| matches!(r.target, Target::Slide(_))))
            || self
                .links
                .last
                .zip(current)
                .is_some_and(|((a, id), (b, other))| {
                    id == other
                        && matches!(
                            (a.source, b.source),
                            (Source::Gallery(..), Source::Gallery(..))
                        )
                });
        if let Err(message) = self.write_address(current, !replace) {
            self.links.disabled = true;
            self.fail(message);
        }
    }

    fn write_address(
        &mut self,
        current: Option<(Route, Option<ElementId>)>,
        push: bool,
    ) -> Result<(), String> {
        let hash = current.map_or_else(String::new, |(r, _)| r.fragment());
        let id = current
            .and_then(|(_, id)| id)
            .map_or_else(String::new, |id| id.raw().to_string());
        // Local reloads restore OPFS first. Keep its original handles only in
        // the tab's history state, never in the portable catalog fragment.
        let mapping = if !self.demo
            && !self.room_first
            && self.collab.is_none()
            && let Some((route, Some(object))) = current
        {
            self.links
                .examples
                .values()
                .find(|e| e.source == route.source && e.objects.contains(&object))
                .map(|e| serde_json::to_string(&(&e.objects, &e.frames)))
                .transpose()
                .map_err(|e| e.to_string())?
        } else {
            None
        };
        writeAddress(&hash, &id, !self.demo, push, mapping)
            .map_err(|e| format!("Could not update the board link: {e:?}"))?;
        self.links.last_write = Some(Instant::now());
        self.links.last = current;
        Ok(())
    }

    pub(super) fn follow_address(&mut self, viewport: Size) {
        if self.links.waiting_for_room || self.recovery == recovery::Gate::Loading {
            return;
        }
        let Some(hash) = readAddress() else {
            return;
        };
        let guide = hash == "#help"
            || hash == "#ai"
            || hash.starts_with("#ai/")
            || hash.starts_with("#tour/");
        let owned =
            guide || hash == "#board" || hash.starts_with("#board/") || hash.starts_with("#demo/");
        self.links.disabled = !hash.is_empty() && !owned;
        if self.links.disabled {
            return;
        }
        if hash.is_empty() && self.links.last.is_none() {
            if self.demo
                && self.chrome.panel == Some(DrawerTab::Library)
                && let Err(e) = self.write_address(self.location_route(), false)
            {
                self.fail(e);
            }
            return;
        }
        self.last_viewport = viewport;
        let leaving_guide =
            self.chrome.guide_path().is_some() || self.tutorial.as_ref().is_some_and(|c| c.open);
        self.chrome.close_guide();
        if let Some(course) = self.tutorial.as_mut().filter(|t| t.open) {
            course.close();
        }
        let result = if guide {
            self.end_editing();
            self.exit_present();
            self.chrome.open_guide(&hash[1..])
        } else if let Some(n) = hash.strip_prefix("#demo/lesson/") {
            n.parse::<usize>()
                .map_err(|_| "Invalid lesson number".to_owned())
                .and_then(|lesson| {
                    self.apply_lesson(e6_ui::LessonAction::Select { lesson })?;
                    // A lesson link opens the example or resumes the local draft,
                    // even when returning from the shader gallery via history.
                    if self.tutorial.as_ref().is_some_and(|course| {
                        course.workshop_category() == e6_ui::TutorialCategory::Shaders
                    }) {
                        self.apply_lesson(e6_ui::LessonAction::StartShader { lesson })?;
                    }
                    Ok(())
                })
        } else if hash == "#demo/tutorial" {
            self.apply_lesson(e6_ui::LessonAction::Home)
        } else if let Some(slug) = hash.strip_prefix("#demo/tutorial/") {
            e6_ui::TutorialCategory::ALL
                .into_iter()
                .find(|c| c.slug() == slug)
                .ok_or_else(|| "Unknown tutorial category".to_owned())
                .and_then(|category| self.apply_lesson(e6_ui::LessonAction::Category { category }))
        } else if hash.is_empty() && leaving_guide {
            // An unaddressed local selection belongs to the underlying board.
            Ok(())
        } else {
            let reduced = self.chrome.reduced_motion;
            self.chrome.reduced_motion = true;
            let result = self.restore_route(&hash);
            self.chrome.reduced_motion = reduced;
            result
        };
        if let Err(e) = result {
            self.notify(format!("Could not open this link. {e}"));
            if self.demo {
                self.chrome.panel = Some(DrawerTab::Library);
            }
        }
        if let Err(e) = self.write_address(self.location_route(), false) {
            self.links.disabled = true;
            self.fail(e);
        }
    }

    fn restore_route(&mut self, hash: &str) -> Result<(), String> {
        self.end_editing();
        self.exit_present();
        self.chrome.panel = None;
        if hash.is_empty() {
            self.selection.clear();
            return Ok(());
        }
        let route = Route::parse(hash)?;
        let in_room = self.room_first || self.collab.is_some();
        if in_room && route.source != Source::Board {
            return Err("This is a room link.".into());
        }
        let remembered = entryId().parse::<u64>().ok().map(ElementId::from_raw);
        if !self.demo
            && !in_room
            && let Some(mapping) = localMapping()
        {
            let (objects, frames): (Vec<ElementId>, Vec<ElementId>) =
                serde_json::from_str(&mapping)
                    .map_err(|e| format!("Invalid local history entry: {e}"))?;
            let root = *objects.first().ok_or("Empty local history entry")?;
            self.links
                .examples
                .insert(root, Example::new(route.source, objects, frames));
        }
        let id = match route.source {
            Source::Gallery(category, palette) => {
                self.chrome.category = category;
                self.chrome.scheme = palette;
                self.chrome.panel = Some(DrawerTab::Library);
                return Ok(());
            }
            Source::Board => match route.target {
                Target::Canvas => {
                    self.selection.clear();
                    return Ok(());
                }
                Target::Slide(n) | Target::Overview(n) | Target::Element(n) => {
                    ElementId::from_raw(n)
                }
            },
            source => {
                let known = |api: &Self| {
                    api.links
                        .examples
                        .values()
                        .filter(|e| e.source == source)
                        .filter_map(|e| e.destination(route.target))
                        .find(|id| remembered.is_none_or(|v| v == *id) && api.element(*id).is_ok())
                };
                if let Some(id) = known(self) {
                    id
                } else if !self.demo {
                    return Err("The original template is unavailable on this board.".into());
                } else {
                    match source {
                        Source::Welcome => self.load_demo_board_if_unseeded(),
                        Source::Template(t, palette) => {
                            self.insert_template(t, palette, false)?;
                        }
                        _ => return Err("Unknown example".into()),
                    }
                    self.links
                        .examples
                        .values()
                        .rev()
                        .find(|e| e.source == source)
                        .and_then(|e| e.destination(route.target))
                        .ok_or("Missing demo object or slide.")?
                }
            }
        };
        let e = self.element(id)?;
        if e.hidden {
            return Err("The destination is hidden.".into());
        }
        if !self.fitted {
            self.fit_camera(self.last_viewport);
        }
        match route.target {
            Target::Slide(_) | Target::Overview(_) => {
                let index = self
                    .presentation_frames()
                    .iter()
                    .position(|f| f.id == id)
                    .ok_or("Slide is unavailable.")?;
                self.begin_path(index);
                if matches!(route.target, Target::Overview(_)) {
                    self.show_overview();
                }
                if let Some(t) = route.time {
                    self.control_animation(Some(t), false)?;
                }
                if let Some(p) = route.pose {
                    self.inspect_view();
                    let b = e.bounds;
                    let v = self.last_viewport;
                    let zoom = (self.slide_camera(b, v).zoom * p.scale).clamp(MIN_ZOOM, MAX_ZOOM);
                    self.camera = Camera {
                        zoom,
                        origin: Point::new(
                            b.center().x + p.x * b.size().width - v.width * 0.5 / zoom,
                            b.center().y + p.y * b.size().height - v.height * 0.5 / zoom,
                        ),
                    };
                    self.angle = p.degrees.to_radians();
                    self.shear = p.shear;
                }
            }
            Target::Canvas if route.source == Source::Welcome => {
                self.selection.clear();
                self.fit_camera(self.last_viewport);
            }
            Target::Canvas => {
                let example = self
                    .links
                    .examples
                    .values()
                    .find(|e| e.frames.first() == Some(&id));
                if let Some(b) = example.and_then(|x| {
                    x.frames
                        .iter()
                        .filter_map(|id| self.element(*id).ok().map(|f| f.bounds))
                        .reduce(Aabb::union)
                }) {
                    self.camera = self.template_camera(b, self.last_viewport);
                }
                self.selection.set([id]);
            }
            Target::Element(_) => self.perform_toolbar(HudCommand::Focus(id)),
        }
        Ok(())
    }
}
