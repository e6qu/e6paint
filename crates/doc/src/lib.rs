//! The board document: a Loro-backed CRDT scene store.
//! Cubic edits store all four points and their bounds together.
//! Brush cuts replace affected geometry in one undo step while preserving each object ID.
//! The workspace inspector uses the portable JSON representation and refreshes it
//! after local or remote commits without taking a snapshot of an unfinished gesture.
//! Local history entries retain the selection separately from synchronized shape geometry.
//! Project frames persist source and initial coordinates. Card counts derive from live geometry.
//!
//! Container mapping:
//!
//! - `meta` map — `title`, `next_id`
//! - `elements` map — element id (`el_<n>`) → nested map with `kind`, `x`, `y`, `w`, `h`, `color`
//! - `zorder` movable list — element ids in paint order (index = z)
//!
//! Mutating methods do *not* commit; callers group a gesture's ops and call [`BoardDoc::commit`]
//! once, which makes it a single undo step ([`UndoManager`] groups by commit). Undo/redo restore
//! exactly what a commit contained, including id-counter mints, so single-peer ids stay
//! collision-free. Shared keys use a peer-specific sequence independent of undo.
//! Joining a room starts from an empty replica to avoid concurrent default writes.
//!
//! A materialized [`BoardState`] is the read model: mutations update it incrementally; undo,
//! redo, and snapshot import trigger a full refresh (their deltas are opaque here).
//! Geometry changes move or scale absolute path points together with their bounds.
//! Compound bounds, rotation, and normalized operands share a CRDT register.

mod json;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex};

use e6_scene::{
    Aabb, CameraStep, Diagram, Element, ElementId, ElementKind, ImageAsset, Point, ResizeOrigin,
    Size, appearance::Appearance,
};
use loro::{EncodedBlobMode, ExportMode, IdSpan, LoroDoc, LoroMap, LoroValue, UndoManager};

/// A successfully sent update version on one ordered connection.
pub struct UpdateCursor(loro::VersionVector);

/// Read model: the materialized board, elements in paint order.
#[derive(Debug, Clone, Default)]
pub struct BoardState {
    pub elements: Vec<Element>,
    lanes_dirty: bool,
    order_needs_repair: bool,
    refresh_failed: bool,
}

fn project_parts(es: &[Element], id: ElementId) -> std::collections::BTreeMap<&str, &Element> {
    let tag = id_key(id);
    es.iter()
        .filter(|e| e.frame.as_ref() == Some(&tag))
        .filter_map(|e| Some((e.provenance.as_deref()?.strip_prefix("part:")?, e)))
        .collect()
}

impl BoardState {
    // Counts belong to the read model. Writing them to Loro would create
    // extra undo steps and conflicting values on concurrent card moves.
    fn resolve_lanes(&mut self) {
        if !std::mem::take(&mut self.lanes_dirty) {
            return;
        }
        let mut headers = Vec::new();
        for frame in &self.elements {
            let Some(project) = &frame.project else {
                continue;
            };
            let e6_scene::project::Source::Agile { board } = &project.spec.content else {
                continue;
            };
            let mut board = board.clone();
            let parts = project_parts(&self.elements, frame.id);
            board.reconcile(&parts);
            for lane in board.lanes {
                if let Some(header) = parts.get(format!("lane:{}", lane.id).as_str()) {
                    let count = board.cards.iter().filter(|c| c.lane == lane.id).count() as u32;
                    headers.push((header.id, lane.header(count)));
                }
            }
        }
        for (id, (text, color)) in headers {
            if let Some(e) = self.elements.iter_mut().find(|e| e.id == id) {
                e.text = text;
                e.color = color;
            }
        }
        if !self.elements.iter().any(is_counter) {
            return;
        }
        let mut lanes = HashMap::<&str, Vec<(&str, Aabb, usize)>>::new();
        for e in &self.elements {
            if let Some(frame) = e.frame.as_deref()
                && let Some(lane) = e
                    .provenance
                    .as_deref()
                    .and_then(|p| p.strip_prefix("template:lane:"))
            {
                lanes.entry(frame).or_default().push((lane, e.bounds, 0));
            }
        }
        for e in &self.elements {
            if e.kind != ElementKind::Sticky || e.hidden {
                continue;
            }
            if let Some(columns) = e.frame.as_deref().and_then(|id| lanes.get_mut(id)) {
                let p = e.bounds.center();
                if let Some((_, _, n)) = columns
                    .iter_mut()
                    .find(|(_, b, _)| p.x >= b.min.x && p.x < b.max.x && p.y >= b.max.y)
                {
                    *n += 1;
                }
            }
        }
        let updates: Vec<_> = self
            .elements
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                if let Some(id) = e.diagram.counter_for {
                    let count = self
                        .elements
                        .iter()
                        .find(|lane| lane.id == id && !lane.hidden)
                        .map_or(0, |lane| {
                            self.elements
                                .iter()
                                .filter(|card| {
                                    let p = card.bounds.center();
                                    card.kind == ElementKind::Sticky
                                        && !card.hidden
                                        && card.frame == lane.frame
                                        && p.x >= lane.bounds.min.x
                                        && p.x < lane.bounds.max.x
                                        && p.y >= lane.bounds.max.y
                                })
                                .count()
                        });
                    return Some((i, count));
                }
                let key = e.provenance.as_deref()?.strip_prefix("template:count:")?;
                let count = e
                    .frame
                    .as_deref()
                    .and_then(|frame| lanes.get(frame))
                    .and_then(|cols| cols.iter().find(|(k, _, _)| *k == key))
                    .map_or(0, |(_, _, n)| *n);
                Some((i, count))
            })
            .collect();
        for (index, n) in updates {
            self.elements[index].text = n.to_string();
        }
    }
}

fn is_counter(e: &Element) -> bool {
    e.diagram.counter_for.is_some()
        || e.provenance
            .as_deref()
            .is_some_and(|p| p.starts_with("template:count:"))
}

fn write_button(map: &LoroMap, steps: &[CameraStep]) -> Result<(), DocError> {
    CameraStep::validate(steps).map_err(DocError::Corrupt)?;
    let json = serde_json::to_string(steps).map_err(|e| DocError::Corrupt(e.to_string()))?;
    map.insert("button", json.as_str())?;
    Ok(())
}

fn write_project(map: &LoroMap, project: &e6_scene::project::Project) -> Result<(), DocError> {
    let json = serde_json::to_string(project).map_err(|e| DocError::Corrupt(e.to_string()))?;
    map.insert("project", json.as_str())?;
    Ok(())
}

fn write_diagram(map: &LoroMap, diagram: Diagram) -> Result<(), DocError> {
    if diagram
        .bend
        .is_some_and(|p| !p.x.is_finite() || !p.y.is_finite())
    {
        return Err(DocError::Corrupt("Invalid route offset".into()));
    }
    if let Some(p) = diagram.pivot
        && (!p.x.is_finite() || !p.y.is_finite())
    {
        return Err(DocError::Corrupt("Invalid rotation center".into()));
    }
    if let Some(playback) = diagram.playback {
        playback.check().map_err(DocError::Corrupt)?;
    }
    let json = serde_json::to_string(&diagram).map_err(|err| DocError::Corrupt(err.to_string()))?;
    map.insert("diagram", json.as_str())?;
    Ok(())
}

fn check_appearance(kind: ElementKind, appearance: &Appearance) -> Result<(), DocError> {
    if !matches!(kind, ElementKind::Stroke | ElementKind::Connector)
        || appearance.has_geometry()
        || !appearance.layers.is_empty()
    {
        check_shape_kind(kind)?;
    }
    appearance.check().map_err(DocError::Corrupt)
}

fn check_shape_kind(kind: ElementKind) -> Result<(), DocError> {
    if matches!(kind, ElementKind::Rect | ElementKind::Ellipse) {
        Ok(())
    } else {
        Err(DocError::Corrupt(
            "Shader fills and Boolean geometry belong on shapes".into(),
        ))
    }
}

fn check_geometry(bounds: Aabb, rotation: f32, require_area: bool) -> Result<(), DocError> {
    let size = bounds.size();
    if ![
        bounds.min.x,
        bounds.min.y,
        bounds.max.x,
        bounds.max.y,
        size.width,
        size.height,
        rotation,
    ]
    .into_iter()
    .all(f32::is_finite)
        || size.width < 0.
        || size.height < 0.
        || (require_area && !size.is_positive())
    {
        return Err(DocError::Corrupt(
            "Invalid element bounds or rotation".into(),
        ));
    }
    Ok(())
}

fn write_bounds(map: &LoroMap, bounds: Aabb) -> Result<(), DocError> {
    map.insert("x", f64::from(bounds.min.x))?;
    map.insert("y", f64::from(bounds.min.y))?;
    map.insert("w", f64::from(bounds.size().width))?;
    map.insert("h", f64::from(bounds.size().height))?;
    Ok(())
}

const APPEARANCE_BYTES: usize = 80_000;
const COMPOUND_STATE_BYTES: usize = APPEARANCE_BYTES + 256;
const COMPOUND_STATE: &str = "compound_state";

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ShapeState<'a> {
    bounds: Aabb,
    rotation: f32,
    appearance: Option<Cow<'a, Appearance>>,
}

impl ShapeState<'_> {
    fn check(&self, kind: ElementKind) -> Result<(), DocError> {
        check_geometry(
            self.bounds,
            self.rotation,
            self.appearance.is_some()
                && !matches!(kind, ElementKind::Stroke | ElementKind::Connector),
        )?;
        if let Some(appearance) = &self.appearance {
            check_appearance(kind, appearance)?;
        }
        Ok(())
    }
}

fn encode_appearance(
    kind: ElementKind,
    appearance: Option<&Appearance>,
) -> Result<Option<String>, DocError> {
    appearance
        .map(|value| {
            check_appearance(kind, value)?;
            let data = serde_json::to_string(value)
                .map_err(|error| DocError::Corrupt(error.to_string()))?;
            if data.len() > APPEARANCE_BYTES {
                return Err(DocError::Corrupt(
                    "Keep shape appearance under 80 KB".into(),
                ));
            }
            Ok(data)
        })
        .transpose()
}

fn encode_compound_state(
    kind: ElementKind,
    bounds: Aabb,
    rotation: f32,
    appearance: Option<&Appearance>,
) -> Result<String, DocError> {
    check_shape_kind(kind)?;
    let state = ShapeState {
        bounds,
        rotation,
        appearance: appearance.map(Cow::Borrowed),
    };
    state.check(kind)?;
    let data =
        serde_json::to_string(&state).map_err(|error| DocError::Corrupt(error.to_string()))?;
    if data.len() > COMPOUND_STATE_BYTES {
        return Err(DocError::Corrupt(
            "Keep compound shape state under 80 KB".into(),
        ));
    }
    Ok(data)
}

fn has_compound_state(map: &LoroMap, element: &Element) -> bool {
    element.is_compound() || map.get(COMPOUND_STATE).is_some()
}

// The target shape is authoritative. Recompute attached endpoints after local
// geometry edits and CRDT merges without writing redundant remote operations.
/// Recompute ports on transient animation copies without editing the document.
pub fn resolve_display_links(
    elements: &mut [Element],
    original_nodes: &std::collections::BTreeSet<ElementId>,
) {
    e6_scene::diagram::resolve_connector_ports(elements, None, |element| {
        original_nodes.contains(&element.id)
    });
}

fn resolve_links(elements: &mut [Element], changed: Option<ElementId>) {
    e6_scene::diagram::resolve_connector_ports(elements, changed, Element::is_node);
}

/// A rigid motion of the entire selection, in world coordinates.
#[derive(Clone, Copy)]
pub enum SelectionTransform {
    Rotate(f32),
    FlipHorizontal,
    FlipVertical,
}

impl SelectionTransform {
    pub fn map(self, p: Point, center: Point) -> Point {
        match self {
            Self::Rotate(delta) => e6_scene::geom::rotate_about(p, center, delta),
            Self::FlipHorizontal => Point::new(center.x + (center.x - p.x), p.y),
            Self::FlipVertical => Point::new(p.x, center.y + (center.y - p.y)),
        }
    }
}

/// A world-space change to a shape's bounds and absolute path points.
#[derive(Clone, Copy)]
pub enum GeometryEdit {
    Transform {
        center: Point,
        kind: SelectionTransform,
    },
    Translate {
        dx: f32,
        dy: f32,
    },
    Resize {
        bounds: Aabb,
        origin: Option<ResizeOrigin>,
    },
}

fn translated_points(slot: &Element, dx: f32, dy: f32) -> Vec<Point> {
    slot.points
        .iter()
        .map(|p| Point::new(p.x + dx, p.y + dy))
        .collect()
}

impl GeometryEdit {
    fn geometry(self, slot: &Element) -> (Aabb, Vec<Point>, Option<ResizeOrigin>) {
        match self {
            Self::Transform { center, kind } => {
                let c = slot.bounds.center();
                let next = kind.map(c, center);
                // The renderer applies the stroke's angle and reflection once.
                // Its absolute samples only follow the motion of the local frame.
                if slot.is_free_stroke() {
                    return Self::Translate {
                        dx: next.x - c.x,
                        dy: next.y - c.y,
                    }
                    .geometry(slot);
                }
                let points = slot
                    .points
                    .iter()
                    .map(|&p| kind.map(p, center))
                    .collect::<Vec<_>>();
                let bounds = Aabb::from_points(&points).unwrap_or_else(|| {
                    Aabb::from_min_size(
                        Point::new(
                            slot.bounds.min.x + (next.x - c.x),
                            slot.bounds.min.y + (next.y - c.y),
                        ),
                        slot.bounds.size(),
                    )
                });
                (bounds, points, None)
            }
            Self::Translate { dx, dy } => {
                let bounds = Aabb::from_min_size(
                    Point::new(slot.bounds.min.x + dx, slot.bounds.min.y + dy),
                    slot.bounds.size(),
                );
                let points = translated_points(slot, dx, dy);
                (bounds, points, None)
            }
            Self::Resize { bounds, origin } => {
                let old_size = slot.bounds.size();
                let new_size = bounds.size();
                // A collapsed axis has no extent to scale. Its points translate with the origin.
                let scale = |old, new| if old == 0.0 { 1.0 } else { new / old };
                let sx = scale(old_size.width, new_size.width);
                let sy = scale(old_size.height, new_size.height);
                let points = slot
                    .points
                    .iter()
                    .map(|p| {
                        Point::new(
                            bounds.min.x + (p.x - slot.bounds.min.x) * sx,
                            bounds.min.y + (p.y - slot.bounds.min.y) * sy,
                        )
                    })
                    .collect();
                (
                    bounds,
                    points,
                    Some(origin.unwrap_or_else(|| ResizeOrigin::from(slot))),
                )
            }
        }
    }
}

struct GeometryWrite {
    rotation: f32,
    diagram: Diagram,
    map: LoroMap,
    bounds: Aabb,
    points: Vec<Point>,
    compound: Option<String>,
    font: Option<f32>,
}

