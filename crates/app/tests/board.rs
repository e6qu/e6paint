//! Commands use the same schema with and without a renderer or network listener.
use base64::{Engine, engine::general_purpose::STANDARD};
use e6_app::BoardApi;
use e6_doc::BoardDoc;
use e6_scene::{ElementId, Point};
use serde_json::{Value, json};
type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

fn run(api: &mut BoardApi, cmd: Value) -> TestResult<Value> {
    Ok(api.execute(serde_json::from_value(cmd)?)?)
}
fn make(api: &mut BoardApi, kind: &str, x: i32) -> TestResult<Value> {
    let result = run(
        api,
        json!({"op":"create","kind":kind,"bounds":{"min":{"x":x,"y":50},"max":{"x":x+140,"y":140}}}),
    )?;
    Ok(result["id"].clone())
}
fn snapshot(api: &mut BoardApi) -> TestResult<BoardDoc> {
    let reply = run(api, json!({"op":"export","format":"snapshot"}))?;
    Ok(BoardDoc::from_snapshot(&STANDARD.decode(
        reply["base64"].as_str().ok_or("Missing snapshot")?,
    )?)?)
}
#[test]
fn bound_arrows_follow_geometry_detach_and_duplicate() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let a = make(&mut api, "Rect", 0)?;
    let b = make(&mut api, "Ellipse", 320)?;
    let line = run(
        &mut api,
        json!({"op":"connect","start":{"id":a,"side":"East"},"end":{"id":b,"side":"West"},"text":"Next","diagram":{"pattern":"Dashed","tips":["Circle","Open"],"route":"Curve","label_position":"Start"}}),
    )?;
    run(
        &mut api,
        json!({"op":"geometry","id":a,"bounds":{"min":{"x":10,"y":30},"max":{"x":160,"y":90}}}),
    )?;
    run(
        &mut api,
        json!({"op":"style","id":line["id"],"font_size":22,"tips":["Diamond","Open"]}),
    )?;
    let doc = snapshot(&mut api)?;
    let elements = doc.elements();
    let arrow = &elements[2];
    assert_eq!(arrow.points[0], Point::new(160., 60.));
    assert_eq!(arrow.points[1], Point::new(320., 95.));
    assert!(arrow.path().len() > 2);
    assert_eq!(arrow.text, "Next");
    assert_eq!(arrow.font_size, 22.);
    let svg = run(&mut api, json!({"op":"export","format":"svg"}))?;
    let text = svg["svg"].as_str().ok_or("Missing SVG")?;
    assert!(text.contains("Next") && text.contains("stroke-dasharray"));
    run(&mut api, json!({"op":"select","ids":[line["id"],a,b]}))?;
    run(&mut api, json!({"op":"toolbar","command":"Duplicate"}))?;
    let copy = snapshot(&mut api)?.elements();
    let copied = copy[3..]
        .iter()
        .find(|e| e.is_line())
        .ok_or("Missing duplicate")?;
    for anchor in copied.diagram.anchors {
        let anchor = anchor.ok_or("Lost anchor")?;
        assert!(copy[3..].iter().any(|e| e.id == anchor.id && e.is_node()));
    }
    run(&mut api, json!({"op":"select","ids":[a]}))?;
    run(&mut api, json!({"op":"toolbar","command":"Delete"}))?;
    let remaining = snapshot(&mut api)?.elements();
    let detached = remaining
        .iter()
        .find(|e| e.id == arrow.id)
        .ok_or("Missing arrow")?;
    assert_eq!(detached.diagram.anchors[0], None);
    assert_eq!(detached.points, arrow.points);
    Ok(())
}

