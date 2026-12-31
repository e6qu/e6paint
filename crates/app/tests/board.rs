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
fn sticky_placement_selects_a_blank_note_until_labeled() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(&mut api, json!({"op":"settings","sticky":0xffaabbcc_u32}))?;
    for request in [
        json!({"op":"place","tool":"Sticky","at":{"x":200,"y":100}}),
        json!({"op":"toolbar","command":{"Panel":{"Insert":"Sticky"}}}),
    ] {
        let placed = run(&mut api, request)?;
        let id = &placed["selection"][0];
        let state = run(&mut api, json!({"op":"read"}))?;
        let notes = state["elements"].as_array().ok_or("missing elements")?;
        let note = notes.last().ok_or("missing sticky")?;
        assert_eq!(&note["id"], id);
        assert_eq!(note["kind"], "Sticky");
        assert_eq!(note["text"], "");
        assert_eq!(note["fill"], 0xffaabbcc_u32);
        assert!(state["editing"].is_null());
        assert_eq!(state["tool"], "Select");
        for axis in ["x", "y"] {
            let b = &note["bounds"];
            assert_eq!(
                b["max"][axis].as_f64().ok_or("max")? - b["min"][axis].as_f64().ok_or("min")?,
                180.
            );
        }
        run(&mut api, json!({"op":"label","id":id,"text":"Later"}))?;
        let after = run(&mut api, json!({"op":"read"}))?;
        let labeled = &after["elements"][notes.len() - 1];
        assert_eq!(&labeled["id"], id);
        assert_eq!(labeled["text"], "Later");
        assert_eq!(labeled["bounds"], note["bounds"]);
    }
    Ok(())
}

#[test]
fn projection_requires_a_browser() -> TestResult<()> {
    let mut api = BoardApi::empty();
    assert_eq!(
        run(&mut api, json!({"op":"read"}))?["projection"],
        "unavailable"
    );
    for command in ["Project", "StopProjection"] {
        let request = serde_json::from_value(json!({"op":"toolbar","command":command}))?;
        assert!(
            api.execute(request)
                .is_err_and(|e| e.contains("live e6paint browser"))
        );
    }
    Ok(())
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
fn repeated_drag_batch_commits_each_shape_separately() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(&mut api, json!({"op":"settings","repeat":true}))?;
    run(&mut api, json!({"op":"pick","tool":{"Shape":"Diamond"}}))?;
    run(
        &mut api,
        json!({"op":"pointer","events":[
            {"Press":{"at":{"x":200,"y":110}}},{"Release":{"at":{"x":60,"y":20}}},
            {"Press":{"at":{"x":300,"y":100}}},{"Release":{"at":{"x":450,"y":220}}}
        ]}),
    )?;
    let state = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(state["tool"], "Rect");
    let es = snapshot(&mut api)?.elements();
    assert_eq!(es.len(), 2);
    for e in &es {
        assert_eq!(e.diagram.form, e6_scene::Form::Diamond);
    }
    assert_eq!(es[0].bounds.min, Point::new(60., 20.));
    assert_eq!(es[1].bounds.max, Point::new(450., 220.));
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert_eq!(snapshot(&mut api)?.elements().len(), 1);
    Ok(())
}

#[test]
fn invisible_shape_defaults_report_the_problem_and_release_the_draft() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(
        &mut api,
        json!({"op":"settings","defaults":{"borderless":true,"fill":0}}),
    )?;
    run(&mut api, json!({"op":"pick","tool":{"Shape":"Diamond"}}))?;
    run(
        &mut api,
        json!({"op":"pointer","events":[{"Press":{"at":{"x":200,"y":110}}}]}),
    )?;
    let click = json!({"op":"pointer","events":[{"Release":{"at":{"x":60,"y":20}}}]});
    assert!(
        run(&mut api, click.clone()).is_err_and(|e| e.to_string().contains("no fill or outline"))
    );
    assert!(snapshot(&mut api)?.elements().is_empty());
    run(&mut api, json!({"op":"settings","fill":0xFFAA_EEEE_u32}))?;
    run(&mut api, click)?;
    let es = snapshot(&mut api)?.elements();
    assert_eq!(es.len(), 1);
    assert_eq!(es[0].bounds.max, Point::new(220., 120.));
    assert_eq!(es[0].stroke_width, 0.);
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
        assert_eq!(run(&mut api, json!({"op":"read"}))?["selection"], json!([]));
    }
    Ok(())
}

#[test]
fn resize_scales_each_label_without_changing_the_tool_or_undo_history() -> TestResult<()> {
    for kind in ["Text", "Sticky", "Rect", "Ellipse", "Frame", "Comment"] {
        let mut api = BoardApi::empty();
        let id = make(&mut api, kind, 0)?;
        run(&mut api, json!({"op":"label","id":id,"text":"Next"}))?;
        run(&mut api, json!({"op":"style","id":id,"font_size":21}))?;
        run(
            &mut api,
            json!({"op":"geometry","id":id,"bounds":{"min":{"x":80,"y":0},"max":{"x":360,"y":180}}}),
        )?;
        let e = &snapshot(&mut api)?.elements()[0];
        assert_eq!(e.font_size, 42., "{kind}");
        let state = run(&mut api, json!({"op":"read"}))?;
        assert_eq!(state["settings"]["defaults"]["font_size"], 21.);
        run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
        let restored = &snapshot(&mut api)?.elements()[0];
        assert_eq!(restored.font_size, 21.);
        assert_eq!(restored.bounds.min, Point::new(0., 50.));
        run(&mut api, json!({"op":"toolbar","command":"Redo"}))?;
        assert_eq!(snapshot(&mut api)?.elements()[0].font_size, 42.);
    }
    Ok(())
}

#[test]
fn group_resize_uses_press_time_sizes_even_after_hitting_font_limit() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let a = make(&mut api, "Sticky", 0)?;
    let b = make(&mut api, "Text", 200)?;
    for (id, size) in [(&a, 16), (&b, 32)] {
        run(&mut api, json!({"op":"label","id":id,"text":"Title"}))?;
        run(&mut api, json!({"op":"style","id":id,"font_size":size}))?;
    }
    run(&mut api, json!({"op":"select","ids":[a,b]}))?;
    run(
        &mut api,
        json!({"op":"pointer","events":[
            {"Press":{"at":{"x":340,"y":140}}},
            {"Move":{"at":{"x":34000,"y":9050}}},
            {"Move":{"at":{"x":680,"y":230}}},
            {"Release":{"at":{"x":680,"y":230}}}
        ]}),
    )?;
    let es = snapshot(&mut api)?.elements();
    assert_eq!((es[0].font_size, es[1].font_size), (32., 64.));
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    let es = snapshot(&mut api)?.elements();
    assert_eq!((es[0].font_size, es[1].font_size), (16., 32.));
    for action in ["Redo", "Undo"] {
        let state = run(&mut api, json!({"op":"read"}))?;
        assert_eq!(state["selection"], json!([a, b]));
        run(&mut api, json!({"op":"toolbar","command":action}))?;
    }
    Ok(())
}

#[test]
fn connector_label_uses_length_even_for_horizontal_and_vertical_lines() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let id = run(
        &mut api,
        json!({"op":"create","kind":"Connector","font_size":18,"text":"Yes",
        "bounds":{"min":{"x":0,"y":0},"max":{"x":120,"y":1}},
        "points":[{"x":0,"y":0},{"x":120,"y":0}] }),
    )?;
    run(
        &mut api,
        json!({"op":"reconnect","id":id["id"],"points":[{"x":0,"y":0},{"x":0,"y":240}],"anchors":[null,null]}),
    )?;
    assert_eq!(snapshot(&mut api)?.elements()[0].font_size, 36.);
    Ok(())
}

#[test]
fn explicit_style_becomes_personal_defaults_but_creation_overrides_stay_local() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let a = make(&mut api, "Rect", 0)?;
    run(
        &mut api,
        json!({"op":"style","id":a,"fill":123,"fill_style":"Hatch","pattern":"Dashed","label_color":456}),
    )?;
    for cmd in [
        json!({"Outline":{"width":7,"color":789}}),
        json!({"Format":{"Italic":true}}),
        json!({"FontSize":27}),
    ] {
        run(&mut api, json!({"op":"toolbar","command":cmd}))?;
    }
    let b = make(&mut api, "Ellipse", 200)?;
    run(&mut api, json!({"op":"select","ids":[b]}))?;
    run(
        &mut api,
        json!({"op":"toolbar","command":{"Format":{"Bold":true}}}),
    )?;
    let note = make(&mut api, "Sticky", 400)?;
    run(&mut api, json!({"op":"style","id":note,"fill":888}))?;
    let c = make(&mut api, "Rect", 600)?;
    run(
        &mut api,
        json!({"op":"style","id":c,"stroke":{"color":333,"width":0}}),
    )?;
    make(&mut api, "Rect", 800)?;
    make(&mut api, "Sticky", 1000)?;
    let es = snapshot(&mut api)?.elements();
    assert_eq!(
        (es[1].stroke_width, es[1].stroke_color, es[1].color),
        (7., 789, 123)
    );
    assert_eq!(es[1].diagram.fill_style, e6_scene::FillStyle::Hatch);
    assert_eq!(es[1].diagram.pattern, e6_scene::Pattern::Dashed);
    assert_ne!(es[2].color, es[1].color);
    assert_eq!(es[4].color, 123);
    assert_eq!(es[4].stroke_width, 0.);
    assert_eq!(es[5].color, 888);
    assert_eq!(es[5].diagram.label_color, Some(456));
    assert_eq!(es[5].font_size, 27.);
    assert!(!es[5].diagram.typography.auto_fit);
    assert!(es[5].diagram.typography.italic && es[5].diagram.typography.bold);
    let state = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(state["settings"]["pen"]["width"], 7.);
    run(&mut api, json!({"op":"settings","defaults":{}}))?;
    make(&mut api, "Sticky", 1200)?;
    let fresh = &snapshot(&mut api)?.elements()[6];
    assert!(fresh.diagram.typography.auto_fit && !fresh.diagram.typography.bold);
    assert_ne!(fresh.color, 888);
    Ok(())
}

#[test]
fn pins_roundtrip_as_named_tools_and_reject_duplicates() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let mut tools: Vec<Value> = e6_scene::Form::ALL
        .iter()
        .map(|(f, _)| json!({"Shape":f}))
        .collect();
    tools.extend(["Line", "Arrow", "Elbow", "Curve"].map(Value::from));
    run(&mut api, json!({"op":"settings","defaults":{"pins":tools}}))?;
    assert!(
        run(
            &mut api,
            json!({"op":"settings","defaults":{"pins":["Arrow","Arrow"]}})
        )
        .is_err()
    );
    let state = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(state["settings"]["defaults"]["pins"], json!(tools));
    Ok(())
}

#[test]
fn screenshots_and_pointer_share_camera_pixels_and_theme_is_local() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let id = make(&mut api, "Rect", 60)?;
    run(
        &mut api,
        json!({"op":"style","id":id,"fill":0xffff0000_u32}),
    )?;
    let svg = json!({"op":"export","format":"svg"});
    let original = run(&mut api, svg.clone())?;
    run(&mut api, json!({"op":"settings","dark":true}))?;
    run(
        &mut api,
        json!({"op":"view","center":{"x":200,"y":100},"zoom":2}),
    )?;
    run(&mut api, json!({"op":"toolbar","command":{"Tool":"Pan"}}))?;
    run(
        &mut api,
        json!({"op":"pointer","screen":true,"events":[
            {"Press":{"at":{"x":40,"y":30}}},{"Move":{"at":{"x":70,"y":30}}},{"Release":{"at":{"x":140,"y":30}}}
        ]}),
    )?;
    let shot = run(&mut api, json!({"op":"screenshot"}))?;
    let bytes = STANDARD.decode(shot["base64"].as_str().ok_or("missing pixels")?)?;
    let pixels = image::load_from_memory(&bytes)?.to_rgba8();
    assert_eq!(pixels.get_pixel(445, 400).0, [24, 26, 37, 255]);
    assert_eq!(pixels.get_pixel(700, 400).0, [255, 0, 0, 255]);
    let hit = json!({"op":"hit_test","screen":true,"at":{"x":700,"y":400}});
    let target = run(&mut api, hit.clone())?;
    assert_eq!(target["id"], id);
    assert_eq!(target["at"]["x"], 180.);
    assert_eq!(run(&mut api, svg)?, original);
    run(&mut api, json!({"op":"select","ids":[id]}))?;
    run(&mut api, json!({"op":"toolbar","command":"ToggleLock"}))?;
    assert!(run(&mut api, hit)?["id"].is_null());
    Ok(())
}

#[test]
fn local_reset_requires_confirmation_and_preserves_a_blank_snapshot() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let read = json!({"op":"read"});
    let before = run(&mut api, read.clone())?;
    assert_eq!(
        before["settings"]["pen"]["width"],
        before["settings"]["widths"][2]
    );
    make(&mut api, "Sticky", 0)?;
    run(
        &mut api,
        json!({"op":"settings","dark":true,"minimap":true,"pen":{"width":10,"color":0xffabcdef_u32}}),
    )?;
    run(&mut api, json!({"op":"pin","tool":"Arrow","pinned":true}))?;
    run(&mut api, json!({"op":"reset_defaults"}))?;
    run(&mut api, json!({"op":"pick","tool":{"Shape":"Diamond"}}))?;
    let state = run(&mut api, read.clone())?;
    assert_eq!(state["tool"], "Rect");
    assert_eq!(state["settings"]["form"], "Diamond");
    assert_eq!(state["settings"]["pen"]["width"], 3.);
    assert_eq!(state["settings"]["defaults"]["pins"], json!(["Arrow"]));
    assert_eq!(state["settings"]["dark"], true);
    for cmd in [
        json!({"op":"reset_local"}),
        json!({"op":"reset_local","confirm":false}),
        json!({"op":"toolbar","command":"ClearLocal"}),
    ] {
        assert!(run(&mut api, cmd).is_err());
    }
    assert_eq!(run(&mut api, read.clone())?, state);
    run(&mut api, json!({"op":"reset_local","confirm":true}))?;
    let cleared = run(&mut api, read)?;
    assert_eq!(cleared["settings"], before["settings"]);
    assert_eq!(cleared["elements"], json!([]));
    assert_eq!(cleared["can_undo"], false);
    assert!(snapshot(&mut api)?.seeded());
    Ok(())
}

#[test]
fn navigate_and_search_match_the_presentation_path() -> TestResult<()> {
    let mut api = BoardApi::empty();
    make(&mut api, "Frame", 0)?;
    let id = make(&mut api, "Frame", 500)?;
    run(
        &mut api,
        json!({"op":"label","id":id,"text":"Closing remarks"}),
    )?;
    let matches = run(
        &mut api,
        json!({"op":"search","query":"closing","open":true}),
    )?;
    assert_eq!(matches["matches"][0]["id"], id);
    assert_eq!(run(&mut api, json!({"op":"read"}))?["panel"], "Layers");
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    run(&mut api, json!({"op":"toolbar","command":"Present"}))?;
    for (direction, index) in [("last", 1), ("first", 0), ("next", 1), ("previous", 0)] {
        run(&mut api, json!({"op":"navigate","direction":direction}))?;
        let state = run(&mut api, json!({"op":"read"}))?;
        assert_eq!(state["presentation"]["index"], index);
    }
    Ok(())
}

#[test]
fn whole_board_navigation_keeps_deck_scripts_and_camera_moves_on_the_same_path() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    let solo = make(&mut api, "Frame", 0)?;
    let a = make(&mut api, "Frame", 500)?;
    let b = make(&mut api, "Frame", 1000)?;
    run(&mut api, json!({"op":"select","ids":[a,b]}))?;
    run(
        &mut api,
        json!({"op":"toolbar","command":"CreatePresentation"}),
    )?;
    let source = format!("frame {a}\ncamera\nat ms=0 scale=1\nat ms=2000 scale=1");
    run(&mut api, json!({"op":"set_script","id":a,"source":source}))?;
    let step = e6_scene::CameraStep::fit(serde_json::from_value(b.clone())?);
    run(&mut api, json!({"op":"set_button","id":b,"steps":[step]}))?;
    let path = json!([solo, a, b]);
    let read = json!({"op":"read"});
    for (command, index) in [
        (json!({"BeginPresentation":0}), 0),
        (json!("NextSlide"), 1),
        // The first Back rewinds the authored clip to its first key.
        (json!("PreviousSlide"), 1),
        (json!("PreviousSlide"), 0),
        (json!({"BeginPresentation":2}), 2),
        (json!("PreviousSlide"), 0),
    ] {
        run(&mut api, json!({"op":"toolbar","command":command}))?;
        let state = run(&mut api, read.clone())?;
        assert_eq!(state["presentation"]["path"], path);
        assert_eq!(state["presentation"]["index"], index);
        assert!(state["presentation"]["deck"].is_null());
    }
    run(
        &mut api,
        json!({"op":"toolbar","command":"ExitPresentation"}),
    )?;
    run(
        &mut api,
        json!({"op":"toolbar","command":{"BeginPresentation":1}}),
    )?;
    let state = run(&mut api, read)?;
    assert_eq!(state["presentation"]["path"], json!([a, b]));
    assert_eq!(state["presentation"]["index"], 0);
    Ok(())
}

