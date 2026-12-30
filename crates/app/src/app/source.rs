//! Build a readable listing from authored data before playback projects any copies.
use super::*;
use e6_editor::catalog::story_key;
use e6_scene::appearance::Appearance;

fn shaders(out: &mut String, paint: &Appearance, path: &str) {
    for (name, layers) in [("fill", &paint.layers), ("line", &paint.line_layers)] {
        for layer in layers {
            out.push_str(&format!(
                "# {path}{name} shader · {}\n{}\n",
                layer.name, layer.source
            ));
        }
    }
    if let Some(compound) = &paint.compound {
        for (i, operand) in compound.operands.iter().enumerate() {
            shaders(
                out,
                &operand.appearance,
                &format!("{path}part {} · ", i + 1),
            );
        }
    }
}

fn describe(out: &mut String, e: &Element) -> Result<(), String> {
    out.push_str(&format!("\n# {:?} {}\n", e.kind, e.reference()));
    if !e.script.is_empty() {
        out.push_str(&e.script);
        out.push('\n');
    }
    if let Some(paint) = &e.appearance {
        shaders(out, paint, "");
    }
    out.push_str(&BoardDoc::element_source(e).map_err(api::error)?);
    out.push('\n');
    Ok(())
}

impl BoardApi {
    pub(super) fn source_view(
        &self,
        id: Option<ElementId>,
        drafts: bool,
    ) -> Result<e6_ui::SourceView, String> {
        let mut elements = self.doc.elements();
        let owner = id.map(|id| self.element(id)).transpose()?;
        let root = owner.as_ref().and_then(|e| {
            if e.kind == ElementKind::Frame {
                return Some(e);
            }
            elements.iter().find(|f| {
                f.kind == ElementKind::Frame
                    && e.frame.as_deref() == Some(&format!("el_{}", f.id.raw()))
            })
        });
        let path = root.and_then(story_key);
        let mut frames = if id.is_none() {
            self.presentation_frames()
        } else if let Some(key) = &path {
            elements
                .iter()
                .filter(|e| story_key(e).as_ref() == Some(key))
                .cloned()
                .collect()
        } else {
            root.cloned().into_iter().collect()
        };
        frames.sort_by_key(|e| e.diagram.order.unwrap_or(u32::MAX));
        if frames.is_empty() && owner.is_none() {
            return Err("No slides to display".into());
        }
        if drafts {
            let draft = self
                .animation
                .as_ref()
                .and_then(|a| Some((self.rehearsal_owner()?, a.code.as_ref()?.draft.as_str())))
                .or_else(|| {
                    Some((
                        self.chrome.button_editor.as_ref()?.0,
                        self.chrome.animation_source()?,
                    ))
                });
            if let Some((id, script)) = draft
                && let Some(e) = elements.iter_mut().find(|e| e.id == id)
            {
                e.script = script.to_owned();
            }
        }
        let mut slides = Vec::new();
        if frames.is_empty() {
            let e = elements
                .iter()
                .find(|e| Some(e.id) == id)
                .ok_or("Missing source object")?;
            let mut section = String::new();
            describe(&mut section, e)?;
            slides.push((e.reference(), section));
        } else {
            let mut sections: Vec<_> = frames.iter().map(|_| Vec::new()).collect();
            let tags: std::collections::BTreeMap<_, _> = frames
                .iter()
                .enumerate()
                .map(|(i, f)| (format!("el_{}", f.id.raw()), i))
                .collect();
            for e in &elements {
                let index = if e.kind == ElementKind::Frame {
                    tags.get(&format!("el_{}", e.id.raw())).copied()
                } else if let Some(frame) = &e.frame {
                    tags.get(frame).copied()
                } else {
                    frames
                        .iter()
                        .enumerate()
                        .filter(|(_, f)| f.bounds.contains(e.bounds.center()))
                        .min_by(|(_, a), (_, b)| {
                            let area = |f: &Element| f.bounds.size().width * f.bounds.size().height;
                            area(a).total_cmp(&area(b))
                        })
                        .map(|(i, _)| i)
                };
                if let Some(i) = index {
                    sections[i].push(e);
                }
            }
            for (i, (frame, objects)) in frames.iter().zip(sections).enumerate() {
                let title = format!("Slide {} · {} {}", i + 1, frame.text, frame.reference());
                let mut section = format!("## {title}\n");
                if let Some(key) = story_key(frame) {
                    let playback = self
                        .stored_playback(&key)
                        .unwrap_or_else(|| e6_editor::decks::legacy_playback(&key));
                    section.push_str(&format!(
                        "# Presentation · {}\n{}\n",
                        self.doc.deck_name(&key),
                        serde_json::to_string(&playback).map_err(|e| e.to_string())?
                    ));
                }
                for e in objects {
                    if e.id == frame.id && e.script.is_empty() && e.button.is_empty() {
                        let scope = if id.is_none() {
                            self.deck.as_deref()
                        } else {
                            path.as_deref()
                        };
                        let camera = self.camera_step_for_path(scope, i, frame);
                        section.push_str(&format!(
                            "# Default camera\n{}\n",
                            serde_json::to_string(&camera).map_err(|e| e.to_string())?
                        ));
                    }
                    describe(&mut section, e)?;
                }
                slides.push((title, section));
            }
        }
        Ok(e6_ui::SourceView {
            slides,
            ..Default::default()
        })
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(module = "/src/shader_preview.js")]
extern "C" {
    pub(super) fn preview_shader(code: &str);
}

impl BoardApi {
    pub(super) fn workspace_source(&self) -> Result<e6_ui::SourceView, String> {
        use e6_editor::{
            animation::{Action, Shader, compile},
            scenes::{ShaderKind, work_area},
        };
        use e6_ui::{Attachment, SourceView};
        let all = self.doc.elements();
        let objects: std::collections::BTreeMap<_, _> = all.iter().map(|e| (e.id, e)).collect();
        let reference = |id: &ElementId| {
            objects
                .get(id)
                .map_or_else(|| format!("#{}", id.raw()), |e| e.reference())
        };
        let (page, shaders) = work_area(&all);
        let mut view = SourceView {
            workspace: true,
            ..Default::default()
        };
        for row in &page.entries {
            let e = objects.get(&row.id).ok_or("Missing scene owner")?;
            let scene = e.kind == ElementKind::Frame;
            let name = row.deck.as_ref().map_or_else(
                || row.name.clone(),
                |key| {
                    let deck = self.doc.deck_name(key);
                    if deck.is_empty() {
                        row.name.clone()
                    } else {
                        format!("{deck} / {}", row.name)
                    }
                },
            );
            let mut detail = format!("{} · {} ms", e.reference(), row.duration_ms);
            if let Some(issue) = &row.issue {
                detail.push_str(&format!(" · {issue}"))
            }
            let targets = row
                .targets
                .iter()
                .chain(row.objects.iter())
                .filter(|id| **id != e.id)
                .copied()
                .collect::<Vec<_>>();
            if !targets.is_empty() {
                detail.push_str(&format!(
                    " → {}",
                    targets.iter().map(reference).collect::<Vec<_>>().join(", ")
                ))
            }
            let body = if !e.script.is_empty() {
                e.script.clone()
            } else if !e.button.is_empty() {
                serde_json::to_string_pretty(&e.button).map_err(|e| e.to_string())?
            } else {
                BoardDoc::element_source(e).map_err(api::error)?
            };
            view.slides.push((name, body));
            view.attachments.push(Attachment {
                kind: if scene { "Scene" } else { "Trigger" },
                owner: e.id,
                target: targets.first().copied().unwrap_or(e.id),
                hidden: e.hidden,
                play: row.index,
                gpu: None,
                detail,
            });
        }
        let mut scripts = std::collections::BTreeMap::new();
        for row in shaders {
            let e = objects.get(&row.id).ok_or("Missing shader owner")?;
            let (body, gpu) = if row.kind == ShaderKind::Timeline {
                let clip = match scripts.entry(e.id) {
                    std::collections::btree_map::Entry::Vacant(slot) => {
                        slot.insert(compile(&e.script)?)
                    }
                    std::collections::btree_map::Entry::Occupied(slot) => slot.into_mut(),
                };
                let Some((_, Action::Shader { program, .. })) = clip.events.get(row.index) else {
                    return Err("Missing timeline shader".into());
                };
                (
                    program.body().to_owned(),
                    program.gpu_source().map(str::to_owned),
                )
            } else {
                let mut paint = e.appearance.as_ref().ok_or("Missing appearance")?.as_ref();
                for &index in &row.operand {
                    paint = &paint
                        .compound
                        .as_ref()
                        .and_then(|c| c.operands.get(index))
                        .ok_or("Missing shader operand")?
                        .appearance;
                }
                let layers = if row.kind == ShaderKind::Fill {
                    &paint.layers
                } else {
                    &paint.line_layers
                };
                let body = layers.get(row.index).ok_or("Missing layer")?.source.clone();
                let gpu = if body.contains('{') {
                    Shader::compile(&body)?.gpu_source().map(str::to_owned)
                } else {
                    None
                };
                (body, gpu)
            };
            let path = row
                .operand
                .iter()
                .map(|n| format!(" · part {}", n + 1))
                .collect::<String>();
            let detail = format!(
                "{}{} → {} · {}–{} ms{}",
                row.reference,
                path,
                reference(&row.target),
                row.start_ms,
                row.end_ms,
                if row.enabled { "" } else { " · Disabled" }
            );
            view.slides
                .push((format!("{:?} · {}", row.kind, row.name), body));
            view.attachments.push(Attachment {
                kind: "Shader",
                owner: e.id,
                target: row.target,
                detail,
                hidden: e.hidden,
                play: None,
                gpu,
            });
        }
        view.selected = (!view.slides.is_empty()).then_some(0);
        Ok(view)
    }
}
