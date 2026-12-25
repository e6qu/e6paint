//! Exercise the real board reducer. The expected decisions live outside this
//! probe so changing a production branch cannot regenerate its own oracle.
use e6_app::BoardApi;
use serde_json::{Value, json};

fn send(api: &mut BoardApi, request: Value) -> Result<Value, String> {
    api.execute(serde_json::from_value(request).map_err(|e| e.to_string())?)
}
fn toolbar(api: &mut BoardApi, command: Value) -> Result<Value, String> {
    send(api, json!({"op":"toolbar","command":command}))
}
fn apply(api: &mut BoardApi, event: &str) -> Result<(), String> {
    match event {
        "Merge" | "Intersect" => {
            let op = if event == "Merge" {
                "union"
            } else {
                "intersect"
            };
            toolbar(api, json!({"MergeShapes":op}))?;
        }
        "Split" => {
            toolbar(api, json!("SplitShapes"))?;
        }
        "Turn" => {
            toolbar(api, json!({"Rotate":std::f32::consts::FRAC_PI_2}))?;
        }
        "Stretch" | "Constrain" => {
            send(
                api,
                json!({"op":"pointer","shift":event=="Constrain","events":[
                    {"Press":{"at":{"x":400,"y":200}}},{"Release":{"at":{"x":700,"y":200}}}
                ]}),
            )?;
        }
        "Group" | "Ungroup" | "Undo" => {
            toolbar(api, json!(event))?;
        }
        _ => return Err(format!("Unknown event {event}")),
    }
    Ok(())
}

fn observe(mode: &str, event: &str) -> Result<(), String> {
    let mut api = BoardApi::empty();
    let mut ids = Vec::new();
    for x in [100, 300] {
        let created = send(
            &mut api,
            json!({"op":"create","kind":"Rect","bounds":{"min":{"x":x,"y":100},"max":{"x":x+100,"y":200}}}),
        )?;
        ids.push(created["id"].clone());
    }
    let select = |ids: &[Value]| json!({"op":"select","ids":ids});
    // A quarter-turned square exposes any unconditional aspect lock on
    // mixed-angle selections without changing the initial handle locations.
    if matches!(event, "Stretch" | "Constrain") && matches!(mode, "Separate" | "Grouped") {
        send(&mut api, select(&ids[..1]))?;
        apply(&mut api, "Turn")?;
    }
    if event == "Turn" {
        send(&mut api, select(&ids[1..]))?;
        toolbar(&mut api, json!({"Pivot":{"x":0.0,"y":0.5}}))?;
    }
    send(&mut api, select(&ids))?;
    let before = send(&mut api, json!({"op":"read"}))?;
    match mode {
        "Grouped" => apply(&mut api, "Group")?,
        "Joined" => apply(&mut api, "Merge")?,
        "Blank" => apply(&mut api, "Intersect")?,
        "Separate" => {}
        _ => return Err("Unknown fixture".into()),
    }
    apply(&mut api, event)?;
    let result = send(&mut api, json!({"op":"read"}))?;
    let es = result["elements"].as_array().ok_or("Missing objects")?;
    let selected = result["selection"].as_array().ok_or("Missing selection")?;
    if selected.len() != es.len() || !es.iter().all(|e| selected.contains(&e["id"])) {
        return Err(format!("{mode}/{event} lost selection"));
    }
    let state = match es.as_slice() {
        [a, b] if a["group"].is_null() && b["group"].is_null() => "Separate",
        [a, b] if a["group"].is_string() && a["group"] == b["group"] => "Grouped",
        [e] => match e["appearance"]["contours"].as_array().map(Vec::len) {
            Some(0) => "Blank",
            Some(2) => "Joined",
            _ => return Err("Unexpected contour count".into()),
        },
        _ => return Err("Unexpected membership".into()),
    };
    let close = |a: f64, b: f64| (a - b).abs() < 0.001;
    let mut boxes = Vec::new();
    for (index, e) in es.iter().enumerate() {
        let get =
            |end: &str, axis: &str| e["bounds"][end][axis].as_f64().ok_or("Missing coordinate");
        let (x, y) = (get("min", "x")?, get("min", "y")?);
        let (w, h) = (get("max", "x")? - x, get("max", "y")? - y);
        let angle = e["rotation"].as_f64().ok_or("Missing angle")?;
        let already_turned = matches!(event, "Stretch" | "Constrain")
            && matches!(mode, "Separate" | "Grouped")
            && index == 0;
        let expected = if event == "Turn" || already_turned {
            std::f64::consts::FRAC_PI_2
        } else {
            0.
        };
        if !close(angle, expected) {
            return Err(format!("{mode}/{event} angle {angle}, expected {expected}"));
        }
        // Fixtures use only zero and quarter turns.
        let (w, h) = if close(angle, 0.) { (w, h) } else { (h, w) };
        boxes.push((
            x + (get("max", "x")? - x) / 2.,
            y + (get("max", "y")? - y) / 2.,
            w,
            h,
        ));
    }
    let shape = |i: usize, x, y, w, h| {
        boxes
            .get(i)
            .is_some_and(|&(a, b, c, d)| close(a, x) && close(b, y) && close(c, w) && close(d, h))
    };
    let effect = match event {
        "Undo"
            if before["selection"] == result["selection"]
                && before["elements"] == result["elements"] =>
        {
            "Restored"
        }
        "Turn" if shape(0, 150., 150., 100., 100.) && shape(1, 300., 200., 100., 100.) => {
            "OwnCenters"
        }
        "Turn" if shape(0, 250., 50., 100., 100.) && shape(1, 250., 250., 100., 100.) => {
            "GroupCenter"
        }
        "Turn" if shape(0, 250., 150., 100., 300.) => "OneCenter",
        "Stretch" | "Constrain"
            if shape(0, 400., 150., 600., 100.)
                || (shape(0, 200., 150., 200., 100.) && shape(1, 600., 150., 200., 100.)) =>
        {
            "Wider"
        }
        "Stretch" | "Constrain"
            if shape(0, 400., 200., 600., 200.)
                || (shape(0, 200., 200., 200., 200.) && shape(1, 600., 200., 200., 200.)) =>
        {
            "Proportional"
        }
        "Group"
            if state == "Grouped"
                && shape(0, 150., 150., 100., 100.)
                && shape(1, 350., 150., 100., 100.) =>
        {
            "OneGroup"
        }
        "Split" | "Ungroup"
            if shape(0, 150., 150., 100., 100.) && shape(1, 350., 150., 100., 100.) =>
        {
            "TwoObjects"
        }
        "Merge" if state == "Joined" && shape(0, 250., 150., 300., 100.) => "TwoRegions",
        "Intersect" if state == "Blank" && shape(0, 250., 150., 300., 100.) => "NoInk",
        _ => {
            return Err(format!(
                "{mode}/{event} unexpected {state} geometry {boxes:?}"
            ));
        }
    };
    println!("{mode}\t{event}\t{state}\t{effect}");
    Ok(())
}