#[test]
fn catalog_inserts_editable_objects_as_one_undo_unit() -> TestResult<()> {
    let list = run(&mut BoardApi::empty(), json!({"op":"templates"}))?;
    let templates = list["templates"].as_array().ok_or("missing catalog")?;
    assert_eq!(templates.len(), 23);
    assert!(templates.iter().any(|t| t["template"] == "Mandelbrot"));
    assert_eq!(
        list["schemes"].as_array().ok_or("missing schemes")?.len(),
        4
    );
    for t in templates {
        let mut api = BoardApi::empty();
        let reply = run(
            &mut api,
            json!({"op":"insert_template","template":t["template"],"scheme":"Midnight"}),
        )?;
        let ids = reply["frames"].as_array().ok_or("missing frame ids")?;
        assert_eq!(t["frames"], ids.len());
        let doc = snapshot(&mut api)?;
        let objects = doc.elements();
        assert!(objects.len() > ids.len());
        for e in &objects {
            for anchor in e.diagram.anchors.iter().flatten() {
                assert!(objects.iter().any(|target| target.id == anchor.id));
            }
            for step in &e.button {
                assert!(ids.contains(&json!(step.target)));
            }
        }
        run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
        assert!(
            snapshot(&mut api)?.elements().is_empty(),
            "{}",
            t["template"]
        );
    }
    Ok(())
}

#[test]
fn independent_paths_nested_navigation_and_loop_rebase() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    for template in ["TopicMap", "TopicMap", "InfiniteArt", "UltraZoom"] {
        let deck = run(
            &mut api,
            json!({"op":"insert_template","template":template,"present":true}),
        )?;
        let start = run(&mut api, json!({"op":"read"}))?;
        assert_eq!(start["presentation"]["path"], deck["frames"]);
        assert_eq!(start["presentation"]["playing"], false);
        run(&mut api, json!({"op":"navigate","direction":"next"}))?;
        let detail = run(&mut api, json!({"op":"read"}))?;
        assert_eq!(detail["presentation"]["parent"], 0);
        assert!(detail["view"]["zoom"].as_f64() > start["view"]["zoom"].as_f64());
        run(&mut api, json!({"op":"navigate","direction":"parent"}))?;
        assert_eq!(
            run(&mut api, json!({"op":"read"}))?["presentation"]["index"],
            0
        );
        if template != "TopicMap" {
            for lap in 1..=3 {
                run(&mut api, json!({"op":"navigate","direction":"last"}))?;
                if template == "UltraZoom" && lap == 1 {
                    let button = snapshot(&mut api)?
                        .elements()
                        .into_iter()
                        .find(|e| e.text == "Into orbit   +")
                        .ok_or("Missing loop action")?;
                    run(&mut api, json!({"op":"activate_button","id":button.id}))?;
                } else {
                    run(&mut api, json!({"op":"navigate","direction":"next"}))?;
                }

                let state = run(&mut api, json!({"op":"read"}))?;
                assert_eq!(state["presentation"]["laps"], lap);
                assert_eq!(state["view"], start["view"]);
            }
        }
        run(
            &mut api,
            json!({"op":"toolbar","command":"ExitPresentation"}),
        )?;
    }
    Ok(())
}

#[test]
fn showcase_pans_and_turns_and_returns_to_its_first_pose() -> TestResult<()> {
    for template in ["UltraZoom", "InfiniteArt"] {
        let mut api = BoardApi::empty();
        run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
        run(
            &mut api,
            json!({"op":"insert_template","template":template,"present":true}),
        )?;
        let root = run(&mut api, json!({"op":"read"}))?;
        let first_id = root["presentation"]["path"][1].clone();
        let first_bounds = snapshot(&mut api)?
            .elements()
            .into_iter()
            .find(|e| json!(e.id) == first_id)
            .ok_or("missing second frame")?
            .bounds;
        run(&mut api, json!({"op":"navigate","direction":"next"}))?;
        let first = run(&mut api, json!({"op":"read"}))?;
        let center_x = first["view"]["center"]["x"]
            .as_f64()
            .ok_or("missing center")?;
        let horizontal_pan =
            (center_x - f64::from(first_bounds.center().x)) / f64::from(first_bounds.size().width);
        assert!(horizontal_pan < -0.02);
        run(&mut api, json!({"op":"navigate","direction":"next"}))?;
        let second = run(&mut api, json!({"op":"read"}))?;
        let first_angle = first["presentation"]["rotation"]
            .as_f64()
            .ok_or("missing rotation")?;
        let second_angle = second["presentation"]["rotation"]
            .as_f64()
            .ok_or("missing rotation")?;
        assert!(first_angle * second_angle < 0.);
        run(&mut api, json!({"op":"toolbar","command":"PreviousSlide"}))?;
        assert_eq!(run(&mut api, json!({"op":"read"}))?["view"], first["view"]);
        run(&mut api, json!({"op":"navigate","direction":"last"}))?;
        let last = run(&mut api, json!({"op":"read"}))?;
        if template == "UltraZoom" {
            let button = snapshot(&mut api)?
                .elements()
                .into_iter()
                .find(|e| e.text == "Into orbit   +")
                .ok_or("missing loop action")?;
            run(&mut api, json!({"op":"activate_button","id":button.id}))?;
        } else {
            run(&mut api, json!({"op":"navigate","direction":"next"}))?;
        }
        let looped = run(&mut api, json!({"op":"read"}))?;
        assert_eq!(looped["view"], root["view"]);
        assert_eq!(
            looped["presentation"]["rotation"],
            root["presentation"]["rotation"]
        );
        run(&mut api, json!({"op":"toolbar","command":"PreviousSlide"}))?;
        let back = run(&mut api, json!({"op":"read"}))?;
        assert_eq!(back["view"], last["view"]);
        assert_eq!(back["presentation"]["laps"], 0);
    }
    Ok(())
}

#[test]
fn back_rewinds_scripted_poses_before_returning_to_the_board() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    let deck = run(&mut api, json!({"op":"insert_template","template":"Pitch"}))?;
    let board = run(&mut api, json!({"op":"read"}))?;
    let button = snapshot(&mut api)?
        .elements()
        .into_iter()
        .find(|e| !e.button.is_empty())
        .ok_or("missing pitch button")?;
    run(
        &mut api,
        json!({"op":"set_button","id":button.id,"steps":[
            {"target":deck["frames"][0],"zoom":1.0,"rotation":8,"translation":{"x":0.04,"y":0.0},"duration_ms":0},
            {"target":deck["frames"][1],"zoom":1.0,"rotation":-16,"translation":{"x":0.0,"y":0.05},"duration_ms":0}
        ]}),
    )?;
    run(&mut api, json!({"op":"activate_button","id":button.id}))?;
    run(&mut api, json!({"op":"toolbar","command":"PreviousSlide"}))?;
    let first = run(&mut api, json!({"op":"read"}))?;
    let angle = first["presentation"]["rotation"]
        .as_f64()
        .ok_or("missing rotation")?;
    assert!((angle - 8.).abs() < 0.001);
    assert_eq!(first["presentation"]["index"], 0);
    run(&mut api, json!({"op":"toolbar","command":"PreviousSlide"}))?;
    let back = run(&mut api, json!({"op":"read"}))?;
    assert!(back["presentation"]["index"].is_null());
    assert_eq!(back["view"], board["view"]);

    run(
        &mut api,
        json!({"op":"toolbar","command":{"BeginPresentation":0}}),
    )?;
    let slide = run(&mut api, json!({"op":"read"}))?;
    run(
        &mut api,
        json!({"op":"set_button","id":button.id,"steps":[
            {"target":deck["frames"][1],"zoom":1.0,"rotation":-16,"translation":{"x":0.0,"y":0.05},"duration_ms":10000},
            {"target":deck["frames"][2],"zoom":1.0,"rotation":0,"translation":{"x":0.0,"y":0.0},"duration_ms":0}
        ]}),
    )?;
    run(&mut api, json!({"op":"settings","reduced_motion":false}))?;
    run(&mut api, json!({"op":"activate_button","id":button.id}))?;
    let running = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(running["presentation"]["index"], 1);
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    run(&mut api, json!({"op":"toolbar","command":"PreviousSlide"}))?;
    let rewound = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(rewound["presentation"]["index"], 0);
    assert_eq!(rewound["view"], slide["view"]);
    run(
        &mut api,
        json!({"op":"toolbar","command":"ExitPresentation"}),
    )?;
    assert_eq!(run(&mut api, json!({"op":"read"}))?["view"], board["view"]);
    Ok(())
}

#[test]
fn scripted_buttons_persist_validate_before_playback_and_restore_the_view() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    let deck = run(&mut api, json!({"op":"insert_template","template":"Pitch"}))?;
    let before = run(&mut api, json!({"op":"read"}))?;
    let button = snapshot(&mut api)?
        .elements()
        .into_iter()
        .find(|e| !e.button.is_empty())
        .ok_or("missing pitch button")?;
    assert_eq!(button.button.len(), 2);
    run(&mut api, json!({"op":"activate_button","id":button.id}))?;
    let next = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(next["presentation"]["index"], 1);
    let mut step = json!({"target":deck["frames"][1],"zoom":1.5,"rotation":90,"translation":{"x":0.1,"y":0.2},"duration_ms":0});
    run(
        &mut api,
        json!({"op":"set_button","id":button.id,"steps":[step]}),
    )?;
    step["target"] = json!(button.id);
    assert!(
        run(
            &mut api,
            json!({"op":"set_button","id":button.id,"steps":[step]})
        )
        .is_err()
    );
    run(&mut api, json!({"op":"activate_button","id":button.id}))?;
    let after = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(after["presentation"]["rotation"], 90.);
    assert!(after["view"]["zoom"].as_f64() > next["view"]["zoom"].as_f64());
    assert_ne!(after["view"]["center"], next["view"]["center"]);
    let p = json!({"x":120.,"y":350.});
    let hit = run(&mut api, json!({"op":"hit_test","at":p,"screen":true}))?;
    assert!((hit["screen"]["x"].as_f64().ok_or("screen x")? - 120.).abs() < 0.01);
    run(
        &mut api,
        json!({"op":"toolbar","command":"ExitPresentation"}),
    )?;
    assert_eq!(run(&mut api, json!({"op":"read"}))?["view"], before["view"]);
    run(
        &mut api,
        json!({"op":"set_button","id":button.id,"steps":[]}),
    )?;
    assert!(run(&mut api, json!({"op":"activate_button","id":button.id})).is_err());
    Ok(())
}

#[test]
fn build_a_presentation_from_existing_frames() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let a = make(&mut api, "Frame", 0)?;
    make(&mut api, "Frame", 600)?;
    let b = make(&mut api, "Frame", 1200)?;
    run(&mut api, json!({"op":"select","ids":[a,b]}))?;
    run(
        &mut api,
        json!({"op":"toolbar","command":"CreatePresentation"}),
    )?;
    run(&mut api, json!({"op":"toolbar","command":"Present"}))?;
    let state = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(state["presentation"]["path"], json!([a, b]));
    run(
        &mut api,
        json!({"op":"toolbar","command":"ExitPresentation"}),
    )?;
    run(
        &mut api,
        json!({"op":"toolbar","command":"ReleasePresentation"}),
    )?;
    assert!(
        snapshot(&mut api)?
            .frames()
            .iter()
            .all(|f| f.diagram.presentation.is_none())
    );
    Ok(())
}

#[test]
fn preview_is_a_draft_and_slide_moves_survive_undo_redo_and_rewind() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    let ids = run(&mut api, json!({"op":"insert_template","template":"Pitch"}))?["frames"].clone();
    let moves = json!([
        {"target":ids[1],"zoom":1.3,"translation":{"x":-0.1,"y":0.2},"rotation":-20,"duration_ms":900,"easing":"EaseIn"},
        {"target":ids[1],"zoom":1.6,"translation":{"x":0.25,"y":-0.1},"rotation":30,"duration_ms":1350,"easing":"EaseOut"}
    ]);
    let board = run(&mut api, json!({"op":"read"}))?;
    run(&mut api, json!({"op":"preview_moves","steps":moves}))?;
    let preview = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(preview["elements"], board["elements"]);
    assert_eq!(preview["presentation"]["index"], 1);
    run(
        &mut api,
        json!({"op":"toolbar","command":"ExitPresentation"}),
    )?;
    assert_eq!(run(&mut api, json!({"op":"read"}))?["view"], board["view"]);
    assert!(
        run(
            &mut api,
            json!({"op":"set_button","id":ids[0],"steps":moves})
        )
        .is_err()
    );
    run(
        &mut api,
        json!({"op":"set_button","id":ids[1],"steps":moves}),
    )?;
    let frames = snapshot(&mut api)?.frames();
    assert_eq!(frames[1].button[1].easing, e6_scene::Easing::EaseOut);
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert!(snapshot(&mut api)?.frames()[1].button.is_empty());
    run(&mut api, json!({"op":"toolbar","command":"Redo"}))?;
    run(&mut api, json!({"op":"toolbar","command":"Present"}))?;
    run(&mut api, json!({"op":"navigate","direction":"next"}))?;
    let final_pose = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(preview["view"], final_pose["view"]);
    assert_eq!(final_pose["presentation"]["scripted_history"], 2);
    run(&mut api, json!({"op":"navigate","direction":"previous"}))?;
    let first = run(&mut api, json!({"op":"read"}))?;
    assert!(
        (first["presentation"]["rotation"]
            .as_f64()
            .ok_or("missing rotation")?
            + 20.)
            .abs()
            < 0.01
    );
    run(&mut api, json!({"op":"navigate","direction":"previous"}))?;
    assert_eq!(
        run(&mut api, json!({"op":"read"}))?["presentation"]["index"],
        0
    );
    Ok(())
}

#[test]
fn named_scripts_follow_renames_without_rewriting_comments_or_captions() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let frame = make(&mut api, "Frame", 0)?;
    let shape = make(&mut api, "Rect", 0)?;
    let rename = |id, name: &str| json!({"op":"name_element","id":id,"name":name});
    run(&mut api, rename(&frame, "@stage"))?;
    run(&mut api, rename(&shape, "sun"))?;
    for name in ["stage", "123", "@", "x y", "a#b"] {
        assert!(run(&mut api, rename(&shape, name)).is_err());
    }
    let source = "frame @stage\n  object @sun  # @sun\ncaption 0 @sun\ncolor @sun 0 FFAA00\nafter 900 1 0 0 -0.3";
    let check = run(&mut api, json!({"op":"check_script","source":source}))?;
    assert!(
        check["named_source"]
            .as_str()
            .is_some_and(|s| s.contains("object @sun"))
    );
    run(
        &mut api,
        json!({"op":"set_script","id":frame,"source":source}),
    )?;
    let doc = snapshot(&mut api)?;
    assert_eq!(doc.frames()[0].reference(), "@stage");
    assert_eq!(
        e6_editor::animation::named(&doc.frames()[0].script, &doc.elements()),
        source
    );
    run(&mut api, rename(&shape, "dawn"))?;
    let state = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(state["elements"][1]["reference"], "@dawn");
    let new = source
        .replace("object @sun", "object @dawn")
        .replace("color @sun", "color @dawn");
    assert_eq!(state["elements"][0]["named_script"], new);
    assert_eq!(state["elements"][0]["script"], doc.frames()[0].script);
    let error = run(&mut api, json!({"op":"check_script","source":source}))
        .err()
        .ok_or("Old name resolved")?;
    assert!(error.to_string().contains("Line 2"));
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert_eq!(
        run(&mut api, json!({"op":"read"}))?["elements"][0]["named_script"],
        source
    );
    run(
        &mut api,
        json!({"op":"preview_script","source":source,"time_ms":420}),
    )?;
    Ok(())
}

