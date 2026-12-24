//! Source documents and coordinates in the owning frame's local space.
use crate::{Aabb, Form, Point};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub color: u32,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lane {
    pub id: String,
    pub name: String,
    pub color: u32,
    pub limit: Option<u32>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub id: String,
    pub title: String,
    pub lane: String,
    pub category: String,
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub detail: String,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Board {
    pub lanes: Vec<Lane>,
    pub categories: Vec<Category>,
    pub cards: Vec<Card>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub id: String,
    #[serde(default)]
    pub label: String,
    pub duration: f64,
    #[serde(default)]
    pub after: Vec<String>,
    #[serde(default)]
    pub start: f64,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub early: f64,
    pub finish: f64,
    pub late: f64,
    pub slack: f64,
    pub critical: bool,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    pub duration: f64,
    pub tasks: BTreeMap<String, Timing>,
    pub critical_edges: Vec<[String; 2]>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Source {
    Agile {
        board: Board,
    },
    Mermaid {
        source: String,
        #[serde(default)]
        analyze: bool,
        #[serde(default)]
        durations: BTreeMap<String, f64>,
    },
    Bpmn {
        source: String,
    },
    Dag {
        tasks: Vec<Task>,
    },
    Gantt {
        tasks: Vec<Task>,
    },
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub name: String,
    pub content: Source,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub spec: Spec,
    pub family: String,
    pub original: BTreeMap<String, Original>,
    pub schedule: Option<Schedule>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Original {
    pub bounds: Aabb,
    pub points: Vec<Point>,
    pub label: String,
    pub color: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub form: Form,
    pub bounds: Aabb,
    pub color: u32,
    pub sticky: bool,
    pub image: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    pub id: String,
    pub label: String,
    pub from: String,
    pub to: String,
    pub dashed: bool,
    pub critical: bool,
    pub bend: Option<Point>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Drawing {
    pub family: String,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub schedule: Option<Schedule>,
}

/// Finish-to-start dependencies, with optional earliest start constraints.
/// The reverse pass starts at a single virtual finish, including disconnected sinks.
pub fn critical_path(tasks: &[Task]) -> Result<Schedule, String> {
    if tasks.is_empty() || tasks.len() > 10000 {
        return Err("Use 1–10000 tasks".into());
    }
    let mut ids = BTreeMap::new();
    for (i, t) in tasks.iter().enumerate() {
        if t.id.trim().is_empty() || ids.insert(&t.id, i).is_some() {
            return Err(format!("Missing or duplicate task id '{}'", t.id));
        }
        if !(0.0..=1e12).contains(&t.duration) || !(0.0..=1e12).contains(&t.start) {
            return Err(format!("Invalid duration or start for {}", t.id));
        }
    }
    let n = tasks.len();
    let mut successors = vec![Vec::new(); n];
    let mut count = vec![0usize; n];
    let mut ready = VecDeque::new();
    for (i, t) in tasks.iter().enumerate() {
        for pred in &t.after {
            let j = *ids
                .get(pred)
                .ok_or_else(|| format!("{} depends on missing task {pred}", t.id))?;
            if successors[j].last() == Some(&i) {
                return Err(format!("Repeated dependency {pred} → {}", t.id));
            }
            successors[j].push(i);
            count[i] += 1;
        }
        if count[i] == 0 {
            ready.push_back(i);
        }
    }
    let mut order = Vec::new();
    let mut early: Vec<_> = tasks.iter().map(|t| t.start).collect();
    let mut duration = 0f64;
    while let Some(i) = ready.pop_front() {
        order.push(i);
        let finish = early[i] + tasks[i].duration;
        duration = duration.max(finish);
        for &j in &successors[i] {
            early[j] = early[j].max(finish);
            count[j] -= 1;
            if count[j] == 0 {
                ready.push_back(j);
            }
        }
    }
    if order.len() != n {
        return Err("Dependencies contain a cycle. Critical paths need an acyclic graph".into());
    }
    let mut late = vec![duration; n];
    let mut result = Schedule {
        duration,
        tasks: BTreeMap::new(),
        critical_edges: Vec::new(),
    };
    let tolerance = duration * f64::EPSILON * (n as f64 + 1.) * 4.;
    for &i in order.iter().rev() {
        let t = &tasks[i];
        let finish = early[i] + t.duration;
        late[i] = successors[i]
            .iter()
            .map(|&j| late[j])
            .fold(duration, f64::min)
            - t.duration;
        let slack = (late[i] - early[i]).max(0.);
        let critical = slack <= tolerance;
        if critical {
            for &j in &successors[i] {
                if (late[j] - finish).abs() <= tolerance {
                    result
                        .critical_edges
                        .push([t.id.clone(), tasks[j].id.clone()]);
                }
            }
        }
        result.tasks.insert(
            t.id.clone(),
            Timing {
                early: early[i],
                finish,
                late: late[i],
                slack: if critical { 0. } else { slack },
                critical,
            },
        );
    }
    Ok(result)
}

impl Board {
    /// Resolve a drag from card centers, independent of z order. In the gap
    /// between two columns the card retains its last authored assignment.
    pub fn reconcile(&mut self, parts: &BTreeMap<&str, &crate::Element>) {
        let lookup = |key: &str| parts.get(key).copied();
        self.cards.retain_mut(|card| {
            let Some(note) = lookup(&format!("card:{}", card.id)) else {
                return false;
            };
            let x = note.bounds.center().x;
            if let Some(lane) = self.lanes.iter().find(|l| {
                lookup(&format!("lane:{}", l.id))
                    .is_some_and(|header| x >= header.bounds.min.x && x < header.bounds.max.x)
            }) {
                card.lane.clone_from(&lane.id);
            }
            if let Some(t) = self.categories.iter().find(|t| t.id == card.category) {
                let title = note
                    .text
                    .split_once('\n')
                    .filter(|(heading, _)| heading.starts_with(&t.name))
                    .map_or(note.text.as_str(), |(_, title)| title);
                card.title = title.into();
            }
            true
        });
    }
}
impl Lane {
    pub fn header(&self, n: u32) -> (String, u32) {
        let limit = self.limit.map_or(String::new(), |l| format!("/{l}"));
        let color = if self.limit.is_some_and(|l| n > l) {
            0xffffb4a0
        } else {
            self.color
        };
        (format!("{}    {n}{limit}", self.name), color)
    }
}
