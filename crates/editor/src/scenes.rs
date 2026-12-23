//! A page-wide view of playback, derived from the same elements and timelines
//! as the player. A broken action must not prevent inspection of the others.
use crate::{
    animation::{Action, compile, gradient::Gradient},
    catalog::story_key,
};
use e6_scene::{CameraStep, Element, ElementId, ElementKind};
use serde::Serialize;

#[derive(Default, Serialize)]
pub struct Inventory {
    pub scenes: usize,
    pub triggers: usize,
    pub scripts: usize,
    pub issues: usize,
    pub entries: Vec<Entry>,
}

#[derive(Serialize)]
pub struct Entry {
    pub id: ElementId,
    pub name: String,
    pub reference: String,
    pub hidden: bool,
    pub locked: bool,
    pub event: &'static str,
    pub index: Option<usize>,
    /// The frame containing a button is independent of its destination.
    pub source_frame: Option<ElementId>,
    pub objects: Vec<ElementId>,
    pub deck: Option<String>,
    pub targets: Vec<ElementId>,
    pub next: Option<ElementId>,
    pub duration_ms: u32,
    pub mode: Option<&'static str>,
    pub tracks: usize,
    pub keys: usize,
    pub scripted: bool,
    pub issue: Option<String>,
}

impl Entry {
    pub fn triggered(&self) -> bool {
        self.scripted || !self.targets.is_empty()
    }