#[test]
fn animation_program_preserves_document_and_tracks_in_snapshots() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let f = make(&mut api, "Frame", 0)?;
    let o = make(&mut api, "Rect", 0)?;
    let source = format!(
        "frame {f}\ncamera\nat 1000 4 360 0.1 0 linear\nobject {o}\nlet beat 500\nrepeat 2\nafter beat 1 0 (i+1)*0.4 0 linear\nend"
    );
    let cmd = |op: &str| json!({"op":op,"id":f,"source":source});
    assert_eq!(run(&mut api, cmd("check_script"))?["tracks"], 2);
    let initial = run(&mut api, json!({"op":"read"}))?;
    run(
        &mut api,
        json!({"op":"preview_script","source":source,"time_ms":500}),
    )?;
    let preview = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(initial["elements"], preview["elements"]);
    assert_eq!(preview["presentation"]["rotation"], 180.);
    assert_eq!(preview["presentation"]["animation"]["playing"], false);
    let seek = |ms| json!({"op":"toolbar","command":{"Animation":{"time_ms":ms,"playing":false}}});
    assert!(run(&mut api, seek(1001)).is_err());
    run(&mut api, seek(1000))?;
    let shifted = run(&mut api, json!({"op":"hit_test","at":{"x":200,"y":80}}))?;
    assert_eq!(shifted["id"], o);
    run(&mut api, json!({"op":"navigate","direction":"previous"}))?;
    assert_eq!(
        run(&mut api, json!({"op":"read"}))?["presentation"]["animation"]["time_ms"],
        500
    );
    run(
        &mut api,
        json!({"op":"toolbar","command":"ExitPresentation"}),
    )?;
    assert_eq!(
        initial["view"],
        run(&mut api, json!({"op":"read"}))?["view"]
    );
    run(&mut api, cmd("set_script"))?;
    assert_eq!(snapshot(&mut api)?.frames()[0].script, source);
    assert!(
        run(
            &mut api,
            json!({"op":"set_script","id":f,"source":"frame 1\nobject 9999\nat 0 1 0 0 0"})
        )
        .is_err()
    );
    assert_eq!(snapshot(&mut api)?.frames()[0].script, source);
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert!(snapshot(&mut api)?.frames()[0].script.is_empty());
    run(&mut api, json!({"op":"toolbar","command":"Redo"}))?;
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    run(&mut api, json!({"op":"toolbar","command":"Present"}))?;
    let end = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(end["presentation"]["animation"]["time_ms"], 1000);
    assert_eq!(end["presentation"]["animation"]["playing"], false);
    Ok(())
}

#[test]
fn linked_templates_do_not_cross_decks_and_button_scripts_can_be_removed() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    for _ in 0..2 {
        let result = run(
            &mut api,
            json!({"op":"insert_template","template":"LinkedAnimation","present":true}),
        )?;
        let state = run(&mut api, json!({"op":"read"}))?;
        assert_eq!(
            state["presentation"]["animation"]["next"],
            result["frames"][1]
        );
        assert_eq!(state["presentation"]["path"], result["frames"]);
    }
    run(
        &mut api,
        json!({"op":"toolbar","command":"ExitPresentation"}),
    )?;
    let result = run(&mut api, json!({"op":"insert_template","template":"Pitch"}))?;
    let id = snapshot(&mut api)?
        .elements()
        .into_iter()
        .find(|e| !e.button.is_empty())
        .ok_or("button")?
        .id;
    let source = format!("frame {}\ncamera\nat 2000 0.9 -30 0 0", result["frames"][1]);
    run(&mut api, json!({"op":"set_script","source":source,"id":id}))?;
    run(&mut api, json!({"op":"activate_button","id":id}))?;
    assert_eq!(
        run(&mut api, json!({"op":"read"}))?["presentation"]["index"],
        1
    );
    run(&mut api, json!({"op":"set_script","source":"","id":id}))?;
    assert!(run(&mut api, json!({"op":"activate_button","id":id})).is_err());
    Ok(())
}

#[test]
fn agile_counts_follow_cards_across_moves_visibility_and_history() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let result = run(&mut api, json!({"op":"templates","query":"Agile tasks"}))?;
    assert_eq!(result["templates"][0]["template"], "Kanban");
    run(
        &mut api,
        json!({"op":"insert_template","template":"Kanban"}),
    )?;
    let doc = snapshot(&mut api)?;
    let elements = doc.elements();
    let card = elements
        .iter()
        .find(|e| e.text == "Help center")
        .ok_or("Missing card")?;
    let target = elements
        .iter()
        .find(|e| e.text == "Filter by owner")
        .ok_or("Missing target")?;
    let counts = |api: &mut BoardApi| -> TestResult<Vec<String>> {
        let elements = snapshot(api)?.elements();
        let mut labels = Vec::new();
        let state = run(api, json!({"op":"read"}))?;
        for (i, e) in elements.iter().enumerate() {
            if e.provenance
                .as_deref()
                .is_some_and(|s| s.starts_with("template:count:"))
            {
                assert_eq!(state["elements"][i]["text"], e.text);
                labels.push(e.text.clone());
            }
        }
        Ok(labels)
    };
    assert_eq!(counts(&mut api)?, ["3", "2", "1", "2"]);
    run(
        &mut api,
        json!({"op":"geometry","id":card.id,"bounds":target.bounds}),
    )?;
    assert_eq!(counts(&mut api)?, ["2", "3", "1", "2"]);
    run(
        &mut api,
        json!({"op":"toolbar","command":{"Panel":{"ToggleHidden":card.id}}}),
    )?;
    assert_eq!(counts(&mut api)?, ["2", "2", "1", "2"]);
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert_eq!(counts(&mut api)?, ["2", "3", "1", "2"]);
    let badge = elements
        .iter()
        .find(|e| e.text == "3")
        .ok_or("Missing count")?;
    run(&mut api, json!({"op":"label","id":badge.id,"text":"WIP"}))?;
    assert_eq!(counts(&mut api)?, ["3", "1", "2"]);
    assert!(
        snapshot(&mut api)?
            .elements()
            .iter()
            .any(|e| e.text == "WIP")
    );
    Ok(())
}

#[test]
fn duplicated_slide_rebinds_its_object_tracks_and_undo_removes_the_whole_copy() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(
        &mut api,
        json!({"op":"insert_template","template":"Cutscene"}),
    )?;
    let before = snapshot(&mut api)?.elements();
    let result = run(&mut api, json!({"op":"toolbar","command":"Duplicate"}))?;
    let all = snapshot(&mut api)?.elements();
    assert_eq!(all.len(), before.len() * 2);
    let cloned = &all[before.len()..];
    let frame = cloned.first().ok_or("Missing duplicated slide")?;
    assert_eq!(result["selection"], json!([frame.id]));
    assert!(frame.bounds.min.x > before[0].bounds.max.x);
    assert_ne!(frame.script, before[0].script);
    let check = run(
        &mut api,
        json!({"op":"check_script","id":frame.id,"source":frame.script}),
    )?;
    assert_eq!(check["tracks"], 3);
    let key = format!("el_{}", frame.id.raw());
    assert!(
        cloned
            .iter()
            .skip(1)
            .all(|e| e.frame.as_ref() == Some(&key))
    );
    run(&mut api, json!({"op":"toolbar","command":"Present"}))?;
    let state = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(state["presentation"]["animation"]["frame"], json!(frame.id));
    run(
        &mut api,
        json!({"op":"toolbar","command":"ExitPresentation"}),
    )?;
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert_eq!(snapshot(&mut api)?.elements(), before);
    Ok(())
}

#[test]
fn page_scenes_track_independent_decks_hidden_targets_and_undo() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    let ocean = run(
        &mut api,
        json!({"op":"insert_template","template":"OceanExplorer"}),
    )?;
    let cues = run(
        &mut api,
        json!({"op":"insert_template","template":"StageCues"}),
    )?;
    let launch = run(
        &mut api,
        json!({"op":"insert_template","template":"LaunchSequence"}),
    )?;
    let list = json!({"op":"scenes"});
    let page = run(&mut api, list.clone())?;
    assert_eq!(page["scenes"], 8);
    assert_eq!(page["triggers"], 11);
    assert_eq!(page["scripts"], 7);
    assert_eq!(page["issues"], 0);
    let entries = page["entries"].as_array().ok_or("missing entries")?;
    let find = |name: &str| {
        entries
            .iter()
            .find(|e| e["name"] == name)
            .ok_or("missing scene or trigger")
    };
    let reef = find("Reef")?;
    assert_eq!(reef["targets"][0], ocean["frames"][1]);
    assert_eq!(reef["source_frame"], ocean["frames"][0]);
    assert_eq!(find("Countdown")?["next"], launch["frames"][1]);
    let spin = find("Spin")?;
    assert_eq!(spin["duration_ms"], 1550);
    assert_eq!(
        spin["objects"]
            .as_array()
            .ok_or("missing object tracks")?
            .len(),
        1
    );
    assert_eq!(spin["targets"][0], cues["frames"][0]);
    assert_eq!(spin["event"], "click");
    for (button, deck) in [(reef, &ocean), (spin, &cues)] {
        run(&mut api, json!({"op":"activate_button","id":button["id"]}))?;
        let state = run(&mut api, json!({"op":"read"}))?;
        assert_eq!(state["presentation"]["path"], deck["frames"]);
        assert_eq!(run(&mut api, list.clone())?, page);
        run(
            &mut api,
            json!({"op":"toolbar","command":"ExitPresentation"}),
        )?;
    }
    run(
        &mut api,
        json!({"op":"toolbar","command":{"Panel":{"ToggleHidden":ocean["frames"][1]}}}),
    )?;
    let hidden = run(&mut api, list.clone())?;
    assert_eq!(hidden["issues"], 1);
    assert!(
        hidden["entries"]
            .as_array()
            .ok_or("missing rows")?
            .iter()
            .any(|e| e["id"] == reef["id"] && e["issue"].is_string())
    );
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert_eq!(run(&mut api, list)?, page);
    Ok(())
}

#[test]
fn spatial_decks_move_reorder_and_rebase_without_changing_content() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let deck = |a: Value| json!({"op":"deck","action":a});
    let list = json!({"op":"presentations"});
    let read = json!({"op":"read"});
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    let root = run(
        &mut api,
        deck(json!({"kind":"create","name":"Board tour","origin":{"x":0,"y":0}})),
    )?;
    let id = root["slide"].clone();
    let a = make(&mut api, "Rect", 75)?;
    let b = make(&mut api, "Sticky", 305)?;
    run(
        &mut api,
        deck(json!({"kind":"layer","slide":id,"id":a,"index":0})),
    )?;
    let members = snapshot(&mut api)?.frame_members(serde_json::from_value(id.clone())?);
    assert_eq!(json!(members), json!([b, a]));
    let right = run(
        &mut api,
        deck(json!({"kind":"add","slide":id,"placement":"right"})),
    )?["slide"]
        .clone();
    let child = run(
        &mut api,
        deck(json!({"kind":"add","slide":right,"placement":"inside"})),
    )?["slide"]
        .clone();
    run(
        &mut api,
        deck(json!({"kind":"infinite","slide":right,"enabled":true})),
    )?;
    let playback = e6_scene::PresentationPlayback {
        portal_center: Point::new(0.35, 0.6),
        portal_scale: 0.28,
        caption_space: true,
        ..Default::default()
    };
    run(
        &mut api,
        deck(json!({"kind":"playback","slide":right,"settings":playback})),
    )?;
    let other = run(
        &mut api,
        deck(json!({"kind":"create","name":"Elsewhere","origin":{"x":-5000,"y":1000}})),
    )?;
    run(&mut api, json!({"op":"select","ids":[a]}))?;
    run(&mut api, json!({"op":"toolbar","command":"Present"}))?;
    assert_eq!(
        run(&mut api, read.clone())?["presentation"]["deck"],
        root["deck"]
    );
    run(
        &mut api,
        json!({"op":"toolbar","command":"ExitPresentation"}),
    )?;
    let before = run(&mut api, list.clone())?;
    assert_eq!(
        before["presentations"][0]["slides"],
        json!([id, right, child])
    );
    assert_eq!(
        before["presentations"][1]["slides"],
        json!([other["slide"]])
    );
    let doc = snapshot(&mut api)?;
    let key = root["deck"].as_str().ok_or("deck key")?;
    assert!(doc.deck_infinite(key));
    assert_eq!(doc.deck_name(key), "Board tour");
    assert_eq!(before["presentations"][0]["playback"], json!(playback));
    run(
        &mut api,
        deck(json!({"kind":"move","slide":child,"whole":true,"origin":{"x":3000,"y":-900}})),
    )?;
    let moved = run(&mut api, list.clone())?;
    assert_eq!(moved["presentations"][1], before["presentations"][1]);
    let obj = snapshot(&mut api)?
        .elements()
        .into_iter()
        .find(|e| json!(e.id) == a)
        .ok_or("missing layer")?;
    assert_eq!(obj.bounds.min, Point::new(3075., -850.));
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert_eq!(run(&mut api, list.clone())?, before);
    run(
        &mut api,
        deck(json!({"kind":"reorder","slide":child,"index":0})),
    )?;
    assert_eq!(
        run(&mut api, list.clone())?["presentations"][0]["slides"],
        json!([child, id, right])
    );
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    run(
        &mut api,
        json!({"op":"toolbar","command":{"BeginPresentation":2}}),
    )?;
    let p = run(&mut api, read.clone())?;
    assert_eq!(p["presentation"]["parent"], 1);
    assert_eq!(p["presentation"]["path"], json!([id, right, child]));
    for lap in 1..=12 {
        run(&mut api, json!({"op":"navigate","direction":"next"}))?;
        let state = run(&mut api, read.clone())?;
        assert_eq!(state["presentation"]["index"], 0);
        assert_eq!(state["presentation"]["laps"], lap);
        run(&mut api, json!({"op":"navigate","direction":"last"}))?;
    }
    run(&mut api, json!({"op":"navigate","direction":"parent"}))?;
    assert_eq!(run(&mut api, read)?["presentation"]["index"], 1);
    assert_eq!(run(&mut api, list)?, before);
    assert_eq!(snapshot(&mut api)?.elements(), doc.elements());
    Ok(())
}

#[test]
fn skewed_camera_projects_labels_and_pointer_hits_and_rewinds() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    let id = run(
        &mut api,
        json!({"op":"deck","action":{"kind":"create","origin":{"x":0,"y":0}}}),
    )?["slide"]
        .clone();
    let note = make(&mut api, "Sticky", 160)?;
    let step = json!({"target":id,"zoom":1.1,"rotation":21,"translation":{"x":0.1,"y":-0.1},"shear":0.5,"duration_ms":0});
    run(&mut api, json!({"op":"set_button","id":id,"steps":[step]}))?;
    run(&mut api, json!({"op":"toolbar","command":"Present"}))?;
    let at = json!({"x":220,"y":95});
    let projected = run(&mut api, json!({"op":"hit_test","at":at}))?;
    let target = run(
        &mut api,
        json!({"op":"hit_test","at":projected["screen"],"screen":true}),
    )?;
    assert_eq!(target["id"], note);
    let p: Point = serde_json::from_value(target["at"].clone())?;
    assert!((p.x - 220.).abs() < 0.001 && (p.y - 95.).abs() < 0.001);
    let png = run(&mut api, json!({"op":"screenshot","scope":"viewport"}))?;
    assert_eq!(png["shear"], 0.5);
    run(
        &mut api,
        json!({"op":"toolbar","command":"ExitPresentation"}),
    )?;
    assert_eq!(
        run(&mut api, json!({"op":"read"}))?["presentation"]["shear"],
        0.
    );
    let source = format!("frame {id}\ncamera\nat 0 1 0 0 0\nat 1000 2 45 0 0 linear shear -0.5");
    let clip = e6_editor::animation::compile(&source)?;
    assert_eq!(clip.camera(500).shear, -0.25);
    assert_eq!(clip, e6_editor::animation::compile(&clip.source())?);
    run(
        &mut api,
        json!({"op":"preview_script","source":source,"time_ms":500}),
    )?;
    assert_eq!(
        run(&mut api, json!({"op":"read"}))?["presentation"]["shear"],
        -0.25
    );
    assert!(e6_editor::animation::compile("frame 1\ncamera\nat 1 1 0 0 0 shear 3").is_err());
    Ok(())
}

#[test]
fn flight_cues_remap_on_insertion_and_seek_without_document_changes() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    make(&mut api, "Rect", 60)?;
    let result = run(
        &mut api,
        json!({"op":"insert_template","template":"LaunchSequence","present":true}),
    )?;
    let original = run(&mut api, json!({"op":"read"}))?;
    let active = &original["presentation"]["animation"];
    assert_eq!(active["cue"], "Crew access");
    run(
        &mut api,
        json!({"op":"toolbar","command":{"Animation":{"time_ms":88000,"playing":false}}}),
    )?;
    let mach = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(mach["presentation"]["animation"]["cue"], "Shock diamonds");
    assert!(
        mach["presentation"]["animation"]["caption"]
            .as_str()
            .is_some_and(|s| s.contains("supersonic"))
    );
    assert_eq!(active["playing"], false);
    assert_eq!(active["next"], result["frames"][1]);
    let frames = result["frames"].as_array().ok_or("missing frames")?;
    assert_eq!(frames.len(), 4);
    for (frame, count) in frames.iter().zip([17, 11, 5, 7]) {
        let element = original["elements"]
            .as_array()
            .ok_or("missing elements")?
            .iter()
            .find(|e| e["id"] == *frame)
            .ok_or("missing slide")?;
        let report = run(
            &mut api,
            json!({"op":"check_script","id":frame,"source":element["script"]}),
        )?;
        assert_eq!(
            report["cues"].as_array().ok_or("missing stops")?.len(),
            count
        );
        run(
            &mut api,
            json!({"op":"check_script","id":frame,"source":report["source"]}),
        )?;
    }
    run(
        &mut api,
        json!({"op":"toolbar","command":{"Animation":{"time_ms":83600,"playing":false}}}),
    )?;
    assert_eq!(
        run(&mut api, json!({"op":"read"}))?["presentation"]["animation"]["cue"],
        "Liftoff"
    );
    run(&mut api, json!({"op":"navigate","direction":"previous"}))?;
    let rewound = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(rewound["presentation"]["animation"]["cue"], "Ignition");
    assert_eq!(rewound["presentation"]["animation"]["time_ms"], 77600);
    assert_eq!(original["elements"], rewound["elements"]);
    Ok(())
}

