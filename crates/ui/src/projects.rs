//! Source editing is isolated from the live board until Generate or Update.
use crate::chrome::{ACCENT, surface};
use e6_scene::{ElementId, project::*};
use egui::{Button, Color32, ComboBox, Context, DragValue, RichText, TextEdit, Ui, vec2};

pub const EXAMPLES: &[(&str, &str)] = &[
    (
        "Flowchart",
        "flowchart LR\n  A[Request] --> B{Ready?}\n  B -->|Yes| C[Ship]\n  B -->|No| D[Revise]\n  D --> B",
    ),
    (
        "Sequence",
        "sequenceDiagram\n  Client->>Server: Request\n  Server-->>Client: Reply",
    ),
    (
        "Class",
        "classDiagram\n  Project \"1\" --> \"*\" Task\n  Task : +String name\n  Task : +finish()",
    ),
    (
        "State",
        "stateDiagram-v2\n  [*] --> Draft\n  Draft --> Ready : approve\n  Ready --> [*]",
    ),
    (
        "Entity relationship",
        "erDiagram\n  CUSTOMER ||--o{ ORDER : places\n  CUSTOMER {\n    string name\n  }",
    ),
    (
        "Mind map",
        "mindmap\n  root((Release))\n    Product\n      Test\n    Marketing\n      Announce",
    ),
    (
        "Gantt",
        "gantt\n  dateFormat YYYY-MM-DD\n  Plan :a, 2026-01-05, 2d\n  Build :b, after a, 5d\n  Docs :c, after a, 2d\n  Launch :d, after b c, 1d",
    ),
    (
        "Kanban",
        "kanban\n  todo[To do]\n    a[Draft]\n  done[Done]\n    b[Review]",
    ),
    ("Pie", "pie title Work\n  \"Build\" : 6\n  \"Test\" : 4"),
    ("Timeline", "timeline\n  2025 : Research\n  2026 : Launch"),
    (
        "Journey",
        "journey\n  title Delivery\n  section Start\n    Draft: 4: Me\n    Review: 5: Team",
    ),
    (
        "Git",
        "gitGraph\n  commit\n  branch demo\n  checkout demo\n  commit",
    ),
    (
        "XY chart",
        "xychart-beta\n  title \"Throughput\"\n  x-axis [Mon, Tue, Wed]\n  bar [3, 5, 4]",
    ),
    ("Sankey", "sankey-beta\n\nInput,Build,6\nInput,Test,4"),
    (
        "Architecture",
        "architecture-beta\n  service api(server)[API]\n  service db(database)[Store]\n  api:R -- L:db",
    ),
    (
        "Block",
        "block-beta\n  columns 2\n  a[\"Request\"] b[\"Response\"]",
    ),
    (
        "Quadrant",
        "quadrantChart\n  title Priorities\n  x-axis Low --> High\n  Task: [0.4, 0.6]",
    ),
    (
        "Packet",
        "packet-beta\n  0-15: \"Source\"\n  16-31: \"Destination\"",
    ),
    (
        "C4",
        "C4Context\n  Person(user, \"Reader\")\n  System(app, \"Library\")\n  Rel(user, app, \"Search\")",
    ),
    (
        "Requirement",
        "requirementDiagram\n  requirement latency {\n    id: 1\n    text: respond quickly\n    risk: low\n    verifymethod: test\n  }",
    ),
    (
        "Radar",
        "radar-beta\n  axis Speed,Quality,Cost\n  curve plan{3,4,5}",
    ),
    (
        "Treemap",
        "treemap-beta\n  \"Effort\"\n    \"Design\": 5\n    \"Build\": 9",
    ),
    ("ZenUML", "zenuml\n  Client->Server: Request"),
];
const BPMN: &str = r#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" id="Definitions" targetNamespace="urn:e6paint">
  <process id="Process" isExecutable="false">
    <startEvent id="Start"/>
    <userTask id="Review" name="Review"/>
    <exclusiveGateway id="Choice"/>
    <endEvent id="Accepted" name="Approved"/>
    <endEvent id="Rejected" name="Rejected"/>
    <sequenceFlow id="f1" sourceRef="Start" targetRef="Review"/>
    <sequenceFlow id="f2" sourceRef="Review" targetRef="Choice"/>
    <sequenceFlow id="f3" sourceRef="Choice" targetRef="Accepted" name="Yes"/>
    <sequenceFlow id="f4" sourceRef="Choice" targetRef="Rejected" name="No"/>
  </process>
