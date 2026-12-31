// Receives {svg, scale} for PNG captures or {artwork: {format, pages, scale}}
// for exports. Built by the trunk pre-build hook
// (render_worker.js + render_worker_bg.wasm land in static/worker/).
importScripts('./render_worker.js');

let ready = false;
const queue = [];

const handle = (job) => {
  try {
    if (job.artwork) {
      const {format, pages, scale} = job.artwork;
      const gif = job.artwork.options?.gif;
      const bytes = wasm_bindgen.render_artwork(format, pages, gif?.width ?? scale,
        gif?.duration_ms ?? 0, gif?.interval_ms ?? 0, gif?.repeat ?? false);
      self.postMessage({ bytes }, [bytes.buffer]);
      return;
    }
    const png = wasm_bindgen.rasterize_svg_png(job.svg, job.scale);
    self.postMessage({ png }, [png.buffer]);
  } catch (err) {
    self.postMessage({ error: String(err) });
  }
};

wasm_bindgen({ module_or_path: './render_worker_bg.wasm' })
  .then(() => {
    ready = true;
    for (const job of queue.splice(0)) {
      handle(job);
    }
  })
  .catch((err) => {
    self.postMessage({ error: 'worker init failed: ' + err });
  });

self.onmessage = (event) => {
  if (ready) {
    handle(event.data);
  } else {
    // Jobs arriving before the wasm finishes initializing.
    queue.push(event.data);
  }
};
