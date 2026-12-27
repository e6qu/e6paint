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

    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = e6paintStarted)]
        fn started(error: Option<&str>);
        #[wasm_bindgen(js_namespace = window, js_name = e6paintAccountReady)]
        fn account_ready() -> js_sys::Promise;
    }

    console_error_panic_hook::set_once();
    if let Err(error) = eframe::WebLogger::init(log::LevelFilter::Info) {
        started(Some(&format!("Could not start logging. {error}")));
        return;
    }

    let web_options = eframe::WebOptions {
        renderer: eframe::Renderer::Glow,
        webgl_context_option: eframe::WebGlContextOption::WebGl2,
        ..Default::default()
    };
    wasm_bindgen_futures::spawn_local(async move {
        wasm_bindgen_futures::spawn_local(async {
            let font = load_emoji()
                .await
                .map_err(|e| format!("Could not load emoji: {e:?}"));
            if let Err(message) = e6_ui::emoji::install(font) {
                log::error!("{message}");
            }
        });
        if let Err(error) = wasm_bindgen_futures::JsFuture::from(account_ready()).await {
            log::error!("Could not check the signed-in account: {error:?}");
        }
        let canvas = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.get_element_by_id("e6paint_canvas"))
            .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok());
        let Some(canvas) = canvas else {
            started(Some("The editor canvas is missing. Reload the page."));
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
            started(Some(
                "Could not start the editor. Check that WebGL 2 and hardware acceleration are available.",
            ));
        } else {
            e6_app::E6App::install_projection_clock(runner);
            started(None);
        }
    });
}

#[cfg(target_arch = "wasm32")]
async fn load_emoji() -> Result<Vec<u8>, wasm_bindgen::JsValue> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;
    let window = web_sys::window().ok_or("Missing window")?;
    let response = JsFuture::from(window.fetch_with_str("fonts/Emoji.ttf"))
        .await?
        .dyn_into::<web_sys::Response>()?;
    if !response.ok() {
        return Err(response.status().into());
    }
    let bytes = JsFuture::from(response.array_buffer()?).await?;
    Ok(js_sys::Uint8Array::new(&bytes).to_vec())
}