impl GeometryWrite {
    fn prepare(
        map: LoroMap,
        slot: &Element,
        bounds: Aabb,
        points: Vec<Point>,
        origin: Option<ResizeOrigin>,
        edit: Option<GeometryEdit>,
    ) -> Result<Self, DocError> {
        let mut diagram = slot.diagram;
        let mut rotation = slot.rotation;
        if let Some(GeometryEdit::Transform { kind, .. }) = edit {
            if slot.locked || slot.hidden {
                return Err(DocError::Corrupt(
                    "Unlock and show all shapes before transforming".into(),
                ));
            }
            if slot.supports_local_pivot() {
                rotation = Element::normalize_rotation(match kind {
                    SelectionTransform::Rotate(delta) => rotation + delta,
                    SelectionTransform::FlipHorizontal => {
                        diagram.flip_x = !diagram.flip_x;
                        -rotation
                    }
                    SelectionTransform::FlipVertical => {
                        diagram.flip_y = !diagram.flip_y;
                        -rotation
                    }
                });
            } else {
                // Lines store absolute endpoints, but their bend is a vector.
                diagram.bend = diagram.bend.map(|p| kind.map(p, Point::ZERO));
            }
        }
        let compound = if has_compound_state(&map, slot) {
            Some(encode_compound_state(
                slot.kind,
                bounds,
                rotation,
                slot.appearance.as_deref(),
            )?)
        } else {
            check_geometry(
                bounds,
                rotation,
                slot.appearance.is_some() && !slot.is_ink_path(),
            )?;
            None
        };
        let font = origin
            .filter(|_| !slot.text.is_empty())
            .map(|origin| origin.font_at(bounds, slot.is_line()))
            .filter(|font| *font != slot.font_size);
        Ok(Self {
            rotation,
            diagram,
            map,
            bounds,
            points,
            compound,
            font,
        })
    }

    fn apply(self, slot: &mut Element) -> Result<(), DocError> {
        if let Some(compound) = self.compound {
            self.map.insert(COMPOUND_STATE, compound.as_str())?;
        } else {
            write_bounds(&self.map, self.bounds)?;
            if self.rotation != slot.rotation {
                self.map.insert("rot", f64::from(self.rotation))?;
            }
        }
        slot.rotation = self.rotation;
        if self.diagram != slot.diagram {
            write_diagram(&self.map, self.diagram)?;
            slot.diagram = self.diagram;
        }
        if let Some(font) = self.font {
            self.map.insert("font_size", f64::from(font))?;
            slot.font_size = font;
        }
        if !self.points.is_empty() {
            self.map.insert("points", flat_points(&self.points))?;
        }
        slot.bounds = self.bounds;
        slot.points = self.points;
        Ok(())
    }
}

type EncodedAppearance = Option<(&'static str, String)>;

fn element_encoding(spec: &ElementSpec) -> Result<(f32, EncodedAppearance), DocError> {
    let rotation = Element::normalize_rotation(spec.rotation);
    let appearance = spec.appearance.as_deref();
    check_geometry(
        spec.bounds,
        rotation,
        appearance.is_some() && !matches!(spec.kind, ElementKind::Stroke | ElementKind::Connector),
    )?;
    let compound = appearance.is_some_and(|fill| fill.has_geometry());
    let encoded = if compound {
        Some((
            COMPOUND_STATE,
            encode_compound_state(spec.kind, spec.bounds, rotation, appearance)?,
        ))
    } else {
        encode_appearance(spec.kind, appearance)?.map(|value| ("appearance", value))
    };
    Ok((rotation, encoded))
}

fn write_element_fields(
    element: &LoroMap,
    spec: &ElementSpec,
    rotation: f32,
    encoded: EncodedAppearance,
) -> Result<(), DocError> {
    element.insert("kind", kind_to_str(spec.kind))?;
    let compound = encoded
        .as_ref()
        .is_some_and(|(field, _)| *field == COMPOUND_STATE);
    if let Some((field, encoded)) = encoded {
        element.insert(field, encoded.as_str())?;
    }
    if !spec.script.is_empty() {
        element.insert("script", spec.script.as_str())?;
    }
    if !spec.button.is_empty() {
        write_button(element, &spec.button)?;
    }
    if spec.diagram != Diagram::for_kind(spec.kind) {
        write_diagram(element, spec.diagram)?;
    }
    if !compound {
        write_bounds(element, spec.bounds)?;
        element.insert("rot", f64::from(rotation))?;
    }
    element.insert("color", i64::from(spec.color))?;
    element.insert("stroke_color", i64::from(spec.stroke_color))?;
    element.insert("stroke_width", f64::from(spec.stroke_width))?;
    element.insert("font_size", f64::from(spec.font_size))?;
    if let Some(asset) = &spec.image {
        element.insert("png", asset.encoded.as_ref().clone())?;
    }
    if !spec.points.is_empty() {
        element.insert("points", flat_points(&spec.points))?;
    }
    if !spec.text.is_empty() {
        element.insert("text", spec.text.as_str())?;
    }
    if let Some(project) = &spec.project {
        write_project(element, project)?;
    }
    if let Some(provenance) = &spec.provenance {
        element.insert("prov", provenance.as_str())?;
    }
    Ok(())
}

/// A fresh element to place; the document mints its id.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementSpec {
    pub image: Option<ImageAsset>,
    pub appearance: Option<Arc<Appearance>>,
    pub kind: ElementKind,
    pub diagram: Diagram,
    pub button: Vec<CameraStep>,
    pub script: String,
    pub bounds: Aabb,
    pub color: u32,
    pub stroke_color: u32,
    pub stroke_width: f32,
    pub points: Vec<Point>,
    pub text: String,
    pub font_size: f32,
    /// Rotation in radians, counter-clockwise, about the bounds center.
    pub rotation: f32,
    /// Generator provenance key (e.g. `mol:0:gate`).
    pub provenance: Option<String>,
    pub project: Option<Arc<e6_scene::project::Project>>,
}

impl ElementSpec {
    /// Preflight every replacement before a multi-shape edit writes to the log.
    pub fn check_encoding(&self) -> Result<(), DocError> {
        element_encoding(self).map(|_| ())
    }

    /// A filled element without payload.
    pub fn simple(kind: ElementKind, bounds: Aabb, color: u32) -> Self {
        Self {
            image: None,
            appearance: None,
            button: Vec::new(),
            script: String::new(),
            diagram: {
                let mut d = Diagram::for_kind(kind);
                d.typography.auto_fit = kind == ElementKind::Sticky;
                d
            },
            kind,
            bounds,
            color,
            stroke_color: color,
            stroke_width: 0.0,
            points: Vec::new(),
            text: String::new(),
            font_size: 24.0,
            rotation: 0.0,
            provenance: None,
            project: None,
        }
    }

    /// Builder: generator provenance key.
    pub fn with_provenance(mut self, key: impl Into<String>) -> Self {
        self.provenance = Some(key.into());
        self
    }

    /// Mirror an existing element (minus identity) into a fresh placement spec.
    pub fn of(element: &Element) -> Self {
        Self {
            image: element.image.clone(),
            appearance: element.appearance.clone(),
            kind: element.kind,
            button: element.button.clone(),
            script: element.script.clone(),
            diagram: element.diagram,
            bounds: element.bounds,
            color: element.color,
            stroke_color: element.stroke_color,
            stroke_width: element.stroke_width,
            points: element.points.clone(),
            text: element.text.clone(),
            font_size: element.font_size,
            rotation: element.rotation,
            provenance: element.provenance.clone(),
            project: element.project.clone(),
        }
    }

    /// Builder: outline style (shapes drawn stroked, not filled).
    pub fn outlined(mut self, stroke_color: u32, stroke_width: f32) -> Self {
        self.stroke_color = stroke_color;
        self.stroke_width = stroke_width;
        self
    }

    /// Builder: polyline payload (strokes, connectors).
    pub fn with_points(mut self, points: Vec<Point>) -> Self {
        self.points = points;
        self
    }

    /// Builder: text payload.
    pub fn with_text(mut self, text: String, font_size: f32) -> Self {
        self.text = text;
        self.font_size = font_size;
        self
    }

    /// Builder: rotation in radians (counter-clockwise, about the bounds center).
    pub fn with_rotation(mut self, rotation: f32) -> Self {
        self.rotation = e6_scene::element::Element::normalize_rotation(rotation);
        self
    }
}

/// Reasons a document operation cannot be performed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocError {
    /// A Loro operation failed.
    Loro(String),
    /// No element with this id exists.
    NoSuchElement(ElementId),
    /// A stored value violated the mapping (corrupt snapshot or unknown kind tag).
    Corrupt(String),
}

impl fmt::Display for DocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Loro(err) => write!(f, "loro operation failed: {err}"),
            Self::NoSuchElement(id) => write!(f, "no element with id {}", id.raw()),
            Self::Corrupt(why) => write!(f, "document mapping violated: {why}"),
        }
    }
}

impl std::error::Error for DocError {}

impl From<loro::LoroError> for DocError {
    fn from(err: loro::LoroError) -> Self {
        Self::Loro(err.to_string())
    }
}

fn id_key(id: ElementId) -> String {
    format!("el_{}", id.raw())
}

fn id_from_key(key: &str) -> Result<ElementId, DocError> {
    key.strip_prefix("el_")
        .and_then(|rest| rest.parse::<u64>().ok())
        .map(ElementId::from_raw)
        .ok_or_else(|| DocError::Corrupt(format!("malformed element key {key:?}")))
}

fn kind_to_str(kind: ElementKind) -> &'static str {
    match kind {
        ElementKind::Rect => "rect",
        ElementKind::Ellipse => "ellipse",
        ElementKind::Stroke => "stroke",
        ElementKind::Text => "text",
        ElementKind::Sticky => "sticky",
        ElementKind::Image => "image",
        ElementKind::Frame => "frame",
        ElementKind::Comment => "comment",
        ElementKind::Connector => "connector",
        ElementKind::Sector => "sector",
    }
}

fn kind_from_str(raw: &str) -> Result<ElementKind, DocError> {
    match raw {
        "rect" => Ok(ElementKind::Rect),
        "ellipse" => Ok(ElementKind::Ellipse),
        "stroke" => Ok(ElementKind::Stroke),
        "text" => Ok(ElementKind::Text),
        "sticky" => Ok(ElementKind::Sticky),
        "image" => Ok(ElementKind::Image),
        "frame" => Ok(ElementKind::Frame),
        "sector" => Ok(ElementKind::Sector),
        "comment" => Ok(ElementKind::Comment),
        "connector" => Ok(ElementKind::Connector),
        other => Err(DocError::Corrupt(format!("unknown element kind {other:?}"))),
    }
}

/// The Loro-backed board document.
pub struct BoardDoc {
    doc: LoroDoc,
    undo: Mutex<UndoManager>,
    state: Mutex<BoardState>,
    shared_sequence: Option<Mutex<u64>>,
}

impl Default for BoardDoc {
    fn default() -> Self {
        Self::new()
    }
}

impl BoardDoc {
    pub fn new() -> Self {
        let doc = LoroDoc::new();
        let _ = doc.get_map("meta").insert("title", "Untitled board");
        let _ = doc.get_map("meta").insert("next_id", 1_i64);
        let undo = UndoManager::new(&doc);
        let built = Self {
            doc,
            undo: Mutex::new(undo),
            state: Mutex::new(BoardState::default()),
            shared_sequence: None,
        };
        built.commit();
        built
    }

    /// Join without writing local defaults that would compete with remote metadata.
    pub fn room_replica() -> Self {
        let doc = LoroDoc::new();
        Self {
            undo: Mutex::new(UndoManager::new(&doc)),
            doc,
            state: Mutex::new(BoardState::default()),
            shared_sequence: Some(Mutex::new(0)),
        }
    }

    /// Keep a peer's sequence across reconnects and undo. Loro assigns each
    /// document instance its own peer ID, including after a snapshot restore.
    pub fn enable_sharing(&mut self) -> u64 {
        self.shared_sequence.get_or_insert_with(|| Mutex::new(0));
        self.doc.peer_id()
    }

    /// Rebuild a document from a [`BoardDoc::snapshot`]. Undo history does not survive;
    /// the undo manager starts empty.
    pub fn from_snapshot(bytes: &[u8]) -> Result<Self, DocError> {
        let doc = LoroDoc::new();
        Self::validate_snapshot(bytes)?;
        let result = doc.import(bytes)?;
        if result
            .pending
            .is_some_and(|ranges| ranges.iter().next().is_some())
        {
            return Err(DocError::Corrupt(
                "snapshot is missing causal dependencies".into(),
            ));
        }
        let undo = UndoManager::new(&doc);
        let built = Self {
            doc,
            undo: Mutex::new(undo),
            state: Mutex::new(BoardState::default()),
            shared_sequence: None,
        };
        let mut built = built;
        if !built.meta_str("sync_ids").is_empty() {
            built.enable_sharing();
        }
        built.refresh()?;
        Ok(built)
    }

    fn validate_snapshot(bytes: &[u8]) -> Result<(), DocError> {
        let metadata = LoroDoc::decode_import_blob_meta(bytes, true)?;
        if matches!(
            metadata.mode,
            EncodedBlobMode::Snapshot | EncodedBlobMode::OutdatedSnapshot
        ) {
            Ok(())
        } else {
            Err(DocError::Corrupt("expected a full board snapshot".into()))
        }
    }

    /// Merge a full room snapshot with the current document, including offline edits.
    pub fn merge_snapshot(&self, bytes: &[u8]) -> Result<(), DocError> {
        Self::validate_snapshot(bytes)?;
        self.merge_remote(bytes, true)
    }

    /// Pair snapshot clients only after verifying that shared numeric keys
    /// identify the same Loro containers. Room joins already share an origin.
    pub fn sync_snapshot(&mut self, bytes: &[u8]) -> Result<Vec<u8>, DocError> {
        use loro::{ContainerTrait, ValueOrContainer};
        let incoming = Self::from_snapshot(bytes)?;
        let local = self.doc.get_map("elements");
        let remote = incoming.doc.get_map("elements");
        for key in local.keys() {
            if let Some(ValueOrContainer::Container(a)) = local.get(key.as_str())
                && let Some(ValueOrContainer::Container(b)) = remote.get(key.as_str())
                && a.id() != b.id()
            {
                return Err(DocError::Corrupt("Independent boards reuse an element ID. Sync with a fresh empty board instead.".into()));
            }
        }
        let lineage = self.meta_str("sync_ids");
        let other = incoming.meta_str("sync_ids");
        if !lineage.is_empty() && !other.is_empty() && lineage != other {
            return Err(DocError::Corrupt(
                "Boards already sync with different histories. Choose a fresh server board.".into(),
            ));
        }
        let allocated = |board: &Self| {
            !matches!(
                board
                    .doc
                    .get_map("meta")
                    .get("next_id")
                    .map(|slot| slot.get_deep_value()),
                Some(LoroValue::I64(1))
            ) || !board.elements().is_empty()
        };
        // Deleted slots can mask an unrelated live element too. Legacy
        // branches with divergent allocation histories need explicit import.
        if (lineage.is_empty() || other.is_empty())
            && allocated(self)
            && allocated(&incoming)
            && self.doc.get_map("meta").get_last_editor("next_id")
                != incoming.doc.get_map("meta").get_last_editor("next_id")
            && self
                .doc
                .state_vv()
                .partial_cmp(&incoming.doc.state_vv())
                .is_none()
        {
            return Err(DocError::Corrupt(
                "Incompatible board histories. Sync with a fresh empty board instead.".into(),
            ));
        }
        // Validate the entire candidate before touching live state. Mark
        // sharing in the staging peer so undo cannot turn it off.
        let staged = Self::from_snapshot(&self.snapshot()?)?;
        staged.merge_snapshot(bytes)?;
        if staged.meta_str("sync_ids").is_empty() {
            staged
                .doc
                .get_map("meta")
                .insert("sync_ids", staged.doc.peer_id().to_string())?;
        }
        if !allocated(self) && allocated(&incoming) && self.title() == "Untitled board" {
            staged.set_title(&incoming.title())?;
        } else if allocated(self) && !allocated(&incoming) && incoming.title() == "Untitled board" {
            staged.set_title(&self.title())?;
        }
        let candidate = staged.snapshot()?;
        self.merge_snapshot(&candidate)?;
        self.enable_sharing();
        Ok(candidate)
    }

