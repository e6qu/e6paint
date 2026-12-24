use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use oxmaid::{
    Diagram as D,
    flowchart::{Arrow, Stroke},
};

fn gantt(src: &str, g: &oxmaid::gantt::Gantt) -> Result<Drawing, String> {
    // The parser resolves dates but discards dependency IDs. Match declarations
    // in source order (labels can repeat), retaining explicit and implicit links.
    let mut lines = src.lines().flat_map(|line| line.split(';'));
    let zero = g
        .tasks
        .iter()
        .map(|t| t.start.unix_millis())
        .min()
        .ok_or("Gantt needs a task")?;
    let mut tasks: Vec<Task> = vec![];
    for t in &g.tasks {
        let fields = lines
            .by_ref()
            .filter_map(|line| line.trim().split_once(':'))
            .find(|(name, _)| name.trim() == t.label.trim())
            .ok_or_else(|| format!("Cannot match Gantt task {}", t.label))?
            .1;
        let parts: Vec<_> = fields
            .split(',')
            .map(str::trim)
            .skip_while(|s| matches!(*s, "crit" | "active" | "done" | "milestone" | "vert"))
            .collect();
        let mut after = vec![];
        if let Some(keys) = parts.iter().find_map(|s| s.strip_prefix("after ")) {
            after.extend(keys.split_whitespace().map(str::to_owned));
        } else if parts.len() == 1
            && let Some(prev) = tasks.last()
        {
            after.push(prev.id.clone());
        }
        let start = (t.start.unix_millis() - zero) as f64 / 86400000.;
        let duration = if t.flags.milestone {
            0.
        } else {
            (t.end.unix_millis() - t.start.unix_millis()) as f64 / 86400000.
        };
        let label = match t.section.and_then(|i| g.sections.get(i)) {
            Some(s) => format!("{s}\n{}", t.label),
            None => t.label.clone(),
        };
        tasks.push(Task {
            id: t.id.clone(),
            label,
            duration,
            start,
            after,
        });
    }
    let mut d = schedule(&tasks, true)?;
    d.family = "Gantt · days".into();
    Ok(d)
}