</definitions>"#;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Agile,
    Mermaid,
    Bpmn,
    Gantt,
    Dag,
}
pub enum Request {
    CopyLayout,
    Save,
    Delete,
    Cancel,
}
pub struct Editor {
    pub id: Option<ElementId>,
    pub spec: Spec,
    pub reset: bool,
    pub request: Option<Request>,
    pub error: Option<String>,
    tab: usize,
    confirm: bool,
    schedule: Option<Schedule>,
    kind: String,
    from: String,
    to: String,
}

fn next_id<'a>(ids: impl Iterator<Item = &'a str>, prefix: &str) -> String {
    let taken: std::collections::BTreeSet<_> = ids.collect();
    let mut i = 1;
    while taken.contains(format!("{prefix}{i}").as_str()) {
        i += 1;
    }
    format!("{prefix}{i}")
}
fn tasks() -> Vec<Task> {
    [
        ("Plan", 2., vec![]),
        ("Build", 5., vec!["Plan"]),
        ("Docs", 2., vec!["Plan"]),
        ("Ship", 1., vec!["Build", "Docs"]),
    ]
    .into_iter()
    .map(|(id, duration, after)| Task {
        id: id.into(),
        label: id.into(),
        duration,
        start: 0.,
        after: after.into_iter().map(String::from).collect(),
    })
    .collect()
}
fn sample() -> Board {
    Board {
        lanes: [
            ("Backlog", 0xffd5ddfc),
            ("In progress", 0xfffee1ac),
            ("In review", 0xffe6d5fd),
            ("Done", 0xffb3f2d6),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (name, color))| Lane {
            id: format!("lane{i}"),
            name: name.into(),
            color,
            limit: None,
        })
        .collect(),
        categories: [
            ("Story", 0xffffe798),
            ("Task", 0xffc7e8ff),
            ("Bug", 0xffffb7ad),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (name, color))| Category {
            id: format!("type{i}"),
            name: name.into(),
            color,
        })
        .collect(),
        cards: ["Plan the release", "Update the guide", "Fix search"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| Card {
                id: format!("card{i}"),
                title: name.into(),
                category: format!("type{i}"),
                lane: format!("lane{i}"),
                owner: String::new(),
                detail: String::new(),
            })
            .collect(),
    }
}

impl Editor {
    pub fn new(kind: Kind) -> Self {
        let (name, content) = match kind {
            Kind::Agile => ("Delivery board", Source::Agile { board: sample() }),
            Kind::Mermaid => (
                "Diagram",
                Source::Mermaid {
                    source: EXAMPLES[0].1.into(),
                    analyze: false,
                    durations: Default::default(),
                },
            ),
            Kind::Bpmn => (
                "Approval process",
                Source::Bpmn {
                    source: BPMN.into(),
                },
            ),
            Kind::Gantt => ("Release schedule", Source::Gantt { tasks: tasks() }),
            Kind::Dag => ("Dependencies", Source::Dag { tasks: tasks() }),
        };
        Self {
            id: None,
            spec: Spec {
                name: name.into(),
                content,
            },
            reset: false,
            request: None,
            error: None,
            tab: 0,
            confirm: false,
            schedule: None,
            kind: "userTask".into(),
            from: String::new(),
            to: String::new(),
        }
    }

    pub fn edit(id: ElementId, p: &Project) -> Self {
        Self {
            id: Some(id),
            spec: p.spec.clone(),
            schedule: p.schedule.clone(),
            ..Self::new(Kind::Mermaid)
        }
    }

    pub(super) fn show(&mut self, ctx: &Context) {
        let size = ctx.content_rect().size();
        let modal = egui::Modal::new(egui::Id::unique("project"))
            .frame(surface(ctx, 16))
            .show(ctx, |ui| self.contents(ui, size));
        if modal.should_close() {
            self.request = Some(Request::Cancel);
        }
    }
}

fn code(ui: &mut Ui, source: &mut String) {
    ui.add(
        TextEdit::multiline(source)
            .code_editor()
            .desired_rows(14)
            .desired_width(f32::INFINITY),
    );
    if ui.button("Copy source").clicked() {
        ui.ctx().copy_text(source.clone());
    }
}
fn field(ui: &mut Ui, value: &mut String, hint: &str, width: f32) {
    ui.add(
        TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width(width),
    );
}
fn color(ui: &mut Ui, value: &mut u32) {
    let [_, r, g, b] = value.to_be_bytes();
    let mut rgb = [r, g, b];
    if ui.color_edit_button_srgb(&mut rgb).changed() {
        *value = u32::from_be_bytes([255, rgb[0], rgb[1], rgb[2]]);
    }
}

