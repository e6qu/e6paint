(() => {
    const enabled = !window.e6GuestScope && window.e6paintDeployment?.account === true;
    const boardPath = "/api/account/board";
    const revisionHeader = "e6paint-board-revision";
    const subjectHeader = "e6paint-account-subject";
    const sessionEnded = "Your session ended. Sign in to use your account board.";
    let user = null;
    let revision = null;
    let pending = false;
    let busy = false;
    let message = "";
    let refreshPromise;
    let sessionChecks = new AbortController();
    // A response from a check that predates a save or download must not
    // change the subject or the revision approved for that operation.
    let generation = 0;
    let profile = false;
    let ready = false;
    let sessionKnown = !enabled;

    window.e6paintHostedAccount = () => enabled;
    window.e6paintCanUseMultiplayer = () => !window.e6GuestScope && (!enabled || user !== null);
    window.e6paintTakeAccountSave = () => {
        const requested = pending;
        pending = false;
        return requested;
    };

    let presence = true;
    let adminData;
    let adminRequest = 0;
    const field = id => document.getElementById(id);
    function clearAdmin() {
        adminRequest++;
        adminData = null;
        field("admin-results").replaceChildren();
        field("admin-status").textContent = "";
    }
    function displayAdmin() {
        if (!adminData) return;
        const results = field("admin-results");
        results.replaceChildren();
        const query = field("admin-query").value.trim().toLowerCase();
        const active = field("admin-active").checked;
        for (const [heading, rows] of [["Users", adminData.users], ["Workspaces", adminData.workspaces]]) {
            const hits = rows.filter(row => (!active || row.active) &&
                [row.name, row.kind, row.owner, row.subject].some(value => value?.toLowerCase().includes(query)));
            const title = document.createElement("h3");
            title.textContent = heading + " · " + rows.filter(row => row.active).length + " active / " + rows.length;
            results.append(title);
            if (!hits.length) results.append("No matching " + heading.toLowerCase() + ".");
            for (const row of hits) {
                const item = document.createElement("div");
                item.className = "admin-row";
                const name = document.createElement("strong");
                name.textContent = row.name || row.subject;
                const badge = document.createElement("span");
                badge.textContent = row.active ? "Active" : "Inactive";
                badge.className = row.active ? "active" : "";
                const detail = document.createElement("small");
                const when = row.last_seen ? new Date(row.last_seen * 1000).toLocaleString() : "No recorded activity";
                detail.textContent = [row.kind, row.owner, row.name && row.subject,
                    row.kind === "room" && row.connections + " connected",
                    row.revision != null && "Revision " + row.revision, when].filter(Boolean).join(" · ");
                item.append(name, badge, detail);
                results.append(item);
            }
        }
        field("admin-status").textContent = "Updated " + new Date(adminData.observed_at * 1000).toLocaleTimeString() +
            (adminData.guests_reported ? "" : " · Guest activity unavailable");
    }
    async function refreshAdmin() {
        if (!profile || !field("admin-view").open || user?.role !== "admin") return;
        const current = ++adminRequest;
        const subject = user.subject;
        if (!adminData) field("admin-status").textContent = "Loading activity…";
        try {
            const response = await request("/api/account/admin", {
                signal: sessionChecks.signal, headers: { [subjectHeader]: subject },
            });
            if (!response.ok) throw new Error("Cannot read administration data. Check your Shauth session.");
            const data = await response.json();
            if (current !== adminRequest || subject !== user?.subject || user.role !== "admin") return;
            adminData = data;
            displayAdmin();
        } catch (error) {
            if (current !== adminRequest) return;
            clearAdmin();
            field("admin-status").textContent = error.message;
        }
    }

    function render() {
        const panel = document.getElementById("account");
        if (!ready || !panel) return;
        panel.hidden = !enabled || !sessionKnown;
        document.getElementById("account-login").hidden = user !== null;
        const identity = document.getElementById("account-user");
        const menu = document.getElementById("account-menu");
        if (user) identity.setAttribute("data-shauth-user", user.username);
        else identity.removeAttribute("data-shauth-user");
        menu.hidden = user === null;
        if (profile) {
            document.getElementById("account-loading").hidden = sessionKnown;
            const admin = field("admin-view");
            admin.hidden = user?.role !== "admin";
            if (admin.hidden || admin.dataset.subject !== user.subject) {
                clearAdmin();
                admin.open = false;
                field("admin-query").value = "";
            }
            admin.dataset.subject = user?.subject ?? "";
            identity.textContent = user?.username ?? "";
            document.getElementById("account-email").textContent = user?.email ?? "";
            document.getElementById("account-role").textContent = user?.role ? `Shauth · ${user.role}` : "Shauth";
            document.getElementById("account-revision").textContent = revision === null
                ? (message ? "Board status unavailable." : "Checking for a saved board…")
                : revision === 0 ? "Save a board from the account menu in the editor."
                : `Revision ${revision} · Open the downloaded .e6p file in the editor.`;
        } else {
            if (!user) menu.open = false;
            identity.title = user ? `Account · ${user.username}` : "";
            identity.setAttribute("aria-label", identity.title);
            document.getElementById("account-name").textContent = user?.username ?? "";
            document.getElementById("account-save").disabled = busy || revision === null;
            const notice = document.getElementById("login-status");
            notice.textContent = user ? "" : message;
            notice.hidden = !notice.textContent;
        }
        document.getElementById("account-download").disabled = busy || !revision;
        const status = document.getElementById("account-status");
        status.textContent = message;
        status.hidden = !message;
    }

    function request(path, options = {}) {
        const timeout = AbortSignal.timeout(options.method === "PUT" ? 20000 : 4000);
        const signal = options.signal ? AbortSignal.any([options.signal, timeout]) : timeout;
        return fetch(path, { ...options, credentials: "same-origin", cache: "no-store", redirect: "error", signal });
    }

    function responseRevision(response) {
        const value = response.headers.get(revisionHeader);
        if (!value || !/^[1-9][0-9]*$/.test(value) || !Number.isSafeInteger(Number(value))) {
            throw new Error("Account storage returned an invalid board revision.");
        }
        return Number(value);
    }

    async function readSession() {
        const check = generation;
        const { signal } = sessionChecks;
        try {
            const response = await request("/auth/session", { signal });
            if (generation !== check) return;
            if (response.status === 401) {
                message = user || message === sessionEnded ? sessionEnded : "";
                user = null;
                revision = null;
                return;
            }
            if (!response.ok) throw new Error("Sign-in is temporarily unavailable.");
            const session = await response.json();
            if (generation !== check) return;
            if (!session.subject || !session.username) throw new Error("Could not read the signed-in account.");
            if (user?.subject !== session.subject) {
                revision = null;
                message = "";
            }
            user = session;
        } catch (error) {
            if (generation !== check) return;
            user = null;
            revision = null;
            message = error.message || "Sign-in is temporarily unavailable.";
            return;
        } finally {
            sessionKnown = true;
            render();
        }
        try {
            const active = presence;
            presence = false;
            const response = await request(boardPath, { method: "HEAD", signal, headers: {
                [subjectHeader]: user.subject, "E6Paint-Presence": active ? "active" : "idle",
            } });
            if (generation !== check) return;
            if (!response.ok) throw new Error("Could not check your saved board.");
            const next = response.status === 204 ? 0 : responseRevision(response);
            if (next !== revision) {
                message = next > 0 && !profile
                    ? "A saved board is available. Your canvas is unchanged."
                    : "";
                revision = next;
            }
        } catch (error) {
            if (generation !== check) return;
            revision = null;
            message = error.message || "Account storage is temporarily unavailable.";
        }
        render();
        await refreshAdmin();
    }

    function refresh() {
        if (busy || sessionChecks.signal.aborted) return;
        refreshPromise ??= readSession().finally(() => { refreshPromise = undefined; });
        return refreshPromise;
    }

    const initialSession = enabled ? refresh() : Promise.resolve();
    window.e6paintAccountReady = () => initialSession;
    window.e6paintAccountSaveError = text => {
        busy = false;
        message = text;
        render();
    };
    window.e6paintSaveAccountBoard = async snapshot => {
        try {
            if (!user || revision === null) throw new Error("Sign in again before saving to your account.");
            const response = await request(boardPath, {
                method: "PUT",
                headers: { "content-type": "application/octet-stream", [revisionHeader]: String(revision), [subjectHeader]: user.subject },
                body: snapshot.slice(),
            });
            if (response.status === 409) {
                const problem = await response.json();
                throw new Error(problem.error || "The saved board changed. Reload the editor and try again.");
            }
            if (response.status === 413) throw new Error("This board exceeds the 16 MiB account limit. Save a board file instead.");
            if (!response.ok) throw new Error("Could not save your account board. Check your connection and sign-in.");
            revision = responseRevision(response);
            message = "Board saved to your account.";
        } catch (error) {
            message = error.message || "Could not save your account board.";
        } finally {
            busy = false;
            render();
        }
    };

    document.addEventListener("DOMContentLoaded", () => {
        profile = document.body.id === "profile";
        if (!enabled) {
            if (profile) document.getElementById("account-loading").textContent =
                "This editor saves boards locally. Shauth accounts are unavailable here.";
            return;
        }
        ready = true;
        for (const event of ["pointerdown", "keydown", "wheel"]) {
            document.addEventListener(event, () => { presence = true; }, { passive: true });
        }
        if (profile) {
            field("admin-view").addEventListener("toggle", () => {
                if (field("admin-view").open) refreshAdmin();
                else clearAdmin();
            });
            field("admin-active").addEventListener("change", displayAdmin);
            field("admin-query").addEventListener("input", displayAdmin);
            field("admin-refresh").addEventListener("click", refresh);
            window.addEventListener("pagehide", clearAdmin);
        }
        const login = document.getElementById("account-login");
        function updateLogin() {
            const path = location.pathname === "/auth/signed-out" ? "/" : location.pathname;
            const current = profile ? "/me" : path + location.search + location.hash;
            login.href = `/auth/login?return_to=${encodeURIComponent(current)}`;
        }
        updateLogin();
        login.addEventListener("click", updateLogin);
        document.getElementById("account-save")?.addEventListener("click", () => {
            if (revision > 0 && !window.confirm("Replace the board saved to your account?")) return;
            generation++;
            pending = true;
            busy = true;
            message = "Saving to your account…";
            render();
        });
        document.getElementById("account-download").addEventListener("click", async () => {
            generation++;
            busy = true;
            render();
            try {
                if (!user) throw new Error("Sign in again before downloading your account board.");
                const response = await request(boardPath, { headers: { [subjectHeader]: user.subject } });
                if (!response.ok) throw new Error("Could not download your saved board.");
                const version = responseRevision(response);
                const url = URL.createObjectURL(await response.blob());
                const link = document.createElement("a");
                link.href = url;
                link.download = "e6paint-account-board.e6p";
                link.click();
                setTimeout(() => URL.revokeObjectURL(url), 1000);
                revision = version;
                message = "Board downloaded. Choose Open board in the editor to use it.";
            } catch (error) {
                message = error.message || "Could not download your saved board.";
            } finally {
                busy = false;
                render();
            }
        });
        if (!profile) {
            const menu = document.getElementById("account-menu");
            menu.addEventListener("toggle", () => {
                if (menu.open) refresh();
            });
            document.addEventListener("pointerdown", event => {
                if (!menu.contains(event.target)) menu.open = false;
            }, true);
            document.addEventListener("focusin", event => {
                if (!menu.open || menu.contains(event.target)) return;
                // eframe inserts and focuses its text input beside the canvas
                // during startup, even if an account action already has focus.
                if (!document.getElementById("startup").hidden && event.target.matches("#e6paint_canvas + input")) {
                    const previous = menu.contains(event.relatedTarget) ? event.relatedTarget : document.getElementById("account-user");
                    previous.focus({ preventScroll: true });
                    return;
                }
                menu.open = false;
            });
            document.addEventListener("keydown", event => {
                if (event.key !== "Escape" || !menu.open) return;
                event.preventDefault();
                event.stopPropagation();
                menu.open = false;
                document.getElementById("account-user").focus();
            }, true);
        }
        // The menu starts a session check just before the user can submit
        // Sign out. Discard its result even if the response was already queued.
        document.querySelector("#account-menu form").addEventListener("submit", () => {
            generation++;
            sessionChecks.abort();
            if (profile) clearAdmin();
        });
        window.addEventListener("pageshow", event => {
            if (!event.persisted) return;
            if (sessionChecks.signal.aborted) sessionChecks = new AbortController();
            refresh();
        });
        window.addEventListener("focus", refresh);
        setInterval(refresh, 15000);
        render();
    }, { once: true });
})();
