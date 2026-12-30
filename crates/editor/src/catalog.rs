//! Editable layouts shared by the gallery, document insertion and remote clients.
//! Local element IDs refer only to this layout. Hosts remap anchors when inserting.
use crate::templates::{SIZE, Template};
use e6_scene::{
    Aabb, Anchor, Element, ElementId, ElementKind as Kind, Family, Form, Point, Route, Side, Size,
    TextAlign, Tip,
};

mod agile;
pub mod planets;
mod shaders;
pub use shaders::{SHADERS, ShaderExample};
mod stories;
pub use stories::{ULTRA, art_inset, inset, looping_camera_step};

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Preset {
    Retrospective,
    SprintPlanning,
    Kanban,
    Workflow,
    Bpmn,
    Pitch,
    TopicMap,
    UltraZoom,
    InfiniteArt,
    Cutscene,
    LinkedAnimation,
    InfiniteZoom,
    Mandelbrot,
    OceanExplorer,
    StageCues,
    LaunchSequence,
    Planets,
    ShaderLab,
    Storyboard,
    Standup,
    Flowchart,
    MindMap,
    OrgChart,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Scheme {
    #[default]
    Iris,
    Coast,
    Citrus,
    Midnight,
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub paper: u32,
    pub ink: u32,
    pub accent: u32,
    pub fills: [u32; 4],
}

impl Scheme {
    pub const ALL: [Self; 4] = [Self::Iris, Self::Coast, Self::Citrus, Self::Midnight];
    pub fn name(self) -> &'static str {
        match self {
            Self::Iris => "Iris",
            Self::Coast => "Coast",
            Self::Citrus => "Citrus",
            Self::Midnight => "Midnight",
        }
    }
    pub fn palette(self) -> Palette {
        let (paper, ink, accent, fills) = match self {
            Self::Iris => (
                0xFFFA_F9FF,
                0xFF22_2054,
                0xFF55_42D6,
                [0xFFCD_C5FF, 0xFFAB_EDCF, 0xFFFF_DD85, 0xFFFF_BFAD],
            ),
            Self::Coast => (
                0xFFF2_FBFC,
                0xFF0D_355A,
                0xFF00_7384,
                [0xFF95_E6DC, 0xFFFF_D9A0, 0xFFA8_D9FF, 0xFFB7_ECBA],
            ),
            Self::Citrus => (
                0xFFFF_FBEF,
                0xFF4D_2449,
                0xFFAD_354A,
                [0xFFFF_B394, 0xFFFF_D841, 0xFFDE_EC85, 0xFFFF_CFE1],
            ),
            Self::Midnight => (
                0xFF19_203F,
                0xFFF6_F5FF,
                0xFF6D_53CE,
                [0xFFA9_B8FF, 0xFFAE_F2E7, 0xFFE9_AFED, 0xFFEB_F78C],
            ),
        };
        Palette {
            paper,
            ink,
            accent,
            fills,
        }
    }
}

pub const CATEGORIES: [&str; 6] = [
    "All",
    "Presentations",
    "Animation",
    "Scenes",
    "Agile",
    "Diagrams",
];