fn order(ui: &mut Ui, i: usize, len: usize, remove: bool) -> Option<(usize, usize)> {
    if ui
        .add_enabled(i > 0, Button::new("↑"))
        .on_hover_text("Move earlier")
        .clicked()
    {
        return Some((i, i - 1));
    }
    if ui
        .add_enabled(i + 1 < len, Button::new("↓"))
        .on_hover_text("Move later")
        .clicked()
    {
        return Some((i, i + 1));
    }
    if ui
        .add_enabled(remove, Button::new("×"))
        .on_hover_text("Remove")
        .clicked()
    {
        return Some((i, i));
    }
    None
}
fn reorder<T>(items: &mut Vec<T>, edit: Option<(usize, usize)>) {
    if let Some((i, j)) = edit {
        if i == j {
            items.remove(i);
        } else {
            items.swap(i, j);
        }
    }
}
fn agile(ui: &mut Ui, b: &mut Board, tab: &mut usize) {
    ui.horizontal_wrapped(|ui| {
        for (i, (label, n)) in [
            ("Cards", b.cards.len()),
            ("Columns", b.lanes.len()),
            ("Types", b.categories.len()),
        ]
        .into_iter()
        .enumerate()
        {
            ui.selectable_value(tab, i, format!("{label}  {n}"));
        }
    });
    let mut edit = None;
    match *tab {
        0 => {
            ui.label("Assign a type and column, or drag a card between columns on the board.");
            if ui.button("+ Card").clicked()
                && let (Some(lane), Some(t)) = (b.lanes.first(), b.categories.first())
            {
                let id = next_id(b.cards.iter().map(|c| c.id.as_str()), "card");
                b.cards.push(Card {
                    id,
                    title: "New card".into(),
                    lane: lane.id.clone(),
                    category: t.id.clone(),
                    owner: String::new(),
                    detail: String::new(),
                });
            }
            let len = b.cards.len();
            for (i, c) in b.cards.iter_mut().enumerate() {
                ui.push_id(&c.id, |ui| {
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        field(ui, &mut c.title, "Title", 180.);
                        ComboBox::from_id_salt("lane")
                            .selected_text(
                                b.lanes
                                    .iter()
                                    .find(|l| l.id == c.lane)
                                    .map_or("Column", |l| &l.name),
                            )
                            .show_ui(ui, |ui| {
                                for l in &b.lanes {
                                    ui.selectable_value(&mut c.lane, l.id.clone(), &l.name);
                                }
                            });
                        ComboBox::from_id_salt("type")
                            .selected_text(
                                b.categories
                                    .iter()
                                    .find(|l| l.id == c.category)
                                    .map_or("Type", |l| &l.name),
                            )
                            .show_ui(ui, |ui| {
                                for l in &b.categories {
                                    ui.selectable_value(&mut c.category, l.id.clone(), &l.name);
                                }
                            });
                        field(ui, &mut c.owner, "Owner", 90.);
                        if let Some(e) = order(ui, i, len, true) {
                            edit = Some(e);
                        }
                    });
                    ui.collapsing("Details", |ui| {
                        ui.text_edit_multiline(&mut c.detail);
                    });
                });
            }
            reorder(&mut b.cards, edit);
        }
        1 => {
            ui.label("Set a work-in-progress limit (0 for unlimited). A column turns coral above its limit. Move cards out before removing a column.");
            if ui.button("+ Column").clicked() {
                let id = next_id(b.lanes.iter().map(|c| c.id.as_str()), "lane");
                b.lanes.push(Lane {
                    id,
                    name: "New column".into(),
                    limit: None,
                    color: 0xffccd9fc,
                });
            }
            let len = b.lanes.len();
            for (i, l) in b.lanes.iter_mut().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    color(ui, &mut l.color);
                    field(ui, &mut l.name, "Column", 180.);
                    let mut n = l.limit.unwrap_or(0);
                    ui.label("Limit");
                    if ui.add(DragValue::new(&mut n)).changed() {
                        l.limit = (n != 0).then_some(n);
                    }
                    if let Some(e) = order(
                        ui,
                        i,
                        len,
                        len > 1 && !b.cards.iter().any(|c| c.lane == l.id),
                    ) {
                        edit = Some(e);
                    }
                });
            }
            reorder(&mut b.lanes, edit);
        }
        _ => {
            ui.label("Set each card type's name and color. Reassign cards before removing a type.");
            if ui.button("+ Type").clicked() {
                let id = next_id(b.categories.iter().map(|c| c.id.as_str()), "type");
                b.categories.push(Category {
                    id,
                    name: "New type".into(),
                    color: 0xffcfeacd,
                });
            }
            let len = b.categories.len();
            for (i, t) in b.categories.iter_mut().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    color(ui, &mut t.color);
                    field(ui, &mut t.name, "Name", 180.);
                    if let Some(e) = order(
                        ui,
                        i,
                        len,
                        len > 1 && !b.cards.iter().any(|c| c.category == t.id),
                    ) {
                        edit = Some(e);
                    }
                });
            }
            reorder(&mut b.categories, edit);
        }
    }
}