#[test]
fn paused_tutorial_drags_edit_the_draft_and_round_trip_to_the_board() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let mut action = |a: Value| run(&mut api, json!({"op":"tutorial","action":a}));
    action(json!({"kind":"select","lesson":18}))?;
    action(json!({"kind":"frame","fill":0xff252653_u32}))?;
    let draw = json!({"kind":"draw","shape":"ellipse","fill":0xffffaa22_u32,"x":300,"y":250,"width":100,"height":100});
    action(draw.clone())?;
    let start = action(draw)?;
    assert_eq!(start["elements"][1]["reference"], "@circle1");
    assert_eq!(start["elements"][2]["reference"], "@circle2");
    let id = &start["elements"][1]["id"];
    let second = action(json!({"kind":"example_target","id":start["elements"][2]["id"]}))?;
    assert!(
        second["example"]
            .as_str()
            .is_some_and(|s| s.contains("object id=@circle2"))
    );
    assert_eq!(second["source"], "");
    assert!(action(json!({"kind":"example_target","id":start["elements"][0]["id"]})).is_err());
    action(json!({"kind":"example_target","id":id}))?;
    let draft = format!(
        "{} # keep me",
        start["example"].as_str().ok_or("No example")?
    );
    action(json!({"kind":"run","source":draft}))?;
    let drag = json!({"kind":"position","id":id,"x":0.1,"y":-0.2});
    assert!(action(drag.clone()).is_err());
    action(json!({"kind":"seek","time_ms":1300}))?;
    let moved = action(drag.clone())?;
    assert_eq!(
        moved["source"],
        format!("{draft}\nposition id=@circle1 ms=1300 x=0.1 y=-0.2")
    );
    assert_eq!(moved["elements"], start["elements"]);
    assert_eq!(moved["animation"]["time_ms"], 1300);
    assert_eq!(moved["animation"]["playing"], false);
    assert_eq!(moved["solved"], true);
    let revised = action(json!({"kind":"position","id":id,"x":0.2,"y":0.1}))?;
    assert_eq!(
        revised["source"],
        format!("{draft}\nposition id=@circle1 ms=1300 x=0.2 y=0.1")
    );
    assert!(action(json!({"kind":"position","id":id,"x":99,"y":0.1})).is_err());
    assert_eq!(action(json!({"kind":"read"}))?["source"], revised["source"]);
    assert_eq!(
        action(json!({"kind":"undo_drag"}))?["source"],
        moved["source"]
    );
    assert_eq!(action(json!({"kind":"undo_drag"}))?["source"], draft);
    action(drag)?;
    action(json!({"kind":"keep"}))?;
    let doc = snapshot(&mut api)?;
    let frame = doc.frames().into_iter().next().ok_or("No frame")?;
    let clip = e6_editor::animation::compile(&frame.script)?;
    clip.check(Some(frame.id), &doc.elements())?;
    assert_eq!(clip.tracks[0].sample(1300).offset.y, -0.2);
    Ok(())
}

#[test]
fn tutorial_uses_real_clips_and_keeps_practice_off_the_board() -> TestResult<()> {
    let mut api = BoardApi::empty();
    make(&mut api, "Sticky", 30)?;
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    let before = run(&mut api, json!({"op":"read"}))?;
    let mut action = |a: Value| run(&mut api, json!({"op":"tutorial","action":a}));
    let home = action(json!({"kind":"home"}))?;
    assert_eq!(
        home["categories"],
        json!(["shapes", "agile", "animations", "shaders"])
    );
    assert!(home["category"].is_null());
    let start = action(json!({"kind":"open"}))?;
    assert_eq!(start["category"], "animations");
    assert_eq!(start["lesson"], 1);
    assert_eq!(start["source"], "");
    assert_eq!(start["elements"], json!([]));
    assert!(start["animation"].is_null());
    assert!(start["example"].is_null());
    assert!(action(json!({"kind":"select","lesson":0})).is_err());
    assert!(action(json!({"kind":"write"})).is_err());
    let frame = json!({"kind":"frame","fill":0xff252653_u32});
    let draw = json!({"kind":"draw","shape":"ellipse","fill":0xfffeaa22_u32,"x":200,"y":200,"width":120,"height":120});
    assert!(action(draw.clone()).is_err());
    action(frame.clone())?;
    let mut bad = draw.clone();
    bad["width"] = json!(-1);
    assert!(action(bad).is_err());
    action(draw.clone())?;
    action(json!({"kind":"undo"}))?;
    assert!(action(json!({"kind":"write"})).is_err());
    let mut label = draw.clone();
    label["shape"] = json!("label");
    label["text"] = json!("Ready");
    action(label)?;
    let first = action(draw.clone())?;
    let id = first["elements"][2]["id"].clone();
    assert_ne!(id, 2);
    let named = "frame id=@frame1\nobject id=@circle1 # @circle1\nafter ms=900 y=-0.3";
    action(json!({"kind":"run","source":named}))?;
    let renamed = action(json!({"kind":"rename","id":id,"name":"sun"}))?;
    assert_eq!(
        renamed["source"],
        named.replace("object id=@circle1", "object id=@sun")
    );
    assert!(
        renamed["example"]
            .as_str()
            .is_some_and(|s| s.contains("object id=@sun"))
    );
    assert_eq!(action(json!({"kind":"undo"}))?["source"], named);
    action(json!({"kind":"reset"}))?;
    action(json!({"kind":"move","id":id,"x":460,"y":180}))?;
    assert_eq!(action(json!({"kind":"write"}))?["source"], "");
    assert!(action(json!({"kind":"run","source":"frame 1\ncamera\nat 0 0 0 0 0"})).is_err());
    assert!(action(json!({"kind":"run","source":"frame 1\nobject 999\nwait 500"})).is_err());
    let script = format!("frame 1\nobject {id}\nafter 900 1 0 0 -0.3");
    assert_eq!(
        action(json!({"kind":"run","source":script}))?["solved"],
        true
    );
    assert_eq!(action(json!({"kind":"reset"}))?["source"], "");
    assert_eq!(
        action(json!({"kind":"select","lesson":8}))?["building"],
        true
    );
    action(draw.clone())?;
    for n in 1..=17 {
        let mut lesson = action(json!({"kind":"select","lesson":n}))?;
        assert_eq!(lesson["source"], "");
        assert!(lesson["animation"].is_null());
        if n == 17 {
            assert_eq!(lesson["building"], true);
            action(frame.clone())?;
            assert!(action(json!({"kind":"write"})).is_err());
            action(draw.clone())?;
            lesson = action(json!({"kind":"write"}))?;
        }
        let preview = action(json!({"kind":"run","source":lesson["example"]}))?;
        assert_eq!(preview["solved"], false);
        assert!(lesson["syntax"].as_str().is_some_and(|s| !s.is_empty()));
        let mut lines: Vec<_> = lesson["example"]
            .as_str()
            .ok_or("Example")?
            .lines()
            .collect();
        let change = lesson["edit"].as_str().ok_or("Edit")?;
        let start = lesson["replace"][0].as_u64().ok_or("Missing edit start")? as usize;
        let end = lesson["replace"][1].as_u64().ok_or("Missing edit end")? as usize;
        lines.splice(start..end, change.lines());
        let checked = action(json!({"kind":"run","source":lines.join("\n")}))?;
        assert_eq!(checked["solved"], true);
        assert_eq!(checked["completed"][n - 1], true);
        let d = &checked["animation"]["duration_ms"];
        let end = action(json!({"kind":"seek","time_ms":d}))?;
        assert_eq!(&end["animation"]["time_ms"], d);
    }
    let linked = action(json!({"kind":"follow"}))?;
    assert_eq!(linked["frame"], linked["elements"][4]["id"]);
    assert_eq!(action(json!({"kind":"replay"}))?["animation"]["frame"], 1);
    let closed = action(json!({"kind":"close"}))?;
    assert_eq!(closed["open"], false);
    assert_eq!(run(&mut api, json!({"op":"read"}))?, before);
    run(&mut api, json!({"op":"tutorial","action":{"kind":"open"}}))?;
    run(&mut api, json!({"op":"tutorial","action":{"kind":"keep"}}))?;
    let board = snapshot(&mut api)?;
    let frames = board.frames();
    assert_eq!(frames.len(), 2);
    let clip = e6_editor::animation::compile(&frames[0].script)?;
    assert_eq!(clip.frame, frames[0].id);
    assert_eq!(clip.next, Some(frames[1].id));
    clip.check(Some(clip.frame), &board.elements())?;
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert_eq!(
        run(&mut api, json!({"op":"read"}))?["elements"],
        before["elements"]
    );
    Ok(())
}

#[test]
fn named_edits_validate_before_changing_the_selection_or_creating_a_layer() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let create = json!({"op":"create","name":"@idea","kind":"Sticky","bounds":{"min":{"x":80,"y":40},"max":{"x":260,"y":220}}});
    let id = run(&mut api, create.clone())?["id"].clone();
    assert!(run(&mut api, create).is_err());
    run(&mut api, json!({"op":"style","id":"@idea","font_size":32}))?;
    run(
        &mut api,
        json!({"op":"geometry","id":"@idea","bounds":{"min":{"x":10,"y":10},"max":{"x":190,"y":190}}}),
    )?;
    run(&mut api, json!({"op":"select","ids":["@idea"]}))?;
    assert!(run(&mut api, json!({"op":"select","ids":["@idea","@missing"]})).is_err());
    run(
        &mut api,
        json!({"op":"name_element","id":"@idea","name":"proposal"}),
    )?;
    let state = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(state["selection"], json!([id]));
    let layers = state["elements"].as_array().ok_or("Missing elements")?;
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0]["reference"], "@proposal");
    assert_eq!(layers[0]["bounds"]["min"]["x"], 10.);
    assert_eq!(layers[0]["font_size"], 32.);
    Ok(())
}

#[test]
fn shader_lab_seeks_reproducibly_and_keeps_source_editable() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    make(&mut api, "Rect", 40)?;
    let result = run(
        &mut api,
        json!({"op":"insert_template","template":"ShaderLab","present":true}),
    )?;
    let frames = result["frames"].as_array().ok_or("missing shader slides")?;
    assert_eq!(frames.len(), e6_editor::catalog::SHADERS.len());
    for id in frames {
        let script = run(&mut api, json!({"op":"get_script", "id":id}))?;
        let source = script["named_script"].as_str().ok_or("missing source")?;
        assert!(source.contains("shader id=@"));
        let check = run(
            &mut api,
            json!({"op":"check_script","id":id,"source":source}),
        )?;
        assert_eq!(check["duration_ms"], 10000);
    }
    run(
        &mut api,
        json!({"op":"toolbar","command":{"BeginPresentation":4}}),
    )?;
    let state = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(state["presentation"]["animation"]["cue"], "Ink");
    let original = snapshot(&mut api)?.elements();
    let mut shot = |time: u32| -> TestResult<Value> {
        run(
            &mut api,
            json!({"op":"toolbar","command":{"Animation":{"time_ms":time,"playing":false}}}),
        )?;
        let image = run(&mut api, json!({"op":"screenshot","scope":"viewport"}))?;
        Ok(image["base64"].clone())
    };
    // These times have matching panel poses but different fragment inputs.
    let first = shot(1200)?;
    let late = shot(8800)?;
    assert!(first.is_string() && first != late && shot(1200)? == first);
    assert_eq!(original, snapshot(&mut api)?.elements());
    Ok(())
}

#[test]
fn survey_map_opens_the_venus_timeline_and_renders_seekable_instruments() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    make(&mut api, "Rect", 60)?;
    let result = run(
        &mut api,
        json!({"op":"insert_template","template":"Planets","present":true}),
    )?;
    let original = snapshot(&mut api)?.elements();
    let venus = original
        .iter()
        .find(|e| e.text == "03 Venus")
        .ok_or("missing Venus link")?;
    run(
        &mut api,
        json!({"op":"toolbar","command":{"BeginPresentation":1}}),
    )?;
    run(
        &mut api,
        json!({"op":"activate_button","id":venus.id.raw()}),
    )?;
    let state = run(&mut api, json!({"op":"read"}))?;
    assert_eq!(state["presentation"]["ultrazoom"], true);
    assert_eq!(
        state["presentation"]["animation"]["frame"],
        result["frames"][4]
    );
    let mut shot = |time: u32| -> TestResult<Value> {
        run(
            &mut api,
            json!({"op":"toolbar","command":{"Animation":{"time_ms":time,"playing":false}}}),
        )?;
        let image = run(&mut api, json!({"op":"screenshot","scope":"viewport"}))?;
        Ok(image["base64"].clone())
    };
    let air = shot(48000)?;
    let full = shot(90000)?;
    let again = shot(48000)?;
    assert!(air.is_string() && air != full && air == again);
    assert_eq!(original, snapshot(&mut api)?.elements());
    Ok(())
}

#[test]
fn survey_decodes_each_archived_observation_and_preserves_its_aspect() -> TestResult<()> {
    use e6_editor::{
        animation::{Action, compile},
        catalog::{
            Preset, Scheme,
            planets::{Instrument, Survey, SurveyView},
        },
    };
    let mut survey = Survey::default();
    let mut observations = 0;
    let mut maps = 0;
    let elements = Preset::Planets.build(Scheme::Iris).elements;
    for frame in elements.iter().filter(|e| e.story_frame()) {
        let clip = compile(&frame.script)?;
        let Some((id, world)) = clip.events.iter().find_map(|(_, event)| {
            if let Action::Instrument {
                target,
                instrument:
                    Instrument::Survey {
                        world,
                        view: SurveyView::Journey,
                        ..
                    },
                ..
            } = event
            {
                Some((*target, *world))
            } else {
                None
            }
        }) else {
            continue;
        };
        let plate = elements
            .iter()
            .find(|e| e.id == id)
            .ok_or("missing survey surface")?;
        let mut orbit = [plate.clone()];
        let decoded = std::cell::Cell::new(0);
        survey.sample_clip(&clip, 15500, &mut orbit, |bytes| {
            let image = e6_doc::decode_image(bytes).map_err(|e| e.to_string())?;
            if (image.width, image.height) != (512, 256) {
                return Err("Non-cylindrical map".into());
            }
            decoded.set(decoded.get() + 1);
            Ok(image)
        })?;
        let expected = !matches!(
            world.name(),
            "Earth" | "Venus" | "Titan" | "Haumea" | "Makemake" | "Gonggong" | "Eris"
        );
        assert_eq!(decoded.get(), usize::from(expected), "{}", world.name());
        maps += decoded.get();
        let mut spun = [plate.clone()];
        survey.sample_clip(&clip, 16100, &mut spun, |_| Err("decoded map twice".into()))?;
        assert!(orbit[0].image != spun[0].image, "{}", world.name());
        let extra = match world.name() {
            "Venus" => Some(27000),
            "Mars" => Some(49000),
            _ => None,
        };
        for ms in std::iter::once(9000).chain(extra) {
            let mut display = [plate.clone()];
            survey.sample_clip(&clip, ms, &mut display, |bytes| {
                e6_doc::decode_image(bytes).map_err(|e| e.to_string())
            })?;
            let frame = &display[0];
            let asset = frame.image.as_ref().ok_or("missing archive observation")?;
            assert!(!asset.encoded.is_empty());
            let size = frame.bounds.size();
            assert!(
                (size.width / size.height - asset.width as f32 / asset.height as f32).abs()
                    < 0.0001
            );
            let mut repeat = [plate.clone()];
            survey.sample_clip(&clip, ms, &mut repeat, |_| Err("decoded twice".into()))?;
            assert_eq!(repeat, display);
            observations += 1;
        }
    }
    assert_eq!(observations, 23);
    assert_eq!(maps, 14);
    Ok(())
}