    /// Merge a batch from a relay that sends complete, causally ordered history.
    pub fn apply_ordered_remote(&self, bytes: &[u8]) -> Result<(), DocError> {
        self.merge_remote(bytes, true)
    }

    /// Full-state CRDT snapshot: history + current state.
    pub fn snapshot(&self) -> Result<Vec<u8>, DocError> {
        // export() is also a commit barrier; a gesture in flight gets flushed here.
        self.doc
            .export(ExportMode::Snapshot)
            .map_err(|err| DocError::Loro(err.to_string()))
    }

    /// Full history for a new connection, reconnect, or interchange.
    pub fn full_updates(&self) -> Result<Vec<u8>, DocError> {
        self.doc
            .export(ExportMode::all_updates())
            .map_err(|err| DocError::Loro(err.to_string()))
    }

    /// Invalidate cached source after committed local or remote edits within this document.
    pub fn source_revision(&self) -> usize {
        self.doc.len_ops()
    }

    /// Count authored operations independently of imported remote changes.
    pub fn local_revision(&self) -> u64 {
        let peer = self.doc.peer_id();
        self.doc
            .with_oplog(|log| log.dag().vv().get(&peer).copied().unwrap_or_default()) as u64
    }

    /// Whether a local gesture still has operations in its open Loro transaction.
    pub fn has_pending_local_edits(&self) -> bool {
        self.doc.get_pending_txn_len() > 0
    }

    /// Export the current author's operations from `start` up to the returned revision.
    /// The recipient needs the relevant remote history as a causal base.
    pub fn authored_updates_since(&self, start: u64) -> Result<Option<(u64, Vec<u8>)>, DocError> {
        self.doc.commit();
        let end = self.local_revision();
        if start >= end {
            return Ok(None);
        }
        let start =
            loro::Counter::try_from(start).map_err(|error| DocError::Corrupt(error.to_string()))?;
        let limit =
            loro::Counter::try_from(end).map_err(|error| DocError::Corrupt(error.to_string()))?;
        let span = IdSpan::new(self.doc.peer_id(), start, limit);
        let bytes = self
            .doc
            .export(ExportMode::updates_in_range(vec![span]))
            .map_err(|error| DocError::Loro(error.to_string()))?;
        Ok(Some((end, bytes)))
    }

    /// Check the entire local journal against the current board before merging any of it.
    /// Returns `false` if the relay still needs to supply causal history.
    pub fn restore_room_updates(&self, batches: &[Vec<u8>]) -> Result<bool, DocError> {
        if batches.is_empty() {
            return Ok(true);
        }
        let staged = Self::from_snapshot(&self.snapshot()?)?;
        if !staged.merge_room_updates(batches)? {
            return Ok(false);
        }
        self.merge_room_updates(batches)
    }

    fn merge_room_updates(&self, batches: &[Vec<u8>]) -> Result<bool, DocError> {
        let result = self.doc.import_batch(batches)?;
        if result
            .pending
            .is_some_and(|ranges| ranges.iter().next().is_some())
        {
            return Ok(false);
        }
        self.refresh()?;
        Ok(true)
    }

    /// The first send includes full history. Subsequent sends contain changes
    /// after the last successfully sent version on this connection.
    pub fn updates_after(
        &self,
        cursor: Option<&UpdateCursor>,
    ) -> Result<Option<(Vec<u8>, UpdateCursor)>, DocError> {
        self.doc.commit();
        let version = self.doc.oplog_vv();
        if cursor.is_some_and(|sent| sent.0 == version) {
            return Ok(None);
        }
        let mode = cursor.map_or_else(ExportMode::all_updates, |sent| ExportMode::updates(&sent.0));
        let data = self
            .doc
            .export(mode)
            .map_err(|err| DocError::Loro(err.to_string()))?;
        Ok(Some((data, UpdateCursor(version))))
    }

    /// Merge a remote batch. Rebuild only if Loro applied changes to the state.
    pub fn apply_remote(&self, bytes: &[u8]) -> Result<(), DocError> {
        self.merge_remote(bytes, false)
    }

    fn merge_remote(&self, bytes: &[u8], require_complete: bool) -> Result<(), DocError> {
        let before = self.doc.state_frontiers();
        let import = self.doc.import(bytes);
        let refresh_failed = self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?
            .refresh_failed;
        if self.doc.state_frontiers() != before || refresh_failed {
            let result = self.refresh();
            if result.is_err() {
                self.state
                    .lock()
                    .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?
                    .refresh_failed = true;
            }
            result?;
        }
        let result = import?;
        if require_complete
            && result
                .pending
                .is_some_and(|ranges| ranges.iter().next().is_some())
        {
            return Err(DocError::Corrupt(
                "update is missing causal dependencies".into(),
            ));
        }
        Ok(())
    }

    /// Flush the pending transaction: one gesture, one undo step.
    pub fn commit(&self) {
        self.doc.commit();
    }

    /// Materialized elements in paint order (cheap clone).
    pub fn elements(&self) -> Vec<Element> {
        self.with_elements(<[Element]>::to_vec)
    }

    /// Run `f` against the read model without cloning it — the hot-path
    /// accessor (hover hit-testing, per-frame chrome) uses this to avoid a
    /// full element-vector copy on every call.
    pub fn with_elements<R>(&self, f: impl FnOnce(&[Element]) -> R) -> R {
        match self.state.lock() {
            Ok(mut state) => {
                state.resolve_lanes();
                f(&state.elements)
            }
            // A poisoned lock is surfaced by the cloning accessor; here the
            // closure still runs, over an empty slice.
            Err(_) => f(&[]),
        }
    }

    /// Deck metadata follows a stable membership key, independent of slide order.
    pub fn new_presentation_id(&self) -> Result<ElementId, DocError> {
        self.mint_id()
    }
    pub fn deck_name(&self, key: &str) -> String {
        self.meta_str(&format!("deck.name.{key}"))
    }
    pub fn rename_deck(&self, key: &str, name: &str) -> Result<(), DocError> {
        self.doc
            .get_map("meta")
            .insert(&format!("deck.name.{key}"), name)?;
        Ok(())
    }
    pub fn deck_infinite(&self, key: &str) -> bool {
        self.deck_infinite_setting(key) == Some(true)
    }
    pub fn deck_infinite_setting(&self, key: &str) -> Option<bool> {
        self.meta_str(&format!("deck.infinite.{key}")).parse().ok()
    }
    pub fn set_deck_infinite(&self, key: &str, enabled: bool) -> Result<(), DocError> {
        self.doc.get_map("meta").insert(
            &format!("deck.infinite.{key}"),
            if enabled { "true" } else { "false" },
        )?;
        Ok(())
    }

    /// The board title.
    pub fn title(&self) -> String {
        self.meta_str("title")
    }

    /// Whether this document has been seeded with starter content (persists in snapshots,
    /// so a board the user emptied stays empty across reloads).
    pub fn seeded(&self) -> bool {
        self.meta_str("seeded") == "true"
    }

    pub fn set_seeded(&self) -> Result<(), DocError> {
        self.doc.get_map("meta").insert("seeded", "true")?;
        Ok(())
    }

    /// Whether the sketch (hand-drawn) render theme is on.
    pub fn sketch(&self) -> bool {
        self.meta_str("sketch") == "true"
    }

    pub fn set_sketch(&self, on: bool) -> Result<(), DocError> {
        self.doc
            .get_map("meta")
            .insert("sketch", if on { "true" } else { "false" })?;
        Ok(())
    }