fn plan(ui: &mut Ui, tasks: &mut Vec<Task>) {
    ui.label("Enter durations and earliest starts in the same unit. Choose predecessors under Dependencies. Coral marks every zero-slack task.");
    if ui.button("+ Task").clicked() {
        let id = next_id(tasks.iter().map(|c| c.id.as_str()), "t");
        tasks.push(Task {
            id,
            label: "New task".into(),
            duration: 1.,
            start: 0.,
            after: vec![],
        });
    }
    let names = tasks
        .iter()
        .map(|t| (t.id.clone(), t.label.clone()))
        .collect::<Vec<_>>();
    let mut edit = None;
    for (i, t) in tasks.iter_mut().enumerate() {
        ui.push_id(&t.id, |ui| {
            ui.horizontal_wrapped(|ui| {
                field(ui, &mut t.label, "Task", 160.);
                ui.label("Duration");
                ui.add(DragValue::new(&mut t.duration).speed(0.1).range(0.0..=1e12));
                ui.label("Start ≥");
                ui.add(DragValue::new(&mut t.start).speed(0.1).range(0.0..=1e12));
                ui.menu_button(format!("Dependencies ({})", t.after.len()), |ui| {
                    for (id, name) in &names {
                        if id != &t.id {
                            let mut checked = t.after.contains(id);
                            if ui.checkbox(&mut checked, format!("{id}  {name}")).changed() {
                                if checked {
                                    t.after.push(id.clone());
                                } else {
                                    t.after.retain(|v| v != id);
                                }
                            }
                        }
                    }
                });
                if let Some(e) = order(ui, i, names.len(), names.len() > 1) {
                    edit = Some(e);
                }
            });
        });
    }
    if let Some((i, j)) = edit
        && i == j
    {
        for t in tasks.iter_mut() {
            t.after.retain(|id| id != &names[i].0);
        }
    }
    reorder(tasks, edit);
    match critical_path(tasks) {
        Ok(times) => timings(ui, &times, tasks),
        Err(e) => {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
    }
}
fn timings(ui: &mut Ui, times: &Schedule, tasks: &[Task]) {
    let labels: std::collections::BTreeMap<_, _> =
        tasks.iter().map(|task| (&task.id, &task.label)).collect();
    ui.separator();
    ui.strong(format!("Project duration   {:.2}", times.duration));
    let mut list = times.tasks.iter().collect::<Vec<_>>();
    list.sort_by(|(_, a), (_, b)| a.early.total_cmp(&b.early));
    for (id, t) in list {
        ui.horizontal_wrapped(|ui| {
            if t.critical {
                ui.colored_label(Color32::from_rgb(229, 105, 66), "●");
            }
            if let Some(label) = labels.get(id) {
                ui.strong(label.as_str());
            }
            ui.label(format!(
                "{id}    {:.2} → {:.2}    slack {:.2}",
                t.early, t.finish, t.slack
            ));
        });
    }
}

impl Editor {
    fn contents(&mut self, ui: &mut egui::Ui, size: egui::Vec2) {
        ui.set_width((size.x - 52.).clamp(230., 780.));
        ui.heading(match self.spec.content {
            Source::Agile { .. } => "Agile board",
            Source::Bpmn { .. } => "BPMN process",
            Source::Mermaid { .. } => "Mermaid diagram",
            Source::Gantt { .. } => "Gantt chart",
            Source::Dag { .. } => "Dependency graph",
        });
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.add(TextEdit::singleline(&mut self.spec.name).desired_width(ui.available_width()));
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .max_height((size.y - 248.).max(95.))
            .show(ui, |ui| self.edit_fields(ui));
        ui.separator();
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(
                    Button::new(
                        RichText::new(if self.id.is_some() {
                            "Update"
                        } else {
                            "Generate"
                        })
                        .color(Color32::WHITE)
                        .strong(),
                    )
                    .fill(ACCENT)
                    .min_size(vec2(90., 34.)),
                )
                .clicked()
            {
                self.request = Some(Request::Save);
            }
            if ui.button("Cancel").clicked() {
                self.request = Some(Request::Cancel);
            }
            if self.id.is_some() {
                ui.checkbox(&mut self.reset, "Reset layout and styles");
                if ui
                    .button(if self.confirm {
                        "Confirm delete"
                    } else {
                        "Delete project"
                    })
                    .clicked()
                {
                    if self.confirm {
                        self.request = Some(Request::Delete);
                    } else {
                        self.confirm = true;
                    }
                }
            }
        });
    }

    fn edit_fields(&mut self, ui: &mut egui::Ui) {
        ui.set_width(ui.available_width());
        match &mut self.spec.content {
            Source::Agile { board } => agile(ui, board, &mut self.tab),
            Source::Gantt { tasks } | Source::Dag { tasks } => plan(ui, tasks),
            Source::Mermaid {
                source,
                analyze,
                durations,
            } => {
                ui.horizontal_wrapped(|ui| {
                    ComboBox::from_id_salt("family")
                        .selected_text("Use an example")
                        .show_ui(ui, |ui| {
                            for (name, code) in EXAMPLES {
                                if ui.selectable_label(source == code, *name).clicked() {
                                    *source = code.to_string();
                                    *analyze = false;
                                    durations.clear();
                                    self.schedule = None;
                                }
                            }
                        });
                    ui.label(
                        "Keep IDs stable to preserve your layout. Drag a connection to bend it.",
                    );
                });
                code(ui, source);
                ui.checkbox(analyze, "Highlight critical paths on an acyclic flowchart");
                if let Some(times) = &self.schedule {
                    if *analyze {
                        ui.horizontal_wrapped(|ui| {
                            for id in times.tasks.keys() {
                                ui.label(id);
                                ui.add(
                                    DragValue::new(durations.entry(id.clone()).or_insert(1.))
                                        .speed(0.1)
                                        .range(0.0..=1e12),
                                );
                            }
                        });
                    }
                    ui.weak("Saved timings · Update to recalculate");
                    timings(ui, times, &[]);
                }
            }
            Source::Bpmn { source } => {
                ui.label(
                    "Paste BPMN 2.0 XML or add elements to the process. Use IDs to connect tasks.",
                );
                ui.horizontal_wrapped(|ui| {
                    ComboBox::from_id_salt("BPMN element")
                        .selected_text(&self.kind)
                        .show_ui(ui, |ui| {
                            for tag in [
                                "startEvent",
                                "endEvent",
                                "intermediateCatchEvent",
                                "intermediateThrowEvent",
                                "boundaryEvent",
                                "task",
                                "userTask",
                                "manualTask",
                                "sendTask",
                                "receiveTask",
                                "serviceTask",
                                "businessRuleTask",
                                "scriptTask",
                                "subProcess",
                                "callActivity",
                                "transaction",
                                "adHocSubProcess",
                                "exclusiveGateway",
                                "inclusiveGateway",
                                "parallelGateway",
                                "complexGateway",
                                "eventBasedGateway",
                                "sequenceFlow",
                                "association",
                                "dataObjectReference",
                                "dataStoreReference",
                                "textAnnotation",
                            ] {
                                ui.selectable_value(&mut self.kind, tag.into(), tag);
                            }
                        });
                    let flow = matches!(self.kind.as_str(), "sequenceFlow" | "association");
                    if flow {
                        field(ui, &mut self.from, "From ID", 94.);
                        field(ui, &mut self.to, "To ID", 94.);
                    }
                    if ui.button("+ Insert").clicked() {
                        if let Some(i) = source.rfind("</process>") {
                            let mut j = 1;
                            while source.contains(&format!("\"Element{j}\"")) {
                                j += 1;
                            }
                            if flow
                                && [&self.from, &self.to]
                                    .iter()
                                    .any(|key| key.is_empty() || key.contains(['<', '"', '&']))
                            {
                                self.error = Some("Enter valid source and target IDs".into());
                            } else {
                                let refs = if flow {
                                    format!(
                                        " sourceRef=\"{}\" targetRef=\"{}\"",
                                        self.from, self.to
                                    )
                                } else {
                                    String::new()
                                };
                                source.insert_str(
                                    i,
                                    &format!("  <{} id=\"Element{j}\"{refs}/>\n  ", self.kind),
                                );
                                self.error = None;
                            }
                        } else {
                            self.error = Some(
                                "Insert into an unprefixed process or edit the XML directly".into(),
                            );
                        }
                    }
                });
                code(ui, source);
                if self.id.is_some() && ui.button("Copy saved BPMN with canvas layout").clicked() {
                    self.request = Some(Request::CopyLayout);
                }
            }
        }
    }
}
