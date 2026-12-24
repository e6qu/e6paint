//! Translate source diagrams into native nodes and connections. No script,
//! external image or link from a diagram gets installed in the host DOM.
use e6_scene::{Aabb, Form, Point, Size, project::*};
use oxmaid::flowchart::Direction;
use std::collections::{BTreeMap, BTreeSet};

mod bpmn;
mod mermaid;

fn rect(x: f32, y: f32, w: f32, h: f32) -> Aabb {
    Aabb::from_min_size(Point::new(x, y), Size::new(w, h))
}
fn node(id: &str, label: &str, form: Form) -> Node {
    let w = (label.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * 9.5 + 36.)
        .clamp(146., 420.);
    let h = 40. + label.lines().count().max(1) as f32 * 25.;
    Node {
        id: id.into(),
        label: label.into(),
        form,
        bounds: rect(0., 0., w, h),
        color: 0xffe6e5ff,
        sticky: false,
        image: None,
    }
}
fn edge(from: &str, to: &str, label: &str) -> Edge {
    Edge {
        id: String::new(),
        from: from.into(),
        to: to.into(),
        label: label.into(),
        dashed: false,
        critical: false,
        bend: None,
    }
}

fn layout(d: &mut Drawing, dir: Direction) -> Result<(), String> {
    use oxmaid::layout::*;
    let horizontal = dir.is_horizontal();
    let mut ids = BTreeMap::new();
    if d.nodes.len() > 500 || d.edges.len() > 1500 {
        return Err("Use up to 500 diagram nodes and 1500 connections".into());
    }
    let mut nodes = Vec::new();
    for (i, n) in d.nodes.iter().enumerate() {
        if ids.insert(&n.id, i).is_some() {
            return Err(format!("Duplicate node {}", n.id));
        }
        let s = n.bounds.size();
        let (w, h) = if horizontal {
            (s.height, s.width)
        } else {
            (s.width, s.height)
        };
        nodes.push(LayoutNode {
            width: f64::from(w),
            height: f64::from(h),
            cluster: None,
        });
    }
    let mut edges = Vec::new();
    for e in &d.edges {
        let find = |id: &String| {
            ids.get(id)
                .copied()
                .ok_or_else(|| format!("Unknown endpoint {id}"))
        };
        edges.push(LayoutEdge {
            from: find(&e.from)?,
            to: find(&e.to)?,
            min_len: 1,
            label: None,
            rank_only: false,
            from_any: vec![],
            to_any: vec![],
        });
    }
    let layout = layout(
        &nodes,
        &edges,
        &[],
        &LayoutConfig {
            rank_sep: 110.,
            ..Default::default()
        },
    );
    for (n, p) in d.nodes.iter_mut().zip(layout.nodes) {
        let s = n.bounds.size();
        let y = if matches!(dir, Direction::RightLeft | Direction::BottomTop) {
            -p.y
        } else {
            p.y
        };
        let (x, y) = if horizontal { (y, p.x) } else { (p.x, y) };
        n.bounds = rect(
            x as f32 - s.width / 2.,
            y as f32 - s.height / 2.,
            s.width,
            s.height,
        );
    }
    Ok(())
}