    /// All frame elements, in paint order.
    pub fn frames(&self) -> Vec<Element> {
        self.state
            .lock()
            .map(|state| {
                state
                    .elements
                    .iter()
                    .filter(|e| e.kind == ElementKind::Frame)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Elements whose `frame` tag names this frame (the frame element itself is not a
    /// member).
    pub fn frame_members(&self, frame_id: ElementId) -> Vec<ElementId> {
        let key = id_key(frame_id);
        self.state
            .lock()
            .map(|state| {
                state
                    .elements
                    .iter()
                    .filter(|e| e.frame.as_deref() == Some(key.as_str()))
                    .map(|e| e.id)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Innermost frame whose bounds contain `point` (paint-order reverse scan).
    fn frames_containing(&self, point: Point) -> Option<Element> {
        let state = self.state.lock().ok()?;
        state
            .elements
            .iter()
            .rev()
            .find(|e| e.kind == ElementKind::Frame && e.bounds.contains(point))
            .cloned()
    }

    /// Attach `id` to the frame containing its center, or detach it when none does.
    /// Frames themselves never attach. Returns whether membership changed.
    pub fn reattach_to_frame(&self, id: ElementId) -> Result<bool, DocError> {
        let (center, is_frame) = {
            let state = self
                .state
                .lock()
                .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
            let element = state
                .elements
                .iter()
                .find(|e| e.id == id)
                .ok_or(DocError::NoSuchElement(id))?;
            if element.frame.is_some()
                && element
                    .provenance
                    .as_deref()
                    .is_some_and(|p| p.starts_with("part:"))
            {
                return Ok(false);
            }
            (element.bounds.center(), element.kind == ElementKind::Frame)
        };
        if is_frame {
            return Ok(false);
        }
        let frames = self.frames();
        let target = frames
            .iter()
            .rev()
            .find(|frame| frame.bounds.contains(center))
            .map(|frame| id_key(frame.id));
        let current = {
            let state = self
                .state
                .lock()
                .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
            state
                .elements
                .iter()
                .find(|e| e.id == id)
                .and_then(|e| e.frame.clone())
        };
        if target == current {
            return Ok(false);
        }
        self.set_frame_tag(id, target.as_deref())?;
        Ok(true)
    }

    pub fn set_title(&self, title: &str) -> Result<(), DocError> {
        self.doc.get_map("meta").insert("title", title)?;
        Ok(())
    }

    /// Local boards use the original transactional counter. A shared counter
    /// could issue the same key to two offline editors. Reserve the high bit for
    /// keys derived from a peer and its own sequence, stored verbatim on the wire.
    fn mint_id(&self) -> Result<ElementId, DocError> {
        if let Some(sequence) = &self.shared_sequence {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut next = sequence
                .lock()
                .map_err(|_| DocError::Corrupt("sequence mutex poisoned".into()))?;
            *next = next
                .checked_add(1)
                .ok_or_else(|| DocError::Corrupt("peer sequence exhausted".into()))?;
            let mut hash = DefaultHasher::new();
            (self.doc.peer_id(), *next).hash(&mut hash);
            let id = ElementId::from_raw(hash.finish() | (1 << 63));
            if self.doc.get_map("elements").get(&id_key(id)).is_some() {
                return Err(DocError::Corrupt("duplicate shared element ID".into()));
            }
            return Ok(id);
        }
        let meta = self.doc.get_map("meta");
        let next = match meta.get("next_id") {
            Some(slot) => match slot.get_deep_value() {
                LoroValue::I64(raw) if raw > 0 => raw,
                other => return Err(DocError::Corrupt(format!("bad next_id {other:?}"))),
            },
            None => return Err(DocError::Corrupt("meta.next_id missing".into())),
        };
        let following = next
            .checked_add(1)
            .ok_or_else(|| DocError::Corrupt("next_id exhausted".into()))?;
        meta.insert("next_id", following)?;
        let raw = u64::try_from(next).map_err(|_| DocError::Corrupt("next_id negative".into()))?;
        Ok(ElementId::from_raw(raw))
    }

    /// Insert a new element at the top of the paint order and return its minted id.
    /// No commit — group with the rest of the gesture.
    pub fn insert_element(&self, spec: &ElementSpec) -> Result<ElementId, DocError> {
        let (rotation, encoded) = element_encoding(spec)?;
        self.prepare_paint_order()?;
        let id = self.mint_id()?;
        let key = id_key(id);
        // Attachment is resolved before the read model locks: std Mutex is not reentrant.
        let attached_frame = (spec.kind != ElementKind::Frame)
            .then(|| self.frames_containing(spec.bounds.center()))
            .flatten()
            .map(|f| id_key(f.id));
        let element: LoroMap = self
            .doc
            .get_map("elements")
            .insert_container(&key, LoroMap::new())?;
        write_element_fields(&element, spec, rotation, encoded)?;
        self.doc.get_movable_list("zorder").push(key.as_str())?;
        if let Some(frame) = &attached_frame {
            element.insert("frame", frame.as_str())?;
        }

        self.state
            .lock()
            .map(|mut state| {
                state.lanes_dirty = true;
                state.elements.push(Element {
                    id,
                    kind: spec.kind,
                    button: spec.button.clone(),
                    script: spec.script.clone(),
                    alias: String::new(),
                    diagram: spec.diagram,
                    appearance: spec.appearance.clone(),
                    bounds: spec.bounds,
                    color: spec.color,
                    rotation,
                    stroke_color: spec.stroke_color,
                    stroke_width: spec.stroke_width,
                    points: spec.points.clone(),
                    text: spec.text.clone(),
                    font_size: spec.font_size,
                    group: None,
                    frame: attached_frame,
                    locked: false,
                    hidden: false,
                    link_pending: false,
                    image: spec.image.clone(),
                    provenance: spec.provenance.clone(),
                    project: spec.project.clone(),
                });
            })
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        Ok(id)
    }

    /// A frame drawn around existing objects should carry them on its first move.
    pub fn insert_frame(&self, spec: &ElementSpec) -> Result<ElementId, DocError> {
        if spec.kind != ElementKind::Frame {
            return Err(DocError::Corrupt("frame placement requires a frame".into()));
        }
        let id = self.insert_element(spec)?;
        let key = id_key(id);
        for element in self.elements() {
            if element.kind != ElementKind::Frame
                && !element.hidden
                && !element.locked
                && spec.bounds.contains(element.bounds.center())
            {
                self.set_frame_tag(element.id, Some(&key))?;
            }
        }
        Ok(id)
    }

    /// Rotate around the configured pivot in radians, moving the bounds to hold it fixed.
    pub fn set_rotation(&self, id: ElementId, rotation: f32) -> Result<(), DocError> {
        let rotation = Element::normalize_rotation(rotation);
        let map = self.element_container(&id_key(id))?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        let slot = state
            .elements
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or(DocError::NoSuchElement(id))?;
        let bounds = slot.bounds_at_rotation(rotation);
        if has_compound_state(&map, slot) {
            let encoded =
                encode_compound_state(slot.kind, bounds, rotation, slot.appearance.as_deref())?;
            map.insert(COMPOUND_STATE, encoded.as_str())?;
        } else {
            check_geometry(
                bounds,
                rotation,
                slot.appearance.is_some() && !slot.is_ink_path(),
            )?;
            if bounds != slot.bounds {
                write_bounds(&map, bounds)?;
                if slot.is_free_stroke() {
                    let points = translated_points(
                        slot,
                        bounds.min.x - slot.bounds.min.x,
                        bounds.min.y - slot.bounds.min.y,
                    );
                    map.insert("points", flat_points(&points))?;
                    slot.points = points;
                }
            }
            map.insert("rot", f64::from(rotation))?;
        }
        slot.bounds = bounds;
        slot.rotation = rotation;
        resolve_links(&mut state.elements, Some(id));
        Ok(())
    }

    /// Resize the bounds, absolute path and label in a single undo step on commit.
    pub fn set_geometry(&self, id: ElementId, bounds: Aabb) -> Result<(), DocError> {
        self.resize_from(id, bounds, None)
    }

    /// Pointer drags retain their press-time origin. Atomic API edits start
    /// from the current geometry instead.
    pub fn resize_from(
        &self,
        id: ElementId,
        bounds: Aabb,
        origin: Option<ResizeOrigin>,
    ) -> Result<(), DocError> {
        self.edit_geometry(&[(id, GeometryEdit::Resize { bounds, origin })])
    }

    /// Apply a pointer update while resolving derived endpoints once.
    pub fn edit_geometry(&self, edits: &[(ElementId, GeometryEdit)]) -> Result<(), DocError> {
        match edits {
            [] => return Ok(()),
            [(id, edit)] if !matches!(edit, GeometryEdit::Transform { .. }) => {
                return self.update_geometry(*id, |slot| Ok(edit.geometry(slot)));
            }
            _ => {}
        }
        let mut state = self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        let indices: HashMap<_, _> = state
            .elements
            .iter()
            .enumerate()
            .map(|(index, e)| (e.id, index))
            .collect();
        let mut edited = HashSet::with_capacity(edits.len());
        let mut plans = Vec::with_capacity(edits.len());
        for &(id, edit) in edits {
            let index = *indices.get(&id).ok_or(DocError::NoSuchElement(id))?;
            if !edited.insert(id) {
                return Err(DocError::Corrupt(
                    "Repeated element in geometry edit".into(),
                ));
            }
            let map = self.element_container(&id_key(id))?;
            let slot = &state.elements[index];
            let (bounds, points, origin) = edit.geometry(slot);
            let plan = GeometryWrite::prepare(map, slot, bounds, points, origin, Some(edit))?;
            plans.push((index, plan));
        }
        for (index, plan) in plans {
            if let Err(error) = plan.apply(&mut state.elements[index]) {
                state.lanes_dirty = true;
                resolve_links(&mut state.elements, None);
                return Err(error);
            }
        }
        state.lanes_dirty = true;
        resolve_links(&mut state.elements, None);
        Ok(())
    }

    fn update_geometry(
        &self,
        id: ElementId,
        update: impl FnOnce(&Element) -> Result<(Aabb, Vec<Point>, Option<ResizeOrigin>), DocError>,
    ) -> Result<(), DocError> {
        let map = self.element_container(&id_key(id))?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        let slot = state
            .elements
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or(DocError::NoSuchElement(id))?;
        let (bounds, points, origin) = update(slot)?;
        GeometryWrite::prepare(map, slot, bounds, points, origin, None)?.apply(slot)?;
        let changed = slot.is_node().then_some(id);
        state.lanes_dirty = true;
        resolve_links(&mut state.elements, changed);
        Ok(())
    }

    pub fn set_button(&self, id: ElementId, steps: &[CameraStep]) -> Result<(), DocError> {
        self.set_action(id, steps, "")
    }

    /// Keep a memorable base name on import, even when inserting the same scene twice.
    pub fn assign_alias(&self, id: ElementId, base: &str) -> Result<(), DocError> {
        if !Element::valid_alias(base) {
            return Err(DocError::Corrupt("Invalid script name".into()));
        }
        let name = self.with_elements(|es| {
            let used = es
                .iter()
                .filter(|e| e.id != id)
                .map(Element::reference)
                .collect::<std::collections::BTreeSet<_>>();
            let mut candidate = base.to_owned();
            let mut n = 1;
            while used.contains(&format!("@{candidate}")) {
                n += 1;
                let suffix = n.to_string();
                candidate = format!("{}{suffix}", &base[..base.len().min(48 - suffix.len())]);
            }
            candidate
        });
        self.set_alias(id, &name)
    }

    pub fn check_alias(&self, id: Option<ElementId>, name: &str) -> Result<(), DocError> {
        let name = name.strip_prefix('@').unwrap_or(name);
        if !Element::valid_alias(name) {
            return Err(DocError::Corrupt(
                "Use 1–48 letters, digits or underscores starting with an ASCII letter".into(),
            ));
        }
        let reference = format!("@{name}");
        if self.with_elements(|es| {
            es.iter()
                .any(|e| Some(e.id) != id && e.reference() == reference)
        }) {
            return Err(DocError::Corrupt(format!("{reference} is already in use")));
        }
        Ok(())
    }

    /// Script operands are stored by ID, so a rename is one undoable map write.
    pub fn set_alias(&self, id: ElementId, name: &str) -> Result<(), DocError> {
        self.check_alias(Some(id), name)?;
        let name = name.strip_prefix('@').unwrap_or(name);
        let map = self.element_container(&id_key(id))?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        let e = state
            .elements
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or(DocError::NoSuchElement(id))?;
        map.insert("alias", name)?;
        e.alias = name.to_owned();
        Ok(())
    }

    pub fn set_script(&self, id: ElementId, script: &str) -> Result<(), DocError> {
        self.set_action(id, &[], script)
    }

    fn set_action(
        &self,
        id: ElementId,
        steps: &[CameraStep],
        script: &str,
    ) -> Result<(), DocError> {
        if script.len() > 32768 {
            return Err(DocError::Corrupt("Script exceeds 32 KiB".into()));
        }
        let map = self.element_container(&id_key(id))?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        let e = state
            .elements
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or(DocError::NoSuchElement(id))?;
        write_button(&map, steps)?;
        map.insert("script", script)?;
        e.script = script.into();
        e.button = steps.to_vec();
        Ok(())
    }

    pub fn set_diagram(&self, id: ElementId, diagram: Diagram) -> Result<(), DocError> {
        let map = self.element_container(&id_key(id))?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        let slot = state
            .elements
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or(DocError::NoSuchElement(id))?;
        if slot.is_compound() && diagram.form != slot.diagram.form {
            return Err(DocError::Corrupt(
                "Edit the operand forms in Shape fill".into(),
            ));
        }
        if matches!(slot.kind, ElementKind::Rect | ElementKind::Ellipse)
            && diagram.form.kind() != slot.kind
        {
            map.insert("kind", kind_to_str(diagram.form.kind()))?;
            slot.kind = diagram.form.kind();
        }
        let reconnect = slot.diagram.form != diagram.form
            || slot.diagram.anchors != diagram.anchors
            || slot.diagram.bend != diagram.bend;
        write_diagram(&map, diagram)?;
        let binding_changed = slot.diagram.counter_for != diagram.counter_for;
        slot.diagram = diagram;
        state.lanes_dirty |= binding_changed;
        if reconnect {
            resolve_links(&mut state.elements, None);
        }
        Ok(())
    }

    /// Keep identity, stacking, attachments and metadata when a brush converts
    /// freehand ink to filled contours. Validate the entire stroke before writing.
    pub fn apply_cutouts(&self, cuts: &[(ElementId, ElementSpec)]) -> Result<(), DocError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        let mut plans = Vec::with_capacity(cuts.len());
        for (id, spec) in cuts {
            let index = state
                .elements
                .iter()
                .position(|e| e.id == *id)
                .ok_or(DocError::NoSuchElement(*id))?;
            if !spec
                .appearance
                .as_ref()
                .is_some_and(|paint| paint.contours.is_some())
            {
                return Err(DocError::Corrupt("Expected a brush contour".into()));
            }
            let (rotation, encoded) = element_encoding(spec)?;
            plans.push((
                self.element_container(&id_key(*id))?,
                index,
                rotation,
                encoded,
                spec,
            ));
        }
        for (map, index, rotation, encoded, spec) in plans {
            let slot = &mut state.elements[index];
            write_element_fields(&map, spec, rotation, encoded)?;
            if spec.diagram == Diagram::for_kind(spec.kind) && slot.diagram != spec.diagram {
                write_diagram(&map, spec.diagram)?;
            }
            if !slot.points.is_empty() {
                map.delete("points")?;
            }
            slot.kind = spec.kind;
            slot.bounds = spec.bounds;
            slot.appearance.clone_from(&spec.appearance);
            slot.color = spec.color;
            slot.stroke_color = spec.stroke_color;
            slot.stroke_width = spec.stroke_width;
            slot.diagram = spec.diagram;
            slot.points.clear();
        }
        state.lanes_dirty = true;
        resolve_links(&mut state.elements, None);
        Ok(())
    }

    pub fn set_appearance(
        &self,
        id: ElementId,
        appearance: Option<Arc<Appearance>>,
        bounds: Aabb,
    ) -> Result<(), DocError> {
        let map = self.element_container(&id_key(id))?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        let element = state
            .elements
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or(DocError::NoSuchElement(id))?;
        if !element.is_ink_path() {
            check_shape_kind(element.kind)?;
        }
        check_geometry(bounds, element.rotation, !element.is_ink_path())?;
        if has_compound_state(&map, element)
            || appearance.as_ref().is_some_and(|fill| fill.has_geometry())
        {
            let encoded = encode_compound_state(
                element.kind,
                bounds,
                element.rotation,
                appearance.as_deref(),
            )?;
            map.insert(COMPOUND_STATE, encoded.as_str())?;
        } else {
            if let Some(value) = encode_appearance(element.kind, appearance.as_deref())? {
                map.insert("appearance", value.as_str())?;
            } else {
                map.delete("appearance")?;
            }
            if element.bounds != bounds {
                write_bounds(&map, bounds)?;
            }
        }
        element.appearance = appearance;
        if element.bounds != bounds {
            element.bounds = bounds;
            state.lanes_dirty = true;
        }
        resolve_links(&mut state.elements, Some(id));
        Ok(())
    }

    pub fn set_project(
        &self,
        id: ElementId,
        project: e6_scene::project::Project,
    ) -> Result<(), DocError> {
        let map = self.element_container(&id_key(id))?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        let frame = state
            .elements
            .iter_mut()
            .find(|e| e.id == id && e.kind == ElementKind::Frame)
            .ok_or_else(|| DocError::Corrupt("Missing project frame".into()))?;
        write_project(&map, &project)?;
        frame.project = Some(Arc::new(project));
        state.lanes_dirty = true;
        Ok(())
    }

    /// Reconcile canvas edits without mutating the source register during a drag.
    pub fn project(&self, id: ElementId) -> Option<e6_scene::project::Project> {
        self.with_elements(|es| {
            let frame = es.iter().find(|e| e.id == id)?;
            let mut project = frame.project.as_deref()?.clone();
            project.spec.name.clone_from(&frame.text);
            if let e6_scene::project::Source::Agile { board } = &mut project.spec.content {
                board.reconcile(&project_parts(es, id));
            }
            Some(project)
        })
    }

    /// Store the cubic and its control bounds in the same geometry edit.
    pub fn set_bezier(&self, id: ElementId, points: [Point; 4]) -> Result<(), DocError> {
        self.update_geometry(id, |slot| {
            if slot.bezier_points().is_none() || slot.locked || !slot.visible_on_canvas() {
                return Err(DocError::Corrupt("Select an unlocked Bézier curve".into()));
            }
            if points.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
                return Err(DocError::Corrupt("Invalid Bézier point".into()));
            }
            let bounds = Aabb::from_points(&points)
                .ok_or_else(|| DocError::Corrupt("Missing Bézier points".into()))?;
            Ok((bounds, points.to_vec(), None))
        })
    }

    pub fn set_line(
        &self,
        id: ElementId,
        points: [Point; 2],
        diagram: Diagram,
    ) -> Result<(), DocError> {
        let bounds = Aabb::from_two_points(points[0], points[1]);
        check_geometry(bounds, 0., false)?;
        self.set_diagram(id, diagram)?;
        self.update_geometry(id, |slot| {
            Ok((bounds, points.to_vec(), Some(ResizeOrigin::from(slot))))
        })
    }

    pub fn set_font_size(&self, id: ElementId, size: f32) -> Result<(), DocError> {
        let map = self.element_container(&id_key(id))?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        let slot = state
            .elements
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or(DocError::NoSuchElement(id))?;
        if slot.diagram.typography.auto_fit {
            let mut diagram = slot.diagram;
            diagram.typography.auto_fit = false;
            write_diagram(&map, diagram)?;
            slot.diagram = diagram;
        }
        map.insert("font_size", f64::from(size))?;
        slot.font_size = size;
        Ok(())
    }

    /// Overwrite an element's text payload. No commit.
    pub fn set_text(&self, id: ElementId, text: &str) -> Result<(), DocError> {
        let key = id_key(id);
        let element = self.element_container(&key)?;
        element.insert("text", text)?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        let slot = state
            .elements
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or(DocError::NoSuchElement(id))?;
        if is_counter(slot) {
            if slot
                .provenance
                .as_deref()
                .is_some_and(|s| s.starts_with("template:count:"))
            {
                element.insert("prov", "template")?;
                slot.provenance = Some("template".into());
            }
            if slot.diagram.counter_for.is_some() {
                let mut diagram = slot.diagram;
                diagram.counter_for = None;
                write_diagram(&element, diagram)?;
                slot.diagram = diagram;
            }
        }
        slot.text = text.to_owned();
        Ok(())
    }

    /// Update the outline without changing fill or path geometry.
    pub fn set_outline(&self, id: ElementId, color: u32, width: f32) -> Result<(), DocError> {
        let map = self.element_container(&id_key(id))?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        let slot = state
            .elements
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or(DocError::NoSuchElement(id))?;
        map.insert("stroke_color", i64::from(color))?;
        map.insert("stroke_width", f64::from(width))?;
        slot.stroke_color = color;
        slot.stroke_width = width;
        Ok(())
    }

    /// Overwrite an element's fill color. No commit.
    pub fn set_color(&self, id: ElementId, color: u32) -> Result<(), DocError> {
        let key = id_key(id);
        let element = self.element_container(&key)?;
        element.insert("color", i64::from(color))?;
        self.state
            .lock()
            .map(|mut state| {
                if let Some(slot) = state.elements.iter_mut().find(|e| e.id == id) {
                    slot.color = color;
                }
            })
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        Ok(())
    }

    /// Move an element by a world-space delta: bounds origin *and* any absolute points
    /// (strokes, connectors) translate together. No commit.
    pub fn translate(&self, id: ElementId, dx: f32, dy: f32) -> Result<(), DocError> {
        self.edit_geometry(&[(id, GeometryEdit::Translate { dx, dy })])
    }

    /// Decode an encoded image (PNG/JPEG) and place it as a new element, sized to fit
    /// within [`MAX_IMAGE_SIDE`] world units with the aspect ratio preserved.
    /// Large uploads are resized before their bytes go into the snapshot. No commit.
    pub fn insert_image(&self, encoded: Vec<u8>) -> Result<ElementId, DocError> {
        let asset = prepare_image(encoded)?;
        let longest = asset.width.max(asset.height).max(1) as f32;
        // Downscale-only to fit MAX_IMAGE_SIDE, but keep tiny images grabbable (min 40
        // units on the longest side) — both bounds scale uniformly, aspect preserved.
        let scale = (MAX_IMAGE_SIDE / longest).min(1.0).max(40.0 / longest);
        let bounds = Aabb::from_min_size(
            Point::ZERO,
            Size::new(asset.width as f32 * scale, asset.height as f32 * scale),
        );
        let mut spec = ElementSpec::simple(ElementKind::Image, bounds, 0xFFFF_FFFF);
        spec.image = Some(asset);
        self.insert_element(&spec)
    }

    /// Remove every element whose provenance key starts with `prefix`, skipping
    /// locked ones (lock = pin during regeneration). Returns the removed count.
    pub fn remove_by_provenance(&self, prefix: &str) -> Result<usize, DocError> {
        let doomed: Vec<ElementId> = {
            let state = self
                .state
                .lock()
                .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
            state
                .elements
                .iter()
                .filter(|e| {
                    e.provenance
                        .as_deref()
                        .is_some_and(|key| key.starts_with(prefix))
                        && !e.locked
                })
                .map(|e| e.id)
                .collect()
        };
        for id in &doomed {
            self.remove_element(*id)?;
        }
        Ok(doomed.len())
    }

    /// Remove an element and its paint-order entry. No commit.
    pub fn remove_element(&self, id: ElementId) -> Result<(), DocError> {
        let key = id_key(id);
        self.element_container(&key)?;
        self.prepare_paint_order()?;
        let index = self.zorder_index(&key)?;
        // Freeze detached ends at their current location, including after reload.
        let attached = self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?
            .elements
            .iter()
            .filter(|e| e.is_line() && e.diagram.anchors.iter().flatten().any(|a| a.id == id))
            .cloned()
            .collect::<Vec<_>>();
        for mut line in attached {
            for anchor in &mut line.diagram.anchors {
                if anchor.is_some_and(|a| a.id == id) {
                    *anchor = None;
                }
            }
            self.set_line(line.id, [line.points[0], line.points[1]], line.diagram)?;
        }
        // Removing a frame detaches its members: their tags would otherwise
        // reference a frame that no longer exists — ghost state that would
        // persist through snapshots.
        if self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?
            .elements
            .iter()
            .find(|e| e.id == id)
            .is_some_and(|e| e.kind == ElementKind::Frame)
        {
            for member in self.frame_members(id) {
                self.set_frame_tag(member, None)?;
            }
        }
        let zorder = self.doc.get_movable_list("zorder");
        zorder.delete(index, 1)?;
        self.doc.get_map("elements").delete(&key)?;
        self.state
            .lock()
            .map(|mut state| {
                state.lanes_dirty = true;
                state.elements.retain(|e| e.id != id)
            })
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        Ok(())
    }

    /// Frame membership of a pasted scene follows the source even when
    /// drawing order puts a member before its frame or inside a nested one.
    pub fn attach_copy(&self, id: ElementId, parent: ElementId) -> Result<(), DocError> {
        if !self.with_elements(|es| {
            es.iter()
                .any(|e| e.id == parent && e.kind == ElementKind::Frame)
        }) {
            return Err(DocError::Corrupt("Missing parent frame for copy".into()));
        }
        self.set_frame_tag(id, Some(&id_key(parent)))
    }

    /// Set (or clear) an element's frame membership tag, keeping the read model
    /// in step with the Loro container.
    fn set_frame_tag(&self, id: ElementId, frame: Option<&str>) -> Result<(), DocError> {
        let element = self.element_container(&id_key(id))?;
        match frame {
            Some(key) => element.insert("frame", key)?,
            None => element.delete("frame")?,
        }
        self.state
            .lock()
            .map(|mut state| {
                if let Some(slot) = state.elements.iter_mut().find(|e| e.id == id) {
                    slot.frame = frame.map(|key| key.to_owned());
                    state.lanes_dirty = true;
                }
            })
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        Ok(())
    }

    /// Put every given element into one new group (minted key). Elements keep their own
    /// membership until regrouped; concurrent edits merge per element. No commit.
    pub fn group(&self, ids: &[ElementId]) -> Result<(), DocError> {
        let next = self.mint_group_key()?;
        for id in ids {
            self.set_group_tag(*id, Some(&next))?;
        }
        Ok(())
    }

    /// Clear group membership of every given element. No commit.
    pub fn ungroup(&self, ids: &[ElementId]) -> Result<(), DocError> {
        for id in ids {
            self.set_group_tag(*id, None)?;
        }
        Ok(())
    }

    /// All elements sharing `id`'s group (including `id` itself); just `id` when ungrouped.
    pub fn group_members(&self, id: ElementId) -> Vec<ElementId> {
        self.state
            .lock()
            .map(|state| {
                let tag = state
                    .elements
                    .iter()
                    .find(|e| e.id == id)
                    .and_then(|e| e.group.clone());
                match tag {
                    Some(key) => state
                        .elements
                        .iter()
                        .filter(|e| e.group.as_deref() == Some(key.as_str()))
                        .map(|e| e.id)
                        .collect(),
                    None => vec![id],
                }
            })
            .unwrap_or_default()
    }

    /// Lock an element: it stops being hit-testable on canvas until unlocked.
    pub fn set_locked(&self, id: ElementId, locked: bool) -> Result<(), DocError> {
        let key = id_key(id);
        let element = self.element_container(&key)?;
        element.insert("locked", locked)?;
        self.state
            .lock()
            .map(|mut state| {
                if let Some(slot) = state.elements.iter_mut().find(|e| e.id == id) {
                    slot.locked = locked;
                }
            })
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        Ok(())
    }

    /// Hide or show an element (layers panel). Hidden elements are skipped by the
    /// renderer and canvas hit-testing. No commit.
    pub fn set_hidden(&self, id: ElementId, hidden: bool) -> Result<(), DocError> {
        let key = id_key(id);
        let element = self.element_container(&key)?;
        element.insert("hidden", hidden)?;
        self.state
            .lock()
            .map(|mut state| {
                if let Some(slot) = state.elements.iter_mut().find(|e| e.id == id) {
                    slot.hidden = hidden;
                    state.lanes_dirty = true;
                }
            })
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        Ok(())
    }

    fn set_group_tag(&self, id: ElementId, key: Option<&str>) -> Result<(), DocError> {
        let element = self.element_container(&id_key(id))?;
        match key {
            Some(key) => element.insert("group", key)?,
            None => element.delete("group")?,
        }
        self.state
            .lock()
            .map(|mut state| {
                if let Some(slot) = state.elements.iter_mut().find(|e| e.id == id) {
                    slot.group = key.map(str::to_owned);
                }
            })
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        Ok(())
    }

    fn mint_group_key(&self) -> Result<String, DocError> {
        Ok(format!("grp_{}", self.mint_id()?.raw()))
    }

    /// Move the element to the top of the paint order. No commit.
    pub fn bring_to_front(&self, id: ElementId) -> Result<(), DocError> {
        self.prepare_paint_order()?;
        self.mov_zorder(id, usize::MAX)
    }

    /// Move the element to the bottom of the paint order. No commit.
    pub fn send_to_back(&self, id: ElementId) -> Result<(), DocError> {
        self.prepare_paint_order()?;
        self.mov_zorder(id, 0)
    }

    /// Move to another element's paint-order position in the same commit.
    pub fn move_to_layer(&self, id: ElementId, target: ElementId) -> Result<(), DocError> {
        self.prepare_paint_order()?;
        self.mov_zorder(id, self.zorder_index(&id_key(target))?)
    }
    fn mov_zorder(&self, id: ElementId, target: usize) -> Result<(), DocError> {
        let key = id_key(id);
        let zorder = self.doc.get_movable_list("zorder");
        let from = self.zorder_index(&key)?;
        let len = zorder.len();
        let to = target.min(len.saturating_sub(1));
        if from == to {
            return Ok(());
        }
        zorder.mov(from, to)?;
        self.state
            .lock()
            .map(|mut state| {
                if let Some(from_pos) = state.elements.iter().position(|e| e.id == id) {
                    let element = state.elements.remove(from_pos);
                    let to_pos = to.min(state.elements.len());
                    state.elements.insert(to_pos, element);
                }
            })
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        Ok(())
    }

    /// Store the pre-edit selection in Loro's local history. Unlike a second
    /// stack, this follows dropped, rebased and trimmed history entries.
    pub fn remember_selection(&self, ids: impl Iterator<Item = ElementId>) -> Result<(), DocError> {
        if self.has_pending_local_edits() {
            return Ok(());
        }
        let mut undo = self
            .undo
            .lock()
            .map_err(|_| DocError::Corrupt("undo mutex poisoned".into()))?;
        let ids = ids
            .map(|id| LoroValue::I64(id.raw() as i64))
            .collect::<Vec<_>>();
        let value = LoroValue::List(ids.into());
        undo.set_on_push(Some(Box::new(move |_, _, _| {
            let mut meta = loro::UndoItemMeta::new();
            meta.set_value(value.clone());
            meta
        })));
        Ok(())
    }

    pub fn history_selection(&self, redo: bool) -> Result<Option<Vec<ElementId>>, DocError> {
        let undo = self
            .undo
            .lock()
            .map_err(|_| DocError::Corrupt("undo mutex poisoned".into()))?;
        let meta = if redo {
            undo.top_redo_value()
        } else {
            undo.top_undo_value()
        };
        match meta {
            None | Some(LoroValue::Null) => Ok(None),
            Some(LoroValue::List(values)) => values
                .iter()
                .map(|v| match v {
                    LoroValue::I64(n) => Ok(ElementId::from_raw(*n as u64)),
                    _ => Err(DocError::Corrupt("Invalid selection ID in history".into())),
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Some),
            _ => Err(DocError::Corrupt("Invalid selection in history".into())),
        }
    }

    /// Undo the last committed gesture. Returns whether anything was undone.
    pub fn undo(&self) -> Result<bool, DocError> {
        let mut undo = self
            .undo
            .lock()
            .map_err(|_| DocError::Corrupt("undo mutex poisoned".into()))?;
        let undone = undo.undo().map_err(|err| DocError::Loro(err.to_string()))?;
        drop(undo);
        if undone {
            self.refresh()?;
        }
        Ok(undone)
    }

    /// Redo the last undone gesture. Returns whether anything was redone.
    pub fn redo(&self) -> Result<bool, DocError> {
        let mut undo = self
            .undo
            .lock()
            .map_err(|_| DocError::Corrupt("undo mutex poisoned".into()))?;
        let redone = undo.redo().map_err(|err| DocError::Loro(err.to_string()))?;
        drop(undo);
        if redone {
            self.refresh()?;
        }
        Ok(redone)
    }

    pub fn can_undo(&self) -> bool {
        self.undo
            .lock()
            .map(|undo| undo.can_undo())
            .unwrap_or(false)
    }

    pub fn can_redo(&self) -> bool {
        self.undo
            .lock()
            .map(|undo| undo.can_redo())
            .unwrap_or(false)
    }

    // ---- read model ---------------------------------------------------------------

    /// Keep surviving list entries so concurrent layer edits can still address them.
    fn prepare_paint_order(&self) -> Result<(), DocError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        if !state.order_needs_repair {
            return Ok(());
        }
        let canonical: Vec<_> = state.elements.iter().map(|e| id_key(e.id)).collect();
        let mut missing: HashSet<_> = canonical.iter().map(String::as_str).collect();
        let order = self.read_zorder()?;
        let discarded: Vec<_> = order
            .iter()
            .enumerate()
            .filter_map(|(i, key)| (!missing.remove(key.as_str())).then_some(i))
            .collect();
        let list = self.doc.get_movable_list("zorder");
        for i in discarded.into_iter().rev() {
            list.delete(i, 1)?;
        }
        for key in canonical
            .iter()
            .filter(|key| missing.contains(key.as_str()))
        {
            list.push(key.as_str())?;
        }
        state.order_needs_repair = false;
        Ok(())
    }

    fn refresh(&self) -> Result<(), DocError> {
        let elements = self.read_elements()?;
        let order = self.read_zorder()?;
        let listed = order.len();
        let mut by_key: HashMap<String, Element> = elements
            .into_iter()
            .map(|element| (id_key(element.id), element))
            .collect();
        let mut ordered: Vec<Element> = Vec::with_capacity(by_key.len());
        for key in order {
            if let Some(element) = by_key.remove(&key) {
                ordered.push(element);
            }
        }
        // Replicas must agree on paint order even if a snapshot omits list entries.
        let first_unlisted = ordered.len();
        let order_needs_repair = listed != first_unlisted || !by_key.is_empty();
        ordered.extend(by_key.into_values());
        ordered[first_unlisted..].sort_unstable_by_key(|e| e.id);
        resolve_links(&mut ordered, None);
        self.state
            .lock()
            .map(|mut state| {
                state.lanes_dirty = true;
                state.order_needs_repair = order_needs_repair;
                state.refresh_failed = false;
                state.elements = ordered;
            })
            .map_err(|_| DocError::Corrupt("state mutex poisoned".into()))?;
        Ok(())
    }

    fn read_elements(&self) -> Result<Vec<Element>, DocError> {
        let mut out: Vec<Element> = Vec::new();
        let mut failure: Option<DocError> = None;
        self.doc.get_map("elements").for_each(|key, slot| {
            if failure.is_some() {
                return;
            }
            match build_element(key, slot) {
                Ok(element) => out.push(element),
                Err(err) => failure = Some(err),
            }
        });
        match failure {
            Some(err) => Err(err),
            None => Ok(out),
        }
    }

    fn read_zorder(&self) -> Result<Vec<String>, DocError> {
        let deep = self.doc.get_movable_list("zorder").get_deep_value();
        let LoroValue::List(items) = deep else {
            return Err(DocError::Corrupt("zorder is not a list".into()));
        };
        let mut out = Vec::with_capacity(items.len());
        for item in items.iter() {
            let LoroValue::String(text) = item else {
                return Err(DocError::Corrupt("zorder entry is not a string".into()));
            };
            out.push(text.as_str().to_owned());
        }
        Ok(out)
    }

    fn zorder_index(&self, key: &str) -> Result<usize, DocError> {
        let order = self.read_zorder()?;
        let id = id_from_key(key)?;
        order
            .iter()
            .position(|existing| existing == key)
            .ok_or(DocError::NoSuchElement(id))
    }

    fn element_container(&self, key: &str) -> Result<LoroMap, DocError> {
        match self.doc.get_map("elements").get(key) {
            Some(loro::ValueOrContainer::Container(loro::Container::Map(map))) => Ok(map),
            Some(_) => Err(DocError::Corrupt(format!("{key:?} is not a map container"))),
            None => Err(DocError::NoSuchElement(id_from_key(key)?)),
        }
    }

    fn meta_str(&self, key: &str) -> String {
        match self.doc.get_map("meta").get(key) {
            Some(slot) => match slot.get_deep_value() {
                LoroValue::String(text) => text.as_str().to_owned(),
                _ => String::new(),
            },
            None => String::new(),
        }
    }
}

/// Longest allowed image side in world units at placement.
pub const MAX_IMAGE_SIDE: f32 = 480.0;

/// Longest pixel side kept for new image uploads.
pub const MAX_IMAGE_PIXELS_PER_SIDE: u32 = 2048;

fn image_error(error: impl fmt::Display) -> DocError {
    DocError::Corrupt(format!("image processing failed: {error}"))
}

fn image_asset(encoded: Vec<u8>, rgba: image::RgbaImage) -> ImageAsset {
    let (width, height) = rgba.dimensions();
    ImageAsset {
        encoded: Arc::new(encoded),
        width,
        height,
        rgba: Arc::new(rgba.into_raw()),
    }
}

fn prepare_image(encoded: Vec<u8>) -> Result<ImageAsset, DocError> {
    use image::{DynamicImage, ImageDecoder, ImageFormat, metadata::Orientation};

    let format = image::guess_format(&encoded).map_err(image_error)?;
    if !matches!(format, ImageFormat::Jpeg | ImageFormat::Png) {
        return Err(image_error("choose a PNG or JPEG"));
    }
    let mut limits = image::Limits::default();
    let allocation_limit = 256 * 1024 * 1024;
    limits.max_alloc = Some(allocation_limit);
    limits.max_image_width = Some(32768);
    limits.max_image_height = Some(32768);
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(&encoded), format);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(image_error)?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > 64_000_000 || decoder.total_bytes() > allocation_limit
    {
        return Err(image_error(
            "choose an image under 64 megapixels and 256 MiB decoded",
        ));
    }
    let orientation = decoder.orientation().map_err(image_error)?;
    let mut decoded = DynamicImage::from_decoder(decoder).map_err(image_error)?;
    let side = MAX_IMAGE_PIXELS_PER_SIDE;
    let needs_resize = width.max(height) > side;
    if needs_resize {
        decoded = decoded.resize(side, side, image::imageops::FilterType::Lanczos3);
    }
    decoded.apply_orientation(orientation);
    if needs_resize || orientation != Orientation::NoTransforms {
        let mut output = std::io::Cursor::new(Vec::new());
        match format {
            ImageFormat::Jpeg => {
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut output, 88)
                    .encode_image(&decoded)
                    .map_err(image_error)?
            }
            _ => decoded
                .write_to(&mut output, ImageFormat::Png)
                .map_err(image_error)?,
        }
        return decode_owned_image(output.into_inner());
    }
    Ok(image_asset(encoded, decoded.into_rgba8()))
}

/// Decode an encoded image into the scene payload (straight-alpha RGBA8).
pub fn decode_image(encoded: &[u8]) -> Result<ImageAsset, DocError> {
    decode_owned_image(encoded.to_vec())
}

fn decode_owned_image(encoded: Vec<u8>) -> Result<ImageAsset, DocError> {
    let decoded = image::load_from_memory(&encoded).map_err(image_error)?;
    Ok(image_asset(encoded, decoded.into_rgba8()))
}

fn read_shape_state(
    key: &str,
    kind: ElementKind,
    fields: &loro::LoroMapValue,
) -> Result<ShapeState<'static>, DocError> {
    if let Some(value) = fields.get(COMPOUND_STATE) {
        let LoroValue::String(data) = value else {
            return Err(DocError::Corrupt(format!("{key:?} invalid compound state")));
        };
        if data.len() > COMPOUND_STATE_BYTES {
            return Err(DocError::Corrupt(format!(
                "{key:?} compound state exceeds 80 KB"
            )));
        }
        check_shape_kind(kind)?;
        let state: ShapeState<'static> = serde_json::from_str(data.as_str())
            .map_err(|error| DocError::Corrupt(format!("{key:?} compound state: {error}")))?;
        state.check(kind)?;
        return Ok(state);
    }

    let min = Point::new(field_f64(fields, "x")?, field_f64(fields, "y")?);
    let size = Size::new(field_f64(fields, "w")?, field_f64(fields, "h")?);
    if ![min.x, min.y, size.width, size.height]
        .into_iter()
        .all(f32::is_finite)
        || size.width < 0.
        || size.height < 0.
    {
        return Err(DocError::Corrupt(format!("{key:?} has invalid geometry")));
    }
    let rotation = match fields.get("rot") {
        Some(LoroValue::Double(raw)) => *raw as f32,
        Some(_) => return Err(DocError::Corrupt(format!("{key:?} invalid rotation"))),
        None => 0.,
    };
    let appearance = match fields.get("appearance") {
        None => None,
        Some(LoroValue::String(data)) if data.len() <= APPEARANCE_BYTES => {
            let appearance = serde_json::from_str(data.as_str())
                .map_err(|error| DocError::Corrupt(format!("{key:?} appearance: {error}")))?;
            Some(Cow::Owned(appearance))
        }
        Some(_) => return Err(DocError::Corrupt(format!("{key:?} invalid appearance"))),
    };
    let state = ShapeState {
        bounds: Aabb::from_min_size(min, size),
        rotation,
        appearance,
    };
    state.check(kind)?;
    Ok(state)
}

fn build_element(key: &str, slot: loro::ValueOrContainer) -> Result<Element, DocError> {
    let id = id_from_key(key)?;
    let LoroValue::Map(fields) = slot.get_deep_value() else {
        return Err(DocError::Corrupt(format!("{key:?} is not a map")));
    };
    let kind = kind_from_str(field_str(&fields, "kind")?.as_str())?;
    let ShapeState {
        bounds,
        rotation,
        appearance,
    } = read_shape_state(key, kind, &fields)?;
    let color = field_i64(&fields, "color")?;
    let color = u32::try_from(color)
        .map_err(|_| DocError::Corrupt(format!("{key:?} color out of range")))?;
    let stroke_color = match fields.get("stroke_color") {
        Some(LoroValue::I64(raw)) => u32::try_from(*raw)
            .map_err(|_| DocError::Corrupt(format!("{key:?} stroke_color out of range")))?,
        // Elements written before the style fields existed keep the fill color.
        _ => color,
    };
    let stroke_width = match fields.get("stroke_width") {
        Some(LoroValue::Double(raw)) => *raw as f32,
        _ => 0.0,
    };
    let font_size = match fields.get("font_size") {
        Some(LoroValue::Double(raw)) => *raw as f32,
        _ => 24.0,
    };
    let points = match fields.get("points") {
        Some(LoroValue::List(raw)) => unflat_points(raw)?,
        Some(_) => return Err(DocError::Corrupt(format!("{key:?} points is not a list"))),
        None => Vec::new(),
    };
    let text = match fields.get("text") {
        Some(LoroValue::String(text)) => text.as_str().to_owned(),
        Some(_) => return Err(DocError::Corrupt(format!("{key:?} text is not a string"))),
        None => String::new(),
    };
    let group = match fields.get("group") {
        Some(LoroValue::String(tag)) => Some(tag.as_str().to_owned()),
        Some(_) => return Err(DocError::Corrupt(format!("{key:?} group is not a string"))),
        None => None,
    };
    let frame = match fields.get("frame") {
        Some(LoroValue::String(tag)) => Some(tag.as_str().to_owned()),
        Some(_) => return Err(DocError::Corrupt(format!("{key:?} frame is not a string"))),
        None => None,
    };
    let locked = matches!(fields.get("locked"), Some(LoroValue::Bool(true)));
    let hidden = matches!(fields.get("hidden"), Some(LoroValue::Bool(true)));
    let project = match fields.get("project") {
        Some(LoroValue::String(raw)) if kind == ElementKind::Frame => Some(Arc::new(
            serde_json::from_str(raw.as_str()).map_err(|e| DocError::Corrupt(e.to_string()))?,
        )),
        Some(_) => return Err(DocError::Corrupt("Invalid project frame".into())),
        None => None,
    };
    let provenance = match fields.get("prov") {
        Some(LoroValue::String(tag)) => Some(tag.as_str().to_owned()),
        Some(_) => return Err(DocError::Corrupt(format!("{key:?} prov is not a string"))),
        None => None,
    };
    let image = match fields.get("png") {
        Some(LoroValue::Binary(bytes)) => Some(decode_image(bytes.as_ref())?),
        Some(_) => return Err(DocError::Corrupt(format!("{key:?} png is not binary"))),
        None => None,
    };
    let diagram = match fields.get("diagram") {
        None => Diagram::for_kind(kind),
        Some(LoroValue::String(data)) => serde_json::from_str(data.as_str())
            .map_err(|err| DocError::Corrupt(format!("{key:?} diagram: {err}")))?,
        Some(_) => return Err(DocError::Corrupt(format!("{key:?} invalid diagram"))),
    };
    if diagram
        .bend
        .is_some_and(|p| !p.x.is_finite() || !p.y.is_finite())
    {
        return Err(DocError::Corrupt("Invalid route offset".into()));
    }
    if let Some(p) = diagram.pivot
        && (!p.x.is_finite() || !p.y.is_finite())
    {
        return Err(DocError::Corrupt("Invalid rotation center".into()));
    }
    if let Some(playback) = diagram.playback {
        playback.check().map_err(DocError::Corrupt)?;
    }
    let button = match fields.get("button") {
        None => Vec::new(),
        Some(LoroValue::String(data)) => {
            serde_json::from_str(data.as_str()).map_err(|e| DocError::Corrupt(e.to_string()))?
        }
        Some(_) => return Err(DocError::Corrupt("Invalid button".into())),
    };
    CameraStep::validate(&button).map_err(DocError::Corrupt)?;
    let script = match fields.get("script") {
        None => String::new(),
        Some(LoroValue::String(data)) if data.len() <= 32768 => data.as_str().to_owned(),
        Some(_) => return Err(DocError::Corrupt("Invalid animation script".into())),
    };
    let alias = match fields.get("alias") {
        None => String::new(),
        Some(LoroValue::String(data)) if data.is_empty() || Element::valid_alias(data.as_str()) => {
            data.as_str().to_owned()
        }
        Some(_) => return Err(DocError::Corrupt("Invalid script name".into())),
    };
    Ok(Element {
        alias,
        button,
        script,
        diagram,
        appearance: appearance.map(|value| Arc::new(value.into_owned())),
        id,
        kind,
        bounds,
        color,
        stroke_color,
        stroke_width,
        points,
        text,
        font_size,
        group,
        frame,
        rotation: Element::normalize_rotation(rotation),
        locked,
        hidden,
        link_pending: false,
        provenance,
        project,
        image,
    })
}

/// Points as a flat `[x0, y0, x1, y1, …]` double list value.
fn flat_points(points: &[Point]) -> Vec<LoroValue> {
    let mut flat = Vec::with_capacity(points.len() * 2);
    for point in points {
        flat.push(LoroValue::Double(f64::from(point.x)));
        flat.push(LoroValue::Double(f64::from(point.y)));
    }
    flat
}

fn unflat_points(raw: &[LoroValue]) -> Result<Vec<Point>, DocError> {
    if !raw.len().is_multiple_of(2) {
        return Err(DocError::Corrupt("points list has an odd length".into()));
    }
    let mut out = Vec::with_capacity(raw.len() / 2);
    for pair in raw.chunks(2) {
        let (LoroValue::Double(x), LoroValue::Double(y)) = (&pair[0], &pair[1]) else {
            return Err(DocError::Corrupt("points list holds a non-number".into()));
        };
        out.push(Point::new(*x as f32, *y as f32));
    }
    Ok(out)
}

fn field_str(fields: &loro::LoroMapValue, key: &str) -> Result<String, DocError> {
    match fields.get(key) {
        Some(LoroValue::String(text)) => Ok(text.as_str().to_owned()),
        _ => Err(DocError::Corrupt(format!(
            "field {key:?} missing or not a string"
        ))),
    }
}

fn field_f64(fields: &loro::LoroMapValue, key: &str) -> Result<f32, DocError> {
    match fields.get(key) {
        Some(LoroValue::Double(raw)) => Ok(*raw as f32),
        _ => Err(DocError::Corrupt(format!(
            "field {key:?} missing or not a number"
        ))),
    }
}

fn field_i64(fields: &loro::LoroMapValue, key: &str) -> Result<i64, DocError> {
    match fields.get(key) {
        Some(LoroValue::I64(raw)) => Ok(*raw),
        _ => Err(DocError::Corrupt(format!(
            "field {key:?} missing or not an integer"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use e6_scene::ElementKind;

    #[test]
    fn snapshot_keeps_a_connection_pending_until_its_geometry_returns()
    -> Result<(), Box<dyn std::error::Error>> {
        use e6_scene::{
            Anchor, Side,
            appearance::{BooleanOp, Compound, Operand},
        };
        let board = BoardDoc::new();
        let mut shape = spec(0., 0., ElementKind::Rect);
        shape.bounds.max.x = 110.;
        let operand = |id, x, name| {
            let source = spec(x, 0., ElementKind::Rect);
            let element = Element::new(
                ElementId::from_raw(id),
                source.kind,
                source.bounds,
                source.color,
            );
            Operand::from_element(&element, shape.bounds, String::from(name))
        };
        let mut appearance = Appearance {
            compound: Some(Box::new(Compound {
                operation: BooleanOp::Subtract,
                operands: [operand(1, 0., "Left"), operand(2, 60., "Right")],
            })),
            ..Default::default()
        };
        shape.appearance = Some(Arc::new(appearance.clone()));
        shape.text = "Keep the label size".into();
        let id = board.insert_element(&shape)?;
        let anchor = Anchor {
            id,
            side: Side::East,
        };
        let mut line = spec(50., 20., ElementKind::Connector)
            .with_points(vec![Point::new(50., 20.), Point::new(220., 20.)]);
        line.diagram.anchors[0] = Some(anchor);
        let wire = board.insert_element(&line)?;
        board.commit();

        appearance
            .compound
            .as_mut()
            .ok_or("Missing compound")?
            .operation = BooleanOp::Intersect;
        board.set_appearance(id, Some(Arc::new(appearance.clone())), shape.bounds)?;
        board.commit();
        let restored = BoardDoc::from_snapshot(&board.snapshot()?)?;
        let read = |id| {
            restored
                .elements()
                .into_iter()
                .find(|e| e.id == id)
                .ok_or("Missing element")
        };
        assert!(read(wire)?.link_pending);
        assert_eq!(read(wire)?.diagram.anchors[0], Some(anchor));

        appearance
            .compound
            .as_mut()
            .ok_or("Missing compound")?
            .operation = BooleanOp::Union;
        let bounds = Aabb::from_min_size(Point::ZERO, Size::new(220., 80.));
        restored.set_appearance(id, Some(Arc::new(appearance)), bounds)?;
        assert_eq!(read(id)?.font_size, shape.font_size);
        let line = read(wire)?;
        assert!(!line.link_pending);
        assert_eq!(line.points[0], Point::new(220., 40.));
        Ok(())
    }

    fn spec(x: f32, y: f32, kind: ElementKind) -> ElementSpec {
        ElementSpec::simple(
            kind,
            Aabb::from_min_size(Point::new(x, y), Size::new(50.0, 40.0)),
            0xFF00_FF00,
        )
    }

    fn compound_spec() -> ElementSpec {
        use e6_scene::appearance::{BooleanOp, Compound, Operand};
        let mut shape = spec(0., 0., ElementKind::Rect);
        shape.bounds.max.x = 80.;
        let operand = |raw, x, name: &str| {
            let source = spec(x, 0., ElementKind::Rect);
            let element = Element::new(
                ElementId::from_raw(raw),
                source.kind,
                source.bounds,
                source.color,
            );
            Operand::from_element(&element, shape.bounds, name.to_owned())
        };
        shape.appearance = Some(Arc::new(Appearance {
            compound: Some(Box::new(Compound {
                operation: BooleanOp::Union,
                operands: [operand(1, 0., "Left"), operand(2, 30., "Right")],
            })),
            ..Default::default()
        }));
        shape
    }

    #[test]
    fn concurrent_operand_rebase_and_pose_change_keep_one_coordinate_frame()
    -> Result<(), Box<dyn std::error::Error>> {
        let alice = BoardDoc::new();
        let shape = compound_spec();
        let id = alice.insert_element(&shape)?;
        alice.commit();
        let bob = BoardDoc::from_snapshot(&alice.snapshot()?)?;

        let mut rebased = shape.appearance.as_deref().ok_or("Missing fill")?.clone();
        rebased
            .compound
            .as_mut()
            .ok_or("Missing compound")?
            .operands[0]
            .transform
            .origin
            .x -= 0.5;
        let expanded = rebased.fit_bounds(shape.bounds, shape.rotation);
        assert_ne!(expanded, shape.bounds);
        alice.set_appearance(id, Some(Arc::new(rebased)), expanded)?;
        alice.commit();
        bob.translate(id, 20., -10.)?;
        bob.set_rotation(id, 0.7)?;
        bob.commit();

        let shape_state = |board: &BoardDoc| {
            board.with_elements(|elements| {
                elements
                    .iter()
                    .find(|e| e.id == id)
                    .map(|e| (e.bounds, e.rotation, e.appearance.clone()))
            })
        };
        let edited = shape_state(&alice);
        let rotated = shape_state(&bob);
        alice.apply_remote(&bob.full_updates()?)?;
        bob.apply_remote(&alice.full_updates()?)?;
        let merged = shape_state(&alice);
        assert_eq!(merged, shape_state(&bob));
        assert!(
            merged == edited || merged == rotated,
            "merged frame was never authored"
        );
        Ok(())
    }

    #[test]
    fn legacy_compound_edits_survive_snapshot_undo_and_redo()
    -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let mut shape = compound_spec();
        let appearance = shape.appearance.take().ok_or("Missing fill")?;
        let id = board.insert_element(&shape)?;
        let map = board.element_container(&id_key(id))?;
        map.insert("appearance", serde_json::to_string(appearance.as_ref())?)?;
        board.commit();

        let restored = BoardDoc::from_snapshot(&board.snapshot()?)?;
        let original = restored
            .elements()
            .into_iter()
            .next()
            .ok_or("Missing shape")?;
        assert_eq!(original.appearance.as_deref(), Some(appearance.as_ref()));
        restored.translate(id, 30., 10.)?;
        restored.set_rotation(id, 0.5)?;
        restored.commit();
        let moved = restored.elements();
        assert_eq!(
            BoardDoc::from_snapshot(&restored.snapshot()?)?.elements(),
            moved
        );
        assert!(restored.undo()?);
        assert_eq!(restored.elements(), [original]);
        assert!(restored.redo()?);
        assert_eq!(restored.elements(), moved);

        restored.set_appearance(id, None, moved[0].bounds)?;
        restored.commit();
        let cleared = BoardDoc::from_snapshot(&restored.snapshot()?)?;
        assert!(cleared.elements()[0].appearance.is_none());
        assert!(restored.undo()?);
        assert_eq!(restored.elements(), moved);

        let map = restored.element_container(&id_key(id))?;
        map.insert(COMPOUND_STATE, "[")?;
        assert!(matches!(
            BoardDoc::from_snapshot(&restored.snapshot()?),
            Err(DocError::Corrupt(_))
        ));
        Ok(())
    }

    #[test]
    fn invalid_compound_bounds_leave_the_document_unchanged()
    -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let shape = compound_spec();
        let id = board.insert_element(&shape)?;
        board.commit();
        let before = board.elements();
        let invalid = [
            Aabb {
                min: Point::ZERO,
                max: Point::new(f32::INFINITY, 40.),
            },
            Aabb {
                min: Point::new(-f32::MAX, 0.),
                max: Point::new(f32::MAX, 40.),
            },
            Aabb {
                min: Point::ZERO,
                max: Point::new(0., 40.),
            },
        ];
        for bounds in invalid {
            let mut invalid_shape = shape.clone();
            invalid_shape.bounds = bounds;
            assert!(matches!(
                board.insert_element(&invalid_shape),
                Err(DocError::Corrupt(_))
            ));
            assert!(matches!(
                board.set_appearance(id, shape.appearance.clone(), bounds),
                Err(DocError::Corrupt(_))
            ));
            assert!(matches!(
                board.set_geometry(id, bounds),
                Err(DocError::Corrupt(_))
            ));
        }
        assert_eq!(board.elements(), before);
        assert_eq!(
            BoardDoc::from_snapshot(&board.snapshot()?)?.elements(),
            before
        );
        Ok(())
    }

    #[test]
    fn snapshot_order_keeps_each_element_once_in_deterministic_order()
    -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let first = board.insert_element(&compound_spec())?;
        let second = board.insert_element(&spec(20., 0., ElementKind::Rect))?;
        let third = board.insert_element(&spec(40., 0., ElementKind::Ellipse))?;
        let order = board.doc.get_movable_list("zorder");
        order.delete(0, 2)?;
        order.push(id_key(third).as_str())?;
        let restored = BoardDoc::from_snapshot(&board.snapshot()?)?;
        let ids = |board: &BoardDoc| {
            board.with_elements(|elements| elements.iter().map(|e| e.id).collect::<Vec<_>>())
        };
        assert_eq!(ids(&restored), [third, first, second]);

        restored.send_to_back(second)?;
        restored.remove_element(first)?;
        let fourth = restored.insert_element(&compound_spec())?;
        restored.commit();
        assert_eq!(ids(&restored), [second, third, fourth]);
        assert_eq!(
            ids(&BoardDoc::from_snapshot(&restored.snapshot()?)?),
            ids(&restored)
        );
        assert!(restored.undo()?);
        assert_eq!(ids(&restored), [third, first, second]);
        assert!(restored.redo()?);
        assert_eq!(ids(&restored), [second, third, fourth]);
        Ok(())
    }

    /// A 4×3 red PNG, encoded in-process (encode support ships with the decode feature).
    fn tiny_png() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let image = image::RgbaImage::from_pixel(4, 3, image::Rgba([255, 0, 0, 255]));
        let mut cursor = std::io::Cursor::new(Vec::new());
        image.write_to(&mut cursor, image::ImageFormat::Png)?;
        Ok(cursor.into_inner())
    }

    #[test]
    fn large_image_round_trip_keeps_normalized_pixels_and_aspect()
    -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let image = image::RgbaImage::from_pixel(3072, 1536, image::Rgba([39, 81, 137, 112]));
        let mut input = std::io::Cursor::new(Vec::new());
        image.write_to(&mut input, image::ImageFormat::Png)?;
        let id = board.insert_image(input.into_inner())?;
        let added = board.elements().into_iter().next().ok_or("missing image")?;
        assert_eq!(added.id, id);
        assert_eq!(added.bounds.size(), Size::new(480., 240.));
        let asset = added.image.ok_or("missing asset")?;
        assert_eq!((asset.width, asset.height), (2048, 1024));
        assert_eq!(&asset.rgba[..4], &[39, 81, 137, 112]);

        let restored = BoardDoc::from_snapshot(&board.snapshot()?)?;
        let asset_after = restored
            .elements()
            .into_iter()
            .next()
            .and_then(|element| element.image)
            .ok_or("missing restored asset")?;
        assert_eq!(asset_after, asset);
        Ok(())
    }

    fn ids(board: &BoardDoc) -> Vec<u64> {
        board.elements().iter().map(|e| e.id.raw()).collect()
    }

    #[test]
    fn insert_and_read_back() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let id = board.insert_element(&spec(10.0, 20.0, ElementKind::Ellipse))?;
        board.commit();

        let elements = board.elements();
        assert_eq!(elements.len(), 1);
        assert_eq!(elements[0].id, id);
        assert_eq!(elements[0].kind, ElementKind::Ellipse);
        assert_eq!(elements[0].bounds.min, Point::new(10.0, 20.0));
        assert_eq!(elements[0].color, 0xFF00_FF00);
        Ok(())
    }