fn main() -> Result<(), String> {
    if std::env::args().nth(1).as_deref() == Some("layout") {
        return layout();
    }
    for mode in ["Separate", "Grouped", "Joined", "Blank"] {
        for event in ["Turn", "Stretch", "Constrain"] {
            observe(mode, event)?;
        }
        if mode != "Separate" {
            observe(mode, "Undo")?;
        }
    }
    for event in ["Group", "Merge", "Intersect"] {
        observe("Separate", event)?;
    }
    observe("Grouped", "Ungroup")?;
    observe("Joined", "Split")
}

fn layout() -> Result<(), String> {
    for mode in [
        "Left",
        "CenterH",
        "Right",
        "DistributeH",
        "EqualGapsH",
        "Top",
        "CenterV",
        "Bottom",
        "DistributeV",
        "EqualGapsV",
    ] {
        let mut api = BoardApi::empty();
        let mut ids = Vec::new();
        // Keep layer order distinct from spatial order.
        for (start, width) in [(100, 30), (10, 20), (310, 80), (70, 40)] {
            let end = start + width;
            let created = send(
                &mut api,
                json!({"op":"create","kind":"Rect",
                "bounds":{"min":{"x":start,"y":start},"max":{"x":end,"y":end}}}),
            )?;
            ids.push(created["id"].clone());
        }
        send(&mut api, json!({"op":"select","ids":ids}))?;
        let read = json!({"op":"read"});
        let before = send(&mut api, read.clone())?;
        let command = json!({"Align":mode});
        toolbar(&mut api, command.clone())?;
        let after = send(&mut api, read.clone())?;
        let (axis, fixed) = if matches!(mode, "Left" | "Right") || mode.ends_with('H') {
            ("x", "y")
        } else {
            ("y", "x")
        };
        let mut starts = Vec::new();
        for i in [1, 3, 0, 2] {
            let prev = &before["elements"][i];
            let next = &after["elements"][i];
            let b = &next["bounds"];
            let old = &prev["bounds"];
            let start = b["min"][axis].as_f64().ok_or("Missing coordinate")?;
            let end = b["max"][axis].as_f64().ok_or("Missing extent")?;
            let width = old["max"][axis].as_f64().ok_or("Missing extent")?
                - old["min"][axis].as_f64().ok_or("Missing start")?;
            if prev["id"] != next["id"]
                || b["min"][fixed] != old["min"][fixed]
                || b["max"][fixed] != old["max"][fixed]
                || end - start != width
            {
                return Err(format!("{mode} changed size, order or the other axis"));
            }
            starts.push(start.to_string());
        }
        toolbar(&mut api, command)?;
        let repeat = send(&mut api, read.clone())?;
        if after["elements"] != repeat["elements"] || after["selection"] != before["selection"] {
            return Err(format!(
                "{mode} changed selection or repeated layout drifted"
            ));
        }
        toolbar(&mut api, json!("Undo"))?;
        let undone = send(&mut api, read)?;
        if undone["elements"] != before["elements"] || undone["selection"] != before["selection"] {
            return Err(format!("{mode} did not undo as one edit"));
        }
        println!("{mode}\t{}", starts.join("\t"));
    }
    Ok(())
}
