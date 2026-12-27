(() => {
    const enabled = window.e6paintDeployment?.account === true;
    const boardPath = "/api/account/board";
    const revisionHeader = "e6paint-board-revision";
    const subjectHeader = "e6paint-account-subject";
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
    let ready = false;
    let sessionKnown = !enabled;

    window.e6paintHostedAccount = () => enabled;
    window.e6paintCanUseMultiplayer = () => !enabled || user !== null;
    window.e6paintTakeAccountSave = () => {
        const requested = pending;
        pending = false;
        return requested;
    };

    function render() {
        const panel = document.getElementById("account");
        if (!ready || !panel) return;
        panel.hidden = !enabled || !sessionKnown;
        document.getElementById("account-login").hidden = user !== null;
        const name = document.getElementById("account-user");
        name.textContent = user?.username ?? "";
        if (user) name.setAttribute("data-shauth-user", user.username);
        else name.removeAttribute("data-shauth-user");
        document.getElementById("account-menu").hidden = user === null;
        document.getElementById("account-save").disabled = busy || revision === null;
        document.getElementById("account-download").disabled = busy || revision === null || revision === 0;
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
                if (user) message = "Your session ended. Sign in to use your account board.";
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
            const response = await request(boardPath, { method: "HEAD", signal, headers: { [subjectHeader]: user.subject } });
            if (generation !== check) return;
            if (!response.ok) throw new Error("Could not check your saved board.");
            const next = response.status === 204 ? 0 : responseRevision(response);
            if (next !== revision) {
                message = next > 0
                    ? "A saved board is available. Download it from your account menu. Your canvas is unchanged."
                    : "";
                revision = next;
            }
        } catch (error) {
            if (generation !== check) return;
            revision = null;
            message = error.message || "Account storage is temporarily unavailable.";
        }
        render();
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
        if (!enabled) return;
        ready = true;
        const login = document.getElementById("account-login");
        login.addEventListener("click", () => {
            const current = (location.pathname === "/auth/signed-out" ? "/" : location.pathname) + location.search + location.hash;
            login.href = `/auth/login?return_to=${encodeURIComponent(current)}`;
        });
        document.getElementById("account-save").addEventListener("click", () => {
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
        document.getElementById("account-menu").addEventListener("toggle", event => {
            if (event.target.open) refresh();
        });
        // The menu starts a session check just before the user can submit
        // Sign out. Discard its result even if the response was already queued.
        document.querySelector("#account-menu form").addEventListener("submit", () => {
            generation++;
            sessionChecks.abort();
        });
        window.addEventListener("pageshow", event => {
            if (event.persisted && sessionChecks.signal.aborted) {
                sessionChecks = new AbortController();
                refresh();
            }
        });
        window.addEventListener("focus", refresh);
        setInterval(refresh, 15000);
        render();
    }, { once: true });
})();