    fn inspect(
        &mut self,
        e: &Element,
        all: &[Element],
        shaders: Option<&mut Vec<ShaderEntry>>,
    ) -> Result<(), String> {
        if self.scripted {
            let clip = compile(&e.script)?;
            if let Some(shaders) = shaders {
                for (index, (start, action)) in clip.events.iter().enumerate() {
                    if let Action::Shader { target, end, .. } = action {
                        shaders.push(ShaderEntry {
                            id: e.id,
                            reference: self.reference.clone(),
                            name: self.name.clone(),
                            kind: ShaderKind::Timeline,
                            index,
                            operand: vec![],
                            target: *target,
                            start_ms: *start,
                            end_ms: *end,
                            enabled: true,
                            hidden: e.hidden,
                            locked: e.locked,
                            gradient: None,
                        });
                    }
                }
            }
            self.targets.push(clip.frame);
            self.next = clip.next;
            self.objects = clip.objects().collect();
            self.objects.sort_unstable();
            self.objects.dedup();
            self.duration_ms = clip.duration();
            self.mode = Some(clip.mode.name());
            self.tracks = clip.tracks.len();
            self.keys = clip.tracks.iter().map(|t| t.keys.len()).sum();
            clip.check(Some(e.id), all)?;
        } else if !e.button.is_empty() {
            self.targets = e.button.iter().map(|s| s.target).collect();
            CameraStep::validate(&e.button)?;
            self.duration_ms = e.button.iter().map(|s| s.duration_ms).sum();
            for id in &self.targets {
                if !all
                    .iter()
                    .any(|f| f.id == *id && f.kind == ElementKind::Frame && !f.hidden)
                {
                    return Err(format!("Missing or hidden scene {}", id.raw()));
                }
                if e.kind == ElementKind::Frame && *id != e.id {
                    return Err("A slide transition must target its own scene".into());
                }
            }
        }
        Ok(())
    }
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ShaderKind {
    Fill,
    Line,
    Timeline,
}

#[derive(Serialize)]
pub struct ShaderEntry {
    pub id: ElementId,
    pub reference: String,
    pub name: String,
    pub kind: ShaderKind,
    pub operand: Vec<usize>,
    pub index: usize,
    pub target: ElementId,
    pub enabled: bool,
    pub hidden: bool,
    pub locked: bool,
    pub start_ms: u32,
    pub end_ms: u32,
    pub gradient: Option<Gradient>,
}

fn collect_layers(
    e: &Element,
    paint: &e6_scene::appearance::Appearance,
    path: &mut Vec<usize>,
    list: &mut Vec<ShaderEntry>,
) {
    for (kind, layers) in [
        (ShaderKind::Fill, &paint.layers),
        (ShaderKind::Line, &paint.line_layers),
    ] {
        for (index, layer) in layers.iter().enumerate() {
            list.push(ShaderEntry {
                id: e.id,
                reference: e.reference(),
                name: layer.name.clone(),
                kind,
                operand: path.clone(),
                index,
                target: e.id,
                enabled: layer.enabled,
                hidden: e.hidden,
                locked: e.locked,
                start_ms: layer.start_ms,
                end_ms: layer.end_ms,
                gradient: Gradient::read(&layer.source),
            });
        }
    }
    if let Some(compound) = &paint.compound {
        for (i, operand) in compound.operands.iter().enumerate() {
            path.push(i);
            collect_layers(e, &operand.appearance, path, list);
            path.pop();
        }
    }
}

pub fn work_area(elements: &[Element]) -> (Inventory, Vec<ShaderEntry>) {
    let mut shaders = Vec::new();
    for e in elements {
        if let Some(paint) = &e.appearance {
            collect_layers(e, paint, &mut Vec::new(), &mut shaders);
        }
    }
    (inspect_page(elements, Some(&mut shaders)), shaders)
}

pub fn inventory(elements: &[Element]) -> Inventory {
    inspect_page(elements, None)
}

fn inspect_page(elements: &[Element], mut shaders: Option<&mut Vec<ShaderEntry>>) -> Inventory {
    let mut list = Inventory::default();
    let mut frames: Vec<_> = elements
        .iter()
        .filter(|e| e.kind == ElementKind::Frame)
        .collect();
    frames.sort_by_key(|e| e.diagram.order.unwrap_or(u32::MAX));
    list.scenes = frames.len();
    let parents = frames
        .iter()
        .enumerate()
        .map(|(i, f)| (format!("el_{}", f.id.raw()), (i, f.id)))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut visible = 0;
    let buttons = elements
        .iter()
        .filter(|e| e.kind != ElementKind::Frame && (!e.script.is_empty() || !e.button.is_empty()));
    for e in frames.into_iter().chain(buttons) {
        let scene = e.kind == ElementKind::Frame;
        let index = (scene && !e.hidden).then(|| {
            let index = visible;
            visible += 1;
            index
        });
        let source_frame = if scene {
            Some(e.id)
        } else {
            e.frame
                .as_ref()
                .and_then(|tag| parents.get(tag))
                .map(|(_, id)| *id)
        };
        let mut item = Entry {
            reference: e.reference(),
            id: e.id,
            name: if e.text.trim().is_empty() {
                format!("{} {}", if scene { "Scene" } else { "Button" }, e.id.raw())
            } else {
                e.text.split_whitespace().collect::<Vec<_>>().join(" ")
            },
            event: if scene { "enter" } else { "click" },
            index,
            source_frame,
            objects: Vec::new(),
            deck: story_key(e),
            hidden: e.hidden,
            locked: e.locked,
            targets: Vec::new(),
            next: None,
            duration_ms: 0,
            mode: None,
            tracks: 0,
            keys: 0,
            scripted: !e.script.is_empty(),
            issue: None,
        };
        item.issue = item.inspect(e, elements, shaders.as_deref_mut()).err();
        list.issues += usize::from(item.issue.is_some());
        list.triggers += usize::from(item.triggered());
        list.scripts += usize::from(item.scripted);
        list.entries.push(item);
    }
    // Keep each scene beside its triggers while preserving layer order.
    let order = parents
        .values()
        .map(|(i, id)| (*id, *i))
        .collect::<std::collections::BTreeMap<_, _>>();
    list.entries.sort_by_key(|e| {
        e.source_frame
            .and_then(|id| order.get(&id))
            .copied()
            .unwrap_or(usize::MAX)
    });
    list
}
