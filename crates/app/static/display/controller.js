// The picker runs in the sender's document so opening a window or invoking
// the browser's device chooser happens directly inside a trusted click.
(() => {
    "use strict";
    const dialog = document.createElement("dialog");
    dialog.id = "projection";
    dialog.setAttribute("aria-labelledby", "projection-title");
    dialog.innerHTML = `
      <header>
        <h2 id="projection-title">Project to a display</h2>
        <button id="dismiss" aria-label="Close" title="Close">
          <svg viewBox="0 0 24 24"><path d="M6 6l12 12M6 18L18 6"/></svg>
        </button>
      </header>
      <p id="scope"></p>
      <p role="status" hidden></p>
      <div id="outputs">
        <button id="device">
          <svg viewBox="0 0 24 24"><path d="M2 8V4h20v15h-8M2 11a9 9 0 0 1 9 9M2 15a5 5 0 0 1 5 5M2 19h1v1H2z"/></svg>
          <span><b>TV or projector</b><small>Choose a display in your browser</small></span>
        </button>
        <button id="window">
          <svg viewBox="0 0 24 24"><rect x="2" y="4" width="20" height="13" rx="2"/><path d="M12 17v4M7 21h10M11 12l5-5m-4 0h4v4"/></svg>
          <span><b>Audience window</b><small>Move it to another screen and press F</small></span>
        </button>
        <p>For Chromecast, open the audience window and use Chrome’s Cast menu in that window.</p>
      </div>
      <div id="live" hidden>
        <button id="stop">Stop projecting</button>
      </div>`;
    document.body.append(dialog);
    const get = selector => dialog.querySelector(selector);
    const note = get("[role=status]");
    const receiver = new URL("display/receiver.html", document.baseURI);
    let session = null;
    let sessionId = 0;
    let slidesOnly = false;
    const chunkSize = 32 * 1024;
    function update(message = "") {
        get("#outputs").hidden = !!session;
        get("#live").hidden = !session;
        get("#scope").textContent = session
            ? (session.connected ? (session.popup ? "Projecting to the audience window." : "Projecting to a display.") : "Connecting to the display…")
            : (slidesOnly ? "Share the slides and captions. Projection ends when you leave the presentation."
                          : "Share the board as you pan, draw and present. Your tools and menus stay private.");
        note.hidden = !message;
        note.textContent = message;
        get("#device").disabled = typeof PresentationRequest !== "function";
        if (get("#device").disabled) {
            get("#device small").textContent = "Device picker unavailable in this browser";
        }
    }
    function choose(presenting, dark) {
        if (!session) slidesOnly = presenting;
        dialog.classList.toggle("dark", dark);
        update();
        dialog.showModal();
        (session ? get("#stop") : get("#window")).focus();
    }
    function stop() {
        const old = session;
        session = null;
        dialog.close();
        if (!old) return;
        clearTimeout(old.timeout);
        clearInterval(old.poll);
        old.clock?.terminate();
        if (old.popup && !old.popup.closed) old.popup.close();
        if (old.link && ["connecting", "connected"].includes(old.link.state)) old.link.terminate();
    }
    function failed(message) {
        stop();
        update(message);
        dialog.showModal();
    }
    function watchdog(s, message) {
        clearTimeout(s.timeout);
        s.timeout = setTimeout(() => {
            if (session === s) failed(message);
        }, 12000);
    }
    let tick;
    function syncClock() {
        const s = session;
        if (!s?.connected) return;
        if (!document.hidden) {
            s.clock?.terminate();
            s.clock = null;
            s.next = 0;
            return;
        }
        if (s.clock) return;
        try {
            const clock = new Worker(new URL("clock.js", receiver));
            s.clock = clock;
            clock.onerror = () => {
                if (session === s && s.clock === clock) failed("Cannot run background playback.");
            };
            clock.onmessage = () => {
                if (session !== s || s.clock !== clock || !document.hidden) return;
                try {
                    tick();
                    if (session === s) clock.postMessage(1000 / (s.popup ? 30 : 20));
                } catch (e) { failed("Background playback stopped. " + e.message); }
            };
        } catch (e) { failed("Cannot start background playback. " + e.message); }
    }
    document.addEventListener("visibilitychange", syncClock);
    function connected(s) {
        clearTimeout(s.timeout);
        s.connected = true;
        dialog.close();
        syncClock();
    }
    function begin() {
        session = { id: ++sessionId, connected: false, waiting: false, next: 0, slow: 0, fast: 0, quality: 0 };
        update();
        return session;
    }
    function openWindow() {
        const s = begin();
        try {
            s.popup = window.open(receiver.href + "#window", "_blank", "popup,width=1120,height=700");
            if (!s.popup) throw new Error("Allow pop-ups for this site and try again.");
            watchdog(s, "The audience window did not finish loading.");
            s.poll = setInterval(() => {
                if (session === s && s.popup.closed) stop();
            }, 400);
        } catch (e) { failed(e.message); }
    }
    window.addEventListener("message", event => {
        const s = session;
        if (!s?.popup || event.origin !== location.origin || event.source !== s.popup) return;
        if (event.data === "display-ready" && !s.connected) {
            s.output = s.popup.document.querySelector("canvas");
            s.caption = s.popup.document.querySelector("figcaption");
            s.context = s.output.getContext("2d", {alpha:false});
            if (!s.context) return failed("The audience window cannot draw this board.");
            connected(s);
        }
        if (event.data === "display-closed") stop();
    });

    async function openDevice() {
        const s = begin();
        try {
            const link = await new PresentationRequest(receiver.href).start();
            if (s !== session) {
                link.terminate();
                return;
            }
            s.link = link;
            watchdog(s, "No response from this display. Try the audience window.");
            link.onclose = link.onterminate = () => {
                if (session === s) failed("The display disconnected.");
            };
            // Only acknowledge the next frame after the receiver has drawn
            // this one. This bounds queue size even on a slow wireless link.
            link.onmessage = ({ data }) => {
                if (session !== s) return;
                if (data === "ready") {
                    if (!s.connected) connected(s);
                } else if (data === "painted" && s.waiting) {
                    clearTimeout(s.timeout);
                    painted(s);
                } else failed("The display could not show the board.");
            };
            const hello = () => {
                if (session !== s) return;
                try { link.send("start"); }
                catch (e) { failed("Cannot start projection. " + e.message); }
            };
            if (link.state === "connected") hello();
            else link.onconnect = hello;
        } catch (e) {
            if (session !== s) return;
            if (e.name === "AbortError" || e.name === "NotAllowedError") {
                failed("Display selection was cancelled or blocked. Choose a display to try again.");
            } else if (e.name === "NotFoundError") {
                failed("No compatible display found. Try the audience window.");
            } else failed("Cannot connect to this display. " + e.message);
        }
    }
    function painted(s) {
        s.waiting = false;
        const cost = performance.now() - s.started;
        const period = 1000 / (s.popup ? 30 : 20);
        s.slow = cost > period * 1.25 ? s.slow + 1 : 0;
        s.fast = cost < period * 0.65 ? s.fast + 1 : 0;
        if (s.slow >= 3 || s.fast >= 45) {
            s.quality = Math.min(3, Math.max(0, s.quality + (s.slow ? 1 : -1)));
            s.slow = s.fast = 0;
        }
    }

    function ready(presenting) {
        const s = session;
        if (!s) return 0;
        if ((slidesOnly && !presenting) || s.popup?.closed) {
            stop();
            return 0;
        }
        const now = performance.now();
        if (!s.connected || s.waiting) return 0;
        // The worker already paces hidden tabs. A second limiter there
        // drops every other frame when a worker timer fires slightly early.
        if (!s.clock && now + 1 < s.next) return 0;
        const period = 1000 / (s.popup ? 30 : 20);
        s.next = s.next && now - s.next < period ? s.next + period : now + period;
        s.started = now;
        return s.id;
    }

    async function publish(svg, caption) {
        const s = session;
        if (!s || (s.svg === svg && s.text === caption)) return;
        s.waiting = true;
        watchdog(s, "Could not render the projected image.");
        s.svg = svg;
        s.text = caption;
        // An SVG in image mode cannot execute document content. Only the
        // resulting pixels and the current caption go to the receiver.
        const limit = (s.popup ? [2560, 1600, 1280, 960] : [1920, 1440, 1080, 800])[s.quality];
        // Downsample before decoding. Preserve the SVG viewBox and aspect.
        const source = svg.replace(/^(<svg [^>]*?)width="([0-9.]+)" height="([0-9.]+)"/,
            (match, head, width, height) => {
                const scale = limit / Math.max(width, height);
                return scale >= 1 ? match : head + 'width="' + Math.max(1, Math.round(width * scale)) +
                    '" height="' + Math.max(1, Math.round(height * scale)) + '"';
            }).replace("<svg ", '<svg font-family="system-ui, sans-serif" ');
        const url = URL.createObjectURL(new Blob([source], {type:"image/svg+xml"}));
        try {
            const frame = new Image();
            frame.src = url;
            await frame.decode();
            if (s !== session) return;
            const edge = Math.max(frame.width, frame.height);
            const scale = Math.min(1, limit / edge);
            const width = Math.max(1, Math.round(frame.width * scale));
            const height = Math.max(1, Math.round(frame.height * scale));
            if (!s.output) {
                s.output = document.createElement("canvas");
                s.context = s.output.getContext("2d", {alpha:false});
                if (!s.context) throw new Error("Cannot draw the projected image.");
            }
            if (s.output.width !== width || s.output.height !== height) {
                s.output.width = width;
                s.output.height = height;
            }
            s.context.drawImage(frame, 0, 0, width, height);
            if (s.popup) {
                clearTimeout(s.timeout);
                if (s.caption.textContent !== caption) s.caption.textContent = caption;
                painted(s);
            } else {
                const jpeg = await new Promise(resolve => s.output.toBlob(resolve, "image/jpeg", 0.9 - s.quality * 0.06));
                if (!jpeg) throw new Error("Cannot encode this frame.");
                const bytes = await jpeg.arrayBuffer();
                if (s !== session) return;
                watchdog(s, "The display stopped responding.");
                s.link.send(JSON.stringify({caption, size:bytes.byteLength}));
                for (let i = 0; i < bytes.byteLength; i += chunkSize) {
                    s.link.send(bytes.slice(i, i + chunkSize));
                }
            }
        } catch (e) {
            if (s === session) failed("Projection stopped. " + e.message);
        } finally { URL.revokeObjectURL(url); }
    }
    get("#device").onclick = openDevice;
    get("#window").onclick = openWindow;
    get("#dismiss").onclick = () => dialog.close();
    get("#stop").onclick = stop;
    for (const type of ["keydown","keyup","pointerdown","pointerup","wheel"]) {
        dialog.addEventListener(type, event => event.stopPropagation());
    }
    dialog.onclose = () => document.getElementById("e6paint_canvas").focus();
    window.addEventListener("pagehide", stop);
    window.e6Projection = {
        setClock(callback) { tick = callback; },
        choose, stop, active: () => !!session, ready, publish, failed,
        state: () => !session ? (dialog.open ? "choosing" : "off")
            : !session.connected ? "connecting" : session.popup ? "window" : "device",
    };
})();