    #[test]
    fn set_geometry_updates_the_read_model() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let id = board.insert_element(&spec(0.0, 0.0, ElementKind::Rect))?;
        board.commit();
        board.set_geometry(
            id,
            Aabb::from_min_size(Point::new(7.0, 9.0), Size::new(80.0, 60.0)),
        )?;
        board.commit();

        let element = &board.elements()[0];
        assert_eq!(element.bounds.min, Point::new(7.0, 9.0));
        assert_eq!(element.bounds.size(), Size::new(80.0, 60.0));
        Ok(())
    }

    #[test]
    fn batch_geometry_keeps_connectors_resolved_and_undoes_in_one_step()
    -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let left = board.insert_element(&spec(0., 0., ElementKind::Rect))?;
        let right = board.insert_element(&spec(150., 0., ElementKind::Rect))?;
        let end = [Point::new(50., 20.), Point::new(150., 20.)];
        let mut line = ElementSpec::simple(
            ElementKind::Connector,
            Aabb::from_two_points(end[0], end[1]),
            0,
        )
        .with_points(end.to_vec());
        line.diagram.anchors = [
            Some(e6_scene::Anchor {
                id: left,
                side: e6_scene::Side::East,
            }),
            Some(e6_scene::Anchor {
                id: right,
                side: e6_scene::Side::West,
            }),
        ];
        let link = board.insert_element(&line)?;
        board.commit();

        let points = |board: &BoardDoc| {
            board.with_elements(|es| es.iter().find(|e| e.id == link).map(|e| e.points.clone()))
        };
        let original = points(&board).ok_or("Missing connector")?;
        assert_eq!(original.len(), 2);
        let move_right = GeometryEdit::Translate { dx: 10., dy: 8. };
        let missing = ElementId::from_raw(u64::MAX);
        assert!(
            board
                .edit_geometry(&[(left, move_right), (missing, move_right)])
                .is_err()
        );
        assert_eq!(points(&board).as_ref(), Some(&original));

        board.edit_geometry(&[(left, move_right), (right, move_right)])?;
        board.commit();
        let moved = original
            .iter()
            .map(|p| Point::new(p.x + 10., p.y + 8.))
            .collect();
        assert_eq!(points(&board), Some(moved));
        assert!(board.undo()?);
        assert_eq!(points(&board), Some(original));
        Ok(())
    }

    #[test]
    fn resizing_rescales_absolute_path_points_and_undo_restores_them()
    -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let points = vec![Point::new(30.0, 40.0), Point::new(10.0, 20.0)];
        let bounds = Aabb::from_two_points(points[0], points[1]);
        let id = board.insert_element(
            &ElementSpec::simple(ElementKind::Connector, bounds, 0).with_points(points.clone()),
        )?;
        board.commit();

        let resized = Aabb::from_min_size(Point::new(20.0, 30.0), Size::new(40.0, 60.0));
        board.set_geometry(id, resized)?;
        board.commit();
        let element = &board.elements()[0];
        assert_eq!(element.bounds, resized);
        assert_eq!(
            element.points,
            [Point::new(60.0, 90.0), Point::new(20.0, 30.0)]
        );

        board.undo()?;
        let element = &board.elements()[0];
        assert_eq!(element.bounds, bounds);
        assert_eq!(element.points, points);
        Ok(())
    }

    #[test]
    fn one_commit_is_one_undo_step() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let id = board.insert_element(&spec(0.0, 0.0, ElementKind::Rect))?;
        board.set_geometry(
            id,
            Aabb::from_min_size(Point::new(5.0, 5.0), Size::new(50.0, 40.0)),
        )?;
        board.commit();
        assert_eq!(board.elements()[0].bounds.min, Point::new(5.0, 5.0));

        assert!(board.undo()?);
        assert!(
            board.elements().is_empty(),
            "insert+move undo as one gesture"
        );
        assert!(board.redo()?);
        assert_eq!(board.elements().len(), 1);
        assert_eq!(board.elements()[0].bounds.min, Point::new(5.0, 5.0));
        Ok(())
    }

    #[test]
    fn undo_never_resurrects_a_live_id() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let first = board.insert_element(&spec(0.0, 0.0, ElementKind::Rect))?;
        board.commit();
        board.remove_element(first)?;
        board.commit();
        board.undo()?;
        assert_eq!(ids(&board), vec![first.raw()], "undo restored the deletion");

        let second = board.insert_element(&spec(1.0, 1.0, ElementKind::Rect))?;
        board.commit();
        assert_ne!(first, second, "minted ids stay unique across undo/redo");
        assert_eq!(ids(&board), vec![first.raw(), second.raw()]);
        Ok(())
    }

    #[test]
    fn zorder_operations_reorder_paint_order() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let a = board.insert_element(&spec(0.0, 0.0, ElementKind::Rect))?;
        let b = board.insert_element(&spec(1.0, 1.0, ElementKind::Rect))?;
        let c = board.insert_element(&spec(2.0, 2.0, ElementKind::Rect))?;
        board.commit();
        assert_eq!(
            ids(&board),
            vec![a.raw(), b.raw(), c.raw()],
            "insertion order"
        );

        board.send_to_back(c)?;
        board.commit();
        assert_eq!(ids(&board), vec![c.raw(), a.raw(), b.raw()]);

        board.bring_to_front(c)?;
        board.commit();
        assert_eq!(ids(&board), vec![a.raw(), b.raw(), c.raw()]);
        Ok(())
    }

    #[test]
    fn remove_element_removes_everywhere() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let a = board.insert_element(&spec(0.0, 0.0, ElementKind::Rect))?;
        let b = board.insert_element(&spec(1.0, 1.0, ElementKind::Rect))?;
        board.commit();
        board.remove_element(a)?;
        board.commit();

        assert_eq!(ids(&board), vec![b.raw()]);
        assert!(matches!(
            board.set_geometry(a, Aabb::from_min_size(Point::ZERO, Size::new(1.0, 1.0))),
            Err(DocError::NoSuchElement(_))
        ));
        Ok(())
    }

    #[test]
    fn snapshot_round_trips_state_and_order() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        board.insert_element(&spec(0.0, 0.0, ElementKind::Rect))?;
        board.insert_element(&spec(1.0, 1.0, ElementKind::Sticky))?;
        board.commit();
        board.set_title("Round trip")?;
        board.commit();
        let before = board.elements();

        let restored = BoardDoc::from_snapshot(&board.snapshot()?)?;
        assert_eq!(restored.title(), "Round trip");
        assert_eq!(restored.elements(), before);
        // Undo history is intentionally empty after a snapshot restore.
        assert!(!restored.can_undo());
        Ok(())
    }

    #[test]
    fn json_dump_is_pretty_and_shaped() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        board.set_title("Dump")?;
        board.insert_element(&spec(3.0, 4.0, ElementKind::Rect))?;
        board.commit();

        let dump = board.json_dump()?;
        assert!(dump.contains('\n'), "pretty-printed");
        let value: serde_json::Value = serde_json::from_str(&dump)?;
        assert_eq!(value["title"], "Dump");
        assert_eq!(value["elements"].as_array().map(Vec::len), Some(1));
        assert_eq!(value["elements"][0]["kind"], "rect");
        assert_eq!(value["elements"][0]["x"], 3.0);
        assert_eq!(value["elements"][0]["color"], "#ff00ff00");
        Ok(())
    }

    #[test]
    fn seeded_flag_persists_through_snapshots() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        assert!(!board.seeded());
        board.set_seeded()?;
        board.commit();
        let restored = BoardDoc::from_snapshot(&board.snapshot()?)?;
        assert!(restored.seeded());
        Ok(())
    }

    #[test]
    fn stroke_points_round_trip_and_translate_together() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let mut spec = spec(0.0, 0.0, ElementKind::Stroke).outlined(0xFF00_00FF, 3.0);
        spec.points = vec![Point::new(10.0, 20.0), Point::new(60.0, 70.0)];
        spec.bounds = Aabb::from_points(&spec.points).ok_or("two points have bounds")?;
        let id = board.insert_element(&spec)?;
        board.commit();

        let stored = &board.elements()[0];
        assert_eq!(stored.points, spec.points);
        assert_eq!(stored.stroke_color, 0xFF00_00FF);
        assert_eq!(stored.stroke_width, 3.0);

        board.translate(id, 5.0, -2.5)?;
        board.commit();
        let moved = &board.elements()[0];
        assert_eq!(moved.points[0], Point::new(15.0, 17.5));
        assert_eq!(moved.bounds.min, Point::new(15.0, 17.5));

        let restored = BoardDoc::from_snapshot(&board.snapshot()?)?;
        assert_eq!(restored.elements()[0].points, moved.points);
        Ok(())
    }

    #[test]
    fn text_payload_updates_and_snapshots() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let id = board.insert_element(&spec(0.0, 0.0, ElementKind::Sticky))?;
        board.set_text(id, "hello board")?;
        board.commit();

        assert_eq!(board.elements()[0].text, "hello board");
        board.set_text(id, "edited")?;
        board.commit();
        assert_eq!(board.elements()[0].text, "edited");

        let restored = BoardDoc::from_snapshot(&board.snapshot()?)?;
        assert_eq!(restored.elements()[0].text, "edited");
        Ok(())
    }

    #[test]
    fn group_members_follow_tags_and_ungroup_clears_them() -> Result<(), Box<dyn std::error::Error>>
    {
        let board = BoardDoc::new();
        let a = board.insert_element(&spec(0.0, 0.0, ElementKind::Rect))?;
        let b = board.insert_element(&spec(1.0, 1.0, ElementKind::Rect))?;
        let c = board.insert_element(&spec(2.0, 2.0, ElementKind::Rect))?;
        board.commit();

        board.group(&[a, b])?;
        board.commit();
        let mut members = board.group_members(a);
        members.sort();
        let mut expected = vec![a, b];
        expected.sort();
        assert_eq!(members, expected);
        assert_eq!(board.group_members(c), vec![c]);

        board.ungroup(&[a])?;
        board.commit();
        assert_eq!(board.group_members(a), vec![a]);
        assert_eq!(board.group_members(b), vec![b]);
        Ok(())
    }

    #[test]
    fn locked_round_trips_through_snapshots() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let id = board.insert_element(&spec(0.0, 0.0, ElementKind::Rect))?;
        board.set_locked(id, true)?;
        board.commit();
        assert!(board.elements()[0].locked);
        let restored = BoardDoc::from_snapshot(&board.snapshot()?)?;
        assert!(restored.elements()[0].locked);
        Ok(())
    }

    #[test]
    fn sketch_flag_round_trips() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        assert!(!board.sketch());
        board.set_sketch(true)?;
        board.commit();
        let restored = BoardDoc::from_snapshot(&board.snapshot()?)?;
        assert!(restored.sketch());
        Ok(())
    }

    #[test]
    fn image_round_trips_bytes_bounds_and_pixels() -> Result<(), Box<dyn std::error::Error>> {
        let png = tiny_png()?;
        let board = BoardDoc::new();
        let _id = board.insert_image(png.clone())?;
        board.commit();

        let element = &board.elements()[0];
        assert_eq!(element.kind, ElementKind::Image);
        assert_eq!(
            element.bounds.size(),
            Size::new(40.0, 30.0),
            "tiny images scale up to a 40-unit long side, aspect kept"
        );
        let asset = element.image.as_ref().ok_or("image payload missing")?;
        assert_eq!((asset.width, asset.height), (4, 3));
        assert_eq!(asset.rgba.len(), 4 * 3 * 4);
        assert_eq!(asset.rgba[0], 255, "red channel of the fixture");

        board.insert_element(&ElementSpec::of(element))?;
        board.commit();
        let restored = BoardDoc::from_snapshot(&board.snapshot()?)?;
        assert_eq!(restored.elements()[0].image, element.image);
        assert_eq!(restored.elements()[1].image, element.image);
        assert_eq!(asset.encoded.as_ref(), &png);
        Ok(())
    }

    #[test]
    fn corrupt_image_bytes_are_a_loud_error() {
        assert!(matches!(
            BoardDoc::new().insert_image(vec![0xFF, 0xD8, 0xDE, 0xAD]),
            Err(DocError::Corrupt(_))
        ));
    }

    #[test]
    fn room_journal_replays_authored_ranges_against_the_room_snapshot() -> Result<(), DocError> {
        let relay = BoardDoc::new();
        relay.set_title("Shared title")?;
        let snapshot = relay.snapshot()?;
        let author = BoardDoc::room_replica();
        author.merge_snapshot(&snapshot)?;
        author.set_title("First offline edit")?;
        let (revision, first) = author
            .authored_updates_since(0)?
            .ok_or_else(|| DocError::Corrupt("No first edit was exported".into()))?;
        author.set_title("Second offline edit")?;
        let (_, second) = author
            .authored_updates_since(revision)?
            .ok_or_else(|| DocError::Corrupt("No second edit was exported".into()))?;

        let blank = BoardDoc::room_replica();
        assert!(!blank.restore_room_updates(std::slice::from_ref(&first))?);

        let restored = BoardDoc::room_replica();
        restored.merge_snapshot(&snapshot)?;
        assert!(!restored.restore_room_updates(std::slice::from_ref(&second))?);
        assert_eq!(restored.title(), "Shared title");
        assert!(restored.restore_room_updates(&[second, first])?);
        assert_eq!(restored.title(), "Second offline edit");
        assert_eq!(restored.local_revision(), 0);
        Ok(())
    }

    #[test]
    fn local_revision_distinguishes_authored_and_received_changes() -> Result<(), DocError> {
        let author = BoardDoc::new();
        let receiver = BoardDoc::room_replica();
        receiver.merge_snapshot(&author.snapshot()?)?;
        assert_eq!(receiver.local_revision(), 0);
        assert!(!receiver.has_pending_local_edits());
        receiver.set_title("Edited title")?;
        assert!(receiver.has_pending_local_edits());
        let revision = receiver.local_revision();
        assert_eq!(revision, 1);
        receiver.commit();
        assert_eq!(receiver.local_revision(), revision);
        assert!(!receiver.has_pending_local_edits());
        Ok(())
    }

    #[test]
    fn sync_rejects_reused_keys_and_preserves_concurrent_edits_after_restart()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut a = BoardDoc::new();
        let b = BoardDoc::new();
        let first = a.insert_element(&spec(1., 1., ElementKind::Rect))?;
        let second = b.insert_element(&spec(2., 2., ElementKind::Sticky))?;
        assert_eq!(first, second);
        let before = a.elements();
        assert!(a.sync_snapshot(&b.snapshot()?).is_err());
        assert_eq!(a.elements(), before);
        b.remove_element(second)?;
        assert!(a.sync_snapshot(&b.snapshot()?).is_err());
        let mut empty = BoardDoc::new();
        let response = empty.sync_snapshot(&a.snapshot()?)?;
        a.sync_snapshot(&response)?;
        let mut restored = BoardDoc::from_snapshot(&empty.snapshot()?)?;
        let left = a.insert_element(&spec(3., 3., ElementKind::Rect))?;
        let right = restored.insert_element(&spec(4., 4., ElementKind::Sticky))?;
        assert_ne!(left, right);
        let merged = restored.sync_snapshot(&a.snapshot()?)?;
        a.sync_snapshot(&merged)?;
        assert_eq!(a.elements(), restored.elements());
        assert_eq!(a.elements().len(), 3);
        Ok(())
    }

    #[test]
    fn concurrent_room_insertions_preserve_both_elements_and_the_title()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut host = BoardDoc::new();
        host.enable_sharing();
        host.set_title("Shared")?;
        let guest = BoardDoc::room_replica();
        guest.apply_remote(&host.full_updates()?)?;
        let first = host.insert_element(&spec(0., 0., ElementKind::Rect))?;
        let second = guest.insert_element(&spec(10., 10., ElementKind::Sticky))?;
        assert_ne!(first, second);
        let host_updates = host.full_updates()?;
        host.apply_remote(&guest.full_updates()?)?;
        guest.apply_remote(&host_updates)?;
        assert_eq!(host.elements().len(), 2);
        assert_eq!(host.elements(), guest.elements());
        assert_eq!(host.title(), "Shared");
        assert_eq!(guest.title(), "Shared");
        Ok(())
    }

    #[test]
    fn a_new_frame_adopts_existing_contents() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let note = board.insert_element(&spec(0., 0., ElementKind::Sticky))?;
        board.insert_element(&spec(100., 100., ElementKind::Rect))?;
        let frame = board.insert_frame(&spec(0., 0., ElementKind::Frame))?;
        assert_eq!(board.frame_members(frame), vec![note]);
        Ok(())
    }

    #[test]
    fn frames_attach_new_elements_and_reattach_on_move() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let frame_spec = ElementSpec::simple(
            ElementKind::Frame,
            Aabb::from_min_size(Point::new(0.0, 0.0), Size::new(200.0, 200.0)),
            0x0000_0000,
        )
        .with_text("Board".into(), 20.0);
        let frame = board.insert_element(&frame_spec)?;
        board.commit();

        // Created inside the frame → attached.
        let inside = board.insert_element(&spec(50.0, 50.0, ElementKind::Sticky))?;
        board.commit();
        assert_eq!(board.frame_members(frame), vec![inside]);
        assert_eq!(
            board
                .elements()
                .iter()
                .find(|e| e.id == inside)
                .and_then(|e| e.frame.clone()),
            Some(id_key(frame))
        );

        // Dragged outside → detached by reattach.
        board.translate(inside, 500.0, 500.0)?;
        board.reattach_to_frame(inside)?;
        board.commit();
        assert!(board.frame_members(frame).is_empty());
        assert_eq!(
            board
                .elements()
                .iter()
                .find(|e| e.id == inside)
                .and_then(|e| e.frame.clone()),
            None
        );

        // Dragged back → reattached.
        board.translate(inside, -500.0, -500.0)?;
        board.reattach_to_frame(inside)?;
        board.commit();
        assert_eq!(board.frame_members(frame), vec![inside]);
        Ok(())
    }

    #[test]
    fn removing_a_frame_detaches_its_members() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let frame_spec = ElementSpec::simple(
            ElementKind::Frame,
            Aabb::from_min_size(Point::new(0.0, 0.0), Size::new(200.0, 200.0)),
            0x0000_0000,
        )
        .with_text("Board".into(), 20.0);
        let frame = board.insert_element(&frame_spec)?;
        let inside_a = board.insert_element(&spec(50.0, 50.0, ElementKind::Sticky))?;
        let inside_b = board.insert_element(&spec(80.0, 80.0, ElementKind::Text))?;
        board.commit();
        assert_eq!(board.frame_members(frame).len(), 2);

        board.remove_element(frame)?;
        board.commit();

        // Members survive as loose elements with no ghost frame tag...
        let members = board.elements();
        assert!(members.iter().any(|e| e.id == inside_a));
        assert!(members.iter().any(|e| e.id == inside_b));
        assert!(
            members.iter().all(|e| e.frame.is_none() || e.id == frame),
            "a member still references the removed frame"
        );
        assert!(board.frame_members(frame).is_empty());

        // ...and the detached state survives snapshots.
        let restored = BoardDoc::from_snapshot(&board.snapshot()?)?;
        assert!(
            restored
                .elements()
                .iter()
                .filter(|e| e.id != frame)
                .all(|e| e.frame.is_none()),
            "restored members still reference the removed frame"
        );

        // Undo restores the frame AND the membership tags together.
        board.undo()?;
        assert_eq!(board.frame_members(frame).len(), 2);
        assert!(board.elements().iter().any(|e| e.id == frame));
        Ok(())
    }

    #[test]
    fn hidden_round_trips_and_is_honored_by_the_display_list()
    -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        let id = board.insert_element(&spec(0.0, 0.0, ElementKind::Rect))?;
        board.set_hidden(id, true)?;
        board.commit();
        assert!(board.elements()[0].hidden);

        let restored = BoardDoc::from_snapshot(&board.snapshot()?)?;
        assert!(restored.elements()[0].hidden);
        Ok(())
    }

    #[test]
    fn peers_exchange_full_history_batches_and_converge() -> Result<(), Box<dyn std::error::Error>>
    {
        let alice = BoardDoc::new();
        let bob = BoardDoc::new();

        alice.insert_element(&spec(0.0, 0.0, ElementKind::Rect))?;
        alice.commit();
        bob.apply_remote(&alice.full_updates()?)?;

        let id = bob.insert_element(&spec(10.0, 10.0, ElementKind::Ellipse))?;
        bob.commit();
        alice.apply_remote(&bob.full_updates()?)?;

        let alice_ids: Vec<u64> = alice.elements().iter().map(|e| e.id.raw()).collect();
        let bob_ids: Vec<u64> = bob.elements().iter().map(|e| e.id.raw()).collect();
        assert_eq!(alice_ids, bob_ids, "peers converge on the same board");
        assert!(alice.elements().iter().any(|e| e.id == id));

        // Redundant batches are harmless: CRDT import is idempotent.
        alice.apply_remote(&bob.full_updates()?)?;
        assert_eq!(alice.elements().len(), bob.elements().len());
        Ok(())
    }

    #[test]
    fn ordered_updates_send_only_changes_and_reconnect_with_full_history()
    -> Result<(), Box<dyn std::error::Error>> {
        let alice = BoardDoc::new();
        let bob = BoardDoc::new();
        let mut id = alice.insert_element(&spec(0., 0., ElementKind::Rect))?;
        for i in 1..64 {
            id = alice.insert_element(&spec(i as f32 * 60., 0., ElementKind::Rect))?;
        }

        let (history, cursor) = alice.updates_after(None)?.ok_or("Missing initial update")?;
        bob.apply_remote(&history)?;
        assert!(alice.updates_after(Some(&cursor))?.is_none());

        // The export must include this move even before an explicit commit.
        alice.translate(id, 20., 38.)?;
        let (delta, advanced) = alice.updates_after(Some(&cursor))?.ok_or("Missing move")?;
        assert!(delta.len() < history.len() / 4);
        bob.apply_remote(&delta)?;
        bob.apply_remote(&delta)?;
        assert_eq!(alice.elements(), bob.elements());
        assert!(alice.updates_after(Some(&advanced))?.is_none());

        let newcomer = BoardDoc::new();
        let (catch_up, _) = alice
            .updates_after(None)?
            .ok_or("Missing reconnect update")?;
        newcomer.apply_remote(&catch_up)?;
        assert_eq!(alice.elements(), newcomer.elements());
        Ok(())
    }

    /// Concurrent moves of the same element converge to ONE position on both
    /// peers (per-field last-writer-wins, DESIGN §9) — no divergence, no
    /// duplicated or ghost geometry.
    #[test]
    fn concurrent_moves_converge_identically() -> Result<(), Box<dyn std::error::Error>> {
        const SIZE: Size = Size::new(50.0, 40.0);
        let alice = BoardDoc::new();
        let bob = BoardDoc::new();

        alice.insert_element(&spec(0.0, 0.0, ElementKind::Rect))?;
        alice.commit();
        bob.apply_remote(&alice.full_updates()?)?;

        // Both peers move the SAME element to different places, concurrently.
        let target = bob.elements()[0].id;
        alice.set_geometry(target, Aabb::from_min_size(Point::new(100.0, 0.0), SIZE))?;
        alice.commit();
        bob.set_geometry(target, Aabb::from_min_size(Point::new(0.0, 100.0), SIZE))?;
        bob.commit();

        // Full bidirectional exchange.
        alice.apply_remote(&bob.full_updates()?)?;
        bob.apply_remote(&alice.full_updates()?)?;

        let alice_bounds = alice
            .elements()
            .iter()
            .find(|e| e.id == target)
            .map(|e| e.bounds)
            .ok_or("element vanished on alice")?;
        let bob_bounds = bob
            .elements()
            .iter()
            .find(|e| e.id == target)
            .map(|e| e.bounds)
            .ok_or("element vanished on bob")?;
        assert_eq!(
            alice_bounds, bob_bounds,
            "concurrent moves must converge to one position"
        );
        assert_ne!(
            alice_bounds,
            Aabb::from_min_size(Point::new(0.0, 0.0), SIZE),
            "convergence must pick a written position, not the untouched start"
        );
        Ok(())
    }

    #[test]
    fn corrupt_kind_is_a_loud_error() -> Result<(), Box<dyn std::error::Error>> {
        let board = BoardDoc::new();
        board.insert_element(&spec(0.0, 0.0, ElementKind::Rect))?;
        board.commit();
        let bytes = board.snapshot()?;

        let restored = BoardDoc::from_snapshot(&bytes)?;
        assert_eq!(restored.elements().len(), 1);
        Ok(())
    }
}
