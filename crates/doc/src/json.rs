//! Portable JSON representation of an editable board.

use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BoardFile {
    version: Option<u32>,
    title: String,
    #[serde(default)]
    sketch: bool,
    #[serde(default)]
    presentations: BTreeMap<String, Presentation>,
    next_id: Option<ElementId>,
    elements: Vec<BoardElement>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Presentation {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    infinite: Option<bool>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BoardElement {
    id: ElementId,
    kind: String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: String,
    stroke_color: u32,
    stroke_width: f32,
    font_size: f32,
    diagram: Diagram,
    rotation: f32,
    frame: Option<String>,
    group: Option<String>,
    locked: bool,
    hidden: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    points: Vec<[f32; 2]>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    script: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    alias: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    button: Vec<CameraStep>,
    #[serde(skip_serializing_if = "Option::is_none")]
    appearance: Option<Appearance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    provenance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    project: Option<e6_scene::project::Project>,
    #[serde(skip_serializing_if = "Option::is_none")]
    image_base64: Option<String>,
}

impl BoardDoc {
    /// The source viewer displays scripts separately as editable, multiline text.
    pub fn element_source(e: &Element) -> Result<String, DocError> {
        let mut item = BoardElement::from(e);
        item.script.clear();
        serde_json::to_string_pretty(&item).map_err(json_error)
    }

    /// Export the editable document in paint order, including encoded images.
    pub fn json_dump(&self) -> Result<String, DocError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        if state.refresh_failed {
            return Err(DocError::Corrupt("Could not read the current board".into()));
        }
        state.resolve_lanes();
        let mut presentations = BTreeMap::<String, Presentation>::new();
        let mut next_id = None;
        self.doc
            .get_map("meta")
            .for_each(|field, value| match (field, value.get_deep_value()) {
                ("next_id", LoroValue::I64(id)) if id > 0 => {
                    next_id = Some(ElementId::from_raw(id as u64));
                }
                (field, LoroValue::String(value)) => {
                    if let Some(key) = field.strip_prefix("deck.name.") {
                        presentations.entry(key.into()).or_default().name =
                            Some(value.as_str().into());
                    } else if let Some(key) = field.strip_prefix("deck.infinite.")
                        && let Ok(infinite) = value.as_str().parse()
                    {
                        presentations.entry(key.into()).or_default().infinite = Some(infinite);
                    }
                }
                _ => {}
            });
        serde_json::to_string_pretty(&BoardFile {
            version: Some(VERSION),
            title: self.title(),
            sketch: self.sketch(),
            presentations,
            next_id,
            elements: state.elements.iter().map(BoardElement::from).collect(),
        })
        .map_err(json_error)
    }

    /// Validate and restore a JSON board into a fresh document and undo history.
    pub fn from_json(bytes: &[u8]) -> Result<Self, DocError> {
        let board: BoardFile = serde_json::from_slice(bytes).map_err(json_error)?;
        if let Some(version) = board.version
            && version != VERSION
        {
            return Err(DocError::Corrupt(format!(
                "Unsupported JSON board version {version}"
            )));
        }
        let mut imported = Self::new();
        imported.set_title(&board.title)?;
        imported.set_sketch(board.sketch)?;
        imported.set_seeded()?;
        let mut ids = HashSet::new();
        let mut highest_local = 0;
        for element in board.elements {
            if !ids.insert(element.id) {
                return Err(DocError::Corrupt(format!(
                    "Duplicate element ID {}",
                    element.id.raw()
                )));
            }
            for id in element.reserved_ids() {
                if let Ok(local) = i64::try_from(id) {
                    highest_local = highest_local.max(local);
                }
            }
            element.restore_into(&imported)?;
        }
        for (key, presentation) in board.presentations {
            if let Some(name) = presentation.name {
                imported.rename_deck(&key, &name)?;
            }
            if let Some(infinite) = presentation.infinite {
                imported.set_deck_infinite(&key, infinite)?;
            }
        }
        let next = board
            .next_id
            .map(|value| i64::try_from(value.raw()))
            .transpose()
            .map_err(|_| DocError::Corrupt("JSON board next_id is out of range".into()))?
            .unwrap_or(1)
            .max(highest_local.saturating_add(1));
        if next == i64::MAX {
            return Err(DocError::Corrupt(
                "JSON board has exhausted local IDs".into(),
            ));
        }
        imported.doc.get_map("meta").insert("next_id", next)?;
        imported.commit();
        imported.refresh()?;
        imported.undo = Mutex::new(UndoManager::new(&imported.doc));
        Ok(imported)
    }
}

impl From<&Element> for BoardElement {
    fn from(element: &Element) -> Self {
        Self {
            id: element.id,
            kind: kind_to_str(element.kind).into(),
            x: element.bounds.min.x,
            y: element.bounds.min.y,
            w: element.bounds.size().width,
            h: element.bounds.size().height,
            color: format!("#{:08x}", element.color),
            stroke_color: element.stroke_color,
            stroke_width: element.stroke_width,
            font_size: element.font_size,
            diagram: element.diagram,
            rotation: element.rotation,
            frame: element.frame.clone(),
            group: element.group.clone(),
            locked: element.locked,
            hidden: element.hidden,
            points: element.points.iter().map(|p| [p.x, p.y]).collect(),
            text: element.text.clone(),
            script: element.script.clone(),
            alias: element.alias.clone(),
            button: element.button.clone(),
            appearance: element.appearance.as_deref().cloned(),
            provenance: element.provenance.clone(),
            project: element.project.as_deref().cloned(),
            image_base64: element
                .image
                .as_ref()
                .map(|image| STANDARD.encode(&*image.encoded)),
        }
    }
}

impl BoardElement {
    fn reserved_ids(&self) -> impl Iterator<Item = u64> + '_ {
        std::iter::once(self.id.raw())
            .chain(self.diagram.presentation.map(ElementId::raw))
            .chain(self.diagram.counter_for.map(ElementId::raw))
            .chain(
                self.diagram
                    .anchors
                    .iter()
                    .flatten()
                    .map(|anchor| anchor.id.raw()),
            )
            .chain(self.button.iter().map(|step| step.target.raw()))
            .chain(
                self.frame
                    .as_deref()
                    .and_then(|tag| tag.strip_prefix("el_"))
                    .and_then(|raw| raw.parse().ok()),
            )
            .chain(
                self.group
                    .as_deref()
                    .and_then(|tag| tag.strip_prefix("grp_"))
                    .and_then(|raw| raw.parse().ok()),
            )
    }

    fn restore_into(self, board: &BoardDoc) -> Result<(), DocError> {
        let key = id_key(self.id);
        let kind = kind_from_str(&self.kind)?;
        let color = self
            .color
            .strip_prefix('#')
            .filter(|value| value.len() == 8)
            .and_then(|value| u32::from_str_radix(value, 16).ok())
            .ok_or_else(|| DocError::Corrupt(format!("{key} has an invalid fill color")))?;
        if self.w < 0. || self.h < 0. || self.stroke_width < 0. || self.font_size <= 0. {
            return Err(DocError::Corrupt(format!(
                "{key} has invalid geometry or style"
            )));
        }
        if kind == ElementKind::Connector && self.points.len() != 2 {
            return Err(DocError::Corrupt(format!(
                "{key} must have two connector endpoints"
            )));
        }
        let spec = ElementSpec {
            kind,
            bounds: Aabb::from_min_size(Point::new(self.x, self.y), Size::new(self.w, self.h)),
            rotation: self.rotation,
            color,
            stroke_color: self.stroke_color,
            stroke_width: self.stroke_width,
            font_size: self.font_size,
            diagram: self.diagram,
            points: self
                .points
                .into_iter()
                .map(|[x, y]| Point::new(x, y))
                .collect(),
            text: self.text,
            script: self.script,
            button: self.button,
            appearance: self.appearance.map(Arc::new),
            provenance: self.provenance,
            project: self.project.map(std::sync::Arc::new),
            image: None,
        };
        let (rotation, encoded) = element_encoding(&spec)?;
        let element = board
            .doc
            .get_map("elements")
            .insert_container(&key, LoroMap::new())?;
        write_element_fields(&element, &spec, rotation, encoded)?;
        if let Some(image) = self.image_base64 {
            let bytes = STANDARD.decode(image).map_err(|error| {
                DocError::Corrupt(format!("{key} has invalid base64 image data: {error}"))
            })?;
            element.insert("png", bytes)?;
        } else if kind == ElementKind::Image {
            return Err(DocError::Corrupt(format!(
                "{key} has no image data. Re-export the original board or open its .e6p file"
            )));
        }
        for (field, value) in [
            ("group", self.group),
            ("frame", self.frame),
            ("alias", Some(self.alias)),
        ] {
            if let Some(value) = value.filter(|value| !value.is_empty()) {
                element.insert(field, value.as_str())?;
            }
        }
        if self.locked {
            element.insert("locked", true)?;
        }
        if self.hidden {
            element.insert("hidden", true)?;
        }
        board.doc.get_movable_list("zorder").push(key.as_str())?;
        Ok(())
    }
}

