// Display-only document. No editor, local board storage, or room credentials.
"use strict";
const screenCanvas = document.querySelector("canvas");
const caption = document.querySelector("figcaption");
const notice = document.getElementById("notice");
const expand = document.getElementById("expand");
function clearDisplay(message) {
    screenCanvas.width = 1;
    caption.textContent = "";
    notice.textContent = message;
}
function audienceWindow() {
    const parentWindow = window.opener;
    if (!parentWindow) return clearDisplay("Open an audience window from e6paint.");
    notice.textContent = "";
    parentWindow.postMessage("display-ready", location.origin);
    window.addEventListener("pagehide", () => parentWindow.postMessage("display-closed", location.origin));
    let idle;
    function reveal() {
        clearTimeout(idle);
        expand.hidden = false;
        document.body.style.cursor = "";
        idle = setTimeout(() => {
            expand.hidden = true;
            document.body.style.cursor = "none";
        }, 2200);
    }
    async function fullscreen() {
        try {
            if (document.fullscreenElement) await document.exitFullscreen();
            else await document.documentElement.requestFullscreen();
            notice.textContent = "";
        } catch (e) { notice.textContent = "Cannot enter full screen. " + e.message; }
    }
    window.addEventListener("pointermove", reveal);
    window.addEventListener("pointerdown", reveal);
    window.addEventListener("keydown", event => {
        if (event.key.toLowerCase() === "f" && !event.repeat && !event.ctrlKey && !event.metaKey) fullscreen();
    });
    screenCanvas.ondblclick = fullscreen;
    expand.onclick = fullscreen;
    reveal();
}

async function device() {
    const receiver = navigator.presentation?.receiver;
    if (!receiver) return clearDisplay("Choose a display from the e6paint website.");
    const list = await receiver.connectionList;
    const link = list.connections[0] || await new Promise(resolve => {
        list.addEventListener("connectionavailable", e => resolve(e.connection), {once:true});
    });
    link.binaryType = "arraybuffer";
    const context = screenCanvas.getContext("2d", {alpha:false});
    if (!context) throw new Error("Cannot draw the projected image.");
    let packet = null;
    // The connection can complete before either document attaches its handlers.
    // Announce readiness as well as answering the controller's initial greeting.
    const announce = () => link.send("ready");
    let closed = false;
    link.onclose = link.onterminate = () => {
        closed = true;
        clearDisplay("Projection ended");
    };
    link.onmessage = async ({data}) => {
        try {
            if (data === "start") return link.send("ready");
            if (typeof data === "string") {
                const {caption, size} = JSON.parse(data);
                if (packet || typeof caption !== "string" || !Number.isSafeInteger(size) ||
                    size <= 0 || size > 16 * 1024 * 1024) throw new Error("Invalid frame header");
                packet = {caption, remaining:size, chunks:[]};
                return;
            }
            if (!packet || !(data instanceof ArrayBuffer) || !data.byteLength || data.byteLength > packet.remaining)
                throw new Error("Invalid frame data");
            packet.chunks.push(data);
            packet.remaining -= data.byteLength;
            if (packet.remaining) return;
            const {caption: nextCaption, chunks} = packet;
            packet = null;
            const frame = await createImageBitmap(new Blob(chunks, {type:"image/jpeg"}));
            try {
                if (closed) return;
                if (screenCanvas.width !== frame.width || screenCanvas.height !== frame.height) {
                    screenCanvas.width = frame.width;
                    screenCanvas.height = frame.height;
                }
                context.drawImage(frame, 0, 0);
                if (notice.textContent) notice.textContent = "";
                if (caption.textContent !== nextCaption) caption.textContent = nextCaption;
                link.send("painted");
            } finally { frame.close(); }
        } catch (e) {
            clearDisplay("Cannot show this frame. " + e.message);
            if (!closed) link.send("error");
        }
    };
    if (link.state === "connected") announce();
    else link.onconnect = announce;
}

if (location.hash === "#window") audienceWindow();
else device().catch(e => clearDisplay("Cannot connect. " + e.message));