fn agile(b: &Board) -> Result<Drawing, String> {
    let mut d = Drawing {
        family: "Agile".into(),
        ..Default::default()
    };
    if b.lanes.is_empty() || b.categories.is_empty() {
        return Err("Keep at least one column and one card type".into());
    }
    let mut counts = BTreeMap::new();
    let mut types = BTreeMap::new();
    for t in &b.categories {
        if t.name.trim().is_empty() || t.id.is_empty() || types.insert(&t.id, t).is_some() {
            return Err("Give every type a name and a unique id".into());
        }
    }
    for (i, lane) in b.lanes.iter().enumerate() {
        if lane.name.trim().is_empty()
            || lane.id.is_empty()
            || counts.insert(&lane.id, (i, 0u32)).is_some()
        {
            return Err("Give every column a name and a unique id".into());
        }
        let mut header = node(&format!("lane:{}", lane.id), &lane.name, Form::Rounded);
        header.bounds = rect(274. * i as f32, 0., 252., 56.);
        header.color = lane.color;
        d.nodes.push(header);
    }
    for c in &b.cards {
        if c.title.trim().is_empty() || c.id.is_empty() {
            return Err("Give every card an id and title".into());
        }
        let (i, index) = counts
            .get_mut(&c.lane)
            .ok_or_else(|| format!("{} needs a valid column", c.title))?;
        let category = types
            .get(&c.category)
            .ok_or_else(|| format!("{} needs a valid card type", c.title))?;
        let owner = if c.owner.is_empty() {
            String::new()
        } else {
            format!(" · {}", c.owner)
        };
        let mut card = node(
            &format!("card:{}", c.id),
            &format!("{}{owner}\n{}", category.name, c.title),
            Form::Rectangle,
        );
        card.bounds = rect(
            *i as f32 * 274. + 4.,
            80. + *index as f32 * 144.,
            244.,
            124.,
        );
        card.sticky = true;
        card.color = category.color;
        d.nodes.push(card);
        *index += 1;
    }
    for lane in &b.lanes {
        let (i, n) = counts[&lane.id];
        (d.nodes[i].label, d.nodes[i].color) = lane.header(n);
    }
    Ok(d)
}

fn schedule(tasks: &[Task], gantt: bool) -> Result<Drawing, String> {
    let times = critical_path(tasks)?;
    let mut d = Drawing {
        family: if gantt { "Gantt" } else { "DAG" }.into(),
        ..Default::default()
    };
    let span = |value: f64| {
        if times.duration == 0. {
            0.
        } else {
            (value / times.duration * 860.) as f32
        }
    };
    let critical: BTreeSet<_> = times.critical_edges.iter().collect();
    for (i, t) in tasks.iter().enumerate() {
        let timing = &times.tasks[&t.id];
        let name = if t.label.is_empty() { &t.id } else { &t.label };
        let mut n = node(
            &t.id,
            &format!("{name}\n{} units", t.duration),
            Form::Rounded,
        );
        if gantt {
            let y = 48. + i as f32 * 74.;
            let mut l = node(&format!("label:{}", t.id), name, Form::Rounded);
            l.bounds = rect(0., y, 204., 52.);
            l.color = 0xfff0f3ff;
            d.nodes.push(l);
            n.bounds = rect(228. + span(timing.early), y, span(t.duration).max(8.), 52.);
            n.label = if n.bounds.size().width >= 54. {
                format!("{}", t.duration)
            } else {
                String::new()
            };
            if t.duration == 0. {
                n.form = Form::Diamond;
                n.bounds = rect(n.bounds.min.x - 12., y + 14., 24., 24.);
            }
        }
        n.color = if timing.critical {
            0xffffb39b
        } else {
            0xffafdfef
        };
        d.nodes.push(n);
        for pred in &t.after {
            let mut e = edge(pred, &t.id, "");
            e.critical = critical.contains(&[pred.clone(), t.id.clone()]);
            d.edges.push(e);
        }
    }
    if gantt {
        let last = if times.duration == 0. { 0 } else { 5 };
        for i in 0..=last {
            let mut tick = node(
                &format!("tick:{i}"),
                &format!("{:.2}", times.duration * f64::from(i) / 5.),
                Form::Rectangle,
            );
            tick.bounds = rect(194. + i as f32 * 172., 0., 68., 32.);
            tick.color = 0xfff7f8ff;
            d.nodes.push(tick);
        }
    } else {
        layout(&mut d, Direction::LeftRight)?
    }
    d.schedule = Some(times);
    Ok(d)
}