#[test]
fn ordered_presentation_preserves_z_order_and_working_view() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let a = make(&mut api, "Frame", 0)?;
    let b = make(&mut api, "Frame", 7000)?;
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    run(
        &mut api,
        json!({"op":"view","center":{"x":32,"y":-80},"zoom":0.5}),
    )?;
    let old = run(&mut api, json!({"op":"read"}))?;
    run(
        &mut api,
        json!({"op":"toolbar","command":{"OrderFrame":[b,-1]}}),
    )?;
    run(&mut api, json!({"op":"toolbar","command":"Present"}))?;
    let state = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(state["presentation"]["path"], json!([b, a]));
    assert_eq!(state["view"]["center"]["x"], 7070.);
    assert_eq!(state["elements"][0]["id"], old["elements"][0]["id"]);
    run(&mut api, json!({"op":"toolbar","command":"Overview"}))?;
    run(&mut api, json!({"op":"toolbar","command":"AutoPlay"}))?;
    assert_eq!(
        run(&mut api, json!({"op":"read"}))?["presentation"]["playing"],
        true
    );
    run(
        &mut api,
        json!({"op":"toolbar","command":"ExitPresentation"}),
    )?;
    let current = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(current["view"], old["view"]);
    assert_eq!(current["presentation"]["playing"], false);
    assert_eq!(snapshot(&mut api)?.frames()[1].diagram.order, Some(0));
    Ok(())
}

#[test]
fn invalid_commands_are_reported_and_peer_ids_are_lossless() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let id = make(&mut api, "Rect", 10)?;
    run(&mut api, json!({"op":"toolbar","command":"ToggleLock"}))?;
    for command in [
        json!({"op":"label","id":id,"text":"blocked"}),
        json!({"op":"zoom","factor":0,"at":{"x":0,"y":0}}),
        json!({"op":"image","base64":"YWJj"}),
        json!({"op":"select","ids":[999]}),
        json!({"op":"read","extra":true}),
        json!({"op":"toolbar","command":"Present"}),
    ] {
        assert!(
            run(&mut api, command.clone()).is_err(),
            "Accepted {command}"
        );
    }
    let peer = ElementId::from_raw(u64::MAX);
    let value = serde_json::to_value(peer)?;
    assert!(value.is_string());
    assert_eq!(serde_json::from_value::<ElementId>(value)?, peer);
    Ok(())
}

#[test]
fn pointer_stream_drafts_a_constrained_line_and_reconnects_it() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let node = make(&mut api, "Rect", 0)?;
    run(&mut api, json!({"op":"toolbar","command":{"Tool":"Line"}}))?;
    run(
        &mut api,
        json!({"op":"pointer","shift":true,"events":[
            {"Press":{"at":{"x":240,"y":95}}},
            {"Move":{"at":{"x":460,"y":107}}},
            {"Release":{"at":{"x":460,"y":107}}}
        ]}),
    )?;
    let state = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(state["elements"][1]["points"][1]["y"], 95.);
    run(
        &mut api,
        json!({"op":"pointer","events":[
            {"Press":{"at":{"x":240,"y":95}}},
            {"Move":{"at":{"x":138,"y":95}}},
            {"Release":{"at":{"x":138,"y":95}}}
        ]}),
    )?;
    let line = &run(&mut api, json!({"op":"read"}))?["elements"][1];
    assert_eq!(line["diagram"]["anchors"][0]["id"], node);
    assert_eq!(line["diagram"]["tips"], json!(["None", "None"]));
    assert_eq!(line["points"][0]["x"], 140.);
    Ok(())
}

#[test]
fn diagram_import_binds_edges_and_pastes_them_at_the_requested_point() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(
        &mut api,
        json!({"op":"code","source":"flow \"Review\" {\n  a --> b : yes\n}\n","expand":true}),
    )?;
    let doc = snapshot(&mut api)?;
    let elements = doc.elements();
    let line = elements
        .iter()
        .find(|e| e.is_line())
        .ok_or("Missing imported edge")?;
    assert_eq!(line.text, "yes");
    assert!(line.diagram.anchors.iter().all(Option::is_some));
    run(&mut api, json!({"op":"select","ids":[line.id]}))?;
    run(&mut api, json!({"op":"shortcut","action":"CopySelection"}))?;
    run(&mut api, json!({"op":"paste_at","at":{"x":2000,"y":500}}))?;
    let pasted = snapshot(&mut api)?.elements();
    let copy = pasted.last().ok_or("No pasted line")?;
    assert_eq!(copy.bounds.center(), Point::new(2000., 500.));
    assert_eq!(copy.diagram.anchors, [None, None]);
    Ok(())
}