impl Preset {
    pub const ALL: [Self; 23] = [
        Self::UltraZoom,
        Self::TopicMap,
        Self::Pitch,
        Self::InfiniteArt,
        Self::Planets,
        Self::ShaderLab,
        Self::Cutscene,
        Self::LinkedAnimation,
        Self::InfiniteZoom,
        Self::OceanExplorer,
        Self::StageCues,
        Self::LaunchSequence,
        Self::Mandelbrot,
        Self::Storyboard,
        Self::Standup,
        Self::Retrospective,
        Self::SprintPlanning,
        Self::Kanban,
        Self::Workflow,
        Self::Bpmn,
        Self::Flowchart,
        Self::MindMap,
        Self::OrgChart,
    ];
    /// Stable URL segments, independent of gallery copy or display order.
    pub fn slug(self) -> &'static str {
        match self {
            Self::ShaderLab => "shader-lab",
            Self::Planets => "planets",
            Self::OceanExplorer => "ocean-explorer",
            Self::StageCues => "stage-cues",
            Self::LaunchSequence => "launch-sequence",
            Self::Storyboard => "storyboard",
            Self::Cutscene => "cutscene",
            Self::LinkedAnimation => "linked-animation",
            Self::InfiniteZoom => "infinite-zoom",
            Self::Mandelbrot => "mandelbrot",
            Self::Standup => "standup",
            Self::Retrospective => "retrospective",
            Self::SprintPlanning => "sprint-planning",
            Self::Kanban => "kanban",
            Self::Workflow => "workflow",
            Self::Bpmn => "bpmn",
            Self::InfiniteArt => "infinite-garden",
            Self::Pitch => "pitch",
            Self::TopicMap => "topic-map",
            Self::UltraZoom => "ultrazoom",
            Self::Flowchart => "flowchart",
            Self::MindMap => "mind-map",
            Self::OrgChart => "org-chart",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::ShaderLab => "Shader Lab",
            Self::Planets => "Planets: Extended Edition",
            Self::OceanExplorer => "Ocean explorer",
            Self::StageCues => "Stage cues",
            Self::LaunchSequence => "Falcon 9 launch",
            Self::Storyboard => "Storyboard",
            Self::Cutscene => "Cutscene",
            Self::LinkedAnimation => "Linked animation",
            Self::InfiniteZoom => "Infinite zoom",
            Self::Mandelbrot => "Mandelbrot zoom",
            Self::Standup => "Daily standup",
            Self::Retrospective => "Retrospective",
            Self::SprintPlanning => "Sprint planning",
            Self::Kanban => "Kanban board",
            Self::Workflow => "Review workflow",
            Self::Bpmn => "BPMN approval",
            Self::InfiniteArt => "Infinite garden",
            Self::Pitch => "Project pitch",
            Self::TopicMap => "Zoomable topics",
            Self::UltraZoom => "Ultrazoom",
            Self::Flowchart => "Flowchart",
            Self::MindMap => "Mind map",
            Self::OrgChart => "Org chart",
        }
    }
    pub fn category(self) -> &'static str {
        match self {
            Self::Standup | Self::Retrospective | Self::SprintPlanning | Self::Kanban => "Agile",
            Self::OceanExplorer | Self::StageCues | Self::LaunchSequence | Self::Storyboard => {
                "Scenes"
            }
            Self::ShaderLab
            | Self::Cutscene
            | Self::LinkedAnimation
            | Self::InfiniteZoom
            | Self::Mandelbrot => "Animation",
            Self::Planets | Self::InfiniteArt | Self::Pitch | Self::TopicMap | Self::UltraZoom => {
                "Presentations"
            }
            _ => "Diagrams",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::ShaderLab => {
                "Explore 20 editable shaders, from liquid ink and chrome to a neon tunnel."
            }
            Self::Planets => {
                "Fly a delta-v map to 20 landing sites and float above Venus in 24m 50s."
            }
            Self::OceanExplorer => "Choose a dive, explore a habitat and return to the surface.",
            Self::StageCues => "Trigger a spin, bounce or close-up from the stage.",
            Self::LaunchSequence => {
                "Follow Demo-2 from pad 39A to docking. Inspect ignition, staging and recovery."
            }
            Self::Storyboard => "Plan a wide shot, a detail and a reveal with camera transitions.",
            Self::Cutscene => "A sunrise title sequence with camera, type and sun tracks.",
            Self::LinkedAnimation => "Follow a signal across three automatically linked slides.",
            Self::InfiniteZoom => "Dive through a repeating geometric composition.",
            Self::Mandelbrot => {
                "Follow an endless dive into the Mandelbrot set and edit the shader."
            }
            Self::Standup => "Share progress, choose today's priority and surface blockers.",
            Self::Retrospective => "Celebrate wins, name friction and agree on an experiment.",
            Self::SprintPlanning => "Set a goal, compare effort with capacity and assign work.",
            Self::Kanban => "Move individual cards from backlog to done.",
            Self::Workflow => "Map peer review, revisions and release.",
            Self::Bpmn => "Route an invoice through an exclusive approval gateway.",
            Self::InfiniteArt => "Drift and turn through six layers of botanical art.",
            Self::Pitch => "Present four scenes in sequence, from problem to pilot.",
            Self::TopicMap => "Start with a map. Click a topic to dive in, then zoom back out.",
            Self::UltraZoom => "Pan and turn through six nested scenes, then dive back into orbit.",
            Self::Flowchart => "Branch at a decision with two labeled paths.",
            Self::MindMap => "Explore four connected ideas around a central theme.",
            Self::OrgChart => "Map a team lead and three reporting lines.",
        }
    }
    pub fn matches(self, query: &str) -> bool {
        if query.trim().is_empty() {
            return true;
        }
        let keywords = match self {
            Self::Mandelbrot => "fractal infinite zoom math shader animation",
            Self::ShaderLab => {
                "glsl fragment shader effects procedural animation script code presentation silk eclipse contours isobaths fire flame smoke fluid simulation ink dye fog terrain generation landscape noise height map aurora dissolve transition caustics water reflection chrome sphere metaballs kaleidoscope warp star flight radar sweep circuit truchet tiles halftone print rain night city arcs lightning electric tunnel"
            }
            Self::Planets => {
                "prezi infinite zoom orbit solar system space astronomy rocket flight planet radar mission isru"
            }
            Self::LaunchSequence => {
                "keyframes cinematic motion scene animation automatic rocket sequence spacex flight nasa script cues"
            }
            Self::Cutscene | Self::LinkedAnimation => {
                "keyframes cinematic motion scene animation automatic"
            }
            Self::StageCues => "buttons triggers scripts animation interactive",
            Self::OceanExplorer => "buttons triggers interactive branching presentation",
            Self::Storyboard => "film script shots planning presentation",
            Self::UltraZoom | Self::TopicMap | Self::InfiniteZoom | Self::InfiniteArt => {
                "prezi presentation zoom"
            }
            Self::Standup => "daily scrum stand-up",
            Self::Kanban => "agile tasks",
            Self::Bpmn | Self::Workflow | Self::Flowchart => "process flow",
            _ => "",
        };
        let text = format!(
            "{} {} {} {} {keywords}",
            self.title(),
            self.category(),
            self.slug(),
            self.description()
        )
        .to_lowercase();
        query
            .split_whitespace()
            .all(|word| text.contains(&word.to_lowercase()))
    }

    pub fn build(self, scheme: Scheme) -> Layout {
        let mut l = Layout {
            elements: Vec::new(),
            size: Size::new(1200., 675.),
            paint: scheme.palette(),
        };
        match self {
            Self::Standup | Self::Retrospective | Self::SprintPlanning | Self::Kanban => {
                l.agile(self)
            }
            Self::Workflow | Self::Bpmn => l.process(self),
            Self::OceanExplorer => l.ocean(),
            Self::StageCues => l.cues(),
            Self::LaunchSequence => l.launch(),
            Self::Planets => l.planets(),
            Self::ShaderLab => l.shader_lab(),
            Self::Storyboard => l.storyboard(),
            Self::Cutscene => l.cutscene(),
            Self::LinkedAnimation => l.relay(),
            Self::InfiniteZoom => l.tunnel(),
            Self::Mandelbrot => {
                l.size = crate::animation::mandelbrot::SIZE;
                l.elements = crate::animation::mandelbrot::scene();
                l.elements[0].provenance = Some("story:mandelbrot".into());
            }
            Self::Pitch => l.pitch(),
            Self::InfiniteArt => l.garden(),
            Self::TopicMap => l.topics(),
            Self::UltraZoom => l.ultra(),
            Self::Flowchart => l.diagram(Template::Flowchart),
            Self::MindMap => l.diagram(Template::MindMap),
            Self::OrgChart => l.diagram(Template::OrgChart),
        }
        l
    }
}

