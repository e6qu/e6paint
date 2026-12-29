// A guest link selects a separate document for the lifetime of this editor.
// Changing the capability must never redirect an in-flight save to a new board.
(() => {
    const prefix = () => /^#guest(?:\/[^/]*)?(?=\/|$)/.exec(location.hash)?.[0] ?? "";
    const scope = prefix();
    const id = scope.slice("#guest/".length);
    const valid = value => /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(value);
    const hosted = window.e6paintDeployment?.guest === true;
    const endpoint = "/api/v1/guest";
    const rev = "e6paint-board-revision";
    const home = new URL(location.pathname, location.origin).href;
    let revision;
    let pending = false;
    let failed = false;
    const status = text => { document.getElementById("guest-status").textContent = text; };
    const warn = error => {
        status(error.message);
        const dialog = document.getElementById("guest-options");
        if (!dialog.open) dialog.showModal();
    };
    addEventListener("hashchange", () => { if (prefix() !== scope) location.reload(); });
    window.e6GuestScope = scope;
    if (!scope) return;

    async function remote(method, bytes) {
        const creating = method === "POST";
        const headers = creating ? {"content-type": "application/json"} :
            method === "PUT" ? {"content-type": "application/octet-stream", [rev]: String(revision)} : {};
        const response = await fetch(creating ? endpoint : endpoint + "/" + id, {
            method, headers, body: creating ? "{}" : bytes,
            credentials: "omit", redirect: "error", cache: "no-store", signal: AbortSignal.timeout(20000)
        });
        if (!response.ok) {
            const error = response.headers.get("content-type")?.includes("application/json") && (await response.json()).error;
            throw new Error(error || "Guest storage request failed (HTTP " + response.status + ").");
        }
        if (creating) return (await response.json()).id;
        if (method === "DELETE") return;
        const next = Number(response.headers.get(rev));
        if (!Number.isSafeInteger(next) || next < 1) throw new Error("Missing guest revision.");
        const snapshot = method === "GET" ? new Uint8Array(await response.arrayBuffer()) : null;
        if (snapshot && !snapshot.length) throw new Error("Empty guest snapshot.");
        revision = next;
        return snapshot;
    }

    // One IndexedDB transaction serializes admission and revision checks across tabs.
    // The touched index counts active boards without reading their snapshots.
    function local(method, bytes) {
        return new Promise((resolve, reject) => {
            const request = indexedDB.open("e6paint-guests", 1);
            request.onerror = () => reject(request.error);
            request.onupgradeneeded = () => request.result.createObjectStore("boards").createIndex("touched", "touched");
            request.onsuccess = () => {
                const db = request.result;
                const tx = db.transaction("boards", "readwrite");
                const boards = tx.objectStore("boards");
                let result, problem, next;
                tx.onabort = () => reject(problem || tx.error);
                tx.oncomplete = () => {
                    if (next !== undefined) revision = next;
                    resolve(result);
                };
                db.close();
                const stop = message => { problem = new Error(message); tx.abort(); };
                const creating = method === "POST";
                const now = Date.now();
                const cutoff = now - 900000;
                const total = boards.count();
                const active = boards.index("touched").count(IDBKeyRange.lowerBound(cutoff, true));
                const read = boards.get(id);
                read.onsuccess = () => {
                    const row = read.result;
                    if (!creating && !row) return stop("This local guest board is unavailable in this browser.");
                    if (method === "DELETE") { boards.delete(id); return; }
                    if (creating && total.result >= 100) return stop("All 100 local boards are saved. Delete one to free a slot.");
                    if ((creating || row.touched <= cutoff) && active.result >= 10)
                        return stop("All 10 local sessions are active. Try again after 15 minutes of inactivity.");
                    if (creating) {
                        result = crypto.randomUUID();
                        boards.add({touched: now, revision: 0, bytes: null}, result);
                        return;
                    }
                    if (method === "PUT") {
                        if (row.revision !== revision) return stop("This board changed in another tab. Export your edits before reloading.");
                        row.bytes = bytes;
                        row.revision++;
                    } else {
                        if (!row.bytes && row.revision !== 0) return stop("Missing saved guest snapshot.");
                        result = row.bytes ?? new Uint8Array();
                    }
                    next = row.revision;
                    row.touched = now;
                    boards.put(row, id);
                };
            };
        });
    }

    const store = hosted ? remote : local;
    window.e6GuestLoad = async () => {
        if (!id) return new Uint8Array();
        try {
            if (!valid(id) || location.search) throw new Error("Invalid guest link. Open the original guest URL.");
            return await store("GET");
        } catch (error) {
            failed = true;
            warn(error);
            throw error;
        }
    };
    window.e6GuestSave = async bytes => {
        if (revision === undefined || !id) throw new Error("Open a guest board before saving.");
        pending = true;
        try {
            await store("PUT", bytes);
            failed = false;
            status("Saved · revision " + revision);
        } catch (error) {
            failed = true;
            warn(error);
            throw error;
        } finally { pending = false; }
    };
    addEventListener("beforeunload", event => {
        if (pending || failed && revision !== undefined) {
            event.preventDefault();
            event.returnValue = true;
        }
    });
    addEventListener("DOMContentLoaded", () => {
        const control = document.getElementById("guest-control");
        const dialog = document.getElementById("guest-options");
        const start = document.getElementById("guest-start");
        const open = document.getElementById("guest-open");
        const link = home + "#guest/" + id;
        const mcp = location.origin + endpoint + "/" + id + "/mcp";
        control.hidden = false;
        control.onclick = () => dialog.showModal();
        document.getElementById("guest-info").textContent = hosted
            ? "Anyone with your private link can read, change or delete this board. Keep it to return on another device."
            : "Saved only in this browser. Bookmark the link to return here. For another device, export a board file.";
        document.getElementById("guest-exit").href = home;
        if (id && valid(id)) {
            open.hidden = false;
            document.getElementById("guest-close").onclick = () => dialog.close();
            function copy(name, text) {
                document.getElementById(name).onclick = async () => {
                    try { await navigator.clipboard.writeText(text); status("Copied. Keep this link private."); }
                    catch (error) { warn(error); }
                };
            }
            copy("guest-link", link);
            if (hosted) {
                document.getElementById("guest-agent").hidden = false;
                copy("guest-mcp", mcp);
                copy("guest-codex", "codex mcp add e6paint-guest --url " + mcp);
            }
            document.getElementById("guest-delete").onclick = async () => {
                if (pending || !confirm("Permanently delete this guest board and invalidate its links?")) return;
                try {
                    await store("DELETE");
                    failed = false;
                    location.replace(home);
                } catch (error) { warn(error); }
            };
        } else {
            dialog.oncancel = event => event.preventDefault();
            dialog.showModal();
        }
        start.onclick = async () => {
            start.disabled = true;
            try {
                const uuid = await store("POST");
                if (!valid(uuid)) throw new Error("Invalid guest ID returned by storage.");
                location.href = home + "#guest/" + uuid;
            } catch (error) { warn(error); start.disabled = false; }
        };
    });
})();