#[test]
fn author_a_survey_and_tune_vehicle_mass_without_a_template() -> TestResult<()> {
    use e6_editor::{animation::compile, catalog::planets::Survey};
    let mut api = BoardApi::empty();
    let stage = run(
        &mut api,
        json!({"op":"deck","action":{"kind":"create","origin":{"x":0,"y":0}}}),
    )?["slide"]
        .clone();
    let plate = make(&mut api, "Ellipse", 28)?;
    let label = make(&mut api, "Text", 220)?;
    let source = format!(
        "frame {stage}\nsurvey id={plate} world=Earth view=orbit start=0 end=5000 from=1000 to=15000 payload=1500 dry=0.1 power=100 exhaust=4.4\nflight id={label} world=Earth field=mass start=0 end=5000 from=62000 to=62000 payload=1500 dry=0.1 power=100 exhaust=4.4\n"
    );
    run(
        &mut api,
        json!({"op":"set_script","id":stage,"source":source}),
    )?;
    let authoring = snapshot(&mut api)?.elements();
    let frame = authoring
        .iter()
        .find(|e| json!(e.id) == stage)
        .ok_or("missing stage")?;
    let mut survey = Survey::default();
    let mut masses = Vec::new();
    for script in [frame.script.clone(), frame.script.replace("1500", "3000")] {
        let clip = compile(&script)?;
        assert_eq!(compile(&clip.source())?, clip);
        clip.check(Some(frame.id), &authoring)?;
        let mut display = authoring.clone();
        clip.transform(2000, frame.bounds, &mut display)?;
        survey.sample_clip(&clip, 2000, &mut display, |_| {
            Err("Orbit should be generated".into())
        })?;
        let instrument = display
            .iter()
            .find(|e| json!(e.id) == plate)
            .ok_or("missing survey")?;
        let readout = display
            .iter()
            .find(|e| json!(e.id) == label)
            .ok_or("missing readout")?;
        assert!(instrument.image.is_some());
        masses.push(
            readout
                .text
                .split_whitespace()
                .nth(1)
                .ok_or("missing mass")?
                .parse::<f64>()?,
        );
    }
    assert!(matches!(masses.as_slice(), [light, heavy] if (heavy - 2. * light).abs() <= 1.));
    assert_eq!(snapshot(&mut api)?.elements(), authoring);
    Ok(())
}

#[test]
fn author_a_sticky_counter_and_detach_it_by_editing_the_label() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let lane = make(&mut api, "Rect", 100)?;
    let note = run(&mut api, json!({"op":"create","kind":"Sticky","bounds":{"min":{"x":120,"y":200},"max":{"x":160,"y":240}}}))?["id"].clone();
    let cmd = run(
        &mut api,
        json!({"op":"toolbar","command":{"AddStickyCounter":lane}}),
    )?;
    let badge: ElementId = serde_json::from_value(cmd["selection"][0].clone())?;
    let value = |api: &mut BoardApi| -> TestResult<String> {
        Ok(snapshot(api)?
            .elements()
            .into_iter()
            .find(|e| e.id == badge)
            .ok_or("missing counter")?
            .text)
    };
    assert_eq!(value(&mut api)?, "1");
    run(
        &mut api,
        json!({"op":"toolbar","command":{"Panel":{"ToggleHidden":note}}}),
    )?;
    assert_eq!(value(&mut api)?, "0");
    run(&mut api, json!({"op":"label","id":badge,"text":"Waiting"}))?;
    run(
        &mut api,
        json!({"op":"toolbar","command":{"Panel":{"ToggleHidden":note}}}),
    )?;
    assert_eq!(value(&mut api)?, "Waiting");
    Ok(())
}

#[test]
fn work_area_tracks_creation_edits_and_undo() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let list = json!({"op":"work_area"});
    assert_eq!(
        run(&mut api, list.clone())?,
        json!({"presentations":[],"animations":[],"shaders":[],"projects":[]})
    );
    run(&mut api, json!({"op":"create_presentation","name":"Talk"}))?;
    let clip = run(&mut api, json!({"op":"create_animation","name":"Bounce"}))?;
    let page = run(&mut api, list.clone())?;
    assert_eq!(page["presentations"][0]["name"], "Talk");
    assert_eq!(page["animations"][0]["id"], clip["id"]);
    assert_eq!(page["animations"][0]["keys"], 3);
    assert!(page["animations"][0]["issue"].is_null());
    let saved = run(&mut api, json!({"op":"get_script","id":clip["reference"]}))?;
    assert!(
        saved["script"]
            .as_str()
            .ok_or("Missing source")?
            .contains("object ")
    );
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert_eq!(run(&mut api, list.clone())?["animations"], json!([]));
    assert_eq!(snapshot(&mut api)?.elements().len(), 1);
    let invalid = json!({"op":"create_shader","source":"bad"});
    assert!(run(&mut api, invalid).is_err());
    assert_eq!(snapshot(&mut api)?.elements().len(), 1);
    let ramp = json!({"from":0xff0000ff_u32,"to":0xffff0000_u32,"direction":"radial"});
    let paint = run(
        &mut api,
        json!({"op":"create_shader","line":true,"gradient":ramp}),
    )?;
    let owner = &paint["id"];
    run(
        &mut api,
        json!({"op":"create_shader","id":paint["reference"],"name":"Wave"}),
    )?;
    let page = run(&mut api, list.clone())?;
    assert_eq!(page["shaders"][0]["name"], "Wave");
    assert_eq!(page["shaders"][1]["kind"], "line");
    assert_eq!(page["shaders"][1]["gradient"], ramp);
    let before = snapshot(&mut api)?;
    let convert = json!({"op":"convert_to_shader","line":true,"id":owner,"index":0});
    run(&mut api, convert.clone())?;
    assert!(run(&mut api, convert).is_err());
    assert!(run(&mut api, list.clone())?["shaders"][1]["gradient"].is_null());
    let pixels = |board: &BoardDoc| -> TestResult<_> {
        let shape = board.elements().pop().ok_or("Missing shape")?;
        Ok(e6_editor::animation::FillCache::default()
            .image(&shape, 0, 96)?
            .ok_or("Missing pixels")?
            .rgba)
    };
    let image = pixels(&before)?;
    assert_eq!(image, pixels(&snapshot(&mut api)?)?);
    assert_ne!(image[2], image[0]);
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert_eq!(run(&mut api, list.clone())?["shaders"][1]["gradient"], ramp);
    run(
        &mut api,
        json!({"op":"insert_template","template":"ShaderLab"}),
    )?;
    let page = run(&mut api, list)?;
    assert!(
        page["shaders"]
            .as_array()
            .ok_or("Missing shaders")?
            .iter()
            .any(|e| e["kind"] == "timeline" && e["id"] != e["target"])
    );
    Ok(())
}

#[test]
fn second_click_rotates_and_third_click_restores_scaling() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let id = make(&mut api, "Rect", 100)?;
    let click = json!({"op":"pointer","events":[{"Release":{"at":{"x":170,"y":95}}}]});
    run(&mut api, click.clone())?;
    let read = json!({"op":"read"});
    assert_eq!(run(&mut api, read.clone())?["rotation_owner"], id);
    run(
        &mut api,
        json!({"op":"pointer","events":[{"Press":{"at":{"x":240,"y":95}}},{"Move":{"at":{"x":230,"y":130}}},{"Release":{"at":{"x":170,"y":165}}}]}),
    )?;
    let board = run(&mut api, read.clone())?;
    let shape = &board["elements"][0];
    assert!(
        (shape["rotation"].as_f64().ok_or("Missing angle")? - std::f64::consts::FRAC_PI_2).abs()
            < 0.001
    );
    assert_eq!(shape["bounds"]["max"]["x"], 240.);
    run(&mut api, click)?;
    assert!(run(&mut api, read.clone())?["rotation_owner"].is_null());
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert_eq!(run(&mut api, read)?["elements"][0]["rotation"], 0.);
    Ok(())
}

#[test]
fn pen_rotation_keeps_the_pivot_and_samples_through_drag_dial_and_undo() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let toolbar = |command: Value| json!({"op":"toolbar","command":command});
    run(&mut api, toolbar(json!({"Tool":"Pen"})))?;
    run(
        &mut api,
        json!({"op":"pointer","events":[
            {"Press":{"at":{"x":100,"y":100}}},
            {"Move":{"at":{"x":200,"y":200}}},
            {"Release":{"at":{"x":300,"y":100}}}
        ]}),
    )?;
    run(&mut api, toolbar(json!({"Tool":"Select"})))?;
    run(&mut api, json!({"op":"select","ids":[]}))?;
    let click = json!({"op":"pointer","events":[{"Release":{"at":{"x":150,"y":150}}}]});
    let id = run(&mut api, click.clone())?["selection"][0].clone();
    assert!(!id.is_null());
    run(&mut api, click)?;
    let read = json!({"op":"read"});
    assert_eq!(run(&mut api, read.clone())?["rotation_owner"], id);
    run(
        &mut api,
        json!({"op":"pointer","events":[
            {"Press":{"at":{"x":200,"y":150}}},{"Release":{"at":{"x":100,"y":100}}}
        ]}),
    )?;
    run(
        &mut api,
        json!({"op":"pointer","events":[
            {"Press":{"at":{"x":300,"y":100}}},{"Release":{"at":{"x":100,"y":300}}}
        ]}),
    )?;
    let quarter = std::f32::consts::FRAC_PI_2;
    let check = |e: &e6_scene::Element, angle: f32, end: Point| {
        let close =
            |a: Point, b: Point| assert!((a.x - b.x).hypot(a.y - b.y) < 0.001, "{a:?} vs {b:?}");
        assert!((e.rotation - angle).abs() < 0.001);
        assert_eq!(e.points.len(), 3);
        close(e.rotation_center(), Point::new(100., 100.));
        close(e.to_local(Point::new(100., 100.)), e.points[0]);
        close(e.to_local(end), e.points[2]);
    };
    check(
        &snapshot(&mut api)?.elements()[0],
        quarter,
        Point::new(100., 300.),
    );
    run(&mut api, toolbar(json!({"Rotate":quarter})))?;
    check(
        &snapshot(&mut api)?.elements()[0],
        2. * quarter,
        Point::new(-100., 100.),
    );
    run(&mut api, toolbar(json!("Undo")))?;
    check(
        &snapshot(&mut api)?.elements()[0],
        quarter,
        Point::new(100., 300.),
    );
    run(&mut api, toolbar(json!("RotationHandles")))?;
    assert_eq!(run(&mut api, read)?["rotation_owner"], id);
    Ok(())
}

#[test]
fn work_area_addresses_shaders_inside_combined_shapes() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let a = make(&mut api, "Rect", 100)?;
    let b = make(&mut api, "Ellipse", 160)?;
    let ramp = json!({"from":0xff0000ff_u32,"to":0xffff0000_u32,"direction":"down"});
    for id in [&a, &b] {
        run(
            &mut api,
            json!({"op":"create_shader","id":id,"gradient":ramp}),
        )?;
    }
    run(&mut api, json!({"op":"select","ids":[a,b]}))?;
    run(
        &mut api,
        json!({"op":"toolbar","command":{"CombineShapes":"union"}}),
    )?;
    let list = json!({"op":"work_area"});
    let page = run(&mut api, list.clone())?;
    let layers = &page["shaders"];
    assert_eq!(layers[0]["operand"], json!([0]));
    let second = &layers[1];
    assert_eq!(second["operand"], json!([1]));
    assert_eq!(layers[0]["id"], second["id"]);
    run(
        &mut api,
        json!({"op":"convert_to_shader","id":second["id"],
        "operand":second["operand"],"index":second["index"]}),
    )?;
    let saved = run(&mut api, list)?;
    assert_eq!(saved["shaders"][0]["gradient"], ramp);
    assert!(saved["shaders"][1]["gradient"].is_null());
    Ok(())
}

#[test]
fn guided_shaders_reuse_the_practice_scene_and_keep_separate_drafts() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(&mut api, json!({"op":"settings","reduced_motion":true}))?;
    let before = run(&mut api, json!({"op":"read"}))?;
    let mut action = |a: Value| run(&mut api, json!({"op":"tutorial","action":a}));
    let home = action(json!({"kind":"category","category":"shaders"}))?;
    assert_eq!(home["gallery"], true);
    assert_eq!(home["elements"], json!([]));
    let list = home["lessons"].as_array().ok_or("Missing shader list")?;
    assert_eq!(list.len(), 6);
    assert!(action(json!({"kind":"start_shader","lesson":1})).is_err());
    let mut first = String::new();
    for (i, item) in list.iter().enumerate() {
        let n = i + 19;
        assert_eq!(item["lesson"], n);
        let lesson = action(json!({"kind":"start_shader","lesson":n}))?;
        assert_eq!(lesson["category"], "shaders");
        assert_eq!(lesson["gallery"], false);
        assert_eq!(
            lesson["elements"].as_array().ok_or("Missing scene")?.len(),
            2
        );
        assert_eq!(lesson["steps"].as_array().ok_or("Missing guide")?.len(), 3);
        assert_eq!(lesson["source"], lesson["example"]);
        assert_eq!(lesson["solved"], false);
        let mut lines = lesson["source"]
            .as_str()
            .ok_or("Missing starter")?
            .lines()
            .collect::<Vec<_>>();
        let row = lesson["replace"][0].as_u64().ok_or("Missing edit range")? as usize;
        lines[row] = lesson["edit"].as_str().ok_or("Missing edit")?;
        let source = lines.join("\n");
        let done = action(json!({"kind":"run","source":source}))?;
        assert_eq!(done["solved"], true);
        assert_eq!(done["completed"][n - 1], true);
        assert_eq!(done["animation"]["playing"], false);
        assert_eq!(
            action(json!({"kind":"seek","time_ms":1000}))?["animation"]["time_ms"],
            1000
        );
        if i == 0 {
            first = source;
        }
    }
    let resumed = action(json!({"kind":"start_shader","lesson":19}))?;
    assert_eq!(resumed["source"], first);
    assert_eq!(resumed["solved"], true);
    action(json!({"kind":"close"}))?;
    assert_eq!(run(&mut api, json!({"op":"read"}))?, before);
    Ok(())
}

#[test]
fn grid_preserves_groups_and_undo_restores_the_original_selection_geometry() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let a = make(&mut api, "Rect", 30)?;
    let b = make(&mut api, "Ellipse", 200)?;
    run(&mut api, json!({"op":"select","ids":[a,b]}))?;
    run(&mut api, json!({"op":"toolbar","command":"Group"}))?;
    assert!(
        run(
            &mut api,
            json!({"op":"toolbar","command":{"CombineShapes":"union"}})
        )
        .is_err()
    );
    let c = make(&mut api, "Rect", 650)?;
    let d = make(&mut api, "Ellipse", 800)?;
    run(&mut api, json!({"op":"select","ids":[a,b,c,d]}))?;
    let read = json!({"op":"read"});
    let before = run(&mut api, read.clone())?["elements"].clone();
    let grid = |rows, columns| json!({"op":"toolbar","command":{"Grid":{"rows":rows,"columns":columns,"gap":20}}});
    for invalid in [grid(1, 2), grid(0, 3), grid(2, 0)] {
        assert!(run(&mut api, invalid).is_err());
    }
    assert_eq!(before, run(&mut api, read.clone())?["elements"]);
    run(&mut api, grid(2, 2))?;
    let after = run(&mut api, read.clone())?;
    let x = |i: usize| after["elements"][i]["bounds"]["min"]["x"].clone();
    assert_eq!(x(0), 30.);
    assert_eq!(x(1), 200.);
    assert_eq!(x(2), 445.);
    assert_eq!(x(3), 115.);
    assert_eq!(after["elements"][3]["bounds"]["min"]["y"], 160.);
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert_eq!(before, run(&mut api, read)?["elements"]);
    Ok(())
}

#[test]
fn macro_replays_edited_draw_move_and_animation_commands_with_fresh_ids() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(&mut api, json!({"op":"macro","action":{"kind":"start"}}))?;
    let frame=run(&mut api,json!({"op":"create","kind":"Frame","bounds":{"min":{"x":0,"y":0},"max":{"x":800,"y":500}}}))?["id"].clone();
    run(&mut api, json!({"op":"toolbar","command":{"Tool":"Rect"}}))?;
    let selected = run(
        &mut api,
        json!({"op":"pointer","events":[{"Press":{"at":{"x":100,"y":100}}},{"Release":{"at":{"x":200,"y":200}}}]}),
    )?;
    let shape = &selected["selection"][0];
    run(&mut api, json!({"op":"move","dx":15,"dy":5}))?;
    run(&mut api, json!({"op":"label","id":shape,"text":"First"}))?;
    run(
        &mut api,
        json!({"op":"set_script","id":frame,"source":format!("frame {frame}\nobject {shape}\nat 0 1 0 0 0\nat 1200 1 0 0.1 0")}),
    )?;
    let result = run(&mut api, json!({"op":"macro","action":{"kind":"stop"}}))?;
    assert_eq!(result["scene"], frame);
    assert_eq!(result["steps"], 6);
    let source = result["source"]
        .as_str()
        .ok_or("Missing macro")?
        .replace("First", "Second")
        .replace("1200", "1500");
    let play = |kind: &str| json!({"op":"macro","action":{"kind":kind,"source":source}});
    run(&mut api, play("check"))?;
    let read = json!({"op":"read"});
    assert_eq!(
        run(&mut api, read.clone())?["elements"]
            .as_array()
            .ok_or("Missing board")?
            .len(),
        2
    );
    run(&mut api, play("run"))?;
    let state = run(&mut api, read)?;
    let items = state["elements"].as_array().ok_or("Missing board")?;
    assert_eq!(items.len(), 4);
    let second = items
        .iter()
        .find(|e| e["text"] == "Second")
        .ok_or("Missing copy")?;
    assert_eq!(second["bounds"]["min"]["x"], 115.);
    assert_ne!(&second["id"], shape);
    let replayed = items
        .iter()
        .find(|e| e["kind"] == "Frame" && e["id"] != frame)
        .ok_or("Missing second frame")?;
    let code = replayed["script"].as_str().ok_or("Missing script")?;
    assert!(code.contains(&format!("object {}", second["id"])));
    assert!(code.contains("1500"));
    Ok(())
}