pub(super) fn parse(src: &str) -> Result<Drawing, String> {
    let diagram = oxmaid::parse(src).map_err(|e| e.to_string())?;
    let mut d = Drawing {
        family: format!("{:?}", diagram.kind()),
        ..Default::default()
    };
    let mut direction = Direction::TopBottom;
    match &diagram {
        D::Flowchart(f) => {
            direction = f.direction;
            for n in &f.nodes {
                let form = match n.shape.name() {
                    "diam" => Form::Diamond,
                    "hex" => Form::Hexagon,
                    "tri" => Form::Triangle,
                    "circle" | "dbl-circ" | "sm-circ" => Form::Ellipse,
                    "rounded" | "stadium" => Form::Rounded,
                    "lean-r" | "lean-l" => Form::Parallelogram,
                    _ => Form::Rectangle,
                };
                d.nodes.push(node(&n.id, &n.label, form));
            }
            for group in &f.subgraphs {
                if f.edges
                    .iter()
                    .any(|e| f.end_id(e.from) == group.id || f.end_id(e.to) == group.id)
                {
                    d.nodes.push(node(&group.id, &group.title, Form::Rounded));
                }
            }
            for e in &f.edges {
                if e.stroke == Stroke::Invisible {
                    continue;
                }
                let (mut a, mut b) = (f.end_id(e.from), f.end_id(e.to));
                if e.start != Arrow::None && e.end == Arrow::None {
                    std::mem::swap(&mut a, &mut b);
                }
                let mut link = edge(a, b, e.label.as_deref().unwrap_or_default());
                link.id = e.id.clone();
                link.dashed = e.stroke == Stroke::Dotted;
                d.edges.push(link);
            }
        }
        D::Gantt(g) => return gantt(src, g),
        D::State(s) => {
            for n in &s.nodes {
                d.nodes.push(node(&n.id, n.label(), Form::Rounded));
            }
            for t in &s.transitions {
                d.edges
                    .push(edge(&s.nodes[t.from].id, &s.nodes[t.to].id, &t.label));
            }
        }
        D::Class(c) => {
            for n in &c.classes {
                let mut label = if n.label.is_empty() {
                    n.id.clone()
                } else {
                    n.label.clone()
                };
                for m in n.members.iter().chain(&n.methods) {
                    label.push('\n');
                    label.push_str(&m.text);
                }
                d.nodes.push(node(&n.id, &label, Form::Rectangle));
            }
            for r in &c.relations {
                let mut link = edge(&r.id1, &r.id2, r.title.as_deref().unwrap_or_default());
                link.dashed = r.dotted;
                d.edges.push(link);
            }
        }
        D::Er(er) => {
            for n in &er.entities {
                let mut label = n.alias.as_ref().unwrap_or(&n.name).clone();
                for a in &n.attributes {
                    label.push_str(&format!(
                        "\n{} {} {}",
                        a.data_type,
                        a.name,
                        a.keys.join(", ")
                    ));
                }
                d.nodes.push(node(&n.name, &label, Form::Rectangle));
            }
            for r in &er.relationships {
                let mut link = edge(
                    &r.from,
                    &r.to,
                    &format!(
                        "{:?} · {} · {:?}",
                        r.from_cardinality, r.label, r.to_cardinality
                    ),
                );
                link.dashed = !r.identifying;
                d.edges.push(link);
            }
        }
        D::Mindmap(m) => {
            for n in &m.nodes {
                d.nodes.push(node(&n.id, &n.label, Form::Rounded));
                if let Some(i) = n.parent {
                    d.edges.push(edge(&m.nodes[i].id, &n.id, ""));
                }
            }
        }
        D::Architecture(a) => {
            direction = Direction::LeftRight;
            for service in &a.services {
                let mut n = node(
                    &service.id,
                    service.title.as_deref().unwrap_or(&service.id),
                    Form::Rounded,
                );
                if let Some(group) = service
                    .parent
                    .as_deref()
                    .and_then(|id| a.groups.iter().find(|g| g.id == id))
                {
                    n.label = format!("{}\n{}", group.title.as_ref().unwrap_or(&group.id), n.label);
                }
                d.nodes.push(n);
            }
            for j in &a.junctions {
                let mut n = node(&j.id, "", Form::Ellipse);
                n.bounds = rect(0., 0., 16., 16.);
                d.nodes.push(n);
            }
            for e in &a.edges {
                let (from, to) = if e.from.arrow && !e.to.arrow {
                    (&e.to, &e.from)
                } else {
                    (&e.from, &e.to)
                };
                d.edges.push(edge(
                    &from.node,
                    &to.node,
                    e.title.as_deref().unwrap_or_default(),
                ));
            }
        }
        D::Block(b) => {
            for (i, n) in b.nodes.iter().enumerate() {
                if i != b.root && n.kind != "space" {
                    d.nodes.push(node(&n.id, &n.label, Form::Rectangle));
                }
            }
            for link in &b.edges {
                d.edges.push(edge(
                    &link.from,
                    &link.to,
                    link.label.as_deref().unwrap_or_default(),
                ));
            }
            if d.edges.is_empty() {
                let count = b.nodes[b.root]
                    .columns
                    .map_or(d.nodes.len(), |c| c as usize)
                    .max(1);
                for (i, n) in d.nodes.iter_mut().enumerate() {
                    n.bounds = rect(
                        (i % count) as f32 * 212.,
                        (i / count) as f32 * 114.,
                        196.,
                        98.,
                    );
                }
                return Ok(d);
            }
        }
        D::C4(c) => {
            for item in &c.elements {
                let mut n = node(
                    &item.alias,
                    &format!("{}\n{:?}", item.label, item.kind),
                    Form::Rounded,
                );
                n.color = if item.external {
                    0xffe6e9ed
                } else {
                    0xffb5e0ff
                };
                d.nodes.push(n);
            }
            for rel in &c.relationships {
                d.edges.push(edge(&rel.from, &rel.to, &rel.label));
            }
        }
        D::Requirement(r) => {
            for req in &r.requirements {
                let label = format!("{}\n{}", req.name, req.text.as_deref().unwrap_or_default());
                d.nodes.push(node(&req.name, &label, Form::Rectangle));
            }
            for item in &r.elements {
                d.nodes.push(node(&item.name, &item.name, Form::Rounded));
            }
            for rel in &r.relationships {
                d.edges
                    .push(edge(&rel.source, &rel.target, &format!("{:?}", rel.kind)));
            }
        }
        D::GitGraph(g) => {
            for c in &g.commits {
                let branch = g
                    .branches
                    .iter()
                    .position(|b| b.name == c.branch)
                    .ok_or("Unknown branch")?;
                let mut n = node(&c.id, &format!("{}\n{}", c.branch, c.id), Form::Rounded);
                n.bounds = rect(c.sequence as f32 * 205., branch as f32 * 130., 155., 80.);
                n.color = [0xffd2ddff, 0xffffdda1, 0xffb1f1db][branch % 3];
                d.nodes.push(n);
                for parent in &c.parents {
                    d.edges.push(edge(parent, &c.id, ""));
                }
            }
            return Ok(d);
        }
        D::Timeline(t) => {
            for (i, p) in t.periods.iter().enumerate() {
                let mut n = node(&format!("period:{i}"), &p.label, Form::Rounded);
                n.bounds = rect(i as f32 * 254., 0., 212., 64.);
                d.nodes.push(n);
                if i > 0 {
                    d.edges.push(edge(
                        &format!("period:{}", i - 1),
                        &format!("period:{i}"),
                        "",
                    ));
                }
                for (j, text) in p.events.iter().enumerate() {
                    let mut n = node(&format!("event:{i}:{j}"), text, Form::Rounded);
                    n.bounds = rect(i as f32 * 254., 88. + j as f32 * 100., 212., 86.);
                    n.color = 0xffcdf3ea;
                    d.nodes.push(n);
                }
            }
            return Ok(d);
        }
        D::Kanban(k) => {
            for (i, c) in k.columns.iter().enumerate() {
                for (j, item) in std::iter::once(&c.heading).chain(&c.cards).enumerate() {
                    let mut n = node(&item.id, &item.label, Form::Rounded);
                    n.sticky = j > 0;
                    n.bounds = rect(260. * i as f32, 116. * j as f32, 238., 96.);
                    if j > 0 {
                        n.color = 0xffffe6ae;
                    }
                    d.nodes.push(n);
                }
            }
            return Ok(d);
        }
        D::Sequence(s) if s.messages.iter().all(|m| m.kind.is_arrow()) => {
            let mut actors = BTreeMap::new();
            for (i, p) in s.participants.iter().enumerate() {
                let x = i as f32 * 300.;
                let mut n = node(&p.id, &p.description, Form::Rounded);
                n.bounds = rect(x, 0., 220., 60.);
                actors.insert(p.id.clone(), x + 110.);
                d.nodes.push(n);
            }
            for (i, m) in s.messages.iter().enumerate() {
                let mut ends = vec![];
                for id in [&m.from, &m.to] {
                    let actor = id.as_ref().ok_or("Message needs two participants")?;
                    let key = format!("message:{i}:{actor}");
                    let x = *actors.get(actor).ok_or("Unknown sequence participant")?;
                    if !ends.contains(&key) {
                        let mut n = node(&key, "", Form::Ellipse);
                        n.bounds = rect(x - 6., 120. + i as f32 * 72., 12., 12.);
                        d.nodes.push(n);
                    }
                    ends.push(key);
                }
                let mut link = edge(&ends[0], &ends[1], &m.text);
                link.dashed = m.kind.is_dotted();
                d.edges.push(link);
            }
            return Ok(d);
        }
        _ => {
            // Chart geometry (slices, axes, curves) remains source-editable.
            let svg = diagram
                .try_to_svg(&Default::default())
                .map_err(|e| e.to_string())?;
            if svg.contains("<image") {
                return Err("External diagram images are unsupported".into());
            }
            let png = e6_render::rasterize_svg_png(&svg, 1)?;
            let dimension = |i: usize| -> Result<f32, String> {
                Ok(u32::from_be_bytes(
                    png.get(i..i + 4)
                        .ok_or("Missing dimensions")?
                        .try_into()
                        .map_err(|_| "Invalid dimensions")?,
                ) as f32)
            };
            let mut n = node("chart", "", Form::Rectangle);
            n.bounds = rect(0., 0., dimension(16)?, dimension(20)?);
            n.image = Some(STANDARD.encode(png));
            d.nodes.push(n);
            return Ok(d);
        }
    }
    layout(&mut d, direction)?;
    Ok(d)
}
