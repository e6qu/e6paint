//! A page-wide view of playback, derived from the same elements and timelines
//! as the player. A broken action must not prevent inspection of the others.
use crate::{animation::compile, catalog::story_key};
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

    fn inspect(&mut self, e: &Element, all: &[Element]) -> Result<(), String> {
        if self.scripted {
            let clip = compile(&e.script)?;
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

pub fn inventory(elements: &[Element]) -> Inventory {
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
        item.issue = item.inspect(e, elements).err();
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