#[test]
fn invalid_macros_reject_the_entire_edit_before_replay() -> TestResult<()> {
    let mut api = BoardApi::empty();
    make(&mut api, "Rect", 10)?;
    let read = json!({"op":"read"});
    let before = run(&mut api, read.clone())?["elements"].clone();
    for bad in [
        r#"{"op":"reset_local","confirm":true}"#,
        r#"{"op":"macro","action":{"kind":"start"}}"#,
        r#"{"op":"select","ids":[990]}"#,
        "{",
    ] {
        let source = format!("# Sample\n{{\"op\":\"move\",\"dx\":50,\"dy\":10}}\n{bad}");
        let result = run(
            &mut api,
            json!({"op":"macro","action":{"kind":"run","source":source}}),
        );
        assert!(result.is_err_and(|e| e.to_string().contains("Line 3")));
        assert_eq!(before, run(&mut api, read.clone())?["elements"]);
    }
    Ok(())
}

#[test]
fn diagram_presets_generate_editable_projects() -> TestResult<()> {
    use e6_ui::projects::{EXAMPLES, Editor, Kind};
    for (name, src) in EXAMPLES {
        let mut api = BoardApi::empty();
        let reply = run(
            &mut api,
            json!({"op":"project","spec":{"name":name,"content":{"kind":"mermaid","source":src}}}),
        )
        .map_err(|e| format!("{name}: {e}"))?;
        assert!(
            reply["original"].as_object().is_some_and(|o| !o.is_empty()),
            "{name}"
        );
        let bytes = snapshot(&mut api)?;
        assert_eq!(
            bytes.frames()[0]
                .project
                .as_ref()
                .ok_or("Missing source")?
                .spec
                .name,
            *name
        );
    }
    for kind in [Kind::Bpmn, Kind::Agile, Kind::Gantt, Kind::Dag] {
        let mut api = BoardApi::empty();
        let reply = run(
            &mut api,
            json!({"op":"project","spec":Editor::new(kind).spec}),
        )?;
        let id = &reply["id"];
        assert_eq!(
            run(&mut api, json!({"op":"work_area"}))?["projects"][0]["id"],
            *id
        );
        assert!(reply["current"].as_object().is_some_and(|o| o.len() > 3));
        if matches!(kind, Kind::Gantt | Kind::Dag) {
            assert_eq!(reply["schedule"]["duration"], 8.);
            assert_eq!(reply["schedule"]["tasks"]["Docs"]["slack"], 3.);
        }
        run(&mut api, json!({"op":"delete_project","id":id}))?;
        assert_eq!(run(&mut api, json!({"op":"read"}))?["elements"], json!([]));
        run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
        assert_eq!(run(&mut api, json!({"op":"get_project","id":id}))?, reply);
    }
    Ok(())
}

#[test]
fn manual_offsets_and_bends_survive_mermaid_update() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let mut spec = json!({"name":"Graph","content":{"kind":"mermaid","source":"flowchart LR\n A[Plan] --> B[Ship]"}});
    let r = run(&mut api, json!({"op":"project","spec":spec}))?;
    let id = &r["id"];
    let edge = r["current"]
        .as_object()
        .ok_or("parts")?
        .keys()
        .find(|k| *k != "A" && *k != "B")
        .ok_or("edge")?;
    for key in ["A", edge] {
        run(
            &mut api,
            json!({"op":"select","ids":[r["current"][key]["id"]]}),
        )?;
        run(&mut api, json!({"op":"move","dx":-15,"dy":40}))?;
    }
    let saved = run(&mut api, json!({"op":"get_project","id":id}))?;
    assert_eq!(saved["original"], r["original"]);
    assert_eq!(saved["current"][edge]["bend"], json!({"x":-15.0,"y":40.0}));
    spec["content"]["source"] = json!("flowchart LR\n A[Plan] --> B[Release]\n B --> C");
    let updated = run(&mut api, json!({"op":"project","id":id,"spec":spec}))?;
    for key in ["A", edge] {
        assert_eq!(updated["current"][key]["id"], r["current"][key]["id"]);
    }
    assert_eq!(
        updated["current"][edge]["bend"],
        saved["current"][edge]["bend"]
    );
    let y = |v: &Value| v["bounds"]["min"]["y"].as_f64().ok_or("y");
    assert_eq!(
        y(&updated["current"]["A"]["geometry"])? - y(&updated["original"]["A"])?,
        40.
    );
    assert_eq!(updated["current"]["B"]["geometry"]["label"], "Release");
    let reset = run(
        &mut api,
        json!({"op":"project","id":id,"spec":spec,"reset":true}),
    )?;
    assert_eq!(reset["current"]["A"]["geometry"], reset["original"]["A"]);
    assert_eq!(reset["current"][edge]["bend"], Value::Null);
    Ok(())
}

#[test]
fn gantt_and_dag_critical_paths_include_tied_branches() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let r = run(
        &mut api,
        json!({"op":"critical_path","tasks":[
            {"id":"end","after":["one","two"],"duration":0.0},
            {"id":"one","duration":3.5},{"id":"two","duration":2,"start":1.5},
            {"id":"short","duration":1}
        ]}),
    )?;
    assert_eq!(r["duration"], 3.5);
    assert_eq!(
        r["critical_edges"]
            .as_array()
            .ok_or("critical edges")?
            .len(),
        2
    );
    assert_eq!(r["tasks"]["short"]["slack"], 2.5);
    for tasks in [
        json!([{"id":"a","after":["b"],"duration":1}]),
        json!([{"id":"a","after":["a"],"duration":1}]),
        json!([{"id":"a","duration":-1}]),
    ] {
        assert!(run(&mut api, json!({"op":"critical_path","tasks":tasks})).is_err());
    }
    let r = run(
        &mut api,
        json!({"op":"project","spec":{"name":"Gantt","content":{"kind":"mermaid","source":"gantt\n Design :a, 2026-01-03, 2d\n Test :b, after a, 3d\n Doc :c, after a, 1d"}}}),
    )?;
    assert_eq!(r["schedule"]["duration"], 5.);
    assert_eq!(r["schedule"]["critical_edges"], json!([["a", "b"]]));
    assert_eq!(r["schedule"]["tasks"]["c"]["slack"], 2.);
    Ok(())
}

#[test]
fn agile_drag_reassigns_cards_and_recomputes_limits() -> TestResult<()> {
    use e6_ui::projects::{Editor, Kind};
    let mut api = BoardApi::empty();
    let mut spec = json!(Editor::new(Kind::Agile).spec);
    spec["content"]["board"]["lanes"][1]["limit"] = json!(1);
    let r = run(&mut api, json!({"op":"project","spec":spec}))?;
    let id = &r["id"];
    let card = &r["current"]["card:card0"]["id"];
    run(&mut api, json!({"op":"select","ids":[card]}))?;
    run(&mut api, json!({"op":"move","dx":274,"dy":140}))?;
    let moved = run(&mut api, json!({"op":"get_project","id":id}))?;
    assert_eq!(
        moved["spec"]["content"]["board"]["cards"][0]["lane"],
        "lane1"
    );
    assert_eq!(
        moved["current"]["lane:lane1"]["geometry"]["label"],
        "In progress    2/1"
    );
    assert_eq!(
        moved["current"]["lane:lane1"]["geometry"]["color"],
        0xffffb4a0u32
    );
    let mut spec = moved["spec"].clone();
    spec["content"]["board"]["categories"][0]["name"] = json!("Feature");
    let updated = run(&mut api, json!({"op":"project","id":id,"spec":spec}))?;
    assert_eq!(updated["current"]["card:card0"]["id"], *card);
    assert_eq!(
        updated["current"]["card:card0"]["geometry"]["label"],
        "Feature\nPlan the release"
    );
    assert_eq!(
        updated["spec"]["content"]["board"]["cards"][0]["lane"],
        "lane1"
    );
    run(&mut api, json!({"op":"toolbar","command":"Delete"}))?;
    assert_eq!(run(&mut api, json!({"op":"read"}))?["elements"], json!([]));
    Ok(())
}

#[test]
fn multi_color_edits_keep_widths_and_sticky_foregrounds() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let a = make(&mut api, "Rect", 60)?;
    let b = make(&mut api, "Ellipse", 260)?;
    for (id, width) in [(&a, 2), (&b, 7)] {
        run(
            &mut api,
            json!({"op":"style","id":id,"stroke":{"color":0xff101010u32,"width":width}}),
        )?;
    }
    run(&mut api, json!({"op":"select","ids":[a,b]}))?;
    for command in [
        json!({"FillColor":0xffaabbccu32}),
        json!({"LineColor":0xff123456u32}),
    ] {
        run(&mut api, json!({"op":"toolbar","command":command}))?;
    }
    let es = snapshot(&mut api)?.elements();
    for (e, width) in es.iter().zip([2., 7.]) {
        assert_eq!(
            (e.color, e.stroke_color, e.stroke_width),
            (0xffaabbcc, 0xff123456, width)
        );
    }
    let a = make(&mut api, "Sticky", 90)?;
    let b = make(&mut api, "Sticky", 320)?;
    run(&mut api, json!({"op":"select","ids":[a,b]}))?;
    for command in [
        json!({"FillColor":0xff172332u32}),
        json!({"Format":{"Color":0xffe6f4fcu32}}),
    ] {
        run(&mut api, json!({"op":"toolbar","command":command}))?;
    }
    let es = snapshot(&mut api)?.elements();
    for e in &es[2..] {
        assert_eq!(
            (e.color, e.diagram.label_color),
            (0xff172332, Some(0xffe6f4fc))
        );
    }
    Ok(())
}

#[test]
fn bpmn_export_keeps_model_extensions_and_replaces_layout() -> TestResult<()> {
    let source = r#"<b:definitions xmlns:b="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:x="urn:custom" targetNamespace="urn:example">
<b:process id="p"><b:startEvent id="s"/><b:userTask id="review"><b:extensionElements><x:task name="custom"/></b:extensionElements></b:userTask>
<b:sequenceFlow id="f" sourceRef="s" targetRef="review"/></b:process>
</b:definitions>"#;
    let mut api = BoardApi::empty();
    let mut spec = json!({"name":"Approval","content":{"kind":"bpmn","source":source}});
    let r = run(&mut api, json!({"op":"project","spec":spec}))?;
    assert_eq!(r["original"].as_object().ok_or("missing parts")?.len(), 3);
    let id = &r["id"];
    run(
        &mut api,
        json!({"op":"select","ids":[r["current"]["review"]["id"]]}),
    )?;
    run(&mut api, json!({"op":"move","dx":20,"dy":40}))?;
    let xml = run(&mut api, json!({"op":"export_bpmn","id":id}))?;
    let src = xml["source"].as_str().ok_or("missing BPMN")?;
    assert!(src.contains(r#"<x:task name="custom"/>"#));
    assert!(src.contains("<di:waypoint "));
    spec["content"]["source"] = json!(src);
    let copy = run(&mut api, json!({"op":"project","spec":spec}))?;
    let exported = run(&mut api, json!({"op":"export_bpmn","id":copy["id"]}))?;
    assert_eq!(
        exported["source"]
            .as_str()
            .ok_or("missing BPMN")?
            .matches("<bpmndi:BPMNDiagram ")
            .count(),
        1
    );
    Ok(())
}

#[test]
fn mermaid_dag_uses_node_weights_and_rejects_cycles_before_mutation() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let mut spec = json!({"name":"Pipeline","content":{"kind":"mermaid","source":"flowchart LR\n A --> B --> D\n A --> C --> D","analyze":true,"durations":{"B":4.5}}});
    let r = run(&mut api, json!({"op":"project","spec":spec}))?;
    assert_eq!(r["schedule"]["duration"], 6.5);
    assert_eq!(r["schedule"]["tasks"]["C"]["slack"], 3.5);
    assert_eq!(r["schedule"]["tasks"]["B"]["critical"], true);
    spec["content"]["source"] = json!("flowchart LR\n A --> B --> A");
    assert!(run(&mut api, json!({"op":"project","id":r["id"],"spec":spec})).is_err());
    assert_eq!(r, run(&mut api, json!({"op":"get_project","id":r["id"]}))?);
    Ok(())
}

#[test]
fn merge_many_shapes_and_stickers_preserves_coverage_order_and_undo() -> TestResult<()> {
    for op in ["union", "subtract", "intersect", "exclude"] {
        let mut api = BoardApi::empty();
        let a = make(&mut api, "Rect", 100)?;
        let b = make(&mut api, "Sticky", 150)?;
        run(&mut api, json!({"op":"label","id":b,"text":"WIP"}))?;
        let c = make(&mut api, "Ellipse", 190)?;
        let d = make(&mut api, "Rect", 210)?;
        let before = snapshot(&mut api)?.elements();
        run(&mut api, json!({"op":"select","ids":[d,b,c,a]}))?;
        let reply = run(
            &mut api,
            json!({"op":"toolbar","command":{"CombineShapes":op}}),
        )?;
        assert_eq!(
            reply["selection"]
                .as_array()
                .ok_or("Selection missing")?
                .len(),
            1
        );
        let merged = snapshot(&mut api)?.elements();
        assert_eq!(merged.len(), 1);
        let shape = &merged[0];
        let covers = |x| shape.contains_shape_at(e6_scene::Point::new(x, 95.));
        assert_eq!(covers(120.), op != "intersect");
        assert_eq!(covers(170.), op == "union");
        assert_eq!(covers(200.), matches!(op, "union" | "exclude"));
        assert_eq!(covers(220.), matches!(op, "union" | "intersect"));
        assert_eq!(covers(345.), matches!(op, "union" | "exclude"));
        run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
        assert_eq!(snapshot(&mut api)?.elements(), before);
    }
    Ok(())
}

#[test]
fn group_rotates_about_a_draggable_shared_pivot_and_flips_across_world_axes() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let a = make(&mut api, "Rect", 100)?;
    let b = make(&mut api, "Ellipse", 300)?;
    run(&mut api, json!({"op":"select","ids":[a,b]}))?;
    run(&mut api, json!({"op":"toolbar","command":"Group"}))?;
    let read = json!({"op":"read"});
    let click = json!({"op":"pointer","events":[{"Release":{"at":{"x":270,"y":50}}}]});
    run(&mut api, click.clone())?;
    assert_eq!(
        run(&mut api, read.clone())?["selection_pivot"],
        json!({"x":270.,"y":95.})
    );
    run(
        &mut api,
        json!({"op":"pointer","events":[{"Press":{"at":{"x":270,"y":95}}},{"Move":{"at":{"x":250,"y":95}}},{"Release":{"at":{"x":250,"y":95}}}]}),
    )?;
    assert_eq!(run(&mut api, read.clone())?["selection_pivot"]["x"], 250.);
    run(
        &mut api,
        json!({"op":"pointer","events":[{"Press":{"at":{"x":440,"y":95}}},{"Move":{"at":{"x":360,"y":205}}},{"Release":{"at":{"x":250,"y":285}}}]}),
    )?;
    let elements = snapshot(&mut api)?.elements();
    for (shape, y) in elements.iter().zip([15., 215.]) {
        assert!((shape.bounds.center().x - 250.).abs() < 0.001);
        assert!((shape.bounds.center().y - y).abs() < 0.001);
        assert!((shape.rotation - std::f32::consts::FRAC_PI_2).abs() < 0.001);
    }
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert_eq!(snapshot(&mut api)?.elements()[0].bounds.min.x, 100.);
    run(&mut api, json!({"op":"toolbar","command":"FlipHorizontal"}))?;
    let first = snapshot(&mut api)?.elements()[0].clone();
    assert_eq!(first.bounds.min.x, 300.);
    assert!(first.diagram.flip_x);
    run(&mut api, json!({"op":"toolbar","command":"FlipVertical"}))?;
    let doc = snapshot(&mut api)?;
    assert!(
        doc.elements()
            .iter()
            .all(|e| e.diagram.flip_x && e.diagram.flip_y)
    );
    assert!(e6_render::export_svg(&doc.elements(), "")?.contains("scale(-1 -1)"));
    run(&mut api, click.clone())?;
    run(&mut api, click)?;
    assert!(run(&mut api, read)?["rotation_owner"].is_null());
    Ok(())
}

