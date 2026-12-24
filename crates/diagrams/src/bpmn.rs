//! Preserve the complete XML on the frame. Only the diagram projection is
//! rebuilt, so extensions and process logic survive a visual edit.
use super::*;
use roxmltree::Node as Xml;

fn number(n: Xml<'_, '_>, name: &str) -> Result<f32, String> {
    n.attribute(name)
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|f| f.is_finite() && f.abs() < 1e6)
        .ok_or_else(|| format!("Invalid BPMN {name}"))
}

fn symbol(tag: &str) -> Option<(&'static str, Form)> {
    use Form::*;
    Some(match tag {
        "startEvent" => ("Start", Ellipse),
        "endEvent" => ("End", Ellipse),
        "intermediateCatchEvent" => ("Catch", Ellipse),
        "intermediateThrowEvent" => ("Throw", Ellipse),
        "boundaryEvent" => ("Boundary", Ellipse),
        "implicitThrowEvent" => ("Throw", Ellipse),
        "exclusiveGateway" => ("×", Diamond),
        "inclusiveGateway" => ("○", Diamond),
        "parallelGateway" => ("+", Diamond),
        "complexGateway" => ("*", Diamond),
        "eventBasedGateway" => ("Event", Diamond),
        "participant" => ("Pool", Rectangle),
        "lane" => ("Lane", Rectangle),
        "task" => ("Task", Rounded),
        "userTask" => ("User", Rounded),
        "serviceTask" => ("Service", Rounded),
        "sendTask" => ("Send", Rounded),
        "receiveTask" => ("Receive", Rounded),
        "scriptTask" => ("Script", Rounded),
        "businessRuleTask" => ("Rule", Rounded),
        "manualTask" => ("Manual", Rounded),
        "subProcess" => ("+ Subprocess", Rounded),
        "callActivity" => ("Call", Rounded),
        "transaction" => ("Transaction", Rounded),
        "adHocSubProcess" => ("Ad hoc", Rounded),
        "dataObject" | "dataObjectReference" | "dataInput" | "dataOutput" => {
            ("Data", Parallelogram)
        }
        "dataStoreReference" => ("Store", Rounded),
        "textAnnotation" => ("", Rectangle),
        "group" => ("Group", Rectangle),
        "conversation" | "subConversation" | "callConversation" => ("Conversation", Hexagon),
        "choreographyTask" | "subChoreography" | "callChoreography" => ("Choreography", Rounded),
        _ => return None,
    })
}

pub(super) fn parse(src: &str) -> Result<Drawing, String> {
    let doc = roxmltree::Document::parse(src).map_err(|e| e.to_string())?;
    if doc.root_element().tag_name().name() != "definitions" {
        return Err("Use a BPMN definitions document".into());
    }
    let mut d = Drawing {
        family: "BPMN".into(),
        ..Default::default()
    };
    let mut positions = BTreeMap::new();
    let mut bends = BTreeMap::new();
    for shape in doc.descendants().filter(|n| n.is_element()) {
        let Some(id) = shape.attribute("bpmnElement") else {
            continue;
        };
        if shape.tag_name().name() == "BPMNShape"
            && let Some(b) = shape.children().find(|c| c.tag_name().name() == "Bounds")
        {
            let (w, h) = (number(b, "width")?, number(b, "height")?);
            if w <= 0. || h <= 0. {
                return Err(format!("Invalid size for {id}"));
            }
            positions.insert(id, rect(number(b, "x")?, number(b, "y")?, w, h));
        }
        if shape.tag_name().name() == "BPMNEdge" {
            let points = shape
                .children()
                .filter(|c| c.tag_name().name() == "waypoint")
                .map(|p| Ok(Point::new(number(p, "x")?, number(p, "y")?)))
                .collect::<Result<Vec<_>, String>>()?;
            if points.len() > 2 {
                let mid = points[points.len() / 2];
                let base = Aabb::from_two_points(points[0], points[points.len() - 1]).center();
                bends.insert(id, Point::new(mid.x - base.x, mid.y - base.y));
            }
        }
    }
    for el in doc.descendants().filter(|n| n.is_element()) {
        if el.tag_name().namespace() != doc.root_element().tag_name().namespace() {
            continue;
        }
        let tag = el.tag_name().name();
        let name = el.attribute("name").unwrap_or_default();
        let id = el.attribute("id").unwrap_or_default();
        if matches!(
            tag,
            "sequenceFlow"
                | "messageFlow"
                | "association"
                | "conversationLink"
                | "dataInputAssociation"
                | "dataOutputAssociation"
        ) {
            let endpoint = |key: &str| {
                el.attribute(key)
                    .or_else(|| {
                        el.children()
                            .find(|n| n.tag_name().name() == key)
                            .and_then(|n| n.text())
                    })
                    .or_else(|| match (tag, key) {
                        ("dataInputAssociation", "targetRef")
                        | ("dataOutputAssociation", "sourceRef") => {
                            el.parent_element().and_then(|n| n.attribute("id"))
                        }
                        _ => None,
                    })
                    .ok_or_else(|| format!("Missing {key} for {id}"))
            };
            let mut link = edge(endpoint("sourceRef")?, endpoint("targetRef")?, name);
            link.id = id.into();
            link.dashed = tag != "sequenceFlow";
            link.bend = bends.get(id).copied();
            d.edges.push(link);
        } else if let Some((kind, form)) = symbol(tag) {
            if tag == "dataObject"
                && doc
                    .descendants()
                    .any(|e| e.attribute("dataObjectRef") == Some(id))
            {
                continue;
            }
            let event = el
                .children()
                .find_map(|e| e.tag_name().name().strip_suffix("EventDefinition"));
            let kind = event.unwrap_or(kind);
            let name = if tag == "textAnnotation" {
                el.children().find_map(|e| e.text()).unwrap_or(name)
            } else {
                name
            };
            let label = if name.is_empty() {
                kind.to_string()
            } else if kind.is_empty() || tag == "task" {
                name.into()
            } else {
                format!("{kind}\n{name}")
            };
            let mut n = node(id, &label, form);
            match form {
                Form::Ellipse => {
                    n.bounds = rect(0., 0., 92., 92.);
                    n.color = if tag == "endEvent" {
                        0xffffcbbc
                    } else {
                        0xffb3eed3
                    };
                }
                Form::Diamond => {
                    n.bounds = rect(0., 0., 132., 120.);
                    n.color = 0xffffe39e;
                }
                _ if matches!(tag, "participant" | "lane" | "group") => n.color = 0x22b3cee8,
                _ => {}
            }
            d.nodes.push(n);
        }
    }
    layout(&mut d, Direction::LeftRight)?;
    for n in &mut d.nodes {
        if let Some(b) = positions.get(n.id.as_str()) {
            n.bounds = *b;
        }
    }
    d.nodes.sort_by(|a, b| {
        let area = |n: &Node| n.bounds.size().width * n.bounds.size().height;
        area(b).total_cmp(&area(a))
    });
    Ok(d)
}