#[test]
fn text_styles_survive_reload_and_preserve_unrelated_properties() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let a = make(&mut api, "Sticky", 0)?;
    let b = make(&mut api, "Sticky", 200)?;
    run(&mut api, json!({"op":"label","id":a,"text":"Ship"}))?;
    run(
        &mut api,
        json!({"op":"style","id":a,"fill":0x80446688_u32,"typography":{"family":"Mono","italic":true,"align":"Right","auto_fit":true}}),
    )?;
    run(&mut api, json!({"op":"select","ids":[a,b]}))?;
    run(
        &mut api,
        json!({"op":"toolbar","command":{"Format":{"Bold":true}}}),
    )?;
    let elements = snapshot(&mut api)?.elements();
    assert!(
        elements
            .iter()
            .all(|e| e.diagram.typography.bold && e.diagram.typography.auto_fit)
    );
    assert!(elements[0].diagram.typography.italic && !elements[1].diagram.typography.italic);
    let svg = run(&mut api, json!({"op":"export","format":"svg"}))?;
    let svg = svg["svg"].as_str().ok_or("missing SVG")?;
    for token in [
        "Hack",
        "font-weight=\"bold\"",
        "font-style=\"italic\"",
        "text-anchor=\"end\"",
        "rgba(68,102,136",
    ] {
        assert!(svg.contains(token), "{token}");
    }
    run(&mut api, json!({"op":"style","id":a,"font_size":31}))?;
    let elements = snapshot(&mut api)?.elements();
    assert!(!elements[0].diagram.typography.auto_fit);
    assert_eq!(elements[0].font_size, 31.);
    assert!(elements[1].diagram.typography.auto_fit);
    Ok(())
}

#[test]
fn templates_are_editable_connected_and_presentable() -> TestResult<()> {
    for name in ["Flowchart", "MindMap", "OrgChart"] {
        let mut api = BoardApi::empty();
        run(
            &mut api,
            json!({"op":"toolbar","command":{"Panel":{"Insert":{"Diagram":name}}}}),
        )?;
        let elements = snapshot(&mut api)?.elements();
        assert_eq!(
            elements
                .iter()
                .filter(|e| e.kind == e6_scene::ElementKind::Frame)
                .count(),
            1
        );
        assert!(elements.iter().filter(|e| e.is_line()).count() >= 3);
        for edge in elements.iter().filter(|e| e.is_line()) {
            for (p, a) in edge.points.iter().zip(edge.diagram.anchors) {
                let a = a.ok_or("unbound edge")?;
                let node = elements
                    .iter()
                    .find(|e| e.id == a.id)
                    .ok_or("missing node")?;
                assert_eq!(*p, node.port(a.side));
                assert!(node.group.is_none());
            }
        }
        run(
            &mut api,
            json!({"op":"toolbar","command":{"Playback":{"seconds":10,"repeat":true}}}),
        )?;
        run(&mut api, json!({"op":"toolbar","command":"Present"}))?;
        let state = run(&mut api, json!({"op":"read"}))?;
        assert_eq!(state["presentation"]["seconds"], 10);
        assert_eq!(state["presentation"]["index"], 0);
        assert_eq!(state["presentation"]["repeat"], true);
        run(
            &mut api,
            json!({"op":"toolbar","command":"ExitPresentation"}),
        )?;
        run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
        assert!(snapshot(&mut api)?.elements().is_empty());
    }
    Ok(())
}