#[test]
fn merge_accepts_every_library_sticker_and_its_legacy_text_equivalent() -> TestResult<()> {
    for stamp in ["★", "♥", "✓", "!", "?"] {
        let mut api = BoardApi::empty();
        let ink = 0xff35a881_u32;
        run(
            &mut api,
            json!({"op":"toolbar","command":{"Panel":{"Insert":{"Stamp":[stamp,ink]}}}}),
        )?;
        let paper = snapshot(&mut api)?
            .elements()
            .into_iter()
            .next()
            .ok_or("Missing sticker")?;
        assert_eq!(paper.kind, e6_scene::ElementKind::Sticky);
        assert_eq!(paper.diagram.label_color, Some(ink));
        let legacy = run(
            &mut api,
            json!({"op":"create","kind":"Text","text":stamp,"fill":ink,"font_size":64,
            "bounds":{"min":{"x":200,"y":100},"max":{"x":280,"y":180}}}),
        )?["id"]
            .clone();
        run(&mut api, json!({"op":"select","ids":[paper.id,legacy]}))?;
        run(
            &mut api,
            json!({"op":"toolbar","command":{"CombineShapes":"union"}}),
        )?;
        let doc = snapshot(&mut api)?;
        let shapes = doc.elements();
        assert_eq!(shapes.len(), 1);
        let merged = shapes[0]
            .appearance
            .as_ref()
            .and_then(|a| a.compound.as_ref())
            .ok_or("Missing merged sticker")?;
        for operand in &merged.operands {
            let paint = operand.stamp.as_ref().ok_or("Missing sticker pixels")?;
            assert!(
                paint.runs.iter().any(|r| r.1 == ink.rotate_left(8)),
                "Missing {stamp} ink"
            );
        }
        run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
        run(
            &mut api,
            json!({"op":"toolbar","command":{"MergeShapes":"union"}}),
        )?;
        let shapes = snapshot(&mut api)?.elements();
        assert_eq!(shapes.len(), 1);
        assert!(!shapes[0].contours().is_empty());
        assert_eq!(shapes[0].text, stamp);
    }
    Ok(())
}

#[test]
fn merge_keeps_holes_and_splits_only_disconnected_regions() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let outer = make(&mut api, "Rect", 100)?;
    let inner=run(&mut api,json!({"op":"create","kind":"Rect","bounds":{"min":{"x":120,"y":70},"max":{"x":180,"y":120}}}))?["id"].clone();
    let toolbar = |command: Value| json!({"op":"toolbar","command":command});
    let select = |ids: Value| json!({"op":"select","ids":ids});
    let read = json!({"op":"read"});
    run(&mut api, select(json!([outer, inner])))?;
    let ring = run(&mut api, toolbar(json!({"MergeShapes":"subtract"})))?["selection"][0].clone();
    assert!(run(&mut api, toolbar(json!("SplitShapes"))).is_err());
    let island = make(&mut api, "Rect", 400)?;
    run(&mut api, select(json!([ring, island])))?;
    let merged = run(&mut api, toolbar(json!({"MergeShapes":"union"})))?["selection"][0].clone();
    let doc = snapshot(&mut api)?;
    let items = doc.elements();
    assert_eq!(items.len(), 1);
    let shape = &items[0];
    assert_eq!(shape.contours().len(), 2);
    assert_eq!(shape.contours().iter().map(Vec::len).sum::<usize>(), 3);
    for (x, inside) in [
        (110, true),
        (150, false),
        (210, true),
        (300, false),
        (450, true),
    ] {
        let hit = run(&mut api, json!({"op":"hit_test","at":{"x":x,"y":95}}))?;
        assert_eq!(hit["id"] == merged, inside, "x={x}");
    }
    let exported = run(&mut api, json!({"op":"export","format":"svg"}))?;
    let svg = exported["svg"].as_str().ok_or("Missing SVG")?;
    assert_eq!(svg.matches("fill-rule=\"evenodd\"").count(), 1);
    assert_eq!(svg.matches(" Z ").count(), 3);
    run(&mut api, toolbar(json!("Undo")))?;
    assert_eq!(
        run(&mut api, read.clone())?["selection"],
        json!([ring, island])
    );
    run(&mut api, toolbar(json!("Redo")))?;
    assert_eq!(run(&mut api, read.clone())?["selection"], json!([merged]));
    run(&mut api, toolbar(json!("FlipHorizontal")))?;
    run(&mut api, toolbar(json!({"Rotate":0.45})))?;
    let before = snapshot(&mut api)?.elements();
    let pieces = run(&mut api, toolbar(json!("SplitShapes")))?["selection"].clone();
    assert_eq!(pieces.as_array().ok_or("No pieces")?.len(), 2);
    let after = snapshot(&mut api)?.elements();
    assert!(after.iter().all(|e| e.contours().len() == 1));
    for x in (100..550).step_by(7) {
        for y in (-60..240).step_by(9) {
            let p = Point::new(x as f32 + 0.3, y as f32 + 0.2);
            assert_eq!(
                before[0].contains_shape_at(p),
                after.iter().any(|e| e.contains_shape_at(p)),
                "{p:?}"
            );
        }
    }
    run(&mut api, toolbar(json!("Undo")))?;
    assert_eq!(run(&mut api, read.clone())?["selection"], json!([merged]));
    run(&mut api, toolbar(json!("Redo")))?;
    assert_eq!(run(&mut api, read)?["selection"], pieces);
    Ok(())
}

#[test]
fn repeated_merges_erase_seams_and_select_as_one_group_member() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let mut shape = make(&mut api, "Rect", 10)?;
    for x in (110..=810).step_by(100) {
        let id = make(&mut api, "Rect", x)?;
        run(&mut api, json!({"op":"select","ids":[shape,id]}))?;
        shape = run(
            &mut api,
            json!({"op":"toolbar","command":{"MergeShapes":"union"}}),
        )?["selection"][0]
            .clone();
    }
    let items = snapshot(&mut api)?.elements();
    assert_eq!(items[0].contours()[0][0].len(), 4);
    let other = make(&mut api, "Sticky", 1050)?;
    run(&mut api, json!({"op":"select","ids":[shape,other]}))?;
    run(&mut api, json!({"op":"toolbar","command":"Group"}))?;
    run(&mut api, json!({"op":"select","ids":[shape]}))?;
    assert_eq!(
        run(&mut api, json!({"op":"read"}))?["selection"],
        json!([shape, other])
    );
    run(&mut api, json!({"op":"toolbar","command":"Delete"}))?;
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert_eq!(
        run(&mut api, json!({"op":"read"}))?["selection"],
        json!([shape, other])
    );
    Ok(())
}

#[test]
fn changing_alpha_keeps_each_selected_shapes_rgb() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let a = make(&mut api, "Rect", 10)?;
    let b = make(&mut api, "Ellipse", 200)?;
    for (id, c) in [(&a, 0xff123456u32), (&b, 0xffabcdefu32)] {
        run(
            &mut api,
            json!({"op":"style","id":id,"fill":c,"stroke":{"color":c,"width":3}}),
        )?;
    }
    run(&mut api, json!({"op":"select","ids":[a,b]}))?;
    for command in [
        json!({"FillAlpha":0}),
        json!({"LineAlpha":37}),
        json!({"FillAlpha":128}),
    ] {
        run(&mut api, json!({"op":"toolbar","command":command}))?;
    }
    let items = snapshot(&mut api)?.elements();
    assert_eq!(
        (items[0].color, items[0].stroke_color),
        (0x80123456, 0x25123456)
    );
    assert_eq!(
        (items[1].color, items[1].stroke_color),
        (0x80abcdef, 0x25abcdef)
    );
    Ok(())
}

#[test]
fn stopping_a_recording_frames_only_the_recorded_work() -> TestResult<()> {
    let mut api = BoardApi::empty();
    make(&mut api, "Rect", 150)?;
    run(&mut api, json!({"op":"macro","action":{"kind":"start"}}))?;
    let a = make(&mut api, "Rect", 100)?;
    let b = make(&mut api, "Sticky", 280)?;
    let result = run(&mut api, json!({"op":"macro","action":{"kind":"stop"}}))?;
    let frame: ElementId = serde_json::from_value(result["scene"].clone())?;
    let doc = snapshot(&mut api)?;
    assert_eq!(doc.frames().len(), 1);
    assert_eq!(json!(doc.frame_members(frame)), json!([a, b]));
    assert_eq!(
        run(&mut api, json!({"op":"macro","action":{"kind":"read"}}))?["scene"],
        result["scene"]
    );
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert!(snapshot(&mut api)?.frames().is_empty());
    Ok(())
}

#[test]
fn empty_merges_keep_one_editable_path_and_restore_the_inputs_on_undo() -> TestResult<()> {
    for (operation, x) in [("intersect", 400), ("subtract", 40), ("exclude", 40)] {
        let mut api = BoardApi::empty();
        let a = make(&mut api, "Rect", 40)?;
        let b = make(&mut api, "Rect", x)?;
        run(&mut api, json!({"op":"label","id":a,"text":"Original"}))?;
        run(&mut api, json!({"op":"select","ids":[a,b]}))?;
        let toolbar = |command: Value| json!({"op":"toolbar","command":command});
        let read = json!({"op":"read"});
        let before = run(&mut api, read.clone())?;
        let merged = run(&mut api, toolbar(json!({"MergeShapes":operation})))?["selection"].clone();
        let state = run(&mut api, read.clone())?;
        let empty = &state["elements"][0];
        assert_eq!(
            state["elements"].as_array().ok_or("Missing shapes")?.len(),
            1
        );
        assert_eq!(merged, json!([empty["id"]]));
        assert_eq!(empty["appearance"]["contours"], json!([]));
        assert_eq!(empty["bounds"]["min"]["x"], 40.);
        assert_eq!(empty["bounds"]["max"]["x"], (x + 140) as f64);
        assert!(run(&mut api, toolbar(json!("SplitShapes"))).is_err());
        run(&mut api, toolbar(json!("Undo")))?;
        let restored = run(&mut api, read.clone())?;
        assert_eq!(restored["elements"], before["elements"]);
        assert_eq!(restored["selection"], before["selection"]);
        run(&mut api, toolbar(json!("Redo")))?;
        assert_eq!(run(&mut api, read.clone())?["selection"], merged);
        run(&mut api, json!({"op":"move","dx":30,"dy":5}))?;
        let shapes = snapshot(&mut api)?.elements();
        let path = &shapes[0];
        assert_eq!(path.bounds.min, Point::new(70., 55.));
        assert!(path.is_compound() && path.contours().is_empty());
        assert_eq!(path.text, "Original");
        assert!(!path.paints_on_canvas());
        assert!(!path.contains_shape_at(path.bounds.center()));
        assert!(path.attachment_port(e6_scene::Side::North).is_none());
        let hit = run(&mut api, json!({"op":"hit_test","at":path.bounds.center()}))?;
        assert!(hit["id"].is_null());
        let exported = run(&mut api, json!({"op":"export","format":"svg"}))?;
        let svg = exported["svg"].as_str().ok_or("Missing SVG")?;
        assert!(
            !svg.contains("<rect") && !svg.contains("<path") && !svg.contains("<text"),
            "{svg}"
        );
        let other = make(&mut api, "Rect", 700)?;
        run(&mut api, json!({"op":"select","ids":[path.id,other]}))?;
        run(&mut api, toolbar(json!({"MergeShapes":"union"})))?;
        let visible = snapshot(&mut api)?.elements();
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].contours().len(), 1);
        assert_eq!(visible[0].bounds.min, Point::new(700., 50.));
    }
    Ok(())
}

#[test]
fn separate_shapes_turn_in_place_and_dragging_one_pivot_only_changes_that_shape() -> TestResult<()>
{
    let mut api = BoardApi::empty();
    let a = make(&mut api, "Rect", 100)?;
    let b = make(&mut api, "Ellipse", 300)?;
    run(&mut api, json!({"op":"select","ids":[a,b]}))?;
    run(
        &mut api,
        json!({"op":"pointer","events":[{"Release":{"at":{"x":270,"y":50}}}]}),
    )?;
    let read = json!({"op":"read"});
    let state = run(&mut api, read.clone())?;
    assert_eq!(state["selection_pivot"], Value::Null);
    assert_eq!(
        state["selection_pivots"],
        json!([{"id":a,"point":{"x":170.,"y":95.}},{"id":b,"point":{"x":370.,"y":95.}}])
    );
    run(
        &mut api,
        json!({"op":"pointer","events":[{"Press":{"at":{"x":370,"y":95}}},{"Release":{"at":{"x":300,"y":95}}}]}),
    )?;
    run(
        &mut api,
        json!({"op":"pointer","events":[{"Press":{"at":{"x":440,"y":95}}},{"Move":{"at":{"x":380,"y":205}}},{"Release":{"at":{"x":270,"y":265}}}]}),
    )?;
    let shapes = snapshot(&mut api)?.elements();
    for (e, (x, y)) in shapes.iter().zip([(170., 95.), (300., 165.)]) {
        assert!(
            (e.bounds.center().x - x).abs() < 0.001 && (e.bounds.center().y - y).abs() < 0.001,
            "{:?}",
            e.bounds
        );
        assert!((e.rotation - std::f32::consts::FRAC_PI_2).abs() < 0.001);
    }
    assert_eq!(shapes[0].diagram.pivot, None);
    assert_eq!(shapes[1].diagram.pivot, Some(Point::new(0., 0.5)));
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert_eq!(run(&mut api, read)?["selection"], json!([a, b]));
    let shapes = snapshot(&mut api)?.elements();
    assert!(shapes.iter().all(|e| e.rotation == 0.));
    assert_eq!(shapes[1].diagram.pivot, Some(Point::new(0., 0.5)));
    Ok(())
}

#[test]
fn rotating_a_group_alongside_a_merged_shape_uses_two_centers() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let a = make(&mut api, "Rect", 100)?;
    let b = make(&mut api, "Ellipse", 300)?;
    let c = make(&mut api, "Rect", 600)?;
    let d = make(&mut api, "Rect", 800)?;
    run(&mut api, json!({"op":"select","ids":[a,b]}))?;
    run(&mut api, json!({"op":"toolbar","command":"Group"}))?;
    run(&mut api, json!({"op":"select","ids":[c,d]}))?;
    let merged = run(
        &mut api,
        json!({"op":"toolbar","command":{"MergeShapes":"union"}}),
    )?["selection"][0]
        .clone();
    run(
        &mut api,
        json!({"op":"toolbar","command":{"Pivot":{"x":0.,"y":0.5}}}),
    )?;
    run(&mut api, json!({"op":"select","ids":[a,merged]}))?;
    run(
        &mut api,
        json!({"op":"toolbar","command":{"Rotate":std::f32::consts::FRAC_PI_2}}),
    )?;
    let shapes = snapshot(&mut api)?.elements();
    assert_eq!(shapes.len(), 3);
    for (e, (x, y)) in shapes.iter().zip([(270., -5.), (270., 195.), (600., 265.)]) {
        assert!(
            (e.bounds.center().x - x).abs() < 0.001 && (e.bounds.center().y - y).abs() < 0.001,
            "{:?}",
            e.bounds
        );
    }
    Ok(())
}

#[test]
fn layer_focus_and_alt_drag_treat_a_group_as_one_object() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let a = make(&mut api, "Rect", 100)?;
    let b = make(&mut api, "Rect", 300)?;
    let toolbar = |command: Value| json!({"op":"toolbar","command":command});
    run(&mut api, json!({"op":"select","ids":[a,b]}))?;
    run(&mut api, toolbar(json!("Group")))?;
    run(&mut api, json!({"op":"select","ids":[]}))?;
    run(&mut api, toolbar(json!({"Focus":b})))?;
    let read = json!({"op":"read"});
    assert_eq!(run(&mut api, read.clone())?["selection"], json!([a, b]));
    run(&mut api, toolbar(json!("RotationHandles")))?;
    assert_eq!(
        run(&mut api, read.clone())?["selection_pivot"],
        json!({"x":270.,"y":95.})
    );
    run(
        &mut api,
        json!({"op":"pointer","centered":true,"events":[
        {"Press":{"at":{"x":170,"y":95}}},{"Release":{"at":{"x":170,"y":395}}}]}),
    )?;
    let state = run(&mut api, read)?;
    let shapes = state["elements"].as_array().ok_or("Missing shapes")?;
    assert_eq!(shapes.len(), 4);
    assert_eq!(shapes[0]["group"], shapes[1]["group"]);
    assert_ne!(shapes[0]["group"], shapes[2]["group"]);
    assert!(shapes[2]["group"].is_string());
    assert_eq!(shapes[2]["group"], shapes[3]["group"]);
    assert_eq!(
        state["selection"],
        json!([shapes[2]["id"], shapes[3]["id"]])
    );
    for (e, y) in shapes.iter().zip([50., 50., 350., 350.]) {
        assert_eq!(e["bounds"]["min"]["y"], y);
    }
    Ok(())
}

#[test]
fn alignment_moves_each_group_pivot_with_its_members_and_requires_distinct_items() -> TestResult<()>
{
    let mut api = BoardApi::empty();
    let mut ids = Vec::new();
    let toolbar = |command: Value| json!({"op":"toolbar","command":command});
    let align = |mode: &str| toolbar(json!({"Align":mode}));
    for x in [100, 700] {
        let a = make(&mut api, "Rect", x)?;
        let b = make(&mut api, "Ellipse", x + 200)?;
        run(&mut api, json!({"op":"select","ids":[a,b]}))?;
        run(&mut api, toolbar(json!("Group")))?;
        assert!(run(&mut api, align("Left")).is_err());
        ids.extend([a, b]);
    }
    run(&mut api, json!({"op":"select","ids":ids}))?;
    assert!(run(&mut api, align("DistributeH")).is_err());
    let read = json!({"op":"read"});
    let original = run(&mut api, read.clone())?;
    run(&mut api, toolbar(json!("RotationHandles")))?;
    run(&mut api, toolbar(json!({"Pivot":{"x":0.,"y":0.5}})))?;
    run(&mut api, align("CenterH"))?;
    let result = run(&mut api, read.clone())?;
    for (i, x) in [400., 600., 400., 600.].iter().enumerate() {
        assert_eq!(result["elements"][i]["bounds"]["min"]["x"], *x);
    }
    for i in [0, 1] {
        assert_eq!(
            result["selection_pivots"][i]["point"],
            json!({"x":400.,"y":95.})
        );
    }
    run(&mut api, toolbar(json!("Undo")))?;
    assert_eq!(run(&mut api, read)?["elements"], original["elements"]);
    Ok(())
}