fn json_error(error: serde_json::Error) -> DocError {
    DocError::Corrupt(format!("Invalid board JSON: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_preserves_editable_board_and_presentation_data()
    -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let bounds = Aabb::from_min_size(Point::ZERO, Size::new(240., 140.));
        board.set_title("Field notes")?;
        board.set_sketch(true)?;
        let presentation = board.new_presentation_id()?;
        let key = format!("custom:{}", presentation.raw());
        board.rename_deck(&key, "Review")?;
        board.set_deck_infinite(&key, false)?;
        let mut frame = ElementSpec::simple(ElementKind::Frame, bounds, 0xffeeffee);
        frame.diagram.presentation = Some(presentation);
        let frame = board.insert_frame(&frame)?;
        let note = board.insert_element(
            &ElementSpec::simple(ElementKind::Sticky, bounds, 0xff0099ff)
                .with_text("Keep editable".into(), 18.)
                .with_provenance("mol:4:note"),
        )?;
        board.set_alias(note, "keep_note")?;
        board.set_script(note, "// A saved animation")?;
        let mut image = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            3,
            2,
            image::Rgba([1, 2, 3, 255]),
        ))
        .write_to(&mut image, image::ImageFormat::Png)?;
        let picture = board.insert_image(image.into_inner())?;
        board.set_button(picture, &[CameraStep::fit(frame)])?;
        board.group(&[note, picture])?;
        board.set_locked(note, true)?;
        board.set_hidden(picture, true)?;
        board.commit();

        let exported = board.json_dump()?;
        let restored = BoardDoc::from_json(exported.as_bytes())?;
        assert_eq!(restored.title(), "Field notes");
        assert!(restored.sketch());
        assert_eq!(restored.deck_name(&key), "Review");
        assert_eq!(restored.deck_infinite_setting(&key), Some(false));
        assert_eq!(restored.elements(), board.elements());
        assert_eq!(restored.frame_members(frame), board.frame_members(frame));
        assert_eq!(restored.group_members(note), [note, picture]);
        assert_eq!(restored.json_dump()?, exported);
        assert!(restored.seeded());
        assert!(!restored.can_undo());
        let next = restored.insert_element(&ElementSpec::simple(ElementKind::Rect, bounds, 0))?;
        assert!(next.raw() > picture.raw());
        Ok(())
    }

    #[test]
    fn json_accepts_legacy_geometry_and_rejects_bad_versions_and_ids()
    -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let bounds = Aabb::from_min_size(Point::ZERO, Size::new(80., 50.));
        board.insert_element(&ElementSpec::simple(ElementKind::Rect, bounds, 0xffaabbcc))?;
        let mut file: serde_json::Value = serde_json::from_str(&board.json_dump()?)?;
        let fields = file.as_object_mut().ok_or("Missing JSON board fields")?;
        for field in ["version", "sketch", "presentations", "next_id"] {
            fields.remove(field);
        }
        assert_eq!(
            BoardDoc::from_json(&serde_json::to_vec(&file)?)?.elements(),
            board.elements()
        );
        file["version"] = 42.into();
        assert!(BoardDoc::from_json(&serde_json::to_vec(&file)?).is_err());
        file["version"] = VERSION.into();
        file["elements"][0]["w"] = (-5).into();
        assert!(BoardDoc::from_json(&serde_json::to_vec(&file)?).is_err());
        file["elements"][0]["w"] = 80.into();
        file["elements"] = serde_json::json!([file["elements"][0], file["elements"][0]]);
        assert!(BoardDoc::from_json(&serde_json::to_vec(&file)?).is_err());
        Ok(())
    }
}