impl From<Template> for Preset {
    fn from(t: Template) -> Self {
        match t {
            Template::Flowchart => Self::Flowchart,
            Template::MindMap => Self::MindMap,
            Template::OrgChart => Self::OrgChart,
        }
    }
}

pub struct Layout {
    pub elements: Vec<Element>,
    pub size: Size,
    paint: Palette,
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Aabb {
    Aabb::from_min_size(Point::new(x, y), Size::new(w, h))
}

impl Layout {
    fn add(&mut self, kind: Kind, b: Aabb, fill: u32) -> &mut Element {
        let id = ElementId::from_raw(self.elements.len() as u64 + 1);
        let mut e = Element::new(id, kind, b, fill);
        e.provenance = Some("template".into());
        self.elements.push_mut(e)
    }

    fn frame(&mut self, name: &str) {
        let e = self.add(
            Kind::Frame,
            Aabb::from_min_size(Point::ZERO, self.size),
            self.paint.paper,
        );
        e.text = name.into();
        e.font_size = 20.;
        e.stroke_color = 0xFFB9_BED6;
        e.stroke_width = 1.5;
    }

    fn label(&mut self, b: Aabb, text: &str, size: f32, ink: u32, bold: bool) {
        let e = self.add(Kind::Text, b, ink);
        e.text = text.into();
        e.font_size = size;
        e.diagram.typography.bold = bold;
    }