/// Replace just the drawing. Keep definitions, documentation, execution
/// attributes and vendor extensions byte-for-byte outside the DI element.
pub fn export(source: &str, positions: &BTreeMap<String, Original>) -> Result<String, String> {
    const DI: &str = "http://www.omg.org/spec/BPMN/20100524/DI";
    let doc = roxmltree::Document::parse(source).map_err(|e| e.to_string())?;
    let definitions = doc.root_element();
    let mut diagrams = definitions
        .children()
        .filter(|n| n.has_tag_name((DI, "BPMNDiagram")));
    let previous = diagrams.next();
    if diagrams.next().is_some() {
        return Err("Choose a single BPMN diagram before exporting its layout".into());
    }
    let plane = previous
        .and_then(|d| d.children().find(|n| n.has_tag_name((DI, "BPMNPlane"))))
        .and_then(|n| n.attribute("bpmnElement"))
        .or_else(|| {
            ["collaboration", "choreography", "process"]
                .into_iter()
                .find_map(|tag| {
                    definitions
                        .children()
                        .find(|n| n.tag_name().name() == tag)
                        .and_then(|n| n.attribute("id"))
                })
        })
        .ok_or("Give the BPMN process or collaboration an ID")?;
    let attr = |s: &str| {
        s.replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;")
    };
    let mut drawing = format!(
        r#"<bpmndi:BPMNDiagram xmlns:bpmndi="{DI}" xmlns:dc="http://www.omg.org/spec/DD/20100524/DC" xmlns:di="http://www.omg.org/spec/DD/20100524/DI">
    <bpmndi:BPMNPlane bpmnElement="{}">
"#,
        attr(plane)
    );
    let ids = doc
        .descendants()
        .filter_map(|n| n.attribute("id"))
        .collect::<BTreeSet<_>>();
    for (key, geometry) in positions {
        if !ids.contains(key.as_str()) {
            return Err(format!(
                "Give the BPMN connection {key} an ID before exporting"
            ));
        }
        let id = attr(key);
        if geometry.points.is_empty() {
            let b = geometry.bounds;
            drawing.push_str(&format!(r#"      <bpmndi:BPMNShape bpmnElement="{id}"><dc:Bounds x="{}" y="{}" width="{}" height="{}"/></bpmndi:BPMNShape>
"#,b.min.x,b.min.y,b.size().width,b.size().height));
        } else {
            drawing.push_str(&format!(r#"      <bpmndi:BPMNEdge bpmnElement="{id}">"#));
            for p in &geometry.points {
                drawing.push_str(&format!(r#"<di:waypoint x="{}" y="{}"/>"#, p.x, p.y));
            }
            drawing.push_str("</bpmndi:BPMNEdge>\n");
        }
    }
    drawing.push_str("    </bpmndi:BPMNPlane>\n  </bpmndi:BPMNDiagram>\n");
    let range = if let Some(prev) = previous {
        prev.range()
    } else {
        let at = source[..definitions.range().end]
            .rfind("</")
            .ok_or("Missing definitions end tag")?;
        at..at
    };
    let mut result = source.to_owned();
    result.replace_range(range, &drawing);
    Ok(result)
}
