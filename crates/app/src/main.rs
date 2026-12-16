//! e6paint entry points: a native window, and the web canvas built by trunk.

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();

    let args: Vec<_> = std::env::args().skip(1).collect();
    let inbox = if args.is_empty() {
        None
    } else if args == ["--api"] {
        Some(e6_app::server::listen()?)
    } else {
        return Ok(e6_app::server::cli(&args)?);
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([480.0, 320.0]),
        ..Default::default()
    };
    eframe::run_native(
        "e6paint",
        options,
        Box::new(move |cc| {
            let mut app = e6_app::E6App::new(cc)?;
            if let Some(inbox) = inbox {
                app.listen(inbox);
            }
            Ok(Box::new(app))
        }),
    )?;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;

    console_error_panic_hook::set_once();
    eframe::WebLogger::init(log::LevelFilter::Info).ok();

    let web_options = eframe::WebOptions::default();
    wasm_bindgen_futures::spawn_local(async move {
        let canvas = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.get_element_by_id("e6paint_canvas"))
            .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok());
        let Some(canvas) = canvas else {
            log::error!("canvas #e6paint_canvas not found in the document");
            return;
        };
        let runner = eframe::WebRunner::new();
        if let Err(err) = runner
            .start(
                canvas,
                web_options,
                Box::new(|cc| {
                    let app = e6_app::E6App::new(cc)?;
                    Ok(Box::new(app))
                }),
            )
            .await
        {
            log::error!("failed to start eframe: {err:?}");
        } else {
            e6_app::E6App::install_projection_clock(runner);
        }
    });
}