    fn node(&mut self, b: Aabb, form: Form, text: &str, color: u32) -> Element {
        let ink = self.paint.ink;
        let e = self.add(form.kind(), b, color);
        e.diagram.form = form;
        e.text = text.into();
        e.font_size = 20.;
        e.stroke_color = ink;
        e.stroke_width = 2.;
        e.clone()
    }

    fn edge(
        &mut self,
        a: &Element,
        start: Side,
        b: &Element,
        end: Side,
        text: &str,
        route: Route,
    ) -> &mut Element {
        let (p, q) = (a.port(start), b.port(end));
        let ink = self.paint.ink;
        let e = self.add(Kind::Connector, Aabb::from_two_points(p, q), ink);
        e.points = vec![p, q];
        e.stroke_width = 2.5;
        e.diagram.anchors = [
            Some(Anchor {
                id: a.id,
                side: start,
            }),
            Some(Anchor {
                id: b.id,
                side: end,
            }),
        ];
        e.diagram.route = route;
        e.text = text.into();
        e.font_size = 17.;
        e
    }

    fn diagram(&mut self, t: Template) {
        let d = t.build();
        self.size = SIZE;
        self.frame(d.title);
        let nodes: Vec<_> = d
            .nodes
            .into_iter()
            .enumerate()
            .map(|(i, n)| {
                let root = i == 0 && t != Template::Flowchart;
                let fill = if root {
                    self.paint.accent
                } else {
                    self.paint.fills[i % 4]
                };
                let e = self.add(n.form.kind(), n.bounds, fill);
                e.diagram.form = if t == Template::OrgChart {
                    Form::Rounded
                } else {
                    n.form
                };
                e.text = n.text.to_owned();
                e.font_size = 20.;
                e.diagram.typography.bold = root || n.form == Form::Diamond;
                e.diagram.label_color = Some(if root { 0xffffffff } else { 0xff191f40 });
                e.clone()
            })
            .collect();
        for edge in d.edges {
            let route = if t == Template::MindMap {
                Route::Curve
            } else {
                Route::Elbow
            };
            let stroke = if t == Template::MindMap {
                self.paint.fills[edge.to % 4]
            } else {
                self.paint.ink
            };
            let line = self.edge(
                &nodes[edge.from],
                edge.start,
                &nodes[edge.to],
                edge.end,
                edge.text,
                route,
            );
            if t != Template::Flowchart {
                line.color = stroke;
                line.stroke_color = stroke;
                line.stroke_width = if t == Template::MindMap { 6. } else { 3. };
                line.diagram.tips = [Tip::None; 2];
            }
        }
    }
}

/// A root carries the story kind. Subsequent frames name its minted document
/// ID so two instances of the same preset have independent playback paths.
pub fn story_key(frame: &Element) -> Option<String> {
    if frame.kind != Kind::Frame {
        return None;
    }
    if let Some(path) = frame.diagram.presentation {
        return Some(format!("custom:{}", path.raw()));
    }
    let name = frame.provenance.as_deref()?;
    let suffix = name.strip_prefix("story:")?;
    Some(if suffix.contains(':') {
        name.to_string()
    } else {
        format!("{name}:{}", frame.id.raw())
    })
}

pub fn inside(parent: Aabb, child: Aabb) -> bool {
    parent != child && parent.contains(child.min) && parent.contains(child.max)
}

/// Immediate geometric parent, independent of slide order.
pub fn parent_of(frames: &[Element], index: usize) -> Option<usize> {
    let child = frames.get(index)?.bounds;
    frames
        .iter()
        .enumerate()
        .filter(|(_, f)| inside(f.bounds, child))
        .min_by(|(_, a), (_, b)| {
            let area = |e: &Element| e.bounds.size().width * e.bounds.size().height;
            area(a).total_cmp(&area(b))
        })
        .map(|(i, _)| i)
}