#[test]
fn equal_gaps_use_the_rotated_frame_and_keep_disjoint_paths_whole() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let first = make(&mut api, "Rect", 100)?;
    run(&mut api, json!({"op":"select","ids":[first]}))?;
    run(
        &mut api,
        json!({"op":"toolbar","command":{"Rotate":std::f32::consts::FRAC_PI_2}}),
    )?;
    let a = make(&mut api, "Rect", 270)?;
    let b = make(&mut api, "Rect", 460)?;
    run(&mut api, json!({"op":"select","ids":[a,b]}))?;
    let merged = run(
        &mut api,
        json!({"op":"toolbar","command":{"MergeShapes":"union"}}),
    )?["selection"][0]
        .clone();
    let last = make(&mut api, "Rect", 1000)?;
    run(&mut api, json!({"op":"select","ids":[first,merged,last]}))?;
    run(
        &mut api,
        json!({"op":"toolbar","command":{"Align":"EqualGapsH"}}),
    )?;
    let shapes = snapshot(&mut api)?.elements();
    assert_eq!(shapes.len(), 3);
    assert_eq!(shapes[1].contours().len(), 2);
    // The rotated first shape ends at 215 and the merged path spans 330.
    assert!((shapes[1].bounds.min.x - 442.5).abs() < 0.001);
    assert!((shapes[1].bounds.max.x - 772.5).abs() < 0.001);
    assert_eq!(shapes[2].bounds.min.x, 1000.);
    Ok(())
}

fn scene_code(api: &mut BoardApi, kind: &str, source: &str) -> TestResult<Value> {
    run(
        api,
        json!({"op":"macro","action":{"kind":kind,"source":source}}),
    )
}

#[test]
fn console_retains_objects_and_preflights_edits_before_touching_the_board() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let code = r##"// code runs on the shared command surface
let dot = ellipse(120, 180, 90, 90, "#154f91")
dot.move(50, -20).label("Hello").stroke("#fff000", 4)
repeat(3) { rect(20 + i * 120, 420, 40, 50) }
if (dot.x > 150) { print(dot.x) }"##;
    let check = scene_code(&mut api, "check", code)?;
    assert_eq!(check["ran"], false);
    assert!(snapshot(&mut api)?.elements().is_empty());
    let result = scene_code(&mut api, "eval", code)?;
    assert_eq!(result["output"], json!(["170.0"]));
    assert_eq!(snapshot(&mut api)?.elements().len(), 4);
    let change = scene_code(&mut api, "eval", "dot.rotate(15); print(dot.text)")?;
    assert_eq!(change["output"], json!(["Hello"]));
    let before = run(&mut api, json!({"op":"read"}))?;
    for bad in [
        "dot.move(30, 20); missing.fill(1)",
        "dot.move(1 / 0, 0)",
        "repeat(0) { print(123) }",
        "repeat(256) { repeat(256) {} }",
        r#"command("{\"op\":\"reset\"}")"#,
        "dot.move(40, 20); let bad = ",
    ] {
        assert!(scene_code(&mut api, "eval", bad).is_err(), "{bad}");
        assert_eq!(run(&mut api, json!({"op":"read"}))?, before);
    }
    run(
        &mut api,
        json!({"op":"macro","action":{"kind":"clear_console"}}),
    )?;
    assert!(scene_code(&mut api, "eval", "dot.x").is_err());
    assert_eq!(run(&mut api, json!({"op":"read"}))?, before);
    Ok(())
}

#[test]
fn recorded_scene_reconstructs_motion_rotation_width_and_fill_on_the_final_board() -> TestResult<()>
{
    let mut api = BoardApi::empty();
    let id = scene_code(
        &mut api,
        "eval",
        r##"let box = rect(100, 150, 100, 50, "#ff8800")"##,
    )?["value"]
        .clone();
    run(&mut api, json!({"op":"macro","action":{"kind":"start"}}))?;
    scene_code(
        &mut api,
        "eval",
        r##"box.move(300, 20).resize(180, 50).rotate(90).fill("#112233")"##,
    )?;
    let result = run(&mut api, json!({"op":"macro","action":{"kind":"stop"}}))?;
    assert_eq!(result["animation_attached"], true);
    let clip =
        e6_editor::animation::compile(result["animation"].as_str().ok_or("Missing animation")?)?;
    assert_eq!(clip.duration(), 1600);
    let doc = snapshot(&mut api)?;
    let elements = doc.elements();
    let frame = elements
        .iter()
        .find(|e| e.id == clip.frame)
        .ok_or("Missing frame")?;
    assert_eq!(frame.script, result["animation"]);
    assert!(frame.bounds.min.x < 100.);
    for (ms, x, y, w, angle, color) in [
        (0, 100., 150., 100., 0., 0xffff8800_u32),
        (200, 250., 160., 100., 0., 0xffff8800),
        (400, 400., 170., 100., 0., 0xffff8800),
        (800, 400., 170., 180., 0., 0xffff8800),
        (1200, 400., 170., 180., 90., 0xffff8800),
        (1600, 400., 170., 180., 90., 0xff112233),
    ] {
        let mut sample = elements.clone();
        clip.transform(ms, frame.bounds, &mut sample)?;
        let object = sample
            .iter()
            .find(|e| json!(e.id) == id)
            .ok_or("Missing object")?;
        assert!(
            (object.bounds.min.x - x).abs() < 0.001 && (object.bounds.min.y - y).abs() < 0.001,
            "{ms} {:?}",
            object.bounds
        );
        assert!(
            (object.bounds.size().width - w).abs() < 0.001
                && (object.bounds.size().height - 50.).abs() < 0.001
        );
        assert!((object.rotation.to_degrees() - angle).abs() < 0.001);
        assert_eq!(object.color, color);
    }
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert!(snapshot(&mut api)?.frames().is_empty());
    Ok(())
}

#[test]
fn scene_program_authors_a_clip_and_recording_keeps_existing_animation() -> TestResult<()> {
    let mut api = BoardApi::empty();
    scene_code(
        &mut api,
        "eval",
        r##"
let stage = frame(40, 50, 500, 300, "Motion")
let actor = rect(90, 100, 40, 60, "#315898")
let path = line(90, 200, 320, 200, "#ff00ff", 3)
stage.animate(actor, 100, 0, 90, 1200)
"##,
    )?;
    let first = snapshot(&mut api)?.frames()[0].script.clone();
    assert!(first.contains("at 1200 1 90 0.2 0 smooth"));
    run(&mut api, json!({"op":"macro","action":{"kind":"start"}}))?;
    scene_code(&mut api, "eval", "actor.move(45, 80)")?;
    let result = run(&mut api, json!({"op":"macro","action":{"kind":"stop"}}))?;
    assert_eq!(result["animation_attached"], false);
    assert!(
        result["animation"]
            .as_str()
            .is_some_and(|s| s.contains("at 400"))
    );
    assert_eq!(snapshot(&mut api)?.frames()[0].script, first);
    Ok(())
}

#[test]
fn scene_functions_reuse_board_bindings_without_leaking_parameters() -> TestResult<()> {
    let mut api = BoardApi::empty();
    scene_code(
        &mut api,
        "eval",
        r##"
let x = 45
function badge(x, caption) {
  let card = sticky(x, 200, 120, 100, caption, "#ffc234")
  return card.rotate(8)
}"##,
    )?;
    scene_code(
        &mut api,
        "eval",
        r#"repeat(3) { badge(160 * i, "Card " + i) }"#,
    )?;
    let elements = snapshot(&mut api)?.elements();
    assert_eq!(elements.len(), 3);
    assert_eq!(elements[2].text, "Card 2");
    assert_eq!(scene_code(&mut api, "eval", "x")?["value"], 45);
    assert!(scene_code(&mut api, "eval", "caption").is_err());
    assert!(scene_code(&mut api, "eval", "function bad() { return bad() } bad()").is_err());
    Ok(())
}

#[test]
fn recorded_timed_labels_and_outline_keep_literal_content_on_seek() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let id = scene_code(&mut api, "eval", "let a = rect(200, 200, 100, 100)")?["value"].clone();
    run(&mut api, json!({"op":"macro","action":{"kind":"start"}}))?;
    scene_code(
        &mut api,
        "eval",
        r##"a.label("note #1\n  two").stroke("#80112233", 7); select(a); flipX()"##,
    )?;
    let result = run(&mut api, json!({"op":"macro","action":{"kind":"stop"}}))?;
    let clip =
        e6_editor::animation::compile(result["animation"].as_str().ok_or("Missing motion")?)?;
    let doc = snapshot(&mut api)?;
    let stage = doc.frames()[0].bounds;
    for ms in [1200, 0, 400, 800] {
        let mut sample = doc.elements();
        clip.transform(ms, stage, &mut sample)?;
        let item = sample
            .iter()
            .find(|e| json!(e.id) == id)
            .ok_or("Missing actor")?;
        assert_eq!(item.text, if ms == 0 { "" } else { "note #1\n  two" });
        assert_eq!(item.diagram.flip_x, ms >= 1200);
        assert_eq!(item.stroke_color == 0x80112233, ms >= 800);
    }
    Ok(())
}

#[test]
fn procedural_scenes_round_trip_and_reject_invalid_grammars_before_insertion() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let recipes = run(&mut api, json!({"op":"plant_presets"}))?;
    let list = recipes["recipes"]
        .as_array()
        .ok_or("Missing plant recipes")?;
    assert!(list.len() >= 20);
    let mut bad = list[0].clone();
    bad["rules"] = json!("start=F]");
    assert!(run(&mut api, json!({"op":"create_plant","recipe":bad})).is_err());
    assert!(snapshot(&mut api)?.elements().is_empty());
    let plant = run(&mut api, json!({"op":"create_plant","recipe":list[0]}))?;
    let stage = plant["id"].as_u64().ok_or("Missing growth frame")?;
    let saved = snapshot(&mut api)?.elements();
    let frame = saved
        .iter()
        .find(|e| e.id.raw() == stage)
        .ok_or("Growth frame lost")?;
    e6_editor::animation::compile(&frame.script)?.check(Some(frame.id), &saved)?;
    assert!(frame.script.contains("grow "));
    assert!(saved.iter().any(|e| !e.contours().is_empty()));
    run(&mut api, json!({"op":"toolbar","command":"Undo"}))?;
    assert!(snapshot(&mut api)?.elements().is_empty());
    let fractal = run(&mut api, json!({"op":"create_mandelbrot"}))?;
    let script = run(&mut api, json!({"op":"get_script","id":fractal["id"]}))?;
    assert!(
        script["script"]
            .as_str()
            .is_some_and(|s| s.contains("mandelbrot("))
    );
    Ok(())
}

#[test]
fn merge_keeps_thin_cubic_ink_as_vector_geometry() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(
        &mut api,
        json!({"op":"macro","action":{"kind":"eval","source":r##"let p = bezier(0,1000,0,0,1000,0,1000,1000,"#4466ff",2)
let q = rect(1200,100,100,100)
select(p,q)
merge("union")"##}}),
    )?;
    let items = snapshot(&mut api)?.elements();
    assert_eq!(items.len(), 1);
    let shape = &items[0];
    assert_eq!(shape.contours().len(), 2);
    assert!((shape.bounds.min.x + 1.).abs() < 0.1);
    assert!((shape.bounds.max.y - 1001.).abs() < 0.1);
    assert!(shape.contours().iter().flatten().any(|ring| {
        ring.windows(2)
            .any(|p| p[0].x != p[1].x && p[0].y != p[1].y)
    }));
    for (y, hit) in [(250, true), (253, false)] {
        let reply = run(&mut api, json!({"op":"hit_test","at":{"x":500,"y":y}}))?;
        assert_eq!(!reply["id"].is_null(), hit);
    }
    for (style, mark) in [
        ("Solid", "<path"),
        ("Hatch", "stroke-width=\"1.3\""),
        ("Shade", "Gradient"),
    ] {
        run(
            &mut api,
            json!({"op":"style","id":shape.id,"fill_style":style}),
        )?;
        let exported = run(&mut api, json!({"op":"export","format":"svg"}))?;
        let svg = exported["svg"].as_str().ok_or("Missing SVG")?;
        assert!(svg.contains("fill-rule=\"evenodd\""));
        assert!(!svg.contains("<image"));
        assert!(svg.contains(mark), "{style}");
    }
    Ok(())
}

#[test]
fn emoji_ink_fits_selection_and_survives_merge_and_snapshot() -> TestResult<()> {
    let mut api = BoardApi::empty();
    run(
        &mut api,
        json!({"op":"toolbar","command":{"Panel":{"Insert":{"Emoji":"🚀"}}}}),
    )?;
    let items = snapshot(&mut api)?.elements();
    let e = items.first().ok_or("missing rocket")?;
    let points = e
        .contours()
        .iter()
        .flatten()
        .flatten()
        .map(|p| e.contour_point(*p))
        .collect::<Vec<_>>();
    assert_eq!(e6_scene::Aabb::from_points(&points), Some(e.bounds));
    let rect = make(&mut api, "Rect", 900)?;
    run(&mut api, json!({"op":"select","ids":[e.id,rect]}))?;
    run(
        &mut api,
        json!({"op":"toolbar","command":{"MergeShapes":"union"}}),
    )?;
    let svg = run(&mut api, json!({"op":"export","format":"svg"}))?;
    let text = svg["svg"].as_str().ok_or("missing svg")?;
    assert!(text.contains("evenodd") && !text.contains("<image"));
    Ok(())
}

#[test]
fn full_source_keeps_slide_order_and_excludes_other_presentations() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let a = run(
        &mut api,
        json!({"op":"insert_template","template":"LinkedAnimation"}),
    )?;
    let b = run(
        &mut api,
        json!({"op":"insert_template","template":"Mandelbrot","present":true}),
    )?;
    let route = run(&mut api, json!({"op":"get_source"}))?;
    let listing = route["slides"].as_array().ok_or("Missing fractal slide")?;
    assert_eq!(listing.len(), 1);
    assert!(
        listing[0]["source"]
            .as_str()
            .ok_or("No shader")?
            .contains("mandelbrot(")
    );
    let deck = run(&mut api, json!({"op":"get_source","id":a["frames"][1]}))?;
    let slides = deck["slides"].as_array().ok_or("Missing slides")?;
    assert_eq!(slides.len(), 3);
    for (i, s) in slides.iter().enumerate() {
        let saved = run(&mut api, json!({"op":"get_script","id":a["frames"][i]}))?;
        let source = s["source"].as_str().ok_or("No source")?;
        assert!(source.contains(saved["script"].as_str().ok_or("No script")?));
        assert!(source.contains("\"kind\": \"rect\""));
        assert!(!source.contains("mandelbrot("));
    }
    run(
        &mut api,
        json!({"op":"toolbar","command":{"ViewSource":b["frames"][0]}}),
    )?;
    assert_eq!(
        run(&mut api, json!({"op":"read"}))?["authoring"]["source_sections"],
        1
    );
    Ok(())
}

#[test]
fn workspace_navigator_keeps_all_decks_and_distinguishes_shader_owners() -> TestResult<()> {
    let mut api = BoardApi::empty();
    let a = run(
        &mut api,
        json!({"op":"insert_template","template":"LinkedAnimation"}),
    )?;
    let b = run(
        &mut api,
        json!({"op":"insert_template","template":"Mandelbrot","present":true}),
    )?;
    let listing = run(&mut api, json!({"op":"get_workspace_source"}))?;
    let rows = listing["entries"].as_array().ok_or("Missing entries")?;
    for id in a["frames"]
        .as_array()
        .ok_or("Missing slides")?
        .iter()
        .chain(b["frames"].as_array().ok_or("Missing fractal")?)
    {
        assert!(
            rows.iter()
                .any(|e| e["attachment"]["kind"] == "Scene" && e["attachment"]["owner"] == *id)
        );
    }
    let fractal = rows
        .iter()
        .find(|e| e["attachment"]["kind"] == "Shader" && e["attachment"]["owner"] == b["frames"][0])
        .ok_or("Missing shader")?;
    assert_ne!(
        fractal["attachment"]["owner"],
        fractal["attachment"]["target"]
    );
    assert!(
        fractal["source"]
            .as_str()
            .ok_or("Missing source")?
            .contains("fn mandelbrot(")
    );
    assert!(
        fractal["attachment"]["gpu"]
            .as_str()
            .ok_or("Missing GPU program")?
            .contains("@fragment")
    );
    Ok(())
}
