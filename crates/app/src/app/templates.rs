//! Diagram presets create real nodes, bound edges and a presentation frame in one edit.
use super::*;
use e6_editor::templates::{SIZE, Template};

impl BoardApi {
    pub(super) fn insert_diagram(
        &mut self,
        template: Template,
        center: Point,
    ) -> Result<(), String> {
        self.apply_tool(Tool::Select);
        let diagram = template.build();
        let mut origin = Point::new(center.x - SIZE.width * 0.5, center.y - SIZE.height * 0.5);
        // A new frame must not silently adopt existing work underneath it.
        self.doc.with_elements(|es| {
            let rect = Aabb::from_min_size(origin, SIZE);
            if es.iter().any(|e| e.bounds.intersects(rect)) {
                for e in es {
                    origin.x = origin.x.max(e.bounds.max.x + 216.);
                }
            }
        });
        let bounds = Aabb::from_min_size(origin, SIZE);
        let frame = ElementSpec::simple(ElementKind::Frame, bounds, 0xFFFF_FFFF)
            .outlined(0xFFCC_D0DE, 1.5)
            .with_text(diagram.title.into(), 18.);
        let frame_id = self.doc.insert_frame(&frame).map_err(|e| e.to_string())?;
        let mut nodes = Vec::new();
        for n in diagram.nodes {
            let rect = Aabb::from_min_size(
                Point::new(n.bounds.min.x + origin.x, n.bounds.min.y + origin.y),
                n.bounds.size(),
            );
            let mut spec = ElementSpec::simple(n.form.kind(), rect, n.color)
                .outlined(0xFF44_4666, 1.8)
                .with_text(n.text.into(), 20.);
            spec.diagram.form = n.form;
            let id = self.doc.insert_element(&spec).map_err(|e| e.to_string())?;
            let mut node = Element::new(id, spec.kind, rect, n.color);
            node.diagram = spec.diagram;
            nodes.push(node);
        }
        for edge in diagram.edges {
            let a = nodes.get(edge.from).ok_or("Missing source node")?;
            let b = nodes.get(edge.to).ok_or("Missing target node")?;
            let start = a.port(edge.start);
            let end = b.port(edge.end);
            let mut line = ElementSpec::simple(
                ElementKind::Connector,
                Aabb::from_two_points(start, end),
                0xFF44_4666,
            )
            .with_points(vec![start, end])
            .outlined(0xFF44_4666, 2.4)
            .with_text(edge.text.into(), 17.);
            line.diagram.anchors = [
                Some(Anchor {
                    id: a.id,
                    side: edge.start,
                }),
                Some(Anchor {
                    id: b.id,
                    side: edge.end,
                }),
            ];
            line.diagram.route = if template == Template::MindMap {
                Route::Curve
            } else {
                Route::Elbow
            };
            if template != Template::Flowchart {
                line.diagram.tips = [Tip::None; 2];
            }
            self.doc.insert_element(&line).map_err(|e| e.to_string())?;
        }
        self.doc.commit();
        self.dirty = true;
        self.selection.set([frame_id]);
        self.fitted = true;
        let v = self.last_viewport;
        let area = Size::new(
            (v.width - 160. * self.pixels_per_point).max(v.width * 0.6),
            (v.height - 288. * self.pixels_per_point).max(v.height * 0.5),
        );
        let mut camera = Self::camera_fit(bounds, area);
        camera.pan_by(Point::new(
            (v.width - area.width) * 0.5,
            (v.height - area.height) * 0.5 + 24. * self.pixels_per_point,
        ));
        self.fly_to(camera);
        Ok(())
    }
}