pub fn compile(source: &Source) -> Result<Drawing, String> {
    let mut d = match source {
        Source::Bpmn { source } | Source::Mermaid { source, .. } if source.len() > 65536 => {
            return Err("Use up to 64 KiB of diagram source".into());
        }
        Source::Agile { board } => agile(board)?,
        Source::Dag { tasks } => schedule(tasks, false)?,
        Source::Gantt { tasks } => schedule(tasks, true)?,
        Source::Mermaid {
            source,
            analyze,
            durations,
        } => {
            let mut d = mermaid::parse(source)?;
            if *analyze {
                if d.family != "Flowchart" {
                    return Err(
                        "Use flowchart or graph to analyze a DAG. Gantt runs automatically".into(),
                    );
                }
                let tasks = d
                    .nodes
                    .iter()
                    .map(|n| Task {
                        id: n.id.clone(),
                        label: n.label.clone(),
                        duration: durations.get(&n.id).copied().unwrap_or(1.),
                        start: 0.,
                        after: d
                            .edges
                            .iter()
                            .filter(|e| e.to == n.id)
                            .map(|e| e.from.clone())
                            .collect::<BTreeSet<_>>()
                            .into_iter()
                            .collect(),
                    })
                    .collect::<Vec<_>>();
                let times = critical_path(&tasks)?;
                for n in &mut d.nodes {
                    if times.tasks[&n.id].critical {
                        n.color = 0xffffb39b;
                    }
                }
                let links = times.critical_edges.iter().collect::<BTreeSet<_>>();
                for e in &mut d.edges {
                    e.critical = links.contains(&[e.from.clone(), e.to.clone()]);
                }
                d.schedule = Some(times);
            }
            d
        }
        Source::Bpmn { source } => bpmn::parse(source)?,
    };
    if d.nodes.is_empty() || d.nodes.len() > 1000 || d.edges.len() > 2000 {
        return Err("Use 1–1000 objects and at most 2000 connections".into());
    }
    let mut keys = BTreeSet::new();
    let mut min = Point::new(f32::MAX, f32::MAX);
    for n in &d.nodes {
        if n.id.is_empty() || !keys.insert(n.id.clone()) {
            return Err(format!("Duplicate or empty object id '{}'", n.id));
        }
        min.x = min.x.min(n.bounds.min.x);
        min.y = min.y.min(n.bounds.min.y);
    }
    for n in &mut d.nodes {
        let b = n.bounds;
        n.bounds = rect(
            b.min.x - min.x + 36.,
            b.min.y - min.y + 48.,
            b.size().width,
            b.size().height,
        );
    }
    let mut serial = BTreeMap::new();
    for e in &mut d.edges {
        if e.id.is_empty() {
            let key = format!("{}:{}→{}", e.from.len(), e.from, e.to);
            let k = serial.entry(key.clone()).or_insert(0);
            e.id = format!("edge:{key}:{k}");
            *k += 1;
        }
        if !keys.insert(e.id.clone()) {
            return Err(format!("Duplicate connection id {}", e.id));
        }
    }
    Ok(d)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn generate(body: &str) -> Result<String, wasm_bindgen::JsValue> {
    let source = serde_json::from_str(body).map_err(|e| e.to_string())?;
    serde_json::to_string(&compile(&source)?).map_err(|e| e.to_string().into())
}

pub use bpmn::export as bpmn_xml;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn with_layout(source: &str, body: &str) -> Result<String, wasm_bindgen::JsValue> {
    let parts = serde_json::from_str(body).map_err(|e| e.to_string())?;
    bpmn_xml(source, &parts).map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_gantt_bar_ends_at_last_tick() -> Result<(), String> {
        let mut task = Task {
            id: "a".into(),
            label: "Review".into(),
            start: 0.25,
            duration: 0.25,
            after: vec![],
        };
        let d = schedule(std::slice::from_ref(&task), true)?;
        let bounds = |id: &str| d.nodes.iter().find(|n| n.id == id).map(|n| n.bounds);
        let bar = bounds("a").ok_or("Missing bar")?;
        let end = bounds("tick:5").ok_or("Missing final tick")?;
        assert_eq!(bar.max.x, end.center().x);
        assert_eq!(bar.size().width, 430.);
        task.duration = 0.;
        task.start = 0.;
        let d = schedule(&[task], true)?;
        assert_eq!(
            d.nodes.iter().filter(|n| n.id.starts_with("tick:")).count(),
            1
        );
        Ok(())
    }
}
