//! The canvas application: document, camera, tool gestures, and per-frame painting.
//! Global tabs preserve each view while the document and its history stay shared.
//! The command boundary also drives project regeneration and macro recording and replay.

#[cfg(target_arch = "wasm32")]
use std::sync::atomic::{AtomicBool, Ordering};
use std::{
    borrow::Cow,
    sync::{Arc, Mutex},
};
use web_time::{Duration, Instant};

#[cfg(target_arch = "wasm32")]
use e6_collab::session::{Action as SessionAction, Event as SessionEvent, Phase, transition};
#[cfg(target_arch = "wasm32")]
use e6_collab::{
    self, Backoff, ClientIdentity, RoomPerson, RoomRole, SendThrottle, frame, presence_json,
};
use e6_doc::{BoardDoc, ElementSpec};
use e6_editor::{Selection, Tool, gesture, resize};
#[cfg(not(target_arch = "wasm32"))]
use e6_render::build_display_list_themed;
use e6_scene::paint::DEFAULT_INK as INK;
use e6_scene::{
    Aabb, Camera, Element, ElementId, ElementKind, MAX_ZOOM, MIN_ZOOM, Point, Size, welcome_board,
};
use e6_scene::{Anchor, Form, Route, Side, Tip};
#[cfg(target_arch = "wasm32")]
use e6_ui::WebRenderer as Renderer;
use e6_ui::{
    BoardView, CanvasViewport, Chrome, DrawerTab, HudAvailability, HudCommand, HudState,
    draw_canvas_text,
};
#[cfg(not(target_arch = "wasm32"))]
use vello::Scene;
#[cfg(target_arch = "wasm32")]
mod account;
mod animation;
mod api;
mod appearance;
mod artwork;
mod authoring;
mod capture;
mod decks;
mod files;
#[cfg(target_arch = "wasm32")]
mod links;
mod macros;
#[cfg(target_arch = "wasm32")]
mod multiplayer;
mod preferences;
mod projection;
mod projects;
mod source;
mod story;
mod tabs;
mod templates;
mod tutorial;
mod work;
pub use api::{
    BoardCommand, ExportFormat, ExportScope, Navigation, PresentationEditor, ProjectionAction,
    Target,
};
pub use capture::ScreenshotScope;

#[cfg(not(target_arch = "wasm32"))]
use crate::gfx::{FrameJob, Gfx, VelloCallback};
use crate::storage::{self, recovery};

/// Exponential-moving-average weight for the frame-time readout.
const FRAME_EMA_WEIGHT: f32 = 0.1;

/// Camera tween duration for present-mode transitions.
const PRESENT_TWEEN: Duration = Duration::from_millis(760);

/// Relay HTTP base when the page carries no `?relay=` override (local dev).
#[cfg(target_arch = "wasm32")]
const RELAY_HTTP_BASE: &str = "http://127.0.0.1:8480";

/// A remote participant's cursor.
#[derive(Debug, Clone)]
#[cfg(target_arch = "wasm32")]
struct RemoteCursor {
    peer: String,
    name: String,
    color: u32,
    at: Point,
    seen: Instant,
}

#[cfg(target_arch = "wasm32")]
#[derive(serde::Deserialize)]
struct Welcome {
    read_only: bool,
    #[serde(default)]
    ordered_updates: bool,
    #[serde(default)]
    commit_acks: bool,
    role: Option<RoomRole>,
    peer: Option<String>,
    share: Option<multiplayer::ShareLinks>,
    owner_name: Option<String>,
}

#[cfg(target_arch = "wasm32")]
struct PendingRoomUpdate {
    cursor: e6_doc::UpdateCursor,
    records: Vec<String>,
    started: Instant,
}

/// A live collaboration session's client-side state.
#[cfg(target_arch = "wasm32")]
struct CollabSession {
    identity: ClientIdentity,
    room: crate::collab_ws::RoomConnection,
    transport: Option<crate::collab_ws::Transport>,
    /// HTTP base for reconnects (the WS URL derives from it).
    relay_http_base: String,
    sent: Option<e6_doc::UpdateCursor>,
    ordered_updates: bool,
    commit_acks: bool,
    commits: e6_collab::commits::Commits<PendingRoomUpdate>,
    outbox: crate::room_outbox::Outbox,
    leave_guard: Option<crate::collab_ws::LeaveGuard>,
    sync_pending: bool,
    initial_sync_pending: bool,
    phase: Phase,
    handshake_started: Instant,
    presence_throttle: SendThrottle,
    backoff: Backoff,
    /// When due, retry the socket connection.
    reconnect_at: Option<Instant>,
    /// Remain view-only until the relay grants edit access.
    read_only: bool,
    /// Liveness: when the last ping went out and when the last pong came back.
    /// A ping without a pong inside the timeout means the transport is dead.
    last_ping_sent: Option<Instant>,
    last_pong_at: Option<Instant>,
    remote_cursors: Vec<RemoteCursor>,
    connection_peer: Option<String>,
    people: Vec<RoomPerson>,
    role: RoomRole,
    share: multiplayer::ShareLinks,
    owner_saved: bool,
    owner_name: Option<String>,
}

#[cfg(target_arch = "wasm32")]
impl CollabSession {
    fn has_unconfirmed_edits(&self, doc: &BoardDoc) -> bool {
        self.initial_sync_pending
            || self.outbox.records.has_pending()
            || doc.local_revision() > self.commits.confirmed()
            || doc.has_pending_local_edits()
    }

    fn unprotected_changes(&self, doc: &BoardDoc) -> bool {
        !self
            .outbox
            .can_leave(doc, self.commits.confirmed(), self.initial_sync_pending)
    }

    fn save_status(&self, doc: &BoardDoc) -> Option<&'static str> {
        if self.outbox.recovery_failed {
            return Some("Could not recover edits saved on this device");
        }
        if !self.has_unconfirmed_edits(doc) {
            return None;
        }
        Some(match (self.phase, self.unprotected_changes(doc)) {
            (Phase::Writer, _) if !self.commit_acks => "This relay cannot confirm saved edits",
            (Phase::Writer, false) => "Saved on this device · sending to room…",
            (Phase::Writer, true) => "Saving room edits…",
            (_, false) => "Room edits saved on this device",
            (Phase::Viewer, true) => "Unsaved edits · room is view-only",
            (_, true) => "Unsaved room edits · connecting…",
        })
    }
}

/// An animated camera transition.
struct CameraTween {
    duration: Duration,
    easing: e6_scene::Easing,
    from_shear: f32,
    to_shear: f32,
    from_angle: f32,
    to_angle: f32,
    rebase: Option<Camera>,
    enter: Option<ElementId>,
    from: Camera,
    to: Camera,
    started: Instant,
}

impl CameraTween {
    fn progress(&self) -> f32 {
        let t = (Instant::now().duration_since(self.started).as_secs_f32()
            / self.duration.as_secs_f32())
        .clamp(0.0, 1.0);
        self.easing.sample(t)
    }
    fn camera_now(&self, viewport: Size, ease: f32) -> Camera {
        let pivot = Point::new(viewport.width * 0.5, viewport.height * 0.5);
        let a = self.from.screen_to_world(pivot);
        let b = self.to.screen_to_world(pivot);
        let distance = (b.x - a.x).hypot(b.y - a.y);
        let natural =
            (self.from.zoom.ln() + (self.to.zoom.ln() - self.from.zoom.ln()) * ease).exp();
        let travel = distance * self.from.zoom.min(self.to.zoom) / viewport.width.max(1.);
        let arc = if self.easing == e6_scene::Easing::Linear {
            0.
        } else {
            4. * ease * (1. - ease) * (travel * 0.8).ln_1p()
        };
        let zoom = (natural * (-arc).exp()).clamp(MIN_ZOOM, MAX_ZOOM);
        Camera {
            origin: Point::new(
                a.x + (b.x - a.x) * ease - pivot.x / zoom,
                a.y + (b.y - a.y) * ease - pivot.y / zoom,
            ),
            zoom,
        }
    }

    fn finished(&self) -> bool {
        Instant::now().duration_since(self.started) >= self.duration
    }
}

enum RestoreOutcome {
    Restored(BoardDoc),
    Missing { copy: bool },
    Failed(String),
}

pub struct E6App {
    api: BoardApi,
    #[cfg(target_arch = "wasm32")]
    context: egui::Context,
    renderer: Renderer,
    #[cfg(not(target_arch = "wasm32"))]
    inbox: Option<crate::server::Inbox>,
    #[cfg(not(target_arch = "wasm32"))]
    connections: crate::server::Connections,
}

#[cfg(not(target_arch = "wasm32"))]
struct Renderer {
    gfx: Arc<Mutex<Gfx>>,
    frame_job: Arc<Mutex<Option<FrameJob>>>,
}

/// One board controller shared by native, browser and headless hosts.
pub struct BoardApi {
    recorder: macros::Recorder,
    code_gesture: macros::Gesture,
    passive_frame: bool,
    console_vars: std::collections::BTreeMap<u64, macros::Scope>,
    places: tabs::Places,
    tutorial: Option<Box<tutorial::Course>>,
    inline_stage: bool,
    overview: bool,
    hide_controls: bool,
    deck: Option<String>,
    angle: f32,
    shear: f32,
    steps: std::collections::VecDeque<e6_scene::CameraStep>,
    scripted_history: Vec<story::ScriptedView>,
    laps: u64,
    auto_play: Option<Instant>,
    playback_seconds: u32,
    playback_repeat: bool,
    map_drag: Option<(Aabb, Point)>,
    context_at: Option<Point>,
    pending_capture: Option<capture::Pending>,
    command_error: Option<String>,
    fill_error: Option<String>,

    doc: BoardDoc,
    #[cfg(not(target_arch = "wasm32"))]
    board_generation: u64,
    selection: Selection,
    gesture: e6_editor::gesture::GestureState,
    last_inserted: Option<ElementId>,
    /// Arrow nudges commit as one undo step once the burst settles.
    nudge_burst: bool,
    last_nudge: Option<Instant>,
    /// The board clipboard: full element snapshots (cmd/ctrl+C/X/V).
    clipboard: Vec<Element>,
    /// Screen-reader live region (web): announces board/selection changes.
    #[cfg(target_arch = "wasm32")]
    live_region: Option<web_sys::Element>,
    /// The last announced summary; updates only on change.
    #[cfg(target_arch = "wasm32")]
    announced: String,
    /// The dedicated PNG rasterization worker (created lazily on first export).
    #[cfg(target_arch = "wasm32")]
    artwork_notifications: std::rc::Rc<std::cell::RefCell<Vec<Result<(), String>>>>,
    editing: Option<ElementId>,
    editing_focused: bool,
    /// Present mode: index into [`BoardDoc::frames`].
    present: Option<usize>,
    /// Animated camera transition (present mode and future fit animations).
    animation: Option<animation::Animation>,
    shaders: std::cell::RefCell<e6_editor::animation::ShaderCache>,
    fills: std::cell::RefCell<e6_editor::animation::FillCache>,
    inset_fills: e6_editor::animation::FillCache,
    fill_editor: Option<e6_ui::FillEditor>,
    preview_fills:
        std::collections::BTreeMap<ElementId, std::sync::Arc<e6_scene::appearance::Appearance>>,
    survey: std::cell::RefCell<e6_editor::catalog::planets::Survey>,
    camera_tween: Option<CameraTween>,
    camera: Camera,
    hud: HudState,
    last_frame: Option<Instant>,
    effect_epoch: Instant,
    /// Set once the first egui frame has run; announces readiness for e2e.
    painted_once: bool,
    /// Opened via a share link: content belongs to the room, so the local demo
    /// seed, restore, and autosave stay out of the way.
    room_first: bool,
    demo: bool,
    #[cfg(target_arch = "wasm32")]
    local_copy: Option<String>,
    #[cfg(target_arch = "wasm32")]
    links: links::Links,
    /// Where rooms are created and joined (`?relay=` override or the default).
    #[cfg(target_arch = "wasm32")]
    relay_http_base: String,
    fitted: bool,
    template_fit: Option<(Aabb, Camera)>,
    chrome: Chrome,
    #[cfg(target_arch = "wasm32")]
    projected_frame: Option<projection::Frame>,
    last_preferences: Option<preferences::Preferences>,
    previous_view: Option<Camera>,
    /// Canvas viewport in physical pixels, remembered for present-mode fitting.
    last_viewport: Size,
    pixels_per_point: f32,
    /// A pan owns its pointer drag until release, even if Space is released first.
    pan_drag: bool,
    /// Retain the origin until egui takes ownership or a quick drag ends.
    pending_press: Option<egui::Pos2>,
    wheel_on_canvas: bool,
    pinching: bool,
    /// Dot grid on/off (the canvas dots are a visual aid, not content).
    show_grid: bool,
    /// A committed gesture is not yet autosaved.
    dirty: bool,
    recovery: recovery::Gate,
    restore_error: Option<String>,
    #[cfg(target_arch = "wasm32")]
    save_result: Arc<Mutex<Option<Result<(), String>>>>,
    #[cfg(target_arch = "wasm32")]
    save_failure: Option<String>,
    /// Source text of the last mol expansion (drives re-apply).
    mol_applied: Option<String>,
    /// Live collaboration session state (web only).
    #[cfg(target_arch = "wasm32")]
    collab: Option<CollabSession>,
    /// Web-only: in-flight join flow + socket events inbox.
    #[cfg(target_arch = "wasm32")]
    join_flow: Option<crate::collab_ws::JoinFlow>,
    #[cfg(target_arch = "wasm32")]
    copy_on_join: bool,
    #[cfg(target_arch = "wasm32")]
    clipboard_result: Arc<Mutex<Option<Result<(), String>>>>,
    /// Web-only: gate so at most one OPFS save runs at a time.
    #[cfg(target_arch = "wasm32")]
    save_inflight: Arc<AtomicBool>,
    /// Web-only: inbox for the async restore task (OPFS reads cannot block startup).
    /// `Empty` is distinct from an error: only an empty store seeds the demo.
    #[cfg(target_arch = "wasm32")]
    pending_restore: Arc<Mutex<Option<RestoreOutcome>>>,
    #[cfg(target_arch = "wasm32")]
    image_picker: Option<files::Picker>,
    #[cfg(target_arch = "wasm32")]
    board_picker: Option<files::Picker>,
}

impl E6App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Result<Self, String> {
        #[cfg(target_arch = "wasm32")]
        let renderer = Renderer::default();
        #[cfg(not(target_arch = "wasm32"))]
        let renderer = {
            let render_state = cc.wgpu_render_state.as_ref().ok_or_else(|| {
                "eframe wgpu render state unavailable; refusing to start".to_owned()
            })?;
            let gfx = Arc::new(Mutex::new(Gfx::new(
                &render_state.device,
                render_state.target_format,
            )));
            Renderer {
                gfx,
                frame_job: Arc::new(Mutex::new(None)),
            }
        };
        e6_ui::configure(&cc.egui_ctx);
        #[cfg(target_arch = "wasm32")]
        api::install_wake(cc.egui_ctx.clone());
        let mut app = BoardApi::empty();
        if let Err(err) = app.restore_defaults() {
            app.fail(format!("Could not restore drawing defaults: {err}"));
        }
        #[cfg(target_arch = "wasm32")]
        let room_first = app.join_from_query_if_present();
        #[cfg(not(target_arch = "wasm32"))]
        let room_first = false;
        app.room_first = room_first;
        if room_first {
            #[cfg(target_arch = "wasm32")]
            {
                app.links.waiting_for_room = true;
            }
            app.doc = BoardDoc::room_replica();
        } else if app.demo {
            app.chrome.panel = Some(DrawerTab::Library);
        } else {
            // A room-first session takes its content from the room: no demo seed
            // and no local board restore may interfere with it. Local web sessions
            // seed from the restore verdict (Empty) so a saved board never flashes
            // the demo first.
            app.recovery = recovery::Gate::Loading;
            #[cfg(not(target_arch = "wasm32"))]
            app.restore_native();
            #[cfg(target_arch = "wasm32")]
            app.restore_web();
        }
        #[cfg(target_arch = "wasm32")]
        app.setup_file_pickers(&cc.egui_ctx);
        Ok(Self {
            api: app,
            #[cfg(target_arch = "wasm32")]
            context: cc.egui_ctx.clone(),
            renderer,
            #[cfg(not(target_arch = "wasm32"))]
            inbox: None,
            #[cfg(not(target_arch = "wasm32"))]
            connections: Default::default(),
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn listen(&mut self, inbox: crate::server::Inbox) {
        self.inbox = Some(inbox);
    }
}

impl BoardApi {
    pub fn empty() -> Self {
        Self {
            recorder: Default::default(),
            code_gesture: Default::default(),
            passive_frame: false,
            console_vars: Default::default(),
            places: Default::default(),
            tutorial: None,
            inline_stage: false,
            pending_capture: None,
            command_error: None,
            fill_error: None,
            overview: false,
            hide_controls: false,
            deck: None,
            angle: 0.,
            shear: 0.,
            steps: Default::default(),
            scripted_history: Default::default(),
            laps: 0,
            auto_play: None,
            playback_seconds: 5,
            playback_repeat: false,
            map_drag: None,
            context_at: None,
            doc: BoardDoc::new(),
            #[cfg(not(target_arch = "wasm32"))]
            board_generation: 0,
            selection: Selection::new(),
            gesture: e6_editor::gesture::GestureState::default(),
            last_inserted: None,
            nudge_burst: false,
            last_nudge: None,
            clipboard: Vec::new(),
            #[cfg(target_arch = "wasm32")]
            live_region: None,
            #[cfg(target_arch = "wasm32")]
            announced: String::new(),
            #[cfg(target_arch = "wasm32")]
            artwork_notifications: Default::default(),
            editing: None,
            editing_focused: false,
            present: None,
            animation: None,
            shaders: Default::default(),
            fills: Default::default(),
            inset_fills: Default::default(),
            fill_editor: None,
            preview_fills: Default::default(),
            survey: Default::default(),
            camera_tween: None,
            camera: Camera::default(),

            hud: HudState {
                title: "Untitled board".to_owned(),
                zoom: 1.0,
                visible_elements: 0,
                total_elements: 0,
                selected_elements: 0,
                frame_ms: 0.0,
                notice: None,
                notice_until: None,
            },
            last_frame: None,
            effect_epoch: Instant::now(),
            painted_once: false,
            room_first: false,
            demo: false,
            #[cfg(target_arch = "wasm32")]
            local_copy: None,
            #[cfg(target_arch = "wasm32")]
            links: Default::default(),
            #[cfg(target_arch = "wasm32")]
            relay_http_base: RELAY_HTTP_BASE.to_owned(),
            fitted: false,
            template_fit: None,
            chrome: Chrome::default(),
            #[cfg(target_arch = "wasm32")]
            projected_frame: None,
            last_preferences: Some(preferences::Preferences::default()),
            previous_view: None,
            last_viewport: Size::new(1280., 800.),
            pixels_per_point: 1.,
            pan_drag: false,
            pending_press: None,
            wheel_on_canvas: false,
            pinching: false,
            show_grid: true,
            dirty: false,
            recovery: recovery::Gate::Ready,
            restore_error: None,
            #[cfg(target_arch = "wasm32")]
            save_result: Arc::new(Mutex::new(None)),
            #[cfg(target_arch = "wasm32")]
            save_failure: None,
            mol_applied: None,
            #[cfg(target_arch = "wasm32")]
            collab: None,
            #[cfg(target_arch = "wasm32")]
            join_flow: None,
            #[cfg(target_arch = "wasm32")]
            copy_on_join: false,
            #[cfg(target_arch = "wasm32")]
            clipboard_result: Arc::new(Mutex::new(None)),
            #[cfg(target_arch = "wasm32")]
            save_inflight: Arc::new(AtomicBool::new(false)),
            #[cfg(target_arch = "wasm32")]
            pending_restore: Arc::new(Mutex::new(None)),
            #[cfg(target_arch = "wasm32")]
            image_picker: None,
            #[cfg(target_arch = "wasm32")]
            board_picker: None,
        }
    }

    /// Returns true when the page was opened via a share link: the session is then
    /// room-first — board content comes from the room, never from the local demo
    /// seed, restore, or autosave slot (which belong to whatever board was local
    /// before, and must not leak into other people's rooms).
    #[cfg(target_arch = "wasm32")]
    fn join_from_query_if_present(&mut self) -> bool {
        if storage::web::guest() {
            return false;
        }
        let Some(search) =
            web_sys::window().map(|window| window.location().search().unwrap_or_default())
        else {
            return false;
        };
        let hash = web_sys::window().and_then(|w| w.location().hash().ok());
        let mut managed = e6_collab::owner_room_query(&search);
        let mut share = e6_collab::parse_share_query(&search);
        if !account::can_use_multiplayer() && (managed.is_some() || share.is_some()) {
            self.notify("Sign in with Shauth to join this shared board.");
            managed = None;
            share = None;
        }
        self.local_copy = (share.is_none() && managed.is_none())
            .then(links::copy_in_address)
            .flatten();
        self.demo = share.is_none()
            && managed.is_none()
            && self.local_copy.is_none()
            && (search
                .trim_start_matches('?')
                .split('&')
                .any(|p| p == "demo=1")
                || hash.is_some_and(|s| s.starts_with("#demo/")) && !links::localEntry());
        self.relay_http_base = if account::hosted() {
            crate::collab_ws::deployed_relay().unwrap_or_default()
        } else {
            Self::relay_base_override(&search)
                .or_else(crate::collab_ws::deployed_relay)
                .unwrap_or_else(|| RELAY_HTTP_BASE.to_owned())
        };
        if let Some(room) = managed {
            match multiplayer::owner_credential(&self.relay_http_base, &room) {
                Ok(Some(token)) => {
                    self.notify("Opening your shared board…");
                    self.join_flow = Some(crate::collab_ws::JoinFlow::connect_to(
                        &self.relay_http_base, &room, &token,
                    ));
                }
                Ok(None) => self.fail("This device does not have the owner's credential. Open a shared invitation link."),
                Err(error) => self.fail(error),
            }
            return true;
        }
        if let Some(link) = share {
            log::info!("share link detected; joining room {}", link.room);
            self.notify("joining room...");
            self.join_flow = Some(crate::collab_ws::JoinFlow::connect_to(
                &self.relay_http_base,
                &link.room,
                &link.token,
            ));
            return true;
        }
        false
    }

    /// Validated `?relay=` override: http(s) only, no trailing slash. An invalid
    /// value is reported and dropped rather than silently coerced.
    #[cfg(target_arch = "wasm32")]
    fn relay_base_override(search: &str) -> Option<String> {
        let base = e6_collab::relay_override(search)?;
        let base = base.trim_end_matches('/').to_owned();
        if base.starts_with("http://") || base.starts_with("https://") {
            Some(base)
        } else {
            log::error!("?relay=`{base}` is not an http(s) base; using the default relay");
            None
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn setup_file_pickers(&mut self, ctx: &egui::Context) {
        let create = |id, accept| files::Picker::new(id, accept, ctx.clone());
        match create("e6_file_input", "image/png,image/jpeg") {
            Ok(picker) => self.image_picker = Some(picker),
            Err(error) => log::error!("Image picker unavailable. {error}"),
        }
        match create("e6_board_input", ".e6p,.json,application/json") {
            Ok(picker) => self.board_picker = Some(picker),
            Err(error) => log::error!("Board file picker unavailable. {error}"),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn restore_web(&mut self) {
        let inbox = self.pending_restore.clone();
        let copy = self.local_copy.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let invalid = copy.as_deref().is_some_and(|id| {
                id.len() != 36 || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
            });
            let loaded = if invalid {
                Err("Invalid editable demo link".into())
            } else {
                storage::web::load_snapshot(copy.as_deref()).await
            };
            let outcome = Self::decode_restore(loaded, copy.is_some());
            match inbox.lock() {
                Ok(mut slot) => *slot = Some(outcome),
                Err(err) => log::error!("restore queue unavailable: {err}"),
            }
        });
    }

    /// Decode + place picked image bytes; the single entry point for both platforms.
    fn insert_image_bytes(&mut self, bytes: Vec<u8>) {
        if !self.can_author() {
            self.fail("This board is not editable");
            return;
        }
        match self.doc.insert_image(bytes) {
            Ok(id) => {
                if let Some(bounds) = self
                    .doc
                    .with_elements(|es| es.iter().find(|e| e.id == id).map(|e| e.bounds))
                {
                    let center = self.viewport_center_world();
                    if let Err(err) = self
                        .doc
                        .translate(
                            id,
                            center.x - bounds.center().x,
                            center.y - bounds.center().y,
                        )
                        .and_then(|_| self.doc.reattach_to_frame(id))
                    {
                        self.fail(format!("image placement failed: {err}"));
                    }
                }
                self.doc.commit();
                self.dirty = true;
                self.apply_tool(Tool::Select);
                self.selection.set([id]);
                // The file picker took focus; shortcuts live on the canvas.
                #[cfg(target_arch = "wasm32")]
                self.refocus_canvas();
            }
            Err(err) => self.fail(format!("image insert failed: {err}")),
        }
    }

    /// Fresh installs open on a deterministic demo board, exactly once: the seeded flag
    /// persists in snapshots, so a board the user emptied stays empty.
    fn load_demo_board_if_unseeded(&mut self) {
        if self.doc.seeded() {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        let start = self.doc.with_elements(<[Element]>::len);
        for element in welcome_board() {
            if let Err(err) = self.doc.insert_element(&ElementSpec::of(&element)) {
                log::error!("demo seed insert failed: {err}");
            }
        }
        #[cfg(target_arch = "wasm32")]
        self.links.welcome(&self.doc, start);
        if let Err(err) = self.doc.set_seeded() {
            log::error!("seed flag failed: {err}");
        }
        if let Err(err) = self.doc.set_title("Sprint retrospective") {
            log::error!("board title failed: {err}");
        }
        self.doc.commit();
        self.selection.clear();
        self.fitted = false;
        self.dirty = true;
    }

    pub(super) fn keep_demo_copy(&mut self) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        if self.demo {
            let id = links::keep_copy()
                .map_err(|error| format!("Could not open an editable demo copy: {error:?}"))?;
            self.local_copy = Some(id);
            self.demo = false;
            self.doc.set_seeded().map_err(api::error)?;
            self.doc.commit();
            self.dirty = true;
        } else if self.local_copy.is_some() && self.save_failure.is_some() {
            self.dirty = true;
        }
        Ok(())
    }

    fn decode_restore(result: Result<Option<Vec<u8>>, String>, copy: bool) -> RestoreOutcome {
        match result {
            Ok(Some(bytes)) => match BoardDoc::from_snapshot(&bytes) {
                Ok(doc) => RestoreOutcome::Restored(doc),
                Err(error) => RestoreOutcome::Failed(error.to_string()),
            },
            Ok(None) => RestoreOutcome::Missing { copy },
            Err(error) => RestoreOutcome::Failed(error),
        }
    }

    fn apply_restore(&mut self, outcome: RestoreOutcome) {
        let event = match &outcome {
            RestoreOutcome::Restored(_) => recovery::Event::Loaded,
            RestoreOutcome::Missing { copy: false } => recovery::Event::MissingPrimary,
            RestoreOutcome::Missing { copy: true } => recovery::Event::MissingCopy,
            RestoreOutcome::Failed(_) => recovery::Event::Failed,
        };
        let (gate, effect) = recovery::transition(self.recovery, event);
        self.recovery = gate;
        match (effect, outcome) {
            (recovery::Effect::Install, RestoreOutcome::Restored(doc)) => {
                self.replace_doc(doc);
                // Opening a guest link must not advance the revision or race
                // the first edit with a redundant write of the loaded board.
                #[cfg(target_arch = "wasm32")]
                if storage::web::guest() {
                    self.dirty = false;
                }
            }
            (recovery::Effect::Seed, RestoreOutcome::Missing { copy: false }) => {
                self.load_demo_board_if_unseeded()
            }
            (recovery::Effect::Protect, RestoreOutcome::Failed(error)) => {
                self.restore_error = Some(error)
            }
            (recovery::Effect::Protect, RestoreOutcome::Missing { copy: true }) => {
                self.restore_error =
                    Some("This editable demo copy is unavailable on this device".into());
            }
            (recovery::Effect::Ignore, _) => {}
            _ => self.fail("Recovery returned an action that does not match the snapshot read"),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn restore_native(&mut self) {
        let path = storage::native::board_path();
        let outcome = match Self::decode_restore(storage::native::load(&path), false) {
            RestoreOutcome::Failed(error) => {
                RestoreOutcome::Failed(format!("{} ({error})", path.display()))
            }
            outcome => outcome,
        };
        self.apply_restore(outcome);
    }

    fn reset_recovery(&mut self) -> Result<(), String> {
        let (gate, effect) = recovery::transition(self.recovery, recovery::Event::Reset);
        if effect != recovery::Effect::Reset {
            return Err("Wait for the board to finish loading before resetting data".into());
        }
        self.recovery = gate;
        self.restore_error = None;
        Ok(())
    }

    /// Push a committed gesture's snapshot to local storage at most once concurrently.
    fn autosave(&mut self) {
        let (_, effect) = recovery::transition(self.recovery, recovery::Event::Autosave);
        if effect != recovery::Effect::Write {
            return;
        }
        let snapshot = match self.doc.snapshot() {
            Ok(bytes) => bytes,
            Err(err) => {
                let message = format!("Snapshot export failed: {err}");
                #[cfg(target_arch = "wasm32")]
                {
                    self.save_failure = Some(message.clone());
                }
                self.fail(message);
                return;
            }
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = storage::native::board_path();
            if let Err(err) = storage::native::save(&path, &snapshot) {
                self.fail(format!("Autosave to {} failed: {err}", path.display()));
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            if self.save_inflight.swap(true, Ordering::SeqCst) {
                return;
            }
            let inflight = self.save_inflight.clone();
            let completed = self.save_result.clone();
            let copy = self.local_copy.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let result = storage::web::save_snapshot(copy.as_deref(), &snapshot).await;
                if let Err(message) = &result {
                    log::error!("Board autosave failed: {message}");
                }
                match completed.lock() {
                    Ok(mut slot) => *slot = Some(result),
                    Err(error) => log::error!("Autosave result queue unavailable: {error}"),
                }
                inflight.store(false, Ordering::SeqCst);
            });
        }
    }

    fn replace_doc(&mut self, doc: BoardDoc) {
        self.recorder = Default::default();
        self.console_vars = Default::default();
        self.code_gesture = Default::default();
        self.chrome.macros.console = Default::default();
        self.chrome.workspace = Default::default();
        self.chrome.source_view = None;
        self.chrome.reset_tabs();
        self.places = Default::default();
        self.chrome.macros.animation.clear();
        self.chrome.macros.recording = false;
        self.chrome.project = None;
        #[cfg(target_arch = "wasm32")]
        {
            self.links = Default::default();
        }
        self.exit_present();
        self.chrome.close_motion();
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.board_generation += 1;
        }
        self.doc = doc;
        self.selection.clear();
        self.gesture = e6_editor::gesture::GestureState {
            tool: self.gesture.tool,
            ..e6_editor::gesture::GestureState::default()
        };
        self.editing = None;
        self.fitted = false;
        self.dirty = true;
    }

    /// Fit `bounds` into `viewport` with a margin.
    fn camera_fit(bounds: Aabb, viewport: Size) -> Camera {
        let fit_zoom = (viewport.width / bounds.size().width)
            .min(viewport.height / bounds.size().height)
            * 0.9;
        let zoom = fit_zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let center = bounds.center();
        Camera {
            origin: Point::new(
                center.x - viewport.width / (2.0 * zoom),
                center.y - viewport.height / (2.0 * zoom),
            ),
            zoom,
        }
    }

    /// Frame the whole board on first sight of a real viewport.
    fn fit_camera(&mut self, viewport: Size) {
        let bounds = self.doc.with_elements(|elements| {
            elements
                .iter()
                .filter(|e| !e.hidden)
                .map(|e| e.bounds)
                .reduce(Aabb::union)
        });
        if let Some(bounds) = bounds {
            let scale = self.pixels_per_point;
            let padded = Size::new(
                (viewport.width - 112. * scale).max(viewport.width * 0.6),
                (viewport.height - 120. * scale).max(viewport.height * 0.6),
            );
            self.camera = Self::camera_fit(bounds, padded);
            self.camera.pan_by(Point::new(
                (viewport.width - padded.width) / 2. + 24. * scale,
                (viewport.height - padded.height) / 2.,
            ));
        }
        // Even an empty board has completed the initial fit.
        self.fitted = true;
    }

    fn presentation_frames(&self) -> Vec<Element> {
        self.frames_in_deck(self.deck.as_deref())
    }

    fn frames_in_deck(&self, deck: Option<&str>) -> Vec<Element> {
        let mut frames = self.doc.frames();
        frames.retain(|e| {
            !e.hidden
                && deck.is_none_or(|key| e6_editor::catalog::story_key(e).as_deref() == Some(key))
        });
        frames.sort_by_key(|e| e.diagram.order.unwrap_or(u32::MAX));
        frames
    }

    fn order_frame(&mut self, id: ElementId, direction: i32) {
        let mut frames = self.presentation_frames();
        let Some(i) = frames.iter().position(|f| f.id == id) else {
            return self.fail("Unknown frame");
        };
        let j = i
            .saturating_add_signed(direction as isize)
            .min(frames.len() - 1);
        if i == j {
            return;
        }
        let current = self.present.and_then(|k| frames.get(k)).map(|e| e.id);
        let moved = frames.remove(i);
        frames.insert(j, moved);
        for (i, e) in frames.iter_mut().enumerate() {
            e.diagram.order = Some(i as u32);
            if let Err(err) = self.doc.set_diagram(e.id, e.diagram) {
                return self.fail(err);
            }
        }
        self.present = frames.iter().position(|f| Some(f.id) == current);
        self.doc.commit();
        self.dirty = true;
    }

    fn show_overview(&mut self) {
        self.fill_editor = None;
        self.animation = None;
        self.steps.clear();
        self.scripted_history.clear();
        let Some(bounds) = self
            .presentation_frames()
            .iter()
            .map(|e| e.bounds)
            .reduce(Aabb::union)
        else {
            return;
        };
        self.end_editing();
        self.previous_view.get_or_insert(self.camera);
        self.present.get_or_insert(0);
        self.auto_play = None;
        self.overview = true;
        let v = self.last_viewport;
        let mut to = Self::camera_fit(
            bounds,
            Size::new(
                v.width,
                (v.height - 130. * self.pixels_per_point).max(v.height * 0.5),
            ),
        );
        to.origin.y = bounds.center().y - (v.height * 0.5 - 16. * self.pixels_per_point) / to.zoom;
        self.fly_to(to);
    }

    fn present_at(&mut self, index: usize, viewport: Size) {
        let frames = self.presentation_frames();
        if frames.is_empty() {
            return;
        }
        let index = index.min(frames.len() - 1);
        self.animation = None;
        self.steps.clear();
        self.scripted_history.clear();
        self.show_slide(index, &frames, viewport);
    }

    fn show_slide(&mut self, index: usize, frames: &[Element], viewport: Size) {
        self.fill_editor = None;
        self.previous_view.get_or_insert(self.camera);
        self.context_at = None;
        self.overview = false;
        if self.auto_play.is_some() {
            self.auto_play = Some(Instant::now())
        }
        let frame = &frames[index];
        self.animation = None;
        if !frame.script.is_empty() {
            if let Err(e) = self
                .validate_script(Some(frame.id), &frame.script)
                .and_then(|clip| self.start_authored_animation(clip, frame))
            {
                self.auto_play = None;
                self.fail(e);
            }
            return;
        }
        if !frame.button.is_empty() {
            self.steps = frame.button.clone().into();
            if let Err(err) = self.run_steps() {
                self.steps.clear();
                self.fail(err);
            }
            return;
        }
        self.present = Some(index);
        let step = self.default_camera_step(index, frame);
        self.start_fill_clock(frame, step);
        let to = self.camera_for_step(frame.bounds, viewport, step);
        self.fly_to_pose(to, step.rotation.to_radians(), PRESENT_TWEEN);
    }

    fn slide_camera(&self, bounds: Aabb, viewport: Size) -> Camera {
        if self.inline_stage {
            return Camera {
                origin: bounds.min,
                zoom: viewport.width / bounds.size().width,
            };
        }
        if self.immersive() {
            let zoom = (viewport.width.min(viewport.height) / bounds.size().height)
                .clamp(MIN_ZOOM, MAX_ZOOM);
            return Camera {
                zoom,
                origin: Point::new(
                    bounds.center().x - viewport.width * 0.5 / zoom,
                    bounds.center().y - viewport.height * 0.5 / zoom,
                ),
            };
        }
        // The survey's instrument strip sits at the bottom of the slide.
        // Leave the caption and transport their own space throughout a shot,
        // including the gaps between captions, to avoid a moving camera.
        let (height, shift) = if self.presentation_settings().caption_space && !self.hide_controls {
            (
                (viewport.height - 192. * self.pixels_per_point).max(viewport.height * 0.5),
                (52. * self.pixels_per_point).min(viewport.height * 0.12),
            )
        } else {
            (
                (viewport.height - 112. * self.pixels_per_point).max(viewport.height * 0.55),
                8. * self.pixels_per_point,
            )
        };
        let mut to = Self::camera_fit(bounds, Size::new(viewport.width, height));
        to.origin.y = bounds.center().y - (viewport.height * 0.5 - shift) / to.zoom;
        to
    }

    fn fly_to(&mut self, to: Camera) {
        self.fly_to_pose(to, 0., PRESENT_TWEEN);
    }

    fn fly_to_pose(&mut self, to: Camera, angle: f32, duration: Duration) {
        self.fly_affine(to, angle, 0., duration);
    }
    fn fly_affine(&mut self, to: Camera, angle: f32, shear: f32, duration: Duration) {
        if self.chrome.reduced_motion || duration.is_zero() {
            self.camera = to;
            self.angle = angle;
            self.shear = shear;
            self.camera_tween = None;
            return;
        }
        self.camera_tween = Some(CameraTween {
            duration,
            easing: e6_scene::Easing::Smooth,
            from_shear: self.shear,
            to_shear: shear,
            from_angle: self.angle,
            to_angle: angle,
            rebase: None,
            enter: None,
            from: self.camera,
            to,
            started: Instant::now(),
        });
    }

    fn exit_present(&mut self) {
        self.fill_editor = None;
        self.preview_fills.clear();
        self.auto_play = None;
        self.overview = false;
        self.hide_controls = false;
        self.deck = None;
        self.angle = 0.;
        self.shear = 0.;
        self.animation = None;
        self.steps.clear();
        self.scripted_history.clear();
        self.laps = 0;
        if self.present.take().is_some() && self.gesture.tool != Tool::Select {
            self.apply_tool(Tool::Select);
        }
        self.camera_tween = None;
        if let Some(camera) = self.previous_view.take() {
            self.camera = camera;
        }
    }
    /// Advance the tween and handle present-mode navigation. Returns true while
    /// presenting (the caller then skips editing gestures).
    fn present_step(&mut self, ctx: &egui::Context, viewport: Size) -> bool {
        let Some(index) = self.present else {
            return false;
        };
        let count = self.presentation_frames().len();
        if count == 0 {
            self.exit_present();
            return false;
        }
        if index >= count || viewport != self.last_viewport {
            let previous_size = self.last_viewport;
            self.last_viewport = viewport;
            if (self.animation.is_some() || self.fill_editor.is_some()) && index < count {
                if self.fill_editor.is_some()
                    || self.animation.as_ref().is_some_and(|a| a.inspecting)
                {
                    self.camera.pan_by(Point::new(
                        (viewport.width - previous_size.width) * 0.5,
                        (viewport.height - previous_size.height) * 0.5,
                    ));
                } else {
                    self.sample_pose();
                }
            } else if self.overview {
                self.present = Some(index.min(count - 1));
                self.show_overview();
            } else {
                self.present_at(index, viewport);
            }
        }
        if self.fill_editor.is_some()
            || self.animation.as_ref().is_some_and(|a| a.code.is_some())
            || egui::Popup::is_any_open(ctx)
        {
            return true;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::H)) {
            self.run_hud_command(HudCommand::TogglePresentationControls);
            return true;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
            self.send(BoardCommand::Navigate {
                direction: Navigation::Parent,
            });
        } else if ctx.input(|i| i.key_pressed(egui::Key::Home)) {
            self.run_hud_command(HudCommand::Overview);
        } else if ctx.input(|i| i.key_pressed(egui::Key::End)) {
            self.send(BoardCommand::Navigate {
                direction: Navigation::Last,
            });
        }
        if let Some(a) = &self.animation
            && !self.chrome.reduced_motion
            && ctx.input(|i| i.key_pressed(egui::Key::Space))
        {
            self.run_hud_command(HudCommand::Animation {
                time_ms: None,
                playing: !a.running(),
            });
            return true;
        }
        let (next, prev, exit) = ctx.input(|input| {
            (
                input.key_pressed(egui::Key::ArrowRight)
                    || input.key_pressed(egui::Key::PageDown)
                    || input.key_pressed(egui::Key::Space)
                    || input.key_pressed(egui::Key::Enter),
                input.key_pressed(egui::Key::ArrowLeft)
                    || input.key_pressed(egui::Key::PageUp)
                    || input.key_pressed(egui::Key::Backspace),
                input.key_pressed(egui::Key::Escape),
            )
        });
        if exit {
            self.run_hud_command(HudCommand::ExitPresentation);
            return true;
        }
        if next || prev {
            self.send(BoardCommand::Navigate {
                direction: if next {
                    Navigation::Next
                } else {
                    Navigation::Previous
                },
            });
        }
        true
    }

    pub(crate) fn tick(&mut self) {
        #[cfg(target_arch = "wasm32")]
        self.finish_artwork_downloads();
        let now = Instant::now();
        if let Some(t) = self.tutorial.as_mut().filter(|t| t.open) {
            t.tick(now, self.chrome.reduced_motion);
        }
        if self.hud.notice_until.is_some_and(|until| now >= until) {
            self.hud.notice = None;
            self.hud.notice_until = None;
        }
        // Arrow-nudge bursts commit as one undo step once the keys settle.
        if self.nudge_burst
            && self
                .last_nudge
                .is_some_and(|at| now.duration_since(at) >= Duration::from_millis(400))
        {
            self.doc.commit();
            self.dirty = true;
            self.nudge_burst = false;
        }

        if let Err(e) = self.tick_animation(now) {
            self.fail(e);
        }
        if let Some(tween) = &self.camera_tween {
            let ease = tween.progress();
            self.shear = tween.from_shear + (tween.to_shear - tween.from_shear) * ease;
            self.angle = tween.from_angle + (tween.to_angle - tween.from_angle) * ease;
            self.camera = tween.camera_now(self.last_viewport, ease);
            if tween.finished() {
                self.camera = tween.rebase.unwrap_or(tween.to);
                self.angle = tween.to_angle;
                self.shear = tween.to_shear;
                let enter = tween.enter;
                self.camera_tween = None;
                if let Some(id) = enter {
                    let frames = self.presentation_frames();
                    if let Some(index) = frames.iter().position(|f| f.id == id) {
                        self.show_slide(index, &frames, self.last_viewport);
                    } else {
                        self.exit_present();
                        self.fail("The opening slide is no longer available");
                    }
                } else if let Err(err) = self.run_steps() {
                    self.steps.clear();
                    self.fail(err);
                }
            }
        }
        if let (Some(i), Some(start)) = (self.present, self.auto_play)
            && self.camera_tween.is_none()
            && !self.animation.as_ref().is_some_and(|a| a.running())
        {
            let frames = self.presentation_frames();
            // Give instantaneous cuts a dwell time even in continuous playback.
            let continuous = self.presentation_settings().continuous
                && !self.chrome.reduced_motion
                && frames.get(i).is_some_and(|f| {
                    f.button.is_empty() || f.button.iter().any(|s| s.duration_ms > 0)
                });
            if !continuous
                && start.elapsed() < Duration::from_secs(u64::from(self.playback_seconds))
            {
                return;
            }
            if i + 1 < frames.len() {
                self.present_at(i + 1, self.last_viewport);
            } else if let Some(target) = self.portal(&frames) {
                self.scripted_history.clear();
                self.dive(&frames, target);
            } else if self.playback_repeat {
                self.present_at(0, self.last_viewport);
            } else {
                self.auto_play = None;
            }
            if self.presentation_settings().continuous
                && self
                    .present
                    .and_then(|i| frames.get(i))
                    .is_some_and(|f| f.button.is_empty())
                && let Some(tween) = &mut self.camera_tween
            {
                tween.easing = e6_scene::Easing::Linear;
                tween.duration = Duration::from_secs(self.playback_seconds.into());
            }
        }
    }

    fn end_editing(&mut self) {
        if self.editing.take().is_some() {
            self.doc.commit();
            self.dirty = true;
        }
        self.editing_focused = false;
        // eframe's hidden IME input keeps DOM focus after the editor closes,
        // which silently kills every canvas-bound keyboard shortcut (keydown is
        // bound on the canvas). Hand focus back explicitly.
        #[cfg(target_arch = "wasm32")]
        self.refocus_canvas();
    }

    /// Hand DOM focus back to the canvas. Keyboard events are bound on the
    /// canvas, so anything that steals focus (the IME agent, the file input)
    /// must return it or every shortcut silently dies.
    #[cfg(target_arch = "wasm32")]
    fn refocus_canvas(&self) {
        use wasm_bindgen::JsCast;
        if let Some(canvas) = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.get_element_by_id("e6paint_canvas"))
        {
            let _ = canvas.set_attribute("tabindex", "0");
            if let Ok(element) = canvas.dyn_into::<web_sys::HtmlElement>() {
                let _ = element.focus();
            }
        }
    }

    fn clear_local(&mut self) -> Result<(), String> {
        let doc = BoardDoc::new();
        // An intentionally empty document must survive the demo seed check on reload.
        doc.set_seeded().map_err(|e| e.to_string())?;
        doc.commit();
        // Keep initialization metadata out of the user's undo stack.
        let bytes = doc.snapshot().map_err(|e| e.to_string())?;
        let cleared = BoardDoc::from_snapshot(&bytes).map_err(|e| e.to_string())?;
        self.reset_recovery()?;
        self.replace_doc(cleared);
        self.hud.notice = None;
        self.chrome = Chrome::default();
        self.last_preferences = None;
        self.gesture = Default::default();
        self.clipboard.clear();
        self.last_inserted = None;
        self.nudge_burst = false;
        self.last_nudge = None;
        self.mol_applied = None;
        self.context_at = None;
        self.map_drag = None;
        self.pan_drag = false;
        self.wheel_on_canvas = false;
        self.show_grid = true;
        self.camera = Camera {
            zoom: self.pixels_per_point,
            ..Camera::default()
        };
        self.camera_tween = None;
        self.previous_view = None;
        self.deck = None;
        self.angle = 0.;
        self.shear = 0.;
        self.animation = None;
        self.steps.clear();
        self.scripted_history.clear();
        self.laps = 0;
        self.present = None;
        self.overview = false;
        self.hide_controls = false;
        self.auto_play = None;
        self.playback_seconds = 5;
        self.playback_repeat = false;
        self.fitted = true;
        Ok(())
    }

    fn run_hud_command(&mut self, command: HudCommand) {
        if matches!(command, HudCommand::SaveButton | HudCommand::PreviewMoves) {
            if let Some((id, steps)) = self.chrome.button_editor.clone() {
                let preview = command == HudCommand::PreviewMoves;
                if !preview {
                    let owner = self.element(id).ok();
                    if let Err(message) = self.chrome.check_motion_save(owner.as_ref()) {
                        self.fail(message);
                        return;
                    }
                }
                let owner = if preview && self.chrome.animation_source().is_some() {
                    self.element(id)
                        .ok()
                        .filter(|owner| self.chrome.check_motion_save(Some(owner)).is_ok())
                } else {
                    None
                };
                let action = if let Some(text) = self.chrome.animation_source() {
                    let source = text.to_owned();
                    if preview {
                        BoardCommand::PreviewScript {
                            source,
                            time_ms: None,
                        }
                    } else {
                        BoardCommand::SetScript {
                            id: id.into(),
                            source,
                        }
                    }
                } else if preview {
                    BoardCommand::PreviewMoves { steps }
                } else {
                    BoardCommand::SetButton {
                        id: id.into(),
                        steps,
                    }
                };
                match self.execute(action) {
                    Ok(_) if !preview => self.chrome.close_motion(),
                    Ok(_) => {
                        if let Some(owner) = owner {
                            self.track_animation_owner(&owner);
                        }
                    }
                    Err(err) => self.fail(err),
                }
            }
        } else if command == HudCommand::ClearLocal {
            self.send(BoardCommand::ResetLocal { confirm: true });
        } else if command == HudCommand::Rename {
            self.send(BoardCommand::Rename {
                title: self.chrome.new_title.clone(),
            });
        } else if command != HudCommand::None {
            self.send(BoardCommand::Toolbar { command });
        }
    }
    fn perform_toolbar(&mut self, command: HudCommand) {
        let viewport = self.last_viewport;
        if matches!(
            command,
            HudCommand::Fit
                | HudCommand::Zoom(_)
                | HudCommand::Focus(_)
                | HudCommand::Present
                | HudCommand::BeginPresentation(_)
        ) {
            self.wheel_on_canvas = false;
        }
        match command {
            HudCommand::None => {}
            HudCommand::Tutorial => {
                if let Err(message) = self.tutorial(e6_ui::LessonAction::Home) {
                    self.fail(message)
                }
            }
            HudCommand::Ai => self.chrome.open_ai(),
            HudCommand::WorkspaceSource | HudCommand::ViewSource(_) => {
                match if let HudCommand::ViewSource(id) = command {
                    self.source_view(id, true)
                } else {
                    self.workspace_source()
                } {
                    Ok(source) => {
                        if let Some(a) = &mut self.animation {
                            a.pause();
                        }
                        self.auto_play = None;
                        self.chrome.source_view = Some(source);
                    }
                    Err(message) => self.fail(message),
                }
            }
            HudCommand::ShowSlideCode => {
                if let Some(a) = &mut self.animation
                    && let Some(source) = &a.source
                {
                    if a.code.is_none() {
                        a.code = Some(e6_ui::PlaybackCode::new(source));
                    }
                    a.pause();
                    self.fill_editor = None;
                    self.auto_play = None;
                } else {
                    self.fail("The active slide has no script");
                }
            }
            HudCommand::KeepDemoCopy => match self.execute(BoardCommand::KeepDemoCopy {}) {
                Ok(_) => self.notify("Editing a local copy of this demo"),
                Err(error) => self.fail(error),
            },
            HudCommand::EditSlide | HudCommand::EditSlideCode => {
                let editor = if command == HudCommand::EditSlide {
                    PresentationEditor::Slide
                } else {
                    PresentationEditor::Code
                };
                if let Err(message) =
                    self.execute(BoardCommand::EditPresentation { id: None, editor })
                {
                    self.fail(message);
                }
            }
            HudCommand::EditFill(id) | HudCommand::EditLinePaint(id) => {
                if let Err(message) = self.open_fill(id) {
                    self.fail(message);
                } else if matches!(command, HudCommand::EditLinePaint(_))
                    && let Some(editor) = &mut self.fill_editor
                {
                    editor.line_tab();
                }
            }
            HudCommand::CombineShapes(_) | HudCommand::MergeShapes(_) | HudCommand::SplitShapes => {
                if let Err(message) = self.combine_shapes(command) {
                    self.fail(message);
                }
            }
            HudCommand::AddStickyCounter(id) => {
                if let Err(message) = self.add_sticky_counter(id) {
                    self.fail(message);
                }
            }
            HudCommand::Project | HudCommand::StopProjection => {
                if let Err(message) =
                    projection::command(command, self.present.is_some(), self.chrome.dark)
                {
                    self.fail(message);
                }
            }
            HudCommand::Animation { time_ms, playing } => {
                if let Err(e) = self.control_animation(time_ms, playing) {
                    self.fail(e)
                }
            }
            HudCommand::ToggleMinimap => self.chrome.minimap = !self.chrome.minimap,
            HudCommand::EditLabel(id) => {
                self.apply_tool(Tool::Select);
                self.selection.set([id]);
                self.apply_command(gesture::Command::BeginEditing(id));
            }
            HudCommand::FontSize(size) => self.for_selected(|doc, id| doc.set_font_size(id, size)),
            HudCommand::Diagram(style) => self.for_selected(|doc, id| doc.set_diagram(id, style)),
            HudCommand::OrderFrame(id, direction) => self.order_frame(id, direction),
            HudCommand::Overview => self.show_overview(),
            HudCommand::Playback { seconds, repeat } => {
                self.playback_seconds = seconds;
                self.playback_repeat = repeat;
                if self.auto_play.is_some() {
                    self.auto_play = Some(Instant::now());
                }
            }
            HudCommand::Format(change) => {
                let elements = self.doc.elements();
                for e in elements.iter().filter(|e| self.selection.contains(e.id)) {
                    let mut style = e.diagram;
                    change.apply(&mut style);
                    if let Err(err) = self.doc.set_diagram(e.id, style) {
                        return self.fail(err);
                    }
                }
                self.doc.commit();
                self.dirty = true;
            }
            HudCommand::CreatePresentation | HudCommand::ReleasePresentation => {
                let make = command == HudCommand::CreatePresentation;
                let ids: Vec<_> = self.selection.iter().collect();
                let Some(&first) = ids.first() else {
                    return self.fail("Select one or more frames");
                };
                let frames: Vec<_> = self
                    .doc
                    .frames()
                    .into_iter()
                    .filter(|e| {
                        ids.contains(&e.id)
                            && !e.locked
                            && !e.hidden
                            && !e.story_frame()
                            && (!make || e.diagram.presentation.is_none())
                    })
                    .collect();
                if frames.len() != ids.len() {
                    return self.fail("Choose editable frames outside a template presentation");
                }
                let key = format!("custom:{}", first.raw());
                let path = if make
                    && (self
                        .doc
                        .frames()
                        .iter()
                        .any(|e| e.diagram.presentation == Some(first))
                        || !self.doc.deck_name(&key).is_empty()
                        || self.doc.deck_infinite(&key))
                {
                    match self.doc.new_presentation_id() {
                        Ok(id) => id,
                        Err(err) => return self.fail(err),
                    }
                } else {
                    first
                };
                for mut f in frames {
                    f.diagram.presentation = make.then_some(path);
                    if let Err(err) = self.doc.set_diagram(f.id, f.diagram) {
                        return self.fail(err);
                    }
                }
                self.doc.commit();
                self.dirty = true;
            }
            HudCommand::AutoPlay => {
                self.end_editing();
                if self.auto_play.take().is_none() {
                    let i = self.present.unwrap_or(0);
                    if self.present.is_none() {
                        self.begin_path(0);
                    } else if !self.presentation_settings().continuous || self.overview {
                        self.present_at(
                            if i + 1 == self.presentation_frames().len() && !self.ultra() {
                                0
                            } else {
                                i
                            },
                            viewport,
                        );
                    }
                    self.auto_play = Some(Instant::now());
                } else if self.presentation_settings().continuous {
                    self.camera_tween = None;
                }
            }
            HudCommand::Tool(tool) => {
                if self.chrome.panel != Some(DrawerTab::Presentations) {
                    self.chrome.panel = None;
                }
                self.apply_tool(tool);
            }
            HudCommand::BackToMain => {
                self.exit_present();
                if self.demo && self.chrome.button_editor.is_none() {
                    self.chrome.panel = Some(DrawerTab::Library);
                }
            }
            HudCommand::ExitPresentation => self.exit_present(),
            HudCommand::TogglePresentationControls => self.hide_controls = !self.hide_controls,
            HudCommand::BeginPresentation(i) => {
                self.end_editing();
                if self.present.is_none()
                    && self.chrome.panel == Some(DrawerTab::Scenes)
                    && let Some(scene) = self.presentation_frames().get(i)
                {
                    self.chrome.open_scene(scene.id);
                    self.sync_tabs();
                }
                self.begin_path(i);
            }
            HudCommand::SaveButton | HudCommand::PreviewMoves => {
                self.fail("Use set_button to configure a button")
            }
            HudCommand::PlayButton(id) => self.send(BoardCommand::ActivateButton { id: id.into() }),
            HudCommand::PreviousSlide => self.send(BoardCommand::Navigate {
                direction: Navigation::Previous,
            }),
            HudCommand::NextSlide => self.send(BoardCommand::Navigate {
                direction: Navigation::Next,
            }),
            HudCommand::ParentSlide => self.send(BoardCommand::Navigate {
                direction: Navigation::Parent,
            }),
            HudCommand::UseTemplate {
                template,
                scheme,
                present,
            } => self.send(BoardCommand::InsertTemplate {
                template,
                scheme,
                present,
            }),
            HudCommand::Zoom(factor) => {
                self.inspect_view();
                self.camera.zoom_at(
                    Point::new(viewport.width / 2., viewport.height / 2.),
                    factor,
                );
            }
            HudCommand::ActualSize => {
                self.run_hud_command(HudCommand::Zoom(self.pixels_per_point / self.camera.zoom))
            }
            HudCommand::Fit => self.fit_camera(viewport),
            HudCommand::Duplicate => self.duplicate_selection(),
            HudCommand::Delete => self.delete_selection(),
            HudCommand::Rename => match self.doc.set_title(self.chrome.new_title.trim()) {
                Ok(()) => {
                    self.doc.commit();
                    self.dirty = true;
                }
                Err(err) => self.fail(format!("rename failed: {err}")),
            },
            HudCommand::Panel(action) => self.handle_panel_action(action, &self.doc.elements()),
            HudCommand::Code(action) => match action {
                e6_ui::CodeAction::None => {}
                e6_ui::CodeAction::ImportMermaid => self.import_mermaid(),
                e6_ui::CodeAction::EditMermaid => {
                    let mut editor = e6_ui::projects::Editor::new(e6_ui::projects::Kind::Mermaid);
                    if let e6_scene::project::Source::Mermaid { source, .. } =
                        &mut editor.spec.content
                    {
                        source.clone_from(&self.chrome.code.text);
                    }
                    self.chrome.project = Some(editor);
                }
                e6_ui::CodeAction::Expand => self.expand_mol(),
            },
            HudCommand::Focus(id) => {
                if let Some(e) = self.doc.elements().iter().find(|e| e.id == id && !e.hidden) {
                    if e.kind == ElementKind::Frame {
                        self.chrome.open_scene(id);
                        self.sync_tabs();
                    }
                    self.inspect_view();
                    self.apply_tool(Tool::Select);
                    self.select_groups(vec![id]);
                    if self.chrome.panel == Some(DrawerTab::Presentations)
                        && e.kind == ElementKind::Frame
                    {
                        self.deck_fit(e.bounds);
                        return;
                    }
                    let search = matches!(
                        self.chrome.panel,
                        Some(DrawerTab::Layers | DrawerTab::Comments)
                    ) && !self.chrome.search.trim().is_empty()
                        && viewport.width >= 620. * self.pixels_per_point;
                    let scale = self.pixels_per_point;
                    let mut offset = 0.;
                    let mut space = viewport;
                    if self.chrome.panel == Some(DrawerTab::Scenes)
                        && let Some([left, _, right, _]) = self.chrome.scene_window.rect
                    {
                        let after = viewport.width - right * scale;
                        let before = left * scale;
                        if before.max(after) < 260. * scale {
                            self.chrome.panel = None;
                            self.chrome.scene_window.minimized = true;
                        } else {
                            space.width = before.max(after) - 24. * scale;
                            if after > before {
                                offset = viewport.width - space.width;
                            }
                        }
                    } else if matches!(
                        self.chrome.panel,
                        Some(DrawerTab::Presentations | DrawerTab::WorkArea)
                    ) && viewport.width >= 700. * scale
                    {
                        space.width -= 372. * scale;
                    } else if search {
                        space.width -= 292. * scale;
                    }
                    let bounds = self
                        .doc
                        .with_elements(|es| e6_editor::group_bounds(es, e))
                        .or_else(|| Aabb::from_points(&e.rotated_corners()))
                        .unwrap_or(e.bounds);
                    self.camera = Self::camera_fit(bounds, space);
                    if e.kind != ElementKind::Frame && self.camera.zoom > 2. {
                        self.camera.zoom_at(
                            Point::new(space.width / 2., space.height / 2.),
                            2. / self.camera.zoom,
                        );
                    }
                    self.camera.pan_by(Point::new(offset, 0.));
                }
            }
            HudCommand::FillColor(_)
            | HudCommand::LineColor(_)
            | HudCommand::FillAlpha(_)
            | HudCommand::LineAlpha(_) => {
                let line = matches!(command, HudCommand::LineColor(_) | HudCommand::LineAlpha(_));
                let targets = self.doc.with_elements(|es| {
                    es.iter()
                        .filter(|e| {
                            self.selection.contains(e.id)
                                && if line {
                                    e6_ui::accepts_outline(e.kind)
                                } else {
                                    e6_ui::accepts_fill(e.kind)
                                }
                        })
                        .map(|e| {
                            (
                                e.id,
                                e.stroke_width,
                                if line { e.stroke_color } else { e.color },
                            )
                        })
                        .collect::<Vec<_>>()
                });
                if targets.is_empty() {
                    return self.fail("No selected object supports this color");
                }
                for (id, width, original) in targets {
                    let color = match command {
                        HudCommand::FillColor(c) | HudCommand::LineColor(c) => c,
                        HudCommand::FillAlpha(a) | HudCommand::LineAlpha(a) => {
                            original & 0x00ffffff | u32::from(a) << 24
                        }
                        _ => return self.fail("Invalid color command"),
                    };
                    let result = if line {
                        let width = if width > 0. {
                            width
                        } else {
                            e6_ui::PenSettings::default().width
                        };
                        self.doc.set_outline(id, color, width)
                    } else {
                        self.doc.set_color(id, color)
                    };
                    if let Err(message) = result {
                        return self.fail(message);
                    }
                }
                self.doc.commit();
                self.dirty = true;
            }
            HudCommand::RotationHandles => {
                let elements = self.doc.elements();
                if !gesture::can_show_rotation(&elements, &self.selection) {
                    return self.fail("Select an unlocked shape or selection to rotate");
                }
                self.apply_tool(Tool::Select);
                self.gesture.show_rotation(&elements, &self.selection);
            }
            HudCommand::Pivot(pivot) => {
                if self.selection.len() > 1
                    && self.gesture.rotation_owner(&self.selection).is_some()
                {
                    let elements = self.doc.elements();
                    let selection = self.selection.clone();
                    let members = elements.iter().filter(|e| selection.contains(e.id));
                    if members.clone().any(|e| e.hidden || e.locked) {
                        return self.fail("Unlock and show all shapes before changing pivots");
                    }
                    for e in members.filter(|e| e.group.is_none() && e.supports_local_pivot()) {
                        if let Err(message) = self.set_pivot(e.id, pivot) {
                            return self.fail(message);
                        }
                    }
                    if let Some(m) = &mut self.gesture.multi_rotation {
                        m.place_groups(&elements, pivot);
                    }
                    self.doc.commit();
                    return;
                }
                let selected = self.selection.iter().next();
                if let Some(id) = selected.filter(|_| self.selection.len() == 1) {
                    if let Err(message) = self.set_pivot(id, pivot) {
                        self.fail(message);
                    } else {
                        self.doc.commit();
                    }
                } else {
                    self.fail("Select one shape to set its rotation center");
                }
            }
            HudCommand::Outline(pen) => {
                self.for_selected(|doc, id| doc.set_outline(id, pen.color, pen.width))
            }
            HudCommand::Present => {
                self.end_editing();
                let frames = self.presentation_frames();
                let start = frames
                    .iter()
                    .position(|e| self.selection.contains(e.id))
                    .or_else(|| {
                        self.doc.with_elements(|es| {
                            es.iter()
                                .filter(|e| self.selection.contains(e.id))
                                .find_map(|e| {
                                    let tag = e.frame.as_ref()?;
                                    frames.iter().position(|f| {
                                        e6_editor::catalog::story_key(f).is_some()
                                            && format!("el_{}", f.id.raw()) == *tag
                                    })
                                })
                        })
                    })
                    .unwrap_or(0);
                self.begin_path(start);
            }
            HudCommand::Undo | HudCommand::Redo => {
                let restore = match self.doc.history_selection(command == HudCommand::Redo) {
                    Ok(ids) => ids,
                    Err(error) => return self.fail(error.to_string()),
                };
                let (name, result) = if command == HudCommand::Undo {
                    ("undo", self.doc.undo())
                } else {
                    ("redo", self.doc.redo())
                };
                match result {
                    Err(err) => self.fail(format!("{name} failed: {err}")),
                    Ok(false) => {}
                    Ok(true) => {
                        self.gesture.end_rotation();
                        if let Some(ids) = restore {
                            self.selection.set(ids);
                        }
                        // A collaborator may since have deleted or hidden members.
                        let ids = self.doc.with_elements(|es| {
                            es.iter()
                                .filter(|e| !e.hidden && self.selection.contains(e.id))
                                .map(|e| e.id)
                                .collect::<Vec<_>>()
                        });
                        self.selection.set(ids);
                        self.dirty = true;
                    }
                }
            }
            HudCommand::ClearLocal => self.fail("Use reset_local with confirmation"),
            HudCommand::ToggleTheme => self.chrome.dark = !self.chrome.dark,
            HudCommand::Reset => {
                if let Err(message) = self.reset_recovery() {
                    self.fail(message);
                    return;
                }
                self.hud.notice = None;
                self.replace_doc(BoardDoc::new());
                if !self.room_first {
                    self.load_demo_board_if_unseeded();
                }
                self.dirty = true;
            }
            HudCommand::ToggleGrid => self.show_grid = !self.show_grid,
            HudCommand::Align(mode) => {
                self.apply_layout(|items| e6_editor::align::align_items(items, mode))
            }
            HudCommand::Grid(grid) => self.apply_layout(|items| grid.deltas(items)),
            HudCommand::Rotate(delta) => {
                self.transform_selection(e6_doc::SelectionTransform::Rotate(delta), true)
            }
            HudCommand::FlipHorizontal => {
                self.transform_selection(e6_doc::SelectionTransform::FlipHorizontal, true)
            }
            HudCommand::FlipVertical => {
                self.transform_selection(e6_doc::SelectionTransform::FlipVertical, true)
            }
            HudCommand::ExportJson
            | HudCommand::ExportSvg
            | HudCommand::ExportPng
            | HudCommand::ExportArtwork(..) => {
                if let Some((scope, format)) = artwork::toolbar_export(command)
                    && let Err(message) = self.download_artwork(scope, format)
                {
                    self.fail(message);
                }
            }
            HudCommand::BringToFront => self.for_selected(|doc, id| doc.bring_to_front(id)),
            HudCommand::SendToBack => self.for_selected(|doc, id| doc.send_to_back(id)),
            HudCommand::Group => {
                let ids: Vec<ElementId> = self.selection.iter().collect();
                if ids.len() >= 2 {
                    self.gesture.end_rotation();
                    if let Err(err) = self.doc.group(&ids) {
                        self.fail(format!("group failed: {err}"));
                    }
                    self.doc.commit();
                    self.dirty = true;
                }
            }
            HudCommand::Ungroup => {
                let ids: Vec<ElementId> = self.selection.iter().collect();
                if ids.is_empty() {
                    return;
                }
                self.gesture.end_rotation();
                if let Err(err) = self.doc.ungroup(&ids) {
                    self.fail(format!("ungroup failed: {err}"));
                }
                self.doc.commit();
                self.dirty = true;
            }
            HudCommand::ToggleLock => {
                let any_unlocked = self
                    .doc
                    .elements()
                    .iter()
                    .any(|e| self.selection.contains(e.id) && !e.locked);
                for id in self.selection.iter().collect::<Vec<_>>() {
                    if let Err(err) = self.doc.set_locked(id, any_unlocked) {
                        self.fail(format!("lock failed: {err}"));
                    }
                }
                self.doc.commit();
                self.dirty = true;
            }
            HudCommand::ShareEdit | HudCommand::ShareView | HudCommand::ShareAdmin => {
                #[cfg(target_arch = "wasm32")]
                if self.collab.is_some() {
                    match command {
                        HudCommand::ShareAdmin => self.copy_invite("admin"),
                        _ => self.copy_link(command == HudCommand::ShareView),
                    }
                } else {
                    self.start_share();
                }
            }
            HudCommand::RenameProfile => {
                #[cfg(target_arch = "wasm32")]
                if let Err(error) = self.change_display_name(&self.chrome.profile_name.clone()) {
                    self.fail(error);
                }
            }
            HudCommand::FindPointer => {
                #[cfg(target_arch = "wasm32")]
                if let Some(peer) = self.chrome.pointer_target.take()
                    && let Err(error) = self.find_pointer(&peer)
                {
                    self.fail(error);
                }
            }
            HudCommand::ToggleSketch => {
                let next = !self.doc.sketch();
                if let Err(err) = self.doc.set_sketch(next) {
                    self.fail(format!("sketch toggle failed: {err}"));
                }
                self.doc.commit();
                self.dirty = true;
            }
            HudCommand::OpenBoardFile | HudCommand::SaveBoardFile | HudCommand::InsertImage => {
                let result = match command {
                    HudCommand::OpenBoardFile => self.pick_board_file(),
                    HudCommand::SaveBoardFile => self.save_board_file(),
                    _ => self.pick_image_file(),
                };
                if let Err(error) = result {
                    self.fail(error);
                }
            }
        }
    }

    fn handle_panel_action(&mut self, action: e6_ui::PanelAction, elements: &[Element]) {
        match action {
            e6_ui::PanelAction::SetColor(color) => {
                for id in self.selection.iter().collect::<Vec<_>>() {
                    if let Err(err) = self.doc.set_color(id, color) {
                        self.fail(format!("sticky recolor failed: {err}"));
                    }
                }
                self.doc.commit();
                self.dirty = true;
            }
            e6_ui::PanelAction::ToggleLock(id) => {
                match self
                    .element(id)
                    .and_then(|e| self.doc.set_locked(id, !e.locked).map_err(api::error))
                {
                    Ok(()) => {
                        self.doc.commit();
                        self.dirty = true;
                    }
                    Err(e) => self.fail(e),
                }
            }
            e6_ui::PanelAction::ToggleHidden(id) => {
                let current = elements.iter().find(|e| e.id == id).map(|e| e.hidden);
                if let Some(hidden) = current {
                    if let Err(err) = self.doc.set_hidden(id, !hidden) {
                        self.fail(format!("visibility toggle failed: {err}"));
                    } else if !hidden && self.selection.contains(id) {
                        self.selection.toggle(id);
                    }
                    self.doc.commit();
                    self.dirty = true;
                }
            }
            e6_ui::PanelAction::Insert(entry) => self.insert_library_entry(entry),
        }
    }

    /// Stamp a library preset at the center of the current view.
    fn insert_library_entry(&mut self, entry: e6_ui::LibraryEntry) {
        use e6_ui::LibraryEntry;
        let center = Point::new(
            self.camera.origin.x + self.last_viewport.width / (2.0 * self.camera.zoom),
            self.camera.origin.y + self.last_viewport.height / (2.0 * self.camera.zoom),
        );
        let place = |offset: (f32, f32), size: (f32, f32)| {
            Aabb::from_min_size(
                Point::new(center.x + offset.0, center.y + offset.1),
                Size::new(size.0, size.1),
            )
        };
        let result = match entry {
            LibraryEntry::Emoji(symbol) => {
                let artwork = match e6_ui::emoji::artwork(symbol) {
                    Ok(artwork) => artwork,
                    Err(message) => return self.fail(message),
                };
                let s = artwork.bounds.size();
                let mut spec = ElementSpec::simple(
                    ElementKind::Rect,
                    place((-s.width * 0.5, -s.height * 0.5), (s.width, s.height)),
                    artwork.color,
                );
                spec.appearance = artwork.appearance;
                self.doc.insert_element(&spec)
            }
            LibraryEntry::Stamp(text, color) => {
                let mut stamp = ElementSpec::simple(
                    ElementKind::Sticky,
                    place((-40., -40.), (80., 80.)),
                    0xfffff5bc,
                )
                .with_text(text.into(), 44.);
                stamp.diagram.label_color = Some(color);
                self.doc.insert_element(&stamp)
            }
            LibraryEntry::Sticky => {
                let half = gesture::STICKY_SIZE * 0.5;
                return self.send(BoardCommand::Place {
                    tool: Tool::Sticky,
                    at: Point::new(center.x - half, center.y - half),
                });
            }
            LibraryEntry::Card => self.doc.insert_element(&ElementSpec::simple(
                ElementKind::Rect,
                place((-140.0, -80.0), (280.0, 160.0)),
                0xFF4C_8DFF,
            )),
            LibraryEntry::Heading => self.doc.insert_element(
                &ElementSpec::simple(
                    ElementKind::Text,
                    place((-360.0, -32.0), (720.0, 64.0)),
                    INK,
                )
                .with_text("Heading".into(), 48.0),
            ),
            LibraryEntry::Frame16x9 => self.doc.insert_element(
                &ElementSpec::simple(
                    ElementKind::Frame,
                    place((-640.0, -360.0), (1280.0, 720.0)),
                    0x0000_0000,
                )
                .outlined(0xFF7C_7CE8, 2.0)
                .with_text(format!("Section {}", self.doc.frames().len() + 1), 20.0),
            ),
            LibraryEntry::Diagram(template) => {
                if let Err(err) = self.insert_template(template.into(), self.chrome.scheme, false) {
                    self.fail(err);
                }
                return;
            }
            LibraryEntry::FlowTrio => {
                let inserted: Result<Vec<ElementId>, e6_doc::DocError> = (|| {
                    let a = self.doc.insert_element(
                        &ElementSpec::simple(
                            ElementKind::Rect,
                            place((-320.0, -40.0), (200.0, 80.0)),
                            0x0000_0000,
                        )
                        .outlined(INK, 2.0)
                        .with_text("A".into(), 28.0),
                    )?;
                    let b = self.doc.insert_element(
                        &ElementSpec::simple(
                            ElementKind::Rect,
                            place((120.0, -40.0), (200.0, 80.0)),
                            0x0000_0000,
                        )
                        .outlined(INK, 2.0)
                        .with_text("B".into(), 28.0),
                    )?;
                    let start = Point::new(center.x - 120., center.y);
                    let end = Point::new(center.x + 120., center.y);
                    let mut line = ElementSpec::simple(
                        ElementKind::Connector,
                        Aabb::from_two_points(start, end),
                        INK,
                    )
                    .outlined(INK, 2.)
                    .with_points(vec![start, end]);
                    line.diagram.anchors = [
                        Some(Anchor {
                            id: a,
                            side: Side::East,
                        }),
                        Some(Anchor {
                            id: b,
                            side: Side::West,
                        }),
                    ];
                    let connector = self.doc.insert_element(&line)?;
                    Ok(vec![a, b, connector])
                })();
                match inserted {
                    Ok(ids) => {
                        if let Err(err) = self.doc.group(&ids) {
                            log::error!("library group failed: {err}");
                        }
                        self.doc.commit();
                        self.dirty = true;
                        self.apply_tool(Tool::Select);
                        self.selection.set(ids);
                    }
                    Err(err) => self.fail(format!("library insert failed: {err}")),
                }
                return;
            }
        };
        match result {
            Ok(id) => {
                self.doc.commit();
                self.dirty = true;
                self.apply_tool(Tool::Select);
                self.selection.set([id]);
            }
            Err(err) => self.fail(format!("library insert failed: {err}")),
        }
    }

    /// Parse + expand the code panel text and stamp the blocks as frames.
    fn expand_mol(&mut self) {
        let text = self.chrome.code.text.clone();
        self.chrome.code.errors.clear();
        let document = match e6_dsl::parse(&text) {
            Ok(document) => document,
            Err(errors) => {
                self.chrome.code.errors = errors.iter().map(|err| err.to_string()).collect();
                return;
            }
        };
        let expansion = match e6_dsl::expand(&document, &e6_dsl::ExpandOptions::default()) {
            Ok(expansion) => expansion,
            Err(err) => {
                self.chrome.code.errors.push(err.to_string());
                return;
            }
        };
        if expansion.blocks.is_empty() {
            self.chrome
                .code
                .errors
                .push("nothing to expand: the document has no blocks".into());
            return;
        }

        // Re-apply: replace the previous generation (unlocked elements only).
        if self.mol_applied.is_some()
            && let Err(err) = self.doc.remove_by_provenance("mol:")
        {
            self.chrome
                .code
                .errors
                .push(format!("re-apply removal failed: {err}"));
            return;
        }
        self.mol_applied = Some(text.clone());

        let center = self.viewport_center_world();
        let mut cursor_x = center.x;
        let center_y = center.y;
        let mut placed_any = false;
        let mut all_bounds: Option<Aabb> = None;

        for (block_index, block) in expansion.blocks.iter().enumerate() {
            let mut block_bounds: Option<Aabb> = None;
            let extend = |bounds: Aabb, acc: &mut Option<Aabb>| {
                *acc = Some(match acc {
                    Some(existing) => existing.union(bounds),
                    None => bounds,
                });
            };
            for node in &block.nodes {
                extend(
                    Aabb::from_min_size(node.position, node.size),
                    &mut block_bounds,
                );
            }
            for edge in &block.edges {
                if let Some(edge_bounds) = Aabb::from_points(&edge.points) {
                    extend(edge_bounds, &mut block_bounds);
                }
            }
            let Some(local) = block_bounds else { continue };
            let target_min = Point::new(
                cursor_x - local.size().width * 0.5,
                center_y - local.size().height * 0.5,
            );
            let offset = Point::new(target_min.x - local.min.x, target_min.y - local.min.y);
            cursor_x = target_min.x + local.size().width + 120.0;

            let frame_bounds = Aabb::from_min_size(
                Point::new(target_min.x - 40.0, target_min.y - 70.0),
                Size::new(local.size().width + 80.0, local.size().height + 100.0),
            );
            let block_prefix = format!("mol:{block_index}:");
            let frame = self.doc.insert_element(
                &ElementSpec::simple(ElementKind::Frame, frame_bounds, 0x0000_0000)
                    .outlined(0xFF7C_7CE8, 2.0)
                    .with_text(block.title.clone(), 20.0)
                    .with_provenance(format!("{block_prefix}frame")),
            );
            if let Err(err) = frame {
                self.chrome
                    .code
                    .errors
                    .push(format!("frame insert failed: {err}"));
                continue;
            }

            const SLICE_PALETTE: [u32; 6] = [
                0xFF5B_8DEF,
                0xFFED_9A6C,
                0xFF7B_C47F,
                0xFFE4_647A,
                0xFF9B_7BDE,
                0xFF4C_BCD4,
            ];
            let mut block_ids: Vec<ElementId> = Vec::new();
            let mut ports = std::collections::HashMap::new();
            for (node_index, node) in block.nodes.iter().enumerate() {
                let node_bounds = Aabb::from_min_size(
                    Point::new(node.position.x + offset.x, node.position.y + offset.y),
                    node.size,
                );
                let mut points: Vec<Point> = node
                    .points
                    .iter()
                    .map(|point| Point::new(point.x + offset.x, point.y + offset.y))
                    .collect();
                let (kind, fill) = match block.kind {
                    e6_dsl::BlockKind::Mind => (ElementKind::Text, INK),
                    e6_dsl::BlockKind::Pie if !points.is_empty() => (
                        ElementKind::Sector,
                        SLICE_PALETTE[node_index % SLICE_PALETTE.len()],
                    ),
                    e6_dsl::BlockKind::Git => (ElementKind::Ellipse, INK),
                    _ => (ElementKind::Rect, 0x0000_0000),
                };
                let mut spec = ElementSpec::simple(kind, node_bounds, fill)
                    .with_text(node.label.clone(), 20.0)
                    .with_provenance(format!("{block_prefix}node:{}", node.id));
                if kind == ElementKind::Rect {
                    spec = spec.outlined(INK, 2.0);
                }
                if kind == ElementKind::Sector {
                    spec = spec.with_points(std::mem::take(&mut points));
                }
                match self.doc.insert_element(&spec) {
                    Ok(id) => {
                        let element = Element::new(id, kind, node_bounds, fill);
                        if element.is_node() {
                            ports.insert(node.id.as_str(), element);
                        }
                        block_ids.push(id);
                    }
                    Err(err) => self
                        .chrome
                        .code
                        .errors
                        .push(format!("node insert failed: {err}")),
                }
            }
            for (edge_index, edge) in block.edges.iter().enumerate() {
                let points = [
                    Point::new(edge.points[0].x + offset.x, edge.points[0].y + offset.y),
                    Point::new(edge.points[1].x + offset.x, edge.points[1].y + offset.y),
                ];
                // Sequence messages and Git lane edges have their own layout.
                // Bind only endpoints emitted on actual node ports.
                let anchor = |key: &str, point: Point| {
                    let node = ports.get(key)?;
                    let side = Side::ALL.into_iter().find(|&side| {
                        let p = node.port(side);
                        (p.x - point.x).hypot(p.y - point.y) < 0.01
                    })?;
                    Some(Anchor { id: node.id, side })
                };
                let mut spec = ElementSpec::simple(
                    ElementKind::Connector,
                    Aabb::from_two_points(points[0], points[1]),
                    INK,
                )
                .outlined(INK, 2.)
                .with_points(points.to_vec())
                .with_text(edge.label.clone().unwrap_or_default(), 16.)
                .with_provenance(format!("{block_prefix}edge:{edge_index}"));
                spec.diagram.anchors = [anchor(&edge.from, points[0]), anchor(&edge.to, points[1])];
                if let Err(err) = self.doc.insert_element(&spec) {
                    self.chrome
                        .code
                        .errors
                        .push(format!("edge insert failed: {err}"));
                }
            }
            placed_any = true;
            let frame_id = frame.ok();
            if let Some(frame_id) = frame_id {
                block_ids.push(frame_id);
            }
            for id in &block_ids {
                if let Err(err) = self.doc.reattach_to_frame(*id) {
                    log::error!("frame reattach failed for {id:?}: {err}");
                }
            }
            extend(frame_bounds, &mut all_bounds);
        }

        if placed_any {
            self.doc.commit();
            self.dirty = true;
            self.selection.clear();
            if let Some(bounds) = all_bounds {
                self.camera = Self::camera_fit(bounds, self.last_viewport);
            }
        } else {
            self.chrome
                .code
                .errors
                .push("expansion produced no placeable content".into());
        }
    }

    /// Convert imported Mermaid text into mol in the editor, logging warnings.
    fn import_mermaid(&mut self) {
        let text = self.chrome.code.text.clone();
        self.chrome.code.errors.clear();
        match e6_dsl::import_mermaid(&text) {
            Ok(conversion) => {
                for warning in &conversion.warnings {
                    log::info!("mermaid import: {warning}");
                }
                self.chrome.code.text = conversion.mol;
            }
            Err(err) => self.chrome.code.errors.push(err),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn room_link(&self, view: bool) -> Result<String, String> {
        self.invite_link(if view { "viewer" } else { "editor" })
    }

    #[cfg(target_arch = "wasm32")]
    fn copy_link(&mut self, view: bool) {
        self.copy_invite(if view { "viewer" } else { "editor" });
    }

    #[cfg(target_arch = "wasm32")]
    fn start_share(&mut self) {
        if !account::can_use_multiplayer() {
            self.notify("Sign in with Shauth to share a board.");
            return;
        }
        if self.join_flow.is_some() {
            return;
        }
        self.copy_on_join = true;
        self.notify("creating room...");
        self.join_flow = Some(crate::collab_ws::JoinFlow::start(
            self.relay_http_base.as_str(),
        ));
    }

    /// Build the collab session once the join flow produced a transport.
    #[cfg(target_arch = "wasm32")]
    fn build_session(&mut self, transport: crate::collab_ws::Transport) {
        let peer = format!("p{:016x}", self.doc.enable_sharing());
        // Stable, cheap tint from the peer string (palette spread, not security).
        let tint_byte = 60 + (peer.bytes().map(u32::from).sum::<u32>() % 160);
        let Some(room) = self.join_flow.as_ref().and_then(|flow| flow.take_room()) else {
            self.notify("The relay did not return a room");
            return;
        };
        let initial_sync_pending = room.created;
        let owner_saved = if room.created
            && room.editor_token.as_deref() != Some(room.token.as_str())
        {
            match multiplayer::remember_owner(&self.relay_http_base, &room.room_id, &room.token) {
                Ok(()) => true,
                Err(error) => {
                    self.fail(error);
                    false
                }
            }
        } else {
            false
        };
        let guest = format!("Guest {}", &peer[1..7]);
        let name = match multiplayer::profile_name(&guest) {
            Ok(name) => name,
            Err(error) => {
                self.fail(error);
                guest
            }
        };
        let outbox = crate::room_outbox::Outbox::new(&self.relay_http_base, &room.room_id);
        self.collab = Some(CollabSession {
            identity: ClientIdentity {
                peer: peer.clone(),
                name,
                color: 0xFF00_0000 | 0x00_8888 | (tint_byte << 16),
            },
            room,
            transport: Some(transport),
            relay_http_base: self.relay_http_base.clone(),
            sent: None,
            ordered_updates: false,
            commit_acks: false,
            commits: Default::default(),
            outbox,
            leave_guard: None,
            sync_pending: false,
            initial_sync_pending,
            phase: transition(Phase::Disconnected, SessionEvent::Connect).0,
            handshake_started: Instant::now(),
            presence_throttle: SendThrottle::default(),
            backoff: Backoff::default(),
            reconnect_at: None,
            read_only: true,
            last_ping_sent: None,
            last_pong_at: None,
            remote_cursors: Vec::new(),
            connection_peer: None,
            people: Vec::new(),
            role: RoomRole::Viewer,
            share: Default::default(),
            owner_saved,
            owner_name: None,
        });
    }

    /// Reopen the socket to the same room after a drop. The room and token are reused —
    /// no new room is created — and the server greeting merges the current snapshot.
    #[cfg(target_arch = "wasm32")]
    fn start_reconnect(&mut self) {
        let Some(session) = self.collab.as_mut() else {
            return;
        };
        let url = crate::collab_ws::to_ws_url(&session.relay_http_base, &session.room);
        let Some(flow) = self.join_flow.as_ref() else {
            self.notify("Missing room event queue");
            return;
        };
        match flow.reconnect(&url) {
            Ok(transport) => {
                session.transport = Some(transport);
                session.phase = transition(session.phase, SessionEvent::Connect).0;
                session.handshake_started = Instant::now();
                session.sent = None;
                session.ordered_updates = false;
                session.commit_acks = false;
                session.last_ping_sent = None;
                session.last_pong_at = None;
                session.reconnect_at = None;
                // Announce our (possibly divergent) history; redundant batches merge
                // idempotently on every peer.
                log::info!("reconnecting to room {}", session.room.room_id);
            }
            Err(err) => {
                let delay = session.backoff.fail();
                session.reconnect_at = Some(Instant::now() + delay);
                log::warn!("reconnect failed ({err}); retrying in {delay:?}");
            }
        }
    }

    /// The first batch repairs any gap from a previous connection.
    #[cfg(target_arch = "wasm32")]
    fn flush_sync(&mut self) {
        let Some(session) = self.collab.as_mut().filter(|session| {
            session.sync_pending
                && session.outbox.ready_to_send(
                    &self.doc,
                    session.commits.confirmed(),
                    session.initial_sync_pending,
                )
                && session.commits.awaiting().is_none()
                && transition(session.phase, SessionEvent::Send).1 == SessionAction::Push
        }) else {
            return;
        };
        let Some(transport) = session
            .transport
            .as_ref()
            .filter(|transport| transport.is_open())
        else {
            return;
        };
        match self.doc.updates_after(session.sent.as_ref()) {
            Ok(Some((batch, version))) => {
                let frame = if session.commit_acks {
                    let pending = PendingRoomUpdate {
                        cursor: version,
                        records: session.outbox.records.capture(),
                        started: Instant::now(),
                    };
                    let id = match session.commits.start(self.doc.local_revision(), pending) {
                        Ok(id) => id,
                        Err(error) => {
                            log::error!("{error}");
                            self.notify(error);
                            return;
                        }
                    };
                    let mut frame = Vec::with_capacity(9 + batch.len());
                    frame.push(frame::TAG_TRACKED_BATCH);
                    frame.extend_from_slice(&id.to_be_bytes());
                    frame.extend_from_slice(&batch);
                    frame
                } else {
                    session.sent = session.ordered_updates.then_some(version);
                    frame::wrap(frame::TAG_BATCH, &batch)
                };
                if let Err(error) = transport.send(frame) {
                    self.retry_room(format!("Could not send board changes: {error}"));
                    return;
                }
                session.sync_pending = false;
            }
            Ok(None) => session.sync_pending = false,
            Err(error) => {
                log::error!("update export failed: {error}");
                self.notify("Could not send board changes. Retrying…");
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn update_room_leave_guard(&mut self) {
        let Some(session) = self.collab.as_mut() else {
            return;
        };
        if !session.unprotected_changes(&self.doc) {
            session.leave_guard = None;
        } else if session.leave_guard.is_none() {
            match crate::collab_ws::LeaveGuard::install() {
                Ok(guard) => session.leave_guard = Some(guard),
                Err(error) => {
                    self.fail(format!("Could not enable the room leave warning: {error}"))
                }
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn poll_room_outbox(&mut self) {
        let Some(session) = self.collab.as_mut() else {
            return;
        };
        let restored = session.outbox.restored();
        let result = session
            .outbox
            .poll(session.phase == Phase::Writer, &self.doc);
        if !restored && session.outbox.restored() {
            session.sync_pending = true;
            if self.links.waiting_for_room {
                self.links.waiting_for_room = false;
                self.fitted = false;
            }
        }
        if let Err(error) = result {
            self.fail(error);
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn save_room_outbox(&mut self) {
        if let Some(session) = self.collab.as_mut().filter(|session| !session.read_only)
            && let Err(error) = session.outbox.save(
                &self.doc,
                &session.identity.peer,
                session.commits.confirmed(),
                session.initial_sync_pending,
            )
        {
            self.fail(error);
        }
    }

    /// Surface transient messages in the HUD.
    fn notify(&mut self, message: impl Into<String>) {
        self.hud.notice = Some(message.into());
        self.hud.notice_until = Some(Instant::now() + Duration::from_secs(8));
    }

    #[cfg(target_arch = "wasm32")]
    fn retry_room(&mut self, message: impl Into<String>) {
        let Some(session) = self.collab.as_mut() else {
            return;
        };
        if session.transport.take().is_none() {
            return;
        }
        session.phase = transition(session.phase, SessionEvent::Disconnect).0;
        session.commits.disconnect();
        session.remote_cursors.clear();
        session.people.clear();
        session.connection_peer = None;
        let delay = session.backoff.fail();
        session.reconnect_at = Some(Instant::now() + delay);
        let message = message.into();
        log::warn!(
            "room {}: {message}; reconnecting in {delay:?}",
            session.room.room_id
        );
        self.notify(format!("{message}. Reconnecting…"));
    }

    /// Apply one inbound socket event.
    #[cfg(target_arch = "wasm32")]
    fn handle_ws_event(&mut self, event: crate::collab_ws::WsEvent) {
        use crate::collab_ws::WsEvent;
        match event {
            WsEvent::Failed(message) => {
                self.join_flow = None;
                self.notify(format!("Could not join the room: {message}"));
            }
            WsEvent::Closed => self.retry_room("Connection to the room closed"),
            WsEvent::Frame(bytes) => {
                let Some(session) = self
                    .collab
                    .as_mut()
                    .filter(|session| session.transport.is_some())
                else {
                    return;
                };
                let Some((tag, payload)) = frame::unwrap(&bytes) else {
                    self.retry_room("The relay sent an empty frame");
                    return;
                };
                match tag {
                    frame::TAG_PONG => {
                        session.last_pong_at = Some(Instant::now());
                    }
                    frame::TAG_SNAPSHOT => {
                        let (next, action) =
                            transition(session.phase, SessionEvent::SnapshotApplied);
                        if action != SessionAction::Accept {
                            self.retry_room("The relay sent an unexpected board snapshot");
                            return;
                        }
                        if let Err(error) = self.doc.merge_snapshot(payload) {
                            self.retry_room(format!("Could not apply the room snapshot: {error}"));
                            return;
                        }
                        session.phase = next;
                        session.outbox.received_history();
                        log::info!("board snapshot applied ({} bytes)", payload.len());
                    }
                    frame::TAG_WELCOME => {
                        let welcome = match serde_json::from_slice::<Welcome>(payload) {
                            Ok(welcome) => welcome,
                            Err(error) => {
                                self.retry_room(format!(
                                    "Could not read the relay welcome: {error}"
                                ));
                                return;
                            }
                        };
                        let event = if welcome.read_only {
                            SessionEvent::ReadWelcome
                        } else {
                            SessionEvent::WriteWelcome
                        };
                        let (next, action) = transition(session.phase, event);
                        if action != SessionAction::Accept {
                            self.retry_room(
                                "The relay granted access before a valid room snapshot",
                            );
                            return;
                        }
                        session.phase = next;
                        session.backoff.reset();
                        if session.read_only && !welcome.read_only {
                            self.gesture.tool = Tool::Select;
                        }
                        session.read_only = welcome.read_only;
                        session.ordered_updates = welcome.ordered_updates;
                        session.commit_acks = welcome.commit_acks;
                        session.sync_pending = !welcome.read_only;
                        if !welcome.read_only {
                            session.outbox.load();
                        }
                        if self.links.waiting_for_room
                            && (welcome.read_only || session.outbox.restored())
                        {
                            self.links.waiting_for_room = false;
                            self.fitted = false;
                        }
                        let copy =
                            self.copy_on_join && session.room.created && !session.commit_acks;
                        let view_only = welcome.read_only;
                        let profile = session.apply_welcome_people(welcome);
                        self.notify(if view_only {
                            log::info!("view-only session");
                            "view-only session"
                        } else {
                            "connected to the room"
                        });
                        if let Err(error) = profile {
                            self.fail(error);
                        }
                        if copy {
                            self.copy_on_join = false;
                            self.copy_link(false);
                        }
                    }
                    frame::TAG_COMMITTED if session.commit_acks => {
                        let Ok(bytes) = <[u8; 8]>::try_from(payload) else {
                            self.retry_room("The relay sent an invalid commit receipt");
                            return;
                        };
                        let id = u64::from_be_bytes(bytes);
                        if let Some(update) = session.commits.confirm(id) {
                            session.sent = session.ordered_updates.then_some(update.cursor);
                            session.outbox.records.confirm(update.records);
                            session.initial_sync_pending = false;
                            if self.copy_on_join && session.room.created {
                                let owner_room =
                                    session.owner_saved.then(|| session.room.room_id.clone());
                                self.copy_on_join = false;
                                self.copy_link(false);
                                if let Some(room) = owner_room
                                    && let Err(error) = self.open_owner_address(&room)
                                {
                                    self.fail(error);
                                }
                            }
                        } else {
                            log::warn!("The relay sent a receipt for an unknown room update");
                        }
                    }
                    frame::TAG_BATCH => {
                        if !session.phase.is_ready() {
                            self.retry_room("The relay sent board changes before granting access");
                            return;
                        }
                        let result = if session.ordered_updates {
                            self.doc.apply_ordered_remote(payload)
                        } else {
                            self.doc.apply_remote(payload)
                        };
                        if let Err(error) = result {
                            self.retry_room(format!("Could not apply a room update: {error}"));
                        } else {
                            session.outbox.received_history();
                            log::info!("remote board update applied ({} bytes)", payload.len());
                        }
                    }
                    frame::TAG_ROSTER if session.phase.is_ready() => {
                        match serde_json::from_slice::<Vec<RoomPerson>>(payload) {
                            Ok(roster) => {
                                if let Some(owner) =
                                    roster.iter().find(|person| person.role == RoomRole::Owner)
                                {
                                    session.owner_name = Some(owner.name.clone());
                                }
                                session.people = roster;
                                session.remote_cursors.retain(|cursor| {
                                    session
                                        .people
                                        .iter()
                                        .any(|person| person.peer == cursor.peer)
                                });
                            }
                            Err(error) => log::error!("Could not read the room roster: {error}"),
                        }
                    }
                    frame::TAG_PRESENCE if session.phase.is_ready() => {
                        match e6_collab::presence_from_json(payload) {
                            Ok(update) => {
                                let peer = update.identity.peer;
                                let name = update.identity.name;
                                let at = update.cursor;
                                let color = update.identity.color;
                                let seen = Instant::now();
                                if session.identity.peer == peer
                                    || session.connection_peer.as_deref() == Some(peer.as_str())
                                {
                                    return;
                                }
                                if session.connection_peer.is_some()
                                    && !session.people.iter().any(|person| person.peer == peer)
                                {
                                    return;
                                }
                                let cursors = &mut session.remote_cursors;
                                let cursor = RemoteCursor {
                                    peer,
                                    name,
                                    color,
                                    at,
                                    seen,
                                };
                                if let Some(slot) = cursors
                                    .iter_mut()
                                    .find(|existing| existing.peer == cursor.peer)
                                {
                                    *slot = cursor;
                                } else {
                                    cursors.push(cursor);
                                }
                            }
                            Err(err) => log::error!("{err}"),
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn room_liveness(&mut self, now: Instant) -> Option<String> {
        const PING_INTERVAL: Duration = Duration::from_secs(5);
        const ROOM_TIMEOUT: Duration = Duration::from_secs(15);
        let session = self.collab.as_mut()?;
        session
            .remote_cursors
            .retain(|cursor| now.duration_since(cursor.seen) < ROOM_TIMEOUT);
        let transport = session.transport.as_ref()?;
        if !session.phase.is_ready() {
            return (now.duration_since(session.handshake_started) >= ROOM_TIMEOUT)
                .then(|| "Timed out waiting for the room snapshot and access grant".into());
        }
        if session
            .commits
            .awaiting()
            .is_some_and(|update| now.duration_since(update.started) >= ROOM_TIMEOUT)
        {
            return Some("The relay has not confirmed the board changes".into());
        }
        if e6_collab::pong_timed_out(
            session.last_ping_sent,
            session.last_pong_at,
            now,
            ROOM_TIMEOUT,
        ) {
            return Some("The room stopped responding".into());
        }
        if !transport.is_open() {
            return Some("Connection to the room closed".into());
        }
        if e6_collab::ping_due(
            session.last_ping_sent,
            session.last_pong_at,
            now,
            PING_INTERVAL,
        ) {
            session.last_ping_sent = Some(now);
            if let Err(error) = transport.send(frame::wrap(frame::TAG_PING, &[0])) {
                return Some(format!("Could not reach the room: {error}"));
            }
        }
        None
    }

    /// Center of the canvas in world space.
    fn viewport_center_world(&self) -> Point {
        Point::new(
            self.camera.origin.x + self.last_viewport.width / (2.0 * self.camera.zoom),
            self.camera.origin.y + self.last_viewport.height / (2.0 * self.camera.zoom),
        )
    }

    fn apply_layout(
        &mut self,
        layout: impl FnOnce(&[e6_editor::align::Item]) -> Result<Vec<(ElementId, Point)>, &'static str>,
    ) {
        let result = self.doc.with_elements(|es| {
            let items =
                e6_editor::align::items(es.iter().filter(|e| self.selection.contains(e.id)));
            layout(&items)
        });
        let deltas = match result {
            Ok(deltas) => deltas,
            Err(message) => return self.fail(message),
        };
        let edits: Vec<_> = deltas
            .into_iter()
            .filter(|(_, delta)| *delta != Point::ZERO)
            .map(|(id, delta)| {
                (
                    id,
                    e6_doc::GeometryEdit::Translate {
                        dx: delta.x,
                        dy: delta.y,
                    },
                )
            })
            .collect();
        if !edits.is_empty() {
            self.apply_geometry_edits(&edits);
            self.doc.commit();
        }
    }

    fn for_selected(&mut self, op: impl Fn(&BoardDoc, ElementId) -> Result<(), e6_doc::DocError>) {
        let ids: Vec<ElementId> = self.selection.iter().collect();
        if ids.is_empty() {
            return;
        }
        for id in &ids {
            if let Err(err) = op(&self.doc, *id) {
                self.fail(format!("z-order op failed: {err}"));
            }
        }
        self.doc.commit();
        self.dirty = true;
    }

    /// A key press from this frame's event stream with the modifiers captured on
    /// that same event. The shared `input.modifiers` state is unreliable on web —
    /// egui clears it between the DOM keydown and the frame read when the text
    /// agent's focus changes — so every modifier shortcut reads per-event state.
    fn key_pressed_with_modifiers(ctx: &egui::Context, key: egui::Key) -> Option<egui::Modifiers> {
        ctx.input(|input| {
            input.events.iter().rev().find_map(|event| match event {
                egui::Event::Key {
                    key: event_key,
                    pressed: true,
                    modifiers,
                    ..
                } if *event_key == key => Some(*modifiers),
                _ => None,
            })
        })
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        // Read per-event key state (see key_pressed_with_modifiers): the
        // global queue is cleared by text-agent focus churn on room-first
        // pages, so shortcuts poll each key individually.
        use egui::Key;
        if (self.editing.is_some() || !ctx.text_edit_focused())
            && !self.selection.is_empty()
            && let Some(e) = self.doc.with_elements(|es| {
                es.iter()
                    .find(|e| self.selection.contains(e.id) && e.can_label())
                    .cloned()
            })
        {
            let t = e.diagram.typography;
            for (key, change) in [
                (Key::B, e6_ui::TextChange::Bold(!t.bold)),
                (Key::I, e6_ui::TextChange::Italic(!t.italic)),
                (Key::U, e6_ui::TextChange::Underline(!t.underline)),
            ] {
                if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, key)) {
                    self.run_hud_command(HudCommand::Format(change));
                    return;
                }
            }
        }
        if self.editing.is_none() && !ctx.text_edit_focused() {
            // Tool shortcuts own a single unmodified key. Shifted letters
            // and composed text can still start a label on a selected shape.
            let plain_key = ctx.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::Text(s) => Some(s.chars().count()),
                        _ => None,
                    })
                    .sum::<usize>()
                    <= 1
            });
            for (key, t) in [
                (Key::V, Tool::Select),
                (Key::H, Tool::Pan),
                (Key::P, Tool::Pen),
                (Key::B, Tool::Bezier),
                (Key::E, Tool::Eraser),
                (Key::N, Tool::Sticky),
                (Key::T, Tool::Text),
                (Key::S, Tool::Rect),
                (Key::O, Tool::Ellipse),
                (Key::L, Tool::Line),
                (Key::F, Tool::Frame),
                (Key::C, Tool::Comment),
                (Key::A, Tool::Connector),
            ] {
                if plain_key
                    && Self::key_pressed_with_modifiers(ctx, key).is_some_and(|m| m.is_none())
                {
                    if self.chrome.panel.is_some() {
                        self.send(BoardCommand::Panel { tab: None });
                    }
                    self.run_hud_command(HudCommand::Tool(t));
                    return;
                }
            }
            if self.selection.len() == 1
                && self.gesture.tool == Tool::Select
                && let Some(id) = self.doc.with_elements(|elements| {
                    elements
                        .iter()
                        .find(|e| {
                            self.selection.contains(e.id) && e.can_label() && !e.locked && !e.hidden
                        })
                        .map(|e| e.id)
                })
            {
                let enter = Self::key_pressed_with_modifiers(ctx, Key::Enter)
                    .is_some_and(|m| !m.ctrl && !m.command);
                let typed = ctx.input(|i| {
                    i.events
                        .iter()
                        .filter_map(|event| match event {
                            egui::Event::Text(s)
                                if !s.trim().is_empty()
                                    && !s.chars().all(|c| c.is_ascii_digit()) =>
                            {
                                Some(s.as_str())
                            }
                            _ => None,
                        })
                        .collect::<String>()
                });
                if enter || ctx.input(|i| i.key_pressed(Key::F2)) || !typed.is_empty() {
                    self.send(BoardCommand::Toolbar {
                        command: HudCommand::EditLabel(id),
                    });
                    if !typed.is_empty() {
                        self.send(BoardCommand::Label {
                            id: id.into(),
                            text: typed,
                        });
                    }
                    return;
                }
            }
            let clip = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Copy if !self.selection.is_empty() => {
                        Some(e6_editor::shortcut::ShortcutAction::CopySelection)
                    }
                    egui::Event::Cut if !self.selection.is_empty() => {
                        Some(e6_editor::shortcut::ShortcutAction::CutSelection)
                    }
                    egui::Event::Paste(_) if !self.clipboard.is_empty() => {
                        Some(e6_editor::shortcut::ShortcutAction::Paste)
                    }
                    _ => None,
                })
            });
            if let Some(action) = clip {
                self.run_shortcut_action(action);
                return;
            }
        }
        use e6_editor::shortcut::ShortcutKey as K;
        let tracked = [
            (Key::C, K::C),
            (Key::X, K::X),
            (Key::V, K::V),
            (Key::ArrowUp, K::ArrowUp),
            (Key::ArrowLeft, K::ArrowLeft),
            (Key::ArrowDown, K::ArrowDown),
            (Key::ArrowRight, K::ArrowRight),
            (egui::Key::Escape, e6_editor::shortcut::ShortcutKey::Escape),
            (egui::Key::Delete, e6_editor::shortcut::ShortcutKey::Delete),
            (
                egui::Key::Backspace,
                e6_editor::shortcut::ShortcutKey::Backspace,
            ),
            (egui::Key::R, e6_editor::shortcut::ShortcutKey::R),
            (egui::Key::D, e6_editor::shortcut::ShortcutKey::D),
            (egui::Key::E, e6_editor::shortcut::ShortcutKey::E),
            (egui::Key::Z, e6_editor::shortcut::ShortcutKey::Z),
            (egui::Key::Y, e6_editor::shortcut::ShortcutKey::Y),
            (egui::Key::Enter, e6_editor::shortcut::ShortcutKey::Enter),
            (egui::Key::A, e6_editor::shortcut::ShortcutKey::A),
            (egui::Key::G, e6_editor::shortcut::ShortcutKey::G),
            (
                egui::Key::CloseBracket,
                e6_editor::shortcut::ShortcutKey::BracketRight,
            ),
            (
                egui::Key::OpenBracket,
                e6_editor::shortcut::ShortcutKey::BracketLeft,
            ),
        ];
        let digits: [(egui::Key, u8); 9] = [
            (egui::Key::Num1, 1),
            (egui::Key::Num2, 2),
            (egui::Key::Num3, 3),
            (egui::Key::Num4, 4),
            (egui::Key::Num5, 5),
            (egui::Key::Num6, 6),
            (egui::Key::Num7, 7),
            (egui::Key::Num8, 8),
            (egui::Key::Num9, 9),
        ];

        // The pressed key this frame, in board precedence order.
        let pressed = tracked
            .into_iter()
            .chain(
                digits
                    .into_iter()
                    .map(|(key, d)| (key, e6_editor::shortcut::ShortcutKey::Digit(d))),
            )
            .find_map(|(egui_key, shortcut_key)| {
                Self::key_pressed_with_modifiers(ctx, egui_key).map(|mods| (shortcut_key, mods))
            });

        let Some((key, mods)) = pressed else {
            return;
        };
        let action = e6_editor::shortcut::shortcut_action(
            key,
            e6_editor::shortcut::ShortcutMods {
                command: mods.command,
                ctrl: mods.ctrl,
                shift: mods.shift,
            },
            e6_editor::shortcut::ShortcutContext {
                editing: self.editing.is_some(),
                keyboard_busy: self.editing.is_some() || ctx.text_edit_focused(),
                has_selection: !self.selection.is_empty(),
                clipboard_nonempty: !self.clipboard.is_empty(),
            },
        );
        let Some(action) = action else {
            return;
        };
        self.run_shortcut_action(action);
    }

    /// Execute a keyboard action resolved by the pure shortcut mapping.
    fn run_shortcut_action(&mut self, action: e6_editor::shortcut::ShortcutAction) {
        self.send(BoardCommand::Shortcut { action });
    }
    fn perform_shortcut(&mut self, action: e6_editor::shortcut::ShortcutAction) {
        use e6_editor::shortcut::ShortcutAction;
        if matches!(
            action,
            ShortcutAction::DeleteSelection
                | ShortcutAction::NudgeSelection { .. }
                | ShortcutAction::RotateSelection
                | ShortcutAction::CutSelection
                | ShortcutAction::Group
                | ShortcutAction::Ungroup
                | ShortcutAction::BringToFront
                | ShortcutAction::SendToBack
        ) && self.doc.with_elements(|es| {
            es.iter()
                .any(|e| self.selection.contains(e.id) && (e.hidden || e.locked))
        }) {
            return self.fail("Selection contains a locked or hidden object");
        }
        match action {
            ShortcutAction::ExpandMol => self.expand_mol(),
            ShortcutAction::CancelGesture => {
                // While editing, the inline editor owns Escape (it applies its
                // buffer and closes in draw_text_editor, so queued keystrokes
                // survive); the pure mapping defers when editing is open.
                let commands = e6_editor::gesture::cancel(&mut self.gesture);
                for command in commands {
                    self.apply_command(command);
                }
                self.chrome.panel = None;
                self.chrome.repeat = false;
                self.pending_press = None;
                self.gesture.tool = Tool::Select;
            }
            ShortcutAction::DeleteSelection => self.delete_selection(),
            ShortcutAction::RotateSelection => self.transform_selection(
                e6_doc::SelectionTransform::Rotate(15_f32.to_radians()),
                true,
            ),
            ShortcutAction::NudgeSelection { dx, dy } => {
                // Screen pixels -> world units; the burst commits as one
                // undo step after the arrows settle.
                let wx = dx * self.pixels_per_point / self.camera.zoom;
                let wy = dy * self.pixels_per_point / self.camera.zoom;
                let edits: Vec<_> = self
                    .selection
                    .iter()
                    .map(|id| (id, e6_doc::GeometryEdit::Translate { dx: wx, dy: wy }))
                    .collect();
                self.apply_geometry_edits(&edits);
                self.nudge_burst = true;
                self.last_nudge = Some(Instant::now());
            }
            ShortcutAction::DuplicateSelection => self.duplicate_selection(),
            ShortcutAction::CopySelection => self.clipboard = self.copy_set(),
            ShortcutAction::CutSelection => {
                self.clipboard = self.copy_set();
                self.delete_selection();
            }
            ShortcutAction::Paste => self.paste_clipboard(),
            ShortcutAction::ExportSvg => self.run_hud_command(HudCommand::ExportSvg),
            ShortcutAction::ExportPng => self.run_hud_command(HudCommand::ExportPng),
            ShortcutAction::Undo => self.run_hud_command(HudCommand::Undo),
            ShortcutAction::Redo => self.run_hud_command(HudCommand::Redo),
            ShortcutAction::ApplyTool(tool) => self.run_hud_command(HudCommand::Tool(tool)),
            ShortcutAction::SelectAll => {
                let ids: Vec<ElementId> = self
                    .doc
                    .elements()
                    .iter()
                    .filter(|e| !e.hidden && !e.locked)
                    .map(|e| e.id)
                    .collect();
                self.selection.set(ids);
            }
            ShortcutAction::Group => self.run_hud_command(HudCommand::Group),
            ShortcutAction::Ungroup => self.run_hud_command(HudCommand::Ungroup),
            ShortcutAction::BringToFront => self.run_hud_command(HudCommand::BringToFront),
            ShortcutAction::SendToBack => self.run_hud_command(HudCommand::SendToBack),
        }
    }
    /// Switch tools the way a tool-bar click does: leave text editing, drop any
    /// in-flight draft and marquee.
    fn apply_tool(&mut self, tool: Tool) {
        self.pending_press = None;
        if !matches!(
            tool,
            Tool::Rect | Tool::Ellipse | Tool::Connector | Tool::Line
        ) {
            self.chrome.repeat = false;
        }
        if self.editing.is_some() {
            self.end_editing();
        }
        if tool != Tool::Select {
            self.selection.clear();
        }
        if tool == Tool::Ellipse {
            self.chrome.form = Form::Ellipse;
        }
        if tool == Tool::Rect && self.chrome.form == Form::Ellipse {
            self.chrome.form = Form::Rectangle;
        }
        self.gesture = gesture::GestureState {
            tool,
            ..Default::default()
        };
    }

    /// Wheel pans the hovered canvas. Pinch or command-wheel zooms at the pointer.
    /// One touch can already have started a draft when the second arrives.
    /// Keep ownership through the final release, including a synthesized click.
    fn pinch(&mut self, response: &egui::Response, viewport: CanvasViewport) -> bool {
        let (touch, down) = response.ctx.input(|i| (i.multi_touch(), i.any_touches()));
        if !self.pinching
            && let Some(t) = touch
            && viewport.rect.contains(t.center_pos)
            && response.ctx.layer_id_at(t.center_pos) == Some(response.layer_id)
        {
            self.pinching = true;
            self.pending_press = None;
            self.pan_drag = false;
            for command in gesture::cancel(&mut self.gesture) {
                if !matches!(command, gesture::Command::ClearSelection) {
                    self.apply_command(command);
                }
            }
        }
        if !self.pinching {
            return false;
        }
        self.pinching = down;
        if let Some(t) = touch {
            let d = t.translation_delta * viewport.pixels_per_point;
            if d.is_finite() && d != egui::Vec2::ZERO {
                self.send(BoardCommand::Pan {
                    delta: Point::new(d.x, d.y),
                });
            }
            if t.zoom_delta.is_finite() && t.zoom_delta > 0. && t.zoom_delta != 1. {
                self.send(BoardCommand::Zoom {
                    at: viewport.local_pixels(t.center_pos),
                    factor: t.zoom_delta,
                });
            }
        }
        true
    }

    fn handle_camera_input(&mut self, response: &egui::Response, viewport: CanvasViewport) {
        // Smoothed wheel events outlive their source. A fit command or a scroll
        // inside a flyout must never leak residual motion into the next view.
        if response.ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::MouseWheel { .. }))
        }) {
            self.wheel_on_canvas = response.hovered();
        }
        let Some(pos) = response.hover_pos() else {
            return;
        };
        let pointer = viewport.local_pixels(pos);
        let (scroll, zoom_delta, zoom_modifier) = response.ctx.input(|input| {
            (
                if self.wheel_on_canvas {
                    input.translation_delta()
                } else {
                    egui::Vec2::ZERO
                },
                input.zoom_delta(),
                input.modifiers.command || input.modifiers.ctrl,
            )
        });
        match e6_scene::camera::wheel_zoom_factor(zoom_delta, scroll.y, zoom_modifier) {
            Some(factor) => self.send(BoardCommand::Zoom {
                at: pointer,
                factor,
            }),
            None if scroll != egui::Vec2::ZERO => self.send(BoardCommand::Pan {
                delta: Point::new(
                    scroll.x * viewport.pixels_per_point,
                    scroll.y * viewport.pixels_per_point,
                ),
            }),
            None => {}
        }
        #[cfg(target_arch = "wasm32")]
        if self.collab.is_some() {
            self.broadcast_presence(self.camera.screen_to_world(pointer), Instant::now());
        }
    }

    /// Web-only: push this client's cursor presence if the send window is open.
    #[cfg(target_arch = "wasm32")]
    fn broadcast_presence(&mut self, world: Point, now: Instant) {
        let Some(session) = self.collab.as_mut() else {
            return;
        };
        if !session.phase.is_ready()
            || !session
                .transport
                .as_ref()
                .is_some_and(|transport| transport.is_open())
            || !session.presence_throttle.ready(now)
        {
            return;
        }
        let update = e6_collab::PresenceUpdate {
            identity: session.identity.clone(),
            cursor: world,
        };
        let frame = frame::wrap(frame::TAG_PRESENCE, presence_json(&update).as_bytes());
        if let Some(transport) = session.transport.as_ref()
            && let Err(err) = transport.send(frame)
        {
            log::error!("presence send failed: {err}");
        }
    }

    /// The screen-reader announcement for the current board state. Pure so
    /// the wording is testable; the wasm shell publishes it to an aria-live
    /// region whenever it changes.
    #[cfg(any(target_arch = "wasm32", test))]
    fn board_announcement(total: usize, selected: usize) -> String {
        fn count(n: usize, noun: &str) -> String {
            if n == 1 {
                format!("1 {noun}")
            } else {
                format!("{n} {noun}s")
            }
        }
        match selected {
            0 => format!("{} on the board, nothing selected", count(total, "element")),
            n => format!(
                "{} on the board, {} selected",
                count(total, "element"),
                count(n, "element")
            ),
        }
    }

    /// The hidden aria-live region screen readers listen to, created once.
    #[cfg(target_arch = "wasm32")]
    fn ensure_live_region() -> Option<web_sys::Element> {
        let document = web_sys::window()?.document()?;
        if let Some(existing) = document.get_element_by_id("e6-live-region") {
            return Some(existing);
        }
        let region = document.create_element("div").ok()?;
        region.set_id("e6-live-region");
        region
            .set_attribute("aria-live", "polite")
            .map_err(|err| log::error!("live region: {err:?}"))
            .ok();
        region
            .set_attribute("aria-atomic", "true")
            .map_err(|err| log::error!("live region: {err:?}"))
            .ok();
        region
            .set_attribute(
                "style",
                "position:absolute;width:1px;height:1px;margin:-1px;overflow:hidden;clip:rect(0 0 0 0);white-space:nowrap",
            )
            .map_err(|err| log::error!("live region: {err:?}"))
            .ok();
        if let Some(body) = document.body() {
            body.append_with_node_1(&region)
                .map_err(|err| log::error!("live region append: {err:?}"))
                .ok();
        }
        Some(region)
    }

    /// Announce board/selection changes to screen readers (web only).
    #[cfg(target_arch = "wasm32")]
    fn update_screen_reader_announcement(&mut self) {
        let summary = if let Some(index) = self.present {
            let frames = self.presentation_frames();
            format!("Presenting frame {} of {}", index + 1, frames.len())
        } else {
            Self::board_announcement(self.hud.total_elements, self.hud.selected_elements)
        };
        if summary == self.announced {
            return;
        }
        if self.live_region.is_none() {
            self.live_region = Self::ensure_live_region();
        }
        let Some(region) = self.live_region.as_ref() else {
            return;
        };
        region.set_text_content(Some(&summary));
        self.announced = summary;
    }

    fn set_pivot(&mut self, id: ElementId, pivot: Option<Point>) -> Result<(), String> {
        let e = self.editable(id)?;
        if !e.supports_local_pivot() || e.group.is_some() {
            return Err("Select an ungrouped shape to set its rotation center".into());
        }
        let mut diagram = e.diagram;
        diagram.pivot = pivot;
        self.doc.set_diagram(id, diagram).map_err(api::error)?;
        self.dirty = true;
        Ok(())
    }

    fn select_groups(&mut self, ids: Vec<ElementId>) {
        let members = self
            .doc
            .with_elements(|es| e6_editor::group_selection(es, &ids));
        self.selection.set(members);
    }

    fn selection_bounds(&self) -> Option<Aabb> {
        self.doc.with_elements(|es| {
            es.iter()
                .filter(|e| self.selection.contains(e.id))
                .filter_map(|e| Aabb::from_points(&e.rotated_corners()))
                .reduce(Aabb::union)
        })
    }

    fn transform_selection(&mut self, kind: e6_doc::SelectionTransform, commit: bool) {
        use e6_doc::SelectionTransform::Rotate;
        let Some(bounds) = self.selection_bounds() else {
            return self.fail("Select shapes to transform");
        };
        let active = self.gesture.rotation_owner(&self.selection).is_some();
        let center = bounds.center();
        let edits = self.doc.with_elements(|es| {
            let temporary;
            let rotation = if matches!(kind, Rotate(_)) {
                if let Some(m) = self.gesture.multi_rotation.as_ref().filter(|_| active) {
                    Some(m)
                } else {
                    temporary = gesture::SelectionRotation::new(es, &self.selection);
                    Some(&temporary)
                }
            } else {
                None
            };
            es.iter()
                .filter(|e| self.selection.contains(e.id))
                .map(|e| {
                    let center = rotation.map_or(center, |m| m.center(e));
                    (e.id, e6_doc::GeometryEdit::Transform { center, kind })
                })
                .collect::<Vec<_>>()
        });
        if edits.len() != self.selection.len() {
            return self.fail("Selection changed during transform");
        }
        if let Err(err) = self.doc.edit_geometry(&edits) {
            return self.fail(format!("Transform failed: {err}"));
        }
        if active && let Some(m) = &mut self.gesture.multi_rotation {
            if !matches!(kind, Rotate(_)) {
                for pivot in m.groups.values_mut() {
                    *pivot = kind.map(*pivot, center);
                }
            }
            m.angle = Element::normalize_rotation(match kind {
                Rotate(delta) => m.angle + delta,
                _ => -m.angle,
            });
        }
        if commit {
            self.doc.commit();
        }
        self.dirty = true;
    }

    fn copy_set(&self) -> Vec<Element> {
        let elements = self.doc.elements();
        let roots: Vec<_> = elements
            .iter()
            .filter(|e| e.kind == ElementKind::Frame && self.selection.contains(e.id))
            .map(|e| e.bounds)
            .collect();
        if roots.is_empty() {
            return elements
                .into_iter()
                .filter(|e| self.selection.contains(e.id))
                .collect();
        }
        let frames: std::collections::HashSet<_> = elements
            .iter()
            .filter(|e| {
                e.kind == ElementKind::Frame
                    && (self.selection.contains(e.id)
                        || roots
                            .iter()
                            .any(|b| e6_editor::catalog::inside(*b, e.bounds)))
            })
            .map(|e| format!("el_{}", e.id.raw()))
            .collect();
        elements
            .into_iter()
            .filter(|e| {
                self.selection.contains(e.id)
                    || (e.kind == ElementKind::Frame
                        && frames.contains(&format!("el_{}", e.id.raw())))
                    || e.frame.as_ref().is_some_and(|id| frames.contains(id))
            })
            .collect()
    }

    fn duplicate_selection(&mut self) {
        self.paste_beside(self.copy_set());
    }

    fn paste_beside(&mut self, elements: Vec<Element>) {
        if elements.iter().any(|e| e.kind == ElementKind::Frame)
            && let Some(bounds) = elements.iter().map(|e| e.bounds).reduce(Aabb::union)
        {
            // Keep a cloned slide outside the original. Overlapping copies
            // would render both sets of objects on the same presentation path.
            let right = self.doc.with_elements(|es| {
                es.iter()
                    .map(|e| e.bounds.max.x)
                    .fold(bounds.max.x, f32::max)
            });
            let offset = Point::new(right + 96. - bounds.min.x, 0.);
            let area = Aabb::from_min_size(Point::new(right + 96., bounds.min.y), bounds.size());
            self.duplicate_elements(elements, offset);
            self.fly_to(Self::camera_fit(area, self.last_viewport));
        } else {
            self.duplicate_elements(elements, Point::new(24., 24.));
        }
    }

    fn duplicate_elements(&mut self, mut elements: Vec<Element>, offset: Point) {
        let mut ids = std::collections::HashMap::new();
        let copied_frames = elements
            .iter()
            .filter(|e| e.project.is_some())
            .map(|e| format!("el_{}", e.id.raw()))
            .collect::<std::collections::HashSet<_>>();
        // Allocate all new handles before rebinding edges, independent of z order.
        for e in &mut elements {
            e.bounds = Aabb::from_min_size(
                Point::new(e.bounds.min.x + offset.x, e.bounds.min.y + offset.y),
                e.bounds.size(),
            );
            for p in &mut e.points {
                p.x += offset.x;
                p.y += offset.y;
            }
            let mut spec = ElementSpec::of(e);
            if spec
                .provenance
                .as_deref()
                .is_some_and(|p| p.starts_with("part:"))
                && !e
                    .frame
                    .as_ref()
                    .is_some_and(|key| copied_frames.contains(key))
            {
                spec.provenance = None;
            }
            if e.story_frame()
                && let Some(tag) = &e.provenance
                && let Some((kind, raw)) = tag.rsplit_once(':')
                && let Ok(raw) = raw.parse::<u64>()
                && let Some(new) = ids.get(&ElementId::from_raw(raw))
            {
                let new: &ElementId = new;
                spec.provenance = Some(format!("{kind}:{}", new.raw()));
            }
            spec.diagram.anchors = [None; 2];
            spec.diagram.order = None;
            match self.doc.insert_element(&spec) {
                Ok(id) => {
                    ids.insert(e.id, id);
                }
                Err(err) => return self.fail(err),
            }
        }
        let frames: std::collections::HashMap<_, _> = elements
            .iter()
            .filter(|e| e.kind == ElementKind::Frame)
            .filter_map(|e| ids.get(&e.id).map(|id| (format!("el_{}", e.id.raw()), *id)))
            .collect();
        let mut groups = std::collections::HashMap::<String, Vec<ElementId>>::new();
        for e in &mut elements {
            if let Some(&id) = ids.get(&e.id) {
                if let Some(new_parent) = e.frame.as_ref().and_then(|key| frames.get(key))
                    && let Err(err) = self.doc.attach_copy(id, *new_parent)
                {
                    return self.fail(err);
                }
                if let Some(group) = &e.group {
                    groups.entry(group.clone()).or_default().push(id);
                }
                if e.hidden
                    && let Err(err) = self.doc.set_hidden(id, true)
                {
                    return self.fail(err);
                }
                if e.locked
                    && let Err(err) = self.doc.set_locked(id, true)
                {
                    return self.fail(err);
                }
            }
            if let Some(path) = e.diagram.presentation
                && let Some(&new) = ids.get(&path)
                && let Some(&id) = ids.get(&e.id)
            {
                e.diagram.presentation = Some(new);
                e.diagram.order = None;
                if let Err(err) = self.doc.set_diagram(id, e.diagram) {
                    return self.fail(err);
                }
            }
            if let Some(bound) = e.diagram.counter_for
                && let Some(&target) = ids.get(&bound)
                && let Some(&id) = ids.get(&e.id)
            {
                e.diagram.counter_for = Some(target);
                if let Err(error) = self.doc.set_diagram(id, e.diagram) {
                    return self.fail(error);
                }
            }
            if !e.script.is_empty()
                && let Some(&id) = ids.get(&e.id)
            {
                let script = e6_editor::animation::remap(&e.script, |old| ids.get(&old).copied());
                if let Err(err) = self.doc.set_script(id, &script) {
                    return self.fail(err);
                }
            }
            if !e.button.is_empty()
                && let Some(&id) = ids.get(&e.id)
            {
                for step in &mut e.button {
                    if let Some(&target) = ids.get(&step.target) {
                        step.target = target;
                    }
                }
                if let Err(err) = self.doc.set_button(id, &e.button) {
                    return self.fail(err);
                }
            }
            if e.is_line() {
                for anchor in &mut e.diagram.anchors {
                    *anchor = anchor.and_then(|a| {
                        ids.get(&a.id).map(|id| Anchor {
                            id: *id,
                            side: a.side,
                        })
                    });
                }
                if let Some(&id) = ids.get(&e.id)
                    && let Err(err) = self.doc.set_diagram(id, e.diagram)
                {
                    return self.fail(err);
                }
            }
        }
        for group in groups.values().filter(|g| g.len() > 1) {
            if let Err(err) = self.doc.group(group) {
                return self.fail(err);
            }
        }
        if !ids.is_empty() {
            self.doc.commit();
            self.dirty = true;
            self.selection.set(
                elements
                    .iter()
                    .filter(|e| {
                        !e.hidden
                            && !e.locked
                            && e.frame.as_ref().is_none_or(|key| !frames.contains_key(key))
                    })
                    .filter_map(|e| ids.get(&e.id).copied())
                    .collect::<Vec<_>>(),
            );
        }
    }

    /// Remove every selected element as one undo step.
    fn delete_selection(&mut self) {
        let elements = self.doc.elements();
        let projects = elements
            .iter()
            .filter(|e| e.project.is_some() && self.selection.contains(e.id))
            .map(|e| format!("el_{}", e.id.raw()))
            .collect::<std::collections::HashSet<_>>();
        let mut ids = Vec::new();
        for e in elements {
            if self.selection.contains(e.id)
                || (e.frame.as_ref().is_some_and(|tag| projects.contains(tag))
                    && e.provenance
                        .as_deref()
                        .is_some_and(|key| key.starts_with("part:")))
            {
                if e.locked || e.hidden {
                    return self.fail("Show and unlock all selected objects before deletion");
                }
                ids.push(e.id);
            }
        }
        for id in &ids {
            if let Err(err) = self.doc.remove_element(*id) {
                self.fail(format!("delete failed: {err}"));
            }
        }
        self.doc.commit();
        self.dirty = true;
        self.selection.clear();
    }

    /// Insert clipboard copies offset by 24 pt, select them, and re-offset the
    /// stored clipboard so repeated pastes cascade.
    fn paste_clipboard(&mut self) {
        if self.clipboard.is_empty() {
            return;
        }
        self.paste_beside(self.clipboard.clone());
        if self.clipboard.iter().any(|e| e.kind == ElementKind::Frame) {
            return;
        }
        // Cascade: the next paste offsets from this one.
        for element in &mut self.clipboard {
            element.bounds = Aabb::from_min_size(
                Point::new(element.bounds.min.x + 24.0, element.bounds.min.y + 24.0),
                element.bounds.size(),
            );
            for point in &mut element.points {
                point.x += 24.0;
                point.y += 24.0;
            }
        }
    }

    /// Alt/Option+drag: clone the element under the press point, select the
    /// copy, and leave it to the drag to move. The insert commits immediately
    /// (its own undo step, matching duplicate), and the copy is painted above
    /// the original so it becomes the topmost hit.
    fn duplicate_at(&mut self, world: Point) -> bool {
        let elements = self.doc.elements();
        let Some(element) =
            gesture::topmost_at_zoom(&elements, world, self.camera.zoom / self.pixels_per_point)
        else {
            return false;
        };
        if element.kind == ElementKind::Frame
            || element.group.is_some()
            || (self.selection.len() > 1 && self.selection.contains(element.id))
        {
            if !self.selection.contains(element.id) {
                self.select_groups(vec![element.id]);
            }
            self.gesture.end_rotation();
            self.duplicate_elements(self.copy_set(), Point::ZERO);
            return true;
        }
        let mut spec = ElementSpec::of(element);
        spec.diagram.anchors = [None; 2];
        spec.diagram.order = None;
        match self.doc.insert_element(&spec) {
            Ok(new_id) => {
                self.doc.commit();
                self.dirty = true;
                self.selection.set([new_id]);
                true
            }
            Err(err) => {
                self.fail(format!("alt-duplicate failed: {err}"));
                false
            }
        }
    }

    fn space_held(&self, ctx: &egui::Context) -> bool {
        self.editing.is_none()
            && !ctx.text_edit_focused()
            && ctx.input(|input| input.key_down(egui::Key::Space))
    }

    /// The press origin can precede the first drag event when input is batched.
    fn world_at_press(&self, response: &egui::Response, viewport: CanvasViewport) -> Option<Point> {
        response
            .ctx
            .input(|input| input.pointer.press_origin())
            .map(|pos| self.camera.screen_to_world(viewport.local_pixels(pos)))
    }

    /// egui can receive a press, movement and release between two paints.
    /// Its drag response never starts in that case. Use the ordered samples
    /// for drawing, and only capture a press that started on the canvas.
    fn stroke_curve(&self) -> e6_scene::StrokeCurve {
        match self.gesture.tool {
            Tool::Bezier => e6_scene::StrokeCurve::Bezier,
            Tool::Pen if self.chrome.drawing.smooth_pen => e6_scene::StrokeCurve::Smooth,
            _ => e6_scene::StrokeCurve::Polyline,
        }
    }

    fn draw_samples(&mut self, response: &egui::Response, viewport: CanvasViewport) {
        use egui::{Event, PointerButton};
        use gesture::PointerEvent::{Move, Press, Release};
        let ctx = &response.ctx;
        let (samples, mods) = ctx.input(|i| {
            let samples = i
                .events
                .iter()
                .filter(|e| {
                    matches!(
                        e,
                        Event::PointerButton {
                            button: PointerButton::Primary,
                            ..
                        } | Event::PointerMoved(_)
                            | Event::PointerGone
                            | Event::WindowFocused(false)
                    )
                })
                .cloned()
                .collect::<Vec<_>>();
            (samples, i.modifiers)
        });
        let mut captured = self.gesture.draft.is_some();
        let mut events = Vec::new();
        let pointer = |events, m: egui::Modifiers| BoardCommand::Pointer {
            events,
            screen: true,
            shift: m.shift,
            free: m.ctrl || m.command,
            centered: m.alt,
        };
        for event in samples {
            match event {
                Event::PointerButton {
                    pos, pressed: true, ..
                } if response.interact_rect.contains(pos)
                    && ctx
                        .layer_id_at(pos)
                        .is_none_or(|layer| layer == response.layer_id) =>
                {
                    captured = true;
                    events.push(Press {
                        at: viewport.local_pixels(pos),
                    });
                }
                Event::PointerMoved(pos) if captured => {
                    events.push(Move {
                        at: viewport.local_pixels(pos),
                    });
                }
                Event::PointerButton {
                    pos,
                    pressed: false,
                    modifiers,
                    ..
                } if captured => {
                    captured = false;
                    events.push(Release {
                        at: viewport.local_pixels(pos),
                    });
                    // Each release owns its modifiers, even when another
                    // gesture begins before the next paint.
                    self.send(pointer(std::mem::take(&mut events), modifiers));
                    if self.gesture.tool == Tool::Select {
                        return;
                    }
                }
                Event::PointerGone | Event::WindowFocused(false) if captured => {
                    self.send(BoardCommand::Shortcut {
                        action: e6_editor::shortcut::ShortcutAction::CancelGesture,
                    });
                    return;
                }
                _ => {}
            }
        }
        if !events.is_empty() {
            self.send(pointer(events, mods));
        }
    }

    fn quick_drag(&mut self, response: &egui::Response) -> Option<(egui::Pos2, egui::Pos2)> {
        let ctx = &response.ctx;
        if response.drag_started()
            || response.dragged()
            || response.drag_stopped()
            || self.chrome.keyboard_busy()
            || egui::Popup::is_any_open(ctx)
        {
            self.pending_press = None;
            return None;
        }
        let (origin, release, lost) = ctx.input(|i| {
            let press = i.events.iter().find_map(|e| match e {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                } => Some(*pos),
                _ => None,
            });
            let end = i
                .pointer
                .primary_released()
                .then(|| i.pointer.interact_pos())
                .flatten();
            (press, end, !i.focused || !i.pointer.primary_down())
        });
        if let Some(pos) = origin {
            self.pending_press = (response.interact_rect.contains(pos)
                && ctx
                    .layer_id_at(pos)
                    .is_none_or(|layer| layer == response.layer_id))
            .then_some(pos);
        }
        if let Some(end) = release {
            let start = self.pending_press.take()?;
            return (start.distance(end) > gesture::CLICK_SLOP_PX).then_some((start, end));
        }
        if lost {
            self.pending_press = None;
        }
        None
    }

    fn handle_canvas_gesture(&mut self, response: &egui::Response, viewport: CanvasViewport) {
        let primary = egui::PointerButton::Primary;
        let middle = egui::PointerButton::Middle;
        let wants_pan = self.gesture.tool == Tool::Pan
            || (self.gesture.draft.is_none() && self.space_held(&response.ctx));
        if (wants_pan || self.gesture.tool == Tool::Select)
            && let Some((start, end)) = self.quick_drag(response)
        {
            if self.editing.is_some() {
                self.end_editing();
            }
            if wants_pan {
                let delta = (end - start) * viewport.pixels_per_point;
                self.send(BoardCommand::Pan {
                    delta: Point::new(delta.x, delta.y),
                });
            } else {
                let mods = response.ctx.input(|i| i.modifiers);
                let at = viewport.local_pixels(end);
                self.send(BoardCommand::Pointer {
                    events: vec![
                        gesture::PointerEvent::Press {
                            at: viewport.local_pixels(start),
                        },
                        gesture::PointerEvent::Move { at },
                        gesture::PointerEvent::Release { at },
                    ],
                    screen: true,
                    shift: mods.shift,
                    free: mods.ctrl || mods.command,
                    centered: mods.alt,
                });
            }
            return;
        }
        if response.drag_started_by(egui::PointerButton::Secondary)
            || response.drag_started_by(middle)
            || (response.drag_started_by(primary) && wants_pan)
        {
            self.pan_drag = true;
        }
        if self.pan_drag {
            let delta = if response.drag_started() {
                response.total_drag_delta()
            } else {
                Some(response.ctx.input(|input| input.pointer.delta()))
            };
            if let Some(delta) = delta {
                self.send(BoardCommand::Pan {
                    delta: Point::new(
                        delta.x * viewport.pixels_per_point,
                        delta.y * viewport.pixels_per_point,
                    ),
                });
            }
            self.pan_drag = response.dragged();
            response.ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            return;
        }
        if response.hovered() && wants_pan {
            response.ctx.set_cursor_icon(egui::CursorIcon::Grab);
        }

        let at = response
            .interact_pointer_pos()
            .map(|pos| self.camera.screen_to_world(viewport.local_pixels(pos)));
        let mut events = Vec::new();
        if let Some(pos) = self.chrome.dropped_at.take() {
            let at = self.camera.screen_to_world(viewport.local_pixels(pos));
            events.push(gesture::PointerEvent::Release { at });
        } else if matches!(
            self.gesture.tool,
            Tool::Rect
                | Tool::Ellipse
                | Tool::Line
                | Tool::Connector
                | Tool::Frame
                | Tool::Pen
                | Tool::Bezier
                | Tool::Eraser
                | Tool::Sticky
                | Tool::Text
                | Tool::Comment
        ) {
            if !wants_pan
                && !self.chrome.keyboard_busy()
                && !egui::Popup::is_any_open(&response.ctx)
            {
                self.draw_samples(response, viewport);
            }
            return;
        } else if (response.double_clicked_by(primary) || response.triple_clicked_by(primary))
            && !wants_pan
            && self.gesture.tool == Tool::Select
        {
            // egui counts a rapid double-click after a click elsewhere as a triple.
            if let Some(at) = at {
                events.push(gesture::PointerEvent::DoubleClick { at });
            }
        } else {
            if response.drag_started_by(primary)
                && let Some(at) = self.world_at_press(response, viewport)
            {
                events.push(gesture::PointerEvent::Press { at });
            }
            if let Some(at) = at {
                let stopped = response.drag_stopped_by(primary);
                if response.dragged_by(primary) || stopped {
                    events.push(gesture::PointerEvent::Move { at });
                }
                if stopped || (response.clicked_by(primary) && !wants_pan) {
                    events.push(gesture::PointerEvent::Release { at });
                }
            }
        }
        if events.is_empty() {
            return;
        }
        let mods = response.ctx.input(|i| i.modifiers);
        self.send(BoardCommand::Pointer {
            events,
            screen: false,
            shift: mods.shift,
            free: mods.ctrl || mods.command,
            centered: mods.alt,
        });
    }

    fn apply_gesture_commands(&mut self, commands: Vec<gesture::Command>) {
        use e6_doc::GeometryEdit;
        if self.logging_actions() {
            self.code_gesture.observe(&commands, &self.doc);
        }
        let mut edits = Vec::new();
        for command in commands {
            match command {
                gesture::Command::Translate { id, dx, dy } => {
                    edits.push((id, GeometryEdit::Translate { dx, dy }));
                }
                gesture::Command::SetGeometry { id, bounds, origin } => {
                    edits.push((
                        id,
                        GeometryEdit::Resize {
                            bounds,
                            origin: Some(origin),
                        },
                    ));
                }
                command => {
                    self.apply_geometry_edits(&edits);
                    edits.clear();
                    self.apply_command(command);
                }
            }
        }
        self.apply_geometry_edits(&edits);
    }

    fn track_group_move(&mut self, edits: &[(ElementId, e6_doc::GeometryEdit)]) {
        let Some(m) = &mut self.gesture.multi_rotation else {
            return;
        };
        if m.groups.is_empty() {
            return;
        }
        let translations = edits
            .iter()
            .filter_map(|(id, edit)| match edit {
                e6_doc::GeometryEdit::Translate { dx, dy } => Some((*id, Point::new(*dx, *dy))),
                _ => None,
            })
            .collect::<std::collections::HashMap<_, _>>();
        // Layout gives every member of one group the same delta, but
        // different groups can move by different amounts or stay fixed.
        self.doc.with_elements(|elements| {
            let mut moved = std::collections::BTreeSet::new();
            for element in elements {
                if let Some(delta) = translations.get(&element.id)
                    && let Some(key) = element.group.as_deref()
                    && let Some(p) = m.groups.get_mut(key)
                    && moved.insert(key)
                {
                    p.x += delta.x;
                    p.y += delta.y;
                }
            }
        });
    }

    fn apply_geometry_edits(&mut self, edits: &[(ElementId, e6_doc::GeometryEdit)]) {
        if edits.is_empty() {
            return;
        }
        match self.move_project_parts(edits) {
            Ok(()) => {
                self.track_group_move(edits);
                self.dirty = true
            }
            Err(error) => self.fail(error),
        }
    }

    /// Apply one reducer command to the document. The gesture reducer decides;
    /// this only performs the mutation and surfaces errors.
    fn apply_command(&mut self, command: e6_editor::gesture::Command) {
        match command {
            gesture::Command::SetBezier { id, points } => {
                if let Err(message) = self.edit_bezier(id, points) {
                    self.fail(message);
                }
            }
            gesture::Command::SetPivot { id, pivot } => {
                if let Err(message) = self.set_pivot(id, Some(pivot)) {
                    self.fail(message);
                }
            }
            gesture::Command::RotateSelection { delta } => {
                self.transform_selection(e6_doc::SelectionTransform::Rotate(delta), false)
            }
            gesture::Command::SetRotation { id, angle } => match self.doc.set_rotation(id, angle) {
                Ok(()) => self.dirty = true,
                Err(err) => self.fail(format!("rotate failed: {err}")),
            },
            gesture::Command::Erase { points, width } => {
                if let Err(err) = self.erase_ink(&points, width) {
                    self.fail(err);
                }
            }
            e6_editor::gesture::Command::Translate { id, dx, dy } => {
                if let Err(err) = self.doc.translate(id, dx, dy) {
                    self.fail(format!("move failed: {err}"));
                }
                self.dirty = true;
            }
            e6_editor::gesture::Command::SetGeometry { id, bounds, origin } => {
                if let Err(err) = self.doc.resize_from(id, bounds, Some(origin)) {
                    self.fail(format!("resize failed: {err}"));
                }
                self.dirty = true;
            }
            e6_editor::gesture::Command::InsertShape {
                kind,
                bounds,
                fill,
                stroke,
                stroke_width,
            } => {
                let mut spec =
                    ElementSpec::simple(kind, bounds, fill).outlined(stroke, stroke_width);
                spec.diagram.form = self.chrome.form_for(kind);
                spec.font_size = 18.;
                self.apply_drawing_defaults(&mut spec);
                match self.doc.insert_element(&spec) {
                    Ok(id) => self.last_inserted = Some(id),
                    Err(err) => self.fail(format!("insert failed: {err}")),
                }
            }
            gesture::Command::InsertConnector {
                start,
                end,
                arrow,
                anchors,
            } => {
                let spec = self.line_spec(start, end, anchors, arrow);
                match self.doc.insert_element(&spec) {
                    Ok(id) => self.last_inserted = Some(id),
                    Err(err) => self.fail(err),
                }
            }
            gesture::Command::Reconnect {
                id,
                points,
                anchors,
            } => {
                if let Some(line) = self.doc.elements().iter().find(|e| e.id == id) {
                    let mut style = line.diagram;
                    style.anchors = anchors;
                    if let Err(err) = self.doc.set_line(id, points, style) {
                        self.fail(err);
                    }
                }
            }
            gesture::Command::Grow(anchor) => {
                if let Err(err) = self.grow(anchor) {
                    self.fail(err);
                }
            }
            e6_editor::gesture::Command::InsertStroke {
                bounds,
                points,
                color,
                width,
            } => {
                let mut spec = ElementSpec::simple(ElementKind::Stroke, bounds, color)
                    .outlined(color, width)
                    .with_points(points);
                spec.diagram.pattern = self.chrome.drawing.pattern;
                spec.diagram.stroke_curve = self.stroke_curve();
                match self.doc.insert_element(&spec) {
                    Ok(id) => self.last_inserted = Some(id),
                    Err(err) => self.fail(format!("stroke insert failed: {err}")),
                }
            }
            e6_editor::gesture::Command::InsertPlaced {
                kind,
                bounds,
                fill,
                font,
                name,
                stroke,
            } => {
                let mut spec = ElementSpec::simple(kind, bounds, fill).with_text(name, font);
                if let Some((color, width)) = stroke {
                    spec = spec.outlined(color, width);
                }
                self.apply_drawing_defaults(&mut spec);
                let placed = if kind == ElementKind::Frame {
                    self.doc.insert_frame(&spec)
                } else {
                    self.doc.insert_element(&spec)
                };
                match placed {
                    Ok(id) => self.last_inserted = Some(id),
                    Err(err) => self.fail(format!("placement failed: {err}")),
                }
            }
            e6_editor::gesture::Command::Select(ids) => self.select_groups(ids),
            e6_editor::gesture::Command::ToggleSelect(id) => {
                let members = self
                    .doc
                    .with_elements(|es| e6_editor::group_selection(es, &[id]));
                let removing = self.selection.contains(id);
                for member in members {
                    if self.selection.contains(member) == removing {
                        self.selection.toggle(member);
                    }
                }
            }
            e6_editor::gesture::Command::ClearSelection => self.selection.clear(),
            e6_editor::gesture::Command::SelectInserted => {
                if let Some(id) = self.last_inserted {
                    self.selection.set([id]);
                }
            }
            e6_editor::gesture::Command::BeginEditing(id) => {
                self.editing = Some(id);
                self.editing_focused = false;
            }
            e6_editor::gesture::Command::BeginEditingInserted => {
                if let Some(id) = self.last_inserted {
                    self.editing = Some(id);
                    self.editing_focused = false;
                }
            }
            e6_editor::gesture::Command::ReattachSelectionToFrames => {
                for id in self.selection.iter().collect::<Vec<_>>() {
                    if let Err(err) = self.doc.reattach_to_frame(id) {
                        log::error!("frame reattach failed for {id:?}: {err}");
                    }
                }
            }
            e6_editor::gesture::Command::Commit => {
                self.doc.commit();
                self.dirty = true;
            }
        }
    }

    /// Make room for a narrow-screen editor once, before it takes focus.
    /// Moving the camera leaves the object at the user's chosen world position.
    fn reveal_editor(&mut self, viewport: CanvasViewport, elements: &[Element]) {
        let rect = viewport.rect;
        if self.editing_focused
            || rect.width() >= 760.
            || rect.width() < 140.
            || rect.height() < 230.
        {
            return;
        }
        let Some(id) = self.editing else { return };
        let Some(e) = elements.iter().find(|e| e.id == id && e.is_node()) else {
            return;
        };
        let safe = egui::Rect::from_min_max(
            rect.min + egui::vec2(76., 122.),
            rect.max - egui::vec2(12., 70.),
        );
        let bounds = egui::Rect::from_two_pos(
            viewport.project(&self.camera, e.bounds.min),
            viewport.project(&self.camera, e.bounds.max),
        );
        let room = ((safe.size() - bounds.size()) * 0.5).max(egui::Vec2::ZERO);
        let target = bounds
            .center()
            .clamp(safe.center() - room, safe.center() + room);
        let delta = (target - bounds.center()) * viewport.pixels_per_point;
        if delta.length_sq() > 0.25 {
            self.send(BoardCommand::Pan {
                delta: Point::new(delta.x, delta.y),
            });
        }
    }

    /// The inline text editor for text/sticky elements, anchored over the canvas.
    fn draw_text_editor(&mut self, ctx: &egui::Context, viewport: CanvasViewport) {
        let Some(id) = self.editing else { return };
        let elements = self.doc.elements();
        let Some(element) = elements.iter().find(|e| e.id == id && !e.hidden) else {
            self.end_editing();
            return;
        };
        let mut position = viewport.project(&self.camera, element.bounds.min);
        let zoom = self.camera.zoom;
        let mut text = element.text.clone();
        let layout = match e6_render::label::layout(element) {
            Ok(l) => l,
            Err(err) => return self.fail(err),
        };
        let edit_width = if element.is_line() {
            e6_render::label::line_wrap_width(element)
        } else {
            layout.width
        };
        let mut width = edit_width * zoom / viewport.pixels_per_point;
        let font_px = (layout.size * zoom / viewport.pixels_per_point).clamp(10.0, 96.0);
        let rows = layout.text.split('\n').count() as f32;
        if element.is_line() || (element.is_node() && element.kind != ElementKind::Text) {
            width = (width + 10.).clamp(112., viewport.rect.width().max(112.));
            position = viewport.project(&self.camera, element.label_center())
                - egui::vec2(
                    width * 0.5,
                    font_px * rows * e6_render::label::LEADING * 0.5 + 4.,
                );
        } else if element.kind == ElementKind::Frame {
            position.y -= font_px * rows * e6_render::label::LEADING + 8.;
        }
        let label = element.kind != ElementKind::Text;
        let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, w: f32| {
            let mut job = e6_ui::label_job(element, buf.as_str().to_owned(), font_px, w);
            job.halign = e6_ui::label_align(element);
            ui.painter().layout_job(job)
        };
        let mut changed = false;
        let mut submitted = false;
        egui::Area::new(egui::Id::unique(("e6_text_editor", id.raw())))
            .fixed_pos(position)
            .constrain_to(viewport.rect)
            .show(ctx, |ui| {
                ui.shrink_clip_rect(viewport.rect);
                submitted = label
                    && !egui::Popup::is_any_open(ctx)
                    && self.editing_focused
                    && Self::key_pressed_with_modifiers(ctx, egui::Key::Enter)
                        .is_some_and(|mods| !mods.shift)
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                let response = egui::TextEdit::multiline(&mut text)
                    .desired_rows(1)
                    .desired_width(width.clamp(80., viewport.rect.width().max(80.)))
                    .font(e6_ui::label_font(element, font_px))
                    .frame(
                        egui::Frame::new()
                            .inner_margin(3.)
                            .corner_radius(4.)
                            .fill(
                                if matches!(
                                    element.kind,
                                    ElementKind::Sticky | ElementKind::Comment
                                ) && !element.text.is_empty()
                                {
                                    egui::Color32::TRANSPARENT
                                } else if element.label_ink() == 0xFFFF_FFFF {
                                    egui::Color32::from_rgb(35, 37, 58)
                                } else {
                                    egui::Color32::WHITE
                                },
                            )
                            .stroke(egui::Stroke::new(1., egui::Color32::from_rgb(83, 70, 215))),
                    )
                    .align(egui::Align2([
                        e6_ui::label_align(element),
                        egui::Align::Min,
                    ]))
                    .layouter(&mut layouter)
                    .show(ui);
                changed = response.response.changed();
                submitted |=
                    response.response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if !self.editing_focused
                    || (!ctx.text_edit_focused() && !egui::Popup::is_any_open(ctx))
                {
                    response.response.request_focus();
                    self.editing_focused = true;
                }
            });
        if changed {
            self.send(BoardCommand::Label {
                id: id.into(),
                text,
            });
        }
        // The editor owns Escape: applying the buffer before closing, so no
        // keystroke queued in the same frame is lost (handle_shortcuts defers
        // Escape to here while editing is open).
        let escape_now = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        if submitted || escape_now {
            self.send(BoardCommand::FinishEditing {});
        }
    }

    fn paint(
        &mut self,
        renderer: &Renderer,
        ui: &mut egui::Ui,
        viewport: CanvasViewport,
        elements: &[Element],
        hover: Option<egui::Pos2>,
    ) {
        let mut elements = Cow::Borrowed(elements);
        // Preview in place so the edited stroke keeps its shader and stacking order.
        if let Some(drag) = self.gesture.bezier
            && self.present.is_none()
            && self.selection.contains(drag.id)
            && let Some(index) = elements.iter().position(|e| e.id == drag.id)
            && let Some(points) = drag.preview(&elements[index])
            && let Some(bounds) = Aabb::from_points(&points)
        {
            let curve = &mut elements.to_mut()[index];
            curve.bounds = bounds;
            curve.points.copy_from_slice(&points);
        }
        if let Some(draft) = self.gesture.draft.as_ref()
            && self.present.is_none()
        {
            let preview = match draft {
                e6_editor::gesture::Draft::Pen { points, .. } => {
                    let Some(bounds) = Aabb::from_points(points) else {
                        return;
                    };
                    let mut element = Element::new(
                        ElementId::from_raw(0),
                        ElementKind::Stroke,
                        bounds,
                        self.chrome.drawing.pen.color,
                    );
                    element.stroke_width = self.chrome.drawing.pen.width;
                    element.stroke_color = self.chrome.drawing.pen.color;
                    element.diagram.stroke_curve = self.stroke_curve();
                    if self.gesture.tool == Tool::Eraser {
                        element.stroke_width = self.chrome.drawing.eraser_width;
                        element.stroke_color = 0x75ee6677;
                    }
                    element.points = points.clone();
                    if self.gesture.tool == Tool::Bezier
                        && points.len() == 2
                        && let Some(pos) = hover
                    {
                        let p = self.camera.screen_to_world(viewport.local_pixels(pos));
                        element.points.extend([p, p]);
                    }
                    element
                }
                e6_editor::gesture::Draft::Shape { kind, start, end } => {
                    let corner = if matches!(kind, ElementKind::Rect | ElementKind::Ellipse)
                        && ui.input(|i| i.modifiers.alt)
                    {
                        Point::new(2. * start.x - end.x, 2. * start.y - end.y)
                    } else {
                        *start
                    };
                    let mut element = Element::new(
                        ElementId::from_raw(0),
                        *kind,
                        Aabb::from_two_points(corner, *end),
                        0x0000_0000,
                    );
                    if matches!(
                        kind,
                        ElementKind::Sticky | ElementKind::Comment | ElementKind::Text
                    ) {
                        element.color = match kind {
                            ElementKind::Sticky => self.chrome.note_color(),
                            ElementKind::Comment => self.chrome.drawing.comment,
                            _ => 0,
                        };
                        element.stroke_width = 0.;
                    } else if *kind == ElementKind::Frame {
                        element.color = self.chrome.drawing.frame;
                        let p = self.default_stroke(*kind);
                        element.stroke_color = p.color;
                        element.stroke_width = p.width;
                    } else {
                        element.diagram.form = self.chrome.form_for(*kind);
                        element.diagram.pattern = self.chrome.drawing.pattern;
                        element.color = self.chrome.drawing.fill;
                        element.stroke_color = self.chrome.drawing.pen.color;
                        element.stroke_width = if self.chrome.drawing.borderless {
                            0.
                        } else {
                            self.chrome.drawing.pen.width
                        };
                        element.diagram.fill_style = self.chrome.drawing.fill_style;
                    }
                    element
                }
                e6_editor::gesture::Draft::Connector {
                    start,
                    end,
                    anchors,
                    editing,
                } => {
                    let mut element = Element::new(
                        ElementId::from_raw(0),
                        ElementKind::Connector,
                        Aabb::from_two_points(*start, *end),
                        0,
                    );
                    let spec =
                        self.line_spec(*start, *end, *anchors, self.gesture.tool != Tool::Line);
                    element.stroke_color = spec.stroke_color;
                    element.stroke_width = spec.stroke_width;
                    element.diagram = spec.diagram;
                    if let Some((id, reverse)) = editing
                        && let Some(old) = elements.to_mut().iter_mut().find(|e| e.id == *id)
                    {
                        element = old.clone();
                        old.hidden = true;
                        let bounds = Aabb::from_two_points(*start, *end);
                        element.font_size =
                            e6_scene::ResizeOrigin::from(&element).font_at(bounds, true);
                        element.bounds = bounds;
                        element.diagram.anchors = *anchors;
                        if *reverse {
                            element.diagram.tips.swap(0, 1);
                        }
                    }
                    element.points = vec![*start, *end];
                    element
                }
            };
            elements.to_mut().push(preview);
        }

        let size = viewport.size();
        if size.width <= 0.0 || size.height <= 0.0 {
            return;
        }
        if self.chrome.dark {
            e6_render::dark_palette(elements.to_mut());
        }
        if self.animation.is_none()
            && !self.chrome.reduced_motion
            && !self.chrome.system_reduced_motion
            && elements.iter().any(|e| {
                e.paints_on_canvas() && e.appearance.as_ref().is_some_and(|p| p.animates_ink()) && {
                    let mut effect = Element::new(
                        e.id,
                        ElementKind::Image,
                        e6_editor::animation::ink::bounds(e),
                        0,
                    );
                    effect.rotation = e.rotation;
                    e6_render::bounds_intersect_view(
                        &effect,
                        self.camera.viewport_aabb(size),
                        self.shear,
                    )
                }
            })
        {
            ui.ctx().request_repaint_after(Duration::from_millis(40));
        }
        let (painted, errors) = self.sample_viewport_layers(&elements, size);
        self.paint_layers(renderer, ui, viewport, (&painted, &elements, errors), hover);
    }

    fn paint_layers(
        &mut self,
        renderer: &Renderer,
        ui: &mut egui::Ui,
        viewport: CanvasViewport,
        (elements, originals, errors): (&[Element], &[Element], Vec<String>),
        hover: Option<egui::Pos2>,
    ) {
        let size = viewport.size();
        let painter = ui.painter_at(viewport.rect);
        let error = (!errors.is_empty()).then(|| errors.join("\n"));
        if error != self.fill_error {
            self.fill_error.clone_from(&error);
            if let Some(message) = &error {
                self.fail(message);
            }
        }
        #[cfg(target_arch = "wasm32")]
        if self.chrome.projecting {
            let session = projection::ready(self.present.is_some());
            if session != 0 {
                if let Some(message) = &error {
                    projection::failed(message);
                } else {
                    self.project_frame(session, size, elements);
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        let visible = renderer.paint(
            &painter,
            viewport,
            &self.camera,
            elements,
            e6_ui::WebStyle {
                sketch: self.doc.sketch(),
                grid: self.show_grid && self.present.is_none(),
                dark: self.chrome.dark,
                shear: self.shear,
            },
        );
        #[cfg(not(target_arch = "wasm32"))]
        let visible = {
            let mut scene = Scene::new();
            let stats = if self.shear != 0. {
                e6_render::build_skewed_view(
                    &mut scene,
                    &self.camera,
                    size,
                    elements,
                    self.doc.sketch(),
                    self.chrome.dark,
                    self.shear,
                )
            } else {
                build_display_list_themed(
                    &mut scene,
                    &self.camera,
                    size,
                    elements,
                    self.doc.sketch(),
                    self.show_grid && self.present.is_none(),
                    self.chrome.dark,
                )
            };

            let job = FrameJob {
                scene,
                dark: self.chrome.dark,
                width: size.width as u32,
                height: size.height as u32,
            };
            match renderer.frame_job.lock() {
                Ok(mut slot) => *slot = Some(job),
                Err(poisoned) => log::error!("frame job mutex poisoned: {poisoned}"),
            }

            let callback = eframe::egui_wgpu::Callback::new_paint_callback(
                viewport.rect,
                VelloCallback {
                    gfx: renderer.gfx.clone(),
                    job: renderer.frame_job.clone(),
                },
            );
            painter.add(callback);
            stats.visible
        };
        self.hud.zoom = self.camera.zoom / viewport.pixels_per_point;
        self.hud.visible_elements = visible;
        if let Err(err) = draw_canvas_text(
            &painter,
            &self.camera,
            elements,
            viewport,
            self.editing,
            self.shear,
        ) {
            return self.fail(err);
        }
        if self.present.is_some() {
            return;
        }

        // Effects may replace a path with a padded image in the display list.
        // Selection overlays must use the same geometry as pointer hit tests.
        let elements = originals;
        // Remote presence cursors (collab sessions, web only).
        #[cfg(target_arch = "wasm32")]
        if let Some(session) = self.collab.as_ref() {
            for cursor in &session.remote_cursors {
                let pos = viewport.project(&self.camera, cursor.at);
                let tint = egui::Color32::from_rgba_unmultiplied(
                    ((cursor.color >> 16) & 0xFF) as u8,
                    ((cursor.color >> 8) & 0xFF) as u8,
                    (cursor.color & 0xFF) as u8,
                    255,
                );
                if !viewport.rect.contains(pos) {
                    continue;
                }
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        pos,
                        pos + egui::vec2(4., 15.),
                        pos + egui::vec2(7., 8.),
                        pos + egui::vec2(14., 6.),
                    ],
                    tint,
                    egui::Stroke::new(1., egui::Color32::WHITE),
                ));
                let label = painter.layout_no_wrap(
                    cursor.name.clone(),
                    egui::FontId::proportional(12.),
                    egui::Color32::WHITE,
                );
                let origin = pos + egui::vec2(13., 15.);
                painter.rect_filled(
                    egui::Rect::from_min_size(origin, label.size() + egui::vec2(10., 4.)),
                    4.,
                    tint,
                );
                painter.text(
                    origin + egui::vec2(5., 2.),
                    egui::Align2::LEFT_TOP,
                    cursor.name.as_str(),
                    egui::FontId::proportional(12.0),
                    egui::Color32::WHITE,
                );
            }
        }

        let project = |world| viewport.project(&self.camera, world);
        if self.gesture.tool == Tool::Eraser
            && let Some(pos) = hover
        {
            let r = self.chrome.drawing.eraser_width * self.camera.zoom
                / (2. * viewport.pixels_per_point);
            painter.circle_stroke(pos, r, (3., egui::Color32::WHITE));
            painter.circle_stroke(pos, r, (1.5, egui::Color32::from_rgb(185, 49, 82)));
        }
        if self.gesture.tool == Tool::Bezier
            && let Some(gesture::Draft::Pen { points, .. }) = &self.gesture.draft
        {
            for pair in points.as_chunks::<2>().0 {
                let ink = egui::Color32::from_rgb(91, 83, 225);
                painter.line_segment([project(pair[0]), project(pair[1])], (1., ink));
                for p in pair {
                    painter.circle(project(*p), 4., egui::Color32::WHITE, (1.5, ink));
                }
            }
        }
        if let Some(gesture::Draft::Shape { kind, start, end }) = self.gesture.draft
            && let Some(preview) = elements.last()
        {
            if matches!(
                kind,
                ElementKind::Sticky | ElementKind::Comment | ElementKind::Text
            ) {
                painter.rect_stroke(
                    egui::Rect::from_two_pos(project(start), project(end)),
                    3.,
                    ui.visuals().selection.stroke,
                    egui::StrokeKind::Outside,
                );
            }
            let size = preview.bounds.size();
            if size.width.min(size.height) * self.camera.zoom / viewport.pixels_per_point
                > gesture::CLICK_SLOP_PX
            {
                e6_ui::size_badge(
                    &painter,
                    viewport.rect,
                    project(end),
                    &format!("{:.0} × {:.0}", size.width, size.height),
                );
            }
        }
        let selected = elements
            .iter()
            .filter(|element| !element.hidden && self.selection.contains(element.id));
        let rotating = self.gesture.rotation_owner(&self.selection).is_some();
        let frame = resize::ResizeFrame::for_selection(selected.clone(), rotating);
        let accent = e6_ui::ACCENT;
        let selection_stroke = egui::Stroke::new(1.5, accent);
        let handles = if self.selection.len() == 1
            && self.gesture.tool == Tool::Select
            && !rotating
            && self.gesture.resize.is_none()
            && self.gesture.drag.is_none()
            && self.gesture.marquee.is_none()
            && self.editing.is_none()
        {
            selected.clone().next().and_then(gesture::bezier_handles)
        } else {
            None
        };
        let zoom = self.camera.zoom / viewport.pixels_per_point;
        let shift = ui.input(|i| i.modifiers.shift);
        let hovered_point = handles.and_then(|points| {
            let pos = hover?;
            gesture::bezier_handle_at(
                points,
                self.camera.screen_to_world(viewport.local_pixels(pos)),
                zoom,
            )
        });
        if self.gesture.bezier.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if hovered_point.is_some() && !shift && !self.space_held(ui.ctx()) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        } else if let Some(resizing) = &self.gesture.resize {
            ui.ctx().set_cursor_icon(if rotating {
                egui::CursorIcon::Grabbing
            } else {
                resize_cursor(resizing.handle)
            });
        } else if let Some(pos) = hover
            && self.gesture.tool == Tool::Select
            && self.gesture.drag.is_none()
            && self.gesture.marquee.is_none()
            && !self.space_held(ui.ctx())
        {
            let world = self.camera.screen_to_world(viewport.local_pixels(pos));
            if let Some(handle) = frame.and_then(|frame| {
                frame.handle_at(
                    world,
                    gesture::GRAB_PX * viewport.pixels_per_point / self.camera.zoom,
                )
            }) {
                ui.ctx().set_cursor_icon(if rotating {
                    egui::CursorIcon::Grab
                } else {
                    resize_cursor(handle)
                });
            } else if let Some(element) =
                gesture::topmost_at_zoom(elements, world, self.camera.zoom / self.pixels_per_point)
                && !self.selection.contains(element.id)
            {
                let stroke = egui::Stroke::new(1.0, accent.gamma_multiply(0.65));
                if element.group.is_some()
                    && let Some(bounds) = e6_editor::group_bounds(elements, element)
                {
                    painter.rect_stroke(
                        egui::Rect::from_two_pos(project(bounds.min), project(bounds.max)),
                        0.,
                        stroke,
                        egui::StrokeKind::Middle,
                    );
                } else {
                    painter.add(viewport.outline(&self.camera, element, stroke));
                }
            }
        }

        if let Some(marquee) = self.gesture.marquee.as_ref() {
            let rect = egui::Rect::from_two_pos(project(marquee.start), project(marquee.end));
            painter.rect_filled(rect, 0.0, accent.gamma_multiply(0.12));
            painter.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(1.0, accent),
                egui::StrokeKind::Middle,
            );
        }
        if let Some(point) = self.gesture.snap_point {
            let at = project(point);
            painter.circle_stroke(at, 7., egui::Stroke::new(4., egui::Color32::WHITE));
            painter.circle_stroke(at, 7., egui::Stroke::new(2., accent));
            painter.circle_filled(at, 2., accent);
        }
        let guide = egui::Stroke::new(1.0, accent.gamma_multiply(0.55));
        for &x in &self.gesture.guides_x {
            let x = project(Point::new(x, 0.0)).x;
            painter.line_segment(
                [
                    egui::pos2(x, viewport.rect.top()),
                    egui::pos2(x, viewport.rect.bottom()),
                ],
                guide,
            );
        }
        for &y in &self.gesture.guides_y {
            let y = project(Point::new(0.0, y)).y;
            painter.line_segment(
                [
                    egui::pos2(viewport.rect.left(), y),
                    egui::pos2(viewport.rect.right(), y),
                ],
                guide,
            );
        }

        if let Some(gesture::Draft::Connector {
            anchors: [_, Some(anchor)],
            end,
            ..
        }) = self.gesture.draft
            && let Some(node) = elements.iter().find(|e| e.id == anchor.id)
        {
            painter.add(viewport.outline(&self.camera, node, selection_stroke));
            painter.circle(
                project(end),
                5.,
                accent,
                egui::Stroke::new(1.5, egui::Color32::WHITE),
            );
        }
        if let Some(resizing) = &self.gesture.resize
            && let Some(frame) = frame
        {
            let size = frame.bounds.size();
            let mut dimensions = format!("{:.0} × {:.0}", size.width, size.height);
            if !frame.multiple
                && let Some(e) = selected.clone().next().filter(|e| !e.text.is_empty())
            {
                let font = match e6_render::label::layout(e) {
                    Ok(label) => label.size,
                    Err(message) => return self.fail(message),
                };
                dimensions.push_str(&format!("   ·   Aa {font:.1}"));
            }
            let handle =
                project(frame.to_world(resize::handle_point(resizing.handle, frame.bounds)));
            if rotating {
                dimensions = format!(
                    "{:.1}°",
                    self.gesture
                        .multi_rotation
                        .as_ref()
                        .map_or(frame.rotation, |m| m.angle)
                        .to_degrees()
                );
            }
            e6_ui::size_badge(&painter, viewport.rect, handle, &dimensions);
        }
        let grouped = selected.clone().next().is_some_and(|e| {
            e.group.is_some() && selected.clone().all(|other| other.group == e.group)
        });
        if !grouped || frame.is_none() {
            let groups = e6_editor::selected_group_bounds(elements, &self.selection);
            for bounds in groups.into_values() {
                painter.rect_stroke(
                    egui::Rect::from_two_pos(project(bounds.min), project(bounds.max)),
                    0.,
                    selection_stroke,
                    egui::StrokeKind::Middle,
                );
            }
        }
        for element in selected {
            if element.group.is_none() && !element.is_line() {
                painter.add(viewport.outline(&self.camera, element, selection_stroke));
            }
            if self.selection.len() == 1
                && !element.locked
                && self.editing.is_none()
                && self.gesture.tool == Tool::Select
                && self.gesture.drag.is_none()
                && self.gesture.resize.is_none()
                && self.gesture.draft.is_none()
            {
                let paint_handle = |point, plus: bool| {
                    let pos = project(point);
                    let active = hover.is_some_and(|p| p.distance(pos) < 9.);
                    if active {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                        let hint = if plus {
                            "Click to add a shape · Drag to connect"
                        } else {
                            "Drag to reconnect"
                        };
                        e6_ui::size_badge(&painter, viewport.rect, pos, hint);
                    }
                    let white = egui::Color32::WHITE;
                    if plus {
                        painter.circle(
                            pos,
                            if active { 9. } else { 4. },
                            accent,
                            egui::Stroke::new(1.5, white),
                        );
                        if active {
                            for delta in [egui::vec2(4., 0.), egui::vec2(0., 4.)] {
                                painter.line_segment(
                                    [pos - delta, pos + delta],
                                    egui::Stroke::new(1.5, white),
                                );
                            }
                        }
                    } else {
                        painter.circle(pos, if active { 7. } else { 5. }, white, selection_stroke);
                    }
                };
                if rotating {
                    continue;
                }
                if element.is_node() {
                    for side in Side::ALL {
                        if let Some(handle) = e6_editor::connection::handle(
                            element,
                            side,
                            self.camera.zoom / self.pixels_per_point,
                        ) {
                            paint_handle(handle, true);
                        }
                    }
                } else if !rotating
                    && element.is_line()
                    && element.rotation == 0.
                    && element.visible_on_canvas()
                {
                    for &p in &element.points {
                        paint_handle(p, false);
                    }
                }
            }
        }
        if let Some(frame) = frame {
            if frame.multiple {
                let rect =
                    egui::Rect::from_two_pos(project(frame.bounds.min), project(frame.bounds.max));
                painter.rect_stroke(
                    rect,
                    0.0,
                    egui::Stroke::new(1.0, accent),
                    egui::StrokeKind::Middle,
                );
            }
            for point in frame.handle_points() {
                if handles.is_some_and(|points| {
                    !shift && gesture::bezier_handle_at(points, point, zoom).is_some()
                }) {
                    continue;
                }
                let pos = project(point);
                let active = hover.is_some_and(|p| p.distance(pos) < gesture::GRAB_PX);
                if active && self.gesture.resize.is_none() && self.gesture.pivot_drag.is_none() {
                    let hint = if rotating {
                        "Drag to rotate · Shift snaps to 15°"
                    } else {
                        "Drag to resize · Shift keeps proportions"
                    };
                    e6_ui::size_badge(&painter, viewport.rect, pos, hint);
                }
                if rotating {
                    painter.circle(
                        pos,
                        if active { 7. } else { 5. },
                        accent,
                        egui::Stroke::new(1.5, egui::Color32::WHITE),
                    );
                    continue;
                }
                let handle = egui::Rect::from_center_size(
                    pos,
                    egui::Vec2::splat(if active { 11. } else { 8. }),
                );
                painter.rect_filled(
                    handle,
                    2.0,
                    if active { accent } else { egui::Color32::WHITE },
                );
                painter.rect_stroke(handle, 2.0, selection_stroke, egui::StrokeKind::Middle);
            }
        }
        if let Some(points) = handles {
            let screen = points.map(project);
            let white = egui::Color32::WHITE;
            let active = self.gesture.bezier.map(|drag| drag.index).or(hovered_point);
            for [start, end] in [[0, 1], [3, 2]] {
                let arm = [screen[start], screen[end]];
                painter.line_segment(arm, (3., white));
                painter.line_segment(arm, (1.25, accent));
            }
            for index in [0, 3, 1, 2] {
                let pos = screen[index];
                let control = matches!(index, 1 | 2);
                let hot = active == Some(index) && !shift;
                let radius = if hot { 7. } else { 5. };
                if control {
                    painter.circle(pos, radius + 1., accent, (1.5, white));
                } else {
                    let diamond = [egui::Vec2::X, egui::Vec2::Y, -egui::Vec2::X, -egui::Vec2::Y]
                        .map(|dir| pos + dir * (radius + 2.));
                    painter.add(egui::Shape::convex_polygon(
                        diamond.to_vec(),
                        white,
                        (2., accent),
                    ));
                }
                if hot && self.gesture.bezier.is_none() {
                    let hint = if control {
                        "Drag control point"
                    } else {
                        "Drag endpoint"
                    };
                    e6_ui::size_badge(&painter, viewport.rect, pos, hint);
                }
            }
        }
        for (id, point) in self.gesture.rotation_pivots(elements, &self.selection) {
            let pos = project(point);
            let active = hover.is_some_and(|p| p.distance(pos) < 9.);
            if active
                || self
                    .gesture
                    .pivot_drag
                    .is_some_and(|(owner, _)| owner == id)
            {
                let hint = if elements
                    .iter()
                    .any(|e| e.id == id && e.group.is_none() && !e.supports_local_pivot())
                {
                    "Path center"
                } else {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
                    "Drag rotation center"
                };
                e6_ui::size_badge(&painter, viewport.rect, pos, hint);
            }
            e6_ui::draw_pivot(&painter, pos, if active { 10. } else { 8. });
        }
    }
}

fn resize_cursor(handle: resize::ResizeHandle) -> egui::CursorIcon {
    use resize::ResizeHandle::*;
    match handle {
        NorthWest | SouthEast => egui::CursorIcon::ResizeNwSe,
        NorthEast | SouthWest => egui::CursorIcon::ResizeNeSw,
        North | South => egui::CursorIcon::ResizeVertical,
        East | West => egui::CursorIcon::ResizeHorizontal,
    }
}

mod context;
mod minimap;

fn has_editor_input(input: &egui::InputState) -> bool {
    use egui::Event;
    input.translation_delta() != egui::Vec2::ZERO
        || input.zoom_delta() != 1.
        || input.events.iter().any(|event| match event {
            Event::PointerMoved(_) | Event::MouseMoved(_) => input.pointer.any_down(),
            Event::PointerGone | Event::WindowFocused(_) | Event::ModifiersChanged(_) => false,
            _ => true,
        })
}

impl eframe::App for E6App {
    #[cfg(target_arch = "wasm32")]
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.api.pending_capture.is_none() {
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(inbox) = &self.inbox {
                inbox.drain(&mut self.api, ui.ctx());
            }
            #[cfg(target_arch = "wasm32")]
            api::drain_browser(&mut self.api, ui.ctx());
        }
        if ui.ctx().global_style().visuals.dark_mode != self.api.chrome.dark {
            e6_ui::configure_theme(ui.ctx(), self.api.chrome.dark);
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.api.chrome.projecting = projection::active();
            if !self.api.chrome.projecting {
                self.api.projected_frame = None;
            }
            self.api.chrome.system_reduced_motion = preferences::prefers_reduced_motion();
        }
        // The inbox above contains explicit commands even on frames without UI input.
        self.api.passive_frame = !ui.input(has_editor_input);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let state = &mut self.api;
            if let Err(e) = self.connections.update(
                ui.ctx(),
                &mut self.inbox,
                &mut state.chrome,
                &mut state.doc,
                state.board_generation,
                &mut state.dirty,
            ) {
                state.fail(e);
            }
        }
        self.api.board_ui(ui, &self.renderer);
        self.api.passive_frame = false;
        #[cfg(target_arch = "wasm32")]
        self.api.update_room_leave_guard();
        if self.api.in_motion() || self.api.pending_capture.is_some() {
            ui.ctx().request_repaint();
        }
        #[cfg(target_arch = "wasm32")]
        self.api.publish_address();
        self.api.submit_capture(ui.ctx());
        if let Err(err) = self.api.persist_defaults() {
            self.api
                .fail(format!("Could not save drawing defaults: {err}"));
        }
    }
}
impl BoardApi {
    fn in_motion(&self) -> bool {
        self.camera_tween.is_some()
            || self.animation.as_ref().is_some_and(|a| a.running())
            || self
                .tutorial
                .as_ref()
                .is_some_and(|course| course.running())
    }

    fn board_ui(&mut self, ui: &mut egui::Ui, renderer: &Renderer) {
        // The relay, address bar and asynchronous file operations can change
        // without pointer input. Poll them slowly while the board is still.
        ui.ctx().request_repaint_after(Duration::from_millis(150));
        let now = Instant::now();
        if let Some(last) = self.last_frame {
            let delta_ms = now.duration_since(last).as_secs_f32() * 1000.0;
            self.hud.frame_ms = if self.hud.frame_ms == 0.0 {
                delta_ms
            } else {
                self.hud.frame_ms + FRAME_EMA_WEIGHT * (delta_ms - self.hud.frame_ms)
            };
        }
        self.last_frame = Some(now);
        if !self.painted_once {
            self.painted_once = true;
            log::info!("first frame painted");
        }

        let pixels_per_point = ui.ctx().pixels_per_point();
        self.pixels_per_point = pixels_per_point;
        let full_viewport = CanvasViewport::new(ui.available_rect_before_wrap(), pixels_per_point);
        self.hud.total_elements = self.doc.with_elements(<[Element]>::len);
        self.hud.selected_elements = self.selection.len();
        #[cfg(target_arch = "wasm32")]
        if self.recovery != recovery::Gate::Loading {
            self.update_screen_reader_announcement();
        }

        self.tick();
        // Apply completed file reads before scheduling another autosave.
        #[cfg(target_arch = "wasm32")]
        {
            let restored = self
                .pending_restore
                .lock()
                .ok()
                .and_then(|mut slot| slot.take());
            if let Some(outcome) = restored {
                self.apply_restore(outcome);
            }
            if self.recovery == recovery::Gate::Loading {
                ui.centered_and_justified(|ui| ui.spinner());
                return;
            }
            self.save_account_board_if_requested();
            let saved = self
                .save_result
                .lock()
                .ok()
                .and_then(|mut slot| slot.take());
            if let Some(result) = saved {
                self.save_failure = result.err();
                if let Some(err) = &self.save_failure {
                    self.notify(format!("Could not save your board. {err}"));
                }
            }
            if let Some(result) = self.board_picker.as_ref().and_then(files::Picker::take) {
                if let Err(error) = result.and_then(|bytes| self.open_board_bytes(&bytes)) {
                    self.fail(error);
                }
                self.refocus_canvas();
            }
            if let Some(result) = self.image_picker.as_ref().and_then(files::Picker::take) {
                match result {
                    Ok(bytes) => self.insert_image_bytes(bytes),
                    Err(error) => self.fail(error),
                }
                self.refocus_canvas();
            }
        }
        // Collaboration drain: join flow completion, socket events, sync + presence.
        #[cfg(target_arch = "wasm32")]
        if let Some(flow) = self.join_flow.as_ref()
            && let Some(transport) = flow.take_transport()
        {
            log::info!("collab session joined");
            self.build_session(transport);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let copied = self
                .clipboard_result
                .lock()
                .ok()
                .and_then(|mut slot| slot.take());
            if let Some(result) = copied {
                match result {
                    Ok(()) => self.notify("Board link copied"),
                    Err(err) => self.notify(format!("Could not copy link: {err}")),
                }
            }
            let events = self
                .join_flow
                .as_ref()
                .map(|flow| flow.drain_events())
                .unwrap_or_default();
            for event in events {
                self.handle_ws_event(event);
            }
            self.poll_room_outbox();
            if let Some(message) = self.room_liveness(Instant::now()) {
                self.retry_room(message);
            }

            // Auto-reconnect: when a dropped session's retry window elapses, reopen the
            // socket to the same room.
            let due = self
                .collab
                .as_ref()
                .map(|session| {
                    session.transport.is_none()
                        && session.reconnect_at.is_some_and(|at| Instant::now() >= at)
                })
                .unwrap_or(false);
            if due {
                self.start_reconnect();
            }
            if self.dirty
                && let Some(session) = self.collab.as_mut()
            {
                session.sync_pending = true;
            }
            if self.gesture.drag.is_none()
                && self.gesture.resize.is_none()
                && !self.nudge_burst
                && self.gesture.press.is_none()
            {
                if self.dirty && (self.room_first || !self.save_inflight.load(Ordering::SeqCst)) {
                    if !self.room_first && !self.demo {
                        self.autosave();
                    }
                    self.dirty = false;
                }
                self.save_room_outbox();
                self.flush_sync();
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.dirty
            && self.gesture.drag.is_none()
            && self.gesture.resize.is_none()
            && !self.nudge_burst
            && self.gesture.press.is_none()
        {
            self.autosave();
            self.dirty = false;
        }

        let viewport = full_viewport;
        if !viewport.rect.is_positive() {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        self.follow_address(viewport.size());
        if let Some(view) = &mut self.chrome.source_view {
            let closed = view.show(ui.ctx());
            let action = view.action.take();
            #[cfg(target_arch = "wasm32")]
            if let Some(code) = view.preview.take() {
                source::preview_shader(&code);
            }
            if closed {
                self.chrome.source_view = None;
                if let Some(action) = action {
                    if self.present.is_some()
                        && matches!(
                            action,
                            HudCommand::Focus(_) | HudCommand::BeginPresentation(_)
                        )
                    {
                        self.exit_present();
                    }
                    self.perform_toolbar(action);
                }
                ui.ctx().request_repaint();
            }
            return;
        }
        if let Some(course) = self.tutorial.as_mut().filter(|t| t.open) {
            if let Some(action) = course.show(ui, renderer)
                && let Err(message) = self.apply_lesson(action)
                && self.tutorial.is_none()
            {
                self.fail(message);
            }
            return;
        }
        let elements = self.doc.elements();
        if self.present_step(ui.ctx(), viewport.size()) {
            let editing_fill = self.draw_fill_editor(ui.ctx(), &elements);
            let reviewing = self.inspecting_code();
            let modal_open = reviewing || editing_fill;
            let response = ui.interact(
                viewport.rect,
                egui::Id::unique("presentation_canvas"),
                if modal_open {
                    egui::Sense::hover()
                } else {
                    egui::Sense::click_and_drag()
                },
            );
            let pinching = !modal_open && self.pinch(&response, viewport);
            if !modal_open && !pinching {
                self.handle_camera_input(&response, viewport);
            }
            if !pinching && response.dragged() {
                let d = response.drag_delta() * viewport.pixels_per_point;
                self.send(BoardCommand::Pan {
                    delta: Point::new(d.x, d.y),
                });
            }
            let (mut display, source) = if reviewing {
                (elements.clone(), Some(elements))
            } else {
                (elements, None)
            };
            if let Err(message) = self.filter_slide(&mut display) {
                if let Some(source) = &source {
                    self.draw_playback_code(ui.ctx(), source, Err(&message));
                } else {
                    self.exit_present();
                    self.fail(message);
                }
                return;
            }
            if !self.hide_controls
                && !self.overview
                && let Some(animation) = &self.animation
                && animation.clip.locator(animation.ms)
                && let Some(stage) = display.iter().find(|e| e.id == animation.clip.frame)
            {
                let bounds = self.camera.viewport_aabb(viewport.size());
                let (lo, hi) = (bounds.min, bounds.max);
                let corners = [lo, Point::new(hi.x, lo.y), hi, Point::new(lo.x, hi.y)]
                    .map(|p| self.unturn(p));
                let mut inset = Cow::Borrowed(display.as_slice());
                if self.chrome.dark {
                    e6_render::dark_palette(inset.to_mut());
                }
                let (painted, errors) =
                    self.inset_fills
                        .display_where(&inset, animation.ms, 192, |e| {
                            e6_render::bounds_intersect_view(e, stage.bounds, 0.)
                        });
                let error = errors.join("\n");
                let inset = if errors.is_empty() {
                    Ok(painted.as_ref())
                } else {
                    Err(error.as_str())
                };
                e6_ui::scene_inset(ui.ctx(), stage.bounds, inset, corners, self.chrome.dark);
            }
            self.turn_scene(&mut display);
            if let Some(source) = &source {
                if self.chrome.dark {
                    e6_render::dark_palette(&mut display);
                }
                let (painted, errors) = self.sample_viewport_layers(&display, viewport.size());
                let error = (!errors.is_empty()).then(|| errors.join("\n"));
                self.paint_layers(renderer, ui, viewport, (&painted, &display, errors), None);
                let preview = error.as_deref().map_or_else(|| Ok(painted.as_ref()), Err);
                self.draw_playback_code(ui.ctx(), source, preview);
                return;
            }

            if !modal_open
                && !pinching
                && let Some(pos) = response
                    .interact_pointer_pos()
                    .or_else(|| response.hover_pos())
            {
                let position = self.camera.screen_to_world(viewport.local_pixels(pos));
                let p = self.unturn(position);
                let frames = self.presentation_frames();
                let child = self.pointed_slide(&frames, p);
                let portal = !self.overview
                    && self.present == frames.len().checked_sub(1)
                    && self.portal(&frames).is_some_and(|b| b.contains(p));
                if !self.overview
                    && !portal
                    && child.is_none()
                    && let Some(button) = display.iter().rev().find(|e| {
                        e.is_node()
                            && !e.hidden
                            && (!e.button.is_empty() || !e.script.is_empty())
                            && e.contains_shape_at(
                                self.unskew(position, self.viewport_center_world()),
                            )
                    })
                {
                    response.ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    if response.clicked() {
                        self.send(BoardCommand::ActivateButton {
                            id: button.id.into(),
                        });
                    }
                } else if child.is_some() || portal {
                    response.ctx.set_cursor_icon(egui::CursorIcon::ZoomIn);
                    if response.clicked() {
                        if let Some(i) = child {
                            self.run_hud_command(HudCommand::BeginPresentation(i));
                        } else {
                            self.send(BoardCommand::Navigate {
                                direction: Navigation::Next,
                            });
                        }
                    }
                } else if self.hide_controls && response.clicked() {
                    self.run_hud_command(HudCommand::TogglePresentationControls);
                }
            }

            self.paint(renderer, ui, viewport, &display, None);
            if self.hide_controls || modal_open {
                return;
            }
            if let Some(index) = self.present {
                let frames = self.presentation_frames();
                if self.overview {
                    for (n, item) in frames.iter().enumerate() {
                        if item.bounds.size().width * self.camera.zoom < 64. * self.pixels_per_point
                        {
                            continue;
                        }
                        let pos =
                            viewport.project(&self.camera, item.bounds.min) + egui::vec2(12., 12.);
                        ui.painter()
                            .circle_filled(pos, 11., egui::Color32::from_rgb(50, 90, 220));
                        ui.painter().text(
                            pos,
                            egui::Align2::CENTER_CENTER,
                            (n + 1).to_string(),
                            egui::FontId::proportional(12.),
                            egui::Color32::WHITE,
                        );
                    }
                }
                if let Some(a) = &self.animation {
                    let action = e6_ui::animation_controls(
                        ui.ctx(),
                        a.ms,
                        &a.clip,
                        a.duration(),
                        a.running(),
                        a.source.is_some(),
                    );
                    self.run_hud_command(action);
                }
                if !self.overview {
                    let mut shown = std::collections::BTreeSet::new();
                    let shaded = display
                        .iter()
                        .filter(|e| !e.hidden && self.stage_has_fill(e) && shown.insert(e.id))
                        .collect::<Vec<_>>();
                    if !shaded.is_empty() {
                        self.run_hud_command(e6_ui::presentation_fills(
                            ui.ctx(),
                            &shaded,
                            self.animation.is_some(),
                        ));
                    }
                }
                let c = e6_ui::presentation(
                    ui.ctx(),
                    index,
                    &frames,
                    e6_ui::PlaybackControls {
                        seconds: self.playback_seconds,
                        repeat: self.playback_repeat,
                        overview: self.overview,
                        playing: self.auto_play.is_some(),
                        projecting: self.chrome.projecting,
                    },
                );
                self.run_hud_command(c);
                if !self.overview {
                    self.run_hud_command(e6_ui::edit_slide_control(
                        ui.ctx(),
                        self.animation.is_some(),
                        self.can_author(),
                        frames.get(index).is_some_and(|frame| !frame.locked),
                    ));
                }
            }
            return;
        }
        if self.fitted && self.last_viewport != viewport.size() {
            // Refit an untouched template on rotation. Once the user has
            // navigated, preserve their zoom and world-space center instead.
            if let Some((bounds, fit)) = self.template_fit.take()
                && self.camera_tween.as_ref().map_or(self.camera, |t| t.to) == fit
            {
                self.camera_tween = None;
                self.camera = self.template_camera(bounds, viewport.size());
            } else {
                self.camera.pan_by(Point::new(
                    (viewport.size().width - self.last_viewport.width) / 2.,
                    (viewport.size().height - self.last_viewport.height) / 2.,
                ));
            }
        }
        self.last_viewport = viewport.size();
        if !self.fitted {
            self.fit_camera(viewport.size());
        }
        let read_only = !self.can_author();
        self.refresh_workspace_code();
        let windows = self.chrome.window_states();
        let source_page = self.chrome.workspace.page.clone();
        self.hud.title = if self.demo {
            "Demo · temporary board".into()
        } else {
            self.doc.title()
        };
        if self.hud.title.is_empty() {
            self.hud.title = "Untitled board".into();
        }
        if !self.chrome.keyboard_busy()
            && Self::key_pressed_with_modifiers(ui.ctx(), egui::Key::F)
                .is_some_and(|mods| mods.ctrl || mods.command)
        {
            self.end_editing();
            self.send(BoardCommand::Search {
                query: String::new(),
                comments: false,
                open: true,
            });
            self.chrome.focus_search = true;
        }
        #[cfg(target_arch = "wasm32")]
        let (people, local_name, role, can_share_edit, can_share_view, can_share_admin, in_room) =
            if let Some(s) = self.collab.as_ref() {
                (
                    s.people_view(),
                    s.identity.name.as_str(),
                    s.role.label(),
                    s.can_share_edit(),
                    s.can_share_view(),
                    s.share.admin.is_some(),
                    true,
                )
            } else {
                (
                    Vec::new(),
                    "",
                    "Connecting",
                    false,
                    false,
                    false,
                    self.room_first,
                )
            };
        #[cfg(not(target_arch = "wasm32"))]
        let (people, local_name, role, can_share_edit, can_share_view, can_share_admin, in_room) =
            (Vec::new(), "", "", false, false, false, false);
        #[cfg(target_arch = "wasm32")]
        let owner_name = self
            .collab
            .as_ref()
            .and_then(|session| session.owner_name.as_deref());
        #[cfg(not(target_arch = "wasm32"))]
        let owner_name = None;
        let available = HudAvailability {
            can_undo: self.doc.can_undo(),
            can_redo: self.doc.can_redo(),
            has_selection: !self.selection.is_empty(),
            can_group: self.selection.len() >= 2,
            any_selected_locked: elements
                .iter()
                .any(|e| self.selection.contains(e.id) && e.locked),
            sketch: self.doc.sketch(),
            can_share_view,
            can_present: elements
                .iter()
                .any(|e| e.kind == ElementKind::Frame && !e.hidden),
            show_grid: self.show_grid,
        };
        let selection_rect = if self.gesture.tool == Tool::Select
            && self.gesture.drag.is_none()
            && self.gesture.resize.is_none()
            && self.gesture.draft.is_none()
        {
            elements
                .iter()
                .filter(|e| !e.hidden && self.selection.contains(e.id))
                .map(|e| {
                    egui::Rect::from_two_pos(
                        viewport.project(&self.camera, e.bounds.min),
                        viewport.project(&self.camera, e.bounds.max),
                    )
                })
                .reduce(egui::Rect::union)
        } else {
            None
        };
        if let Some(err) = &self.restore_error {
            self.hud.notice = Some(format!(
                "Could not open your saved board. Autosave is paused to protect it. {err}"
            ));
        }
        // Widgets edit a draft for the duration of a frame. Only the API applies it.
        let popup_open = egui::Popup::is_any_open(ui.ctx());
        let controls = self.chrome.controls;
        // Enter may dismiss a panel text field and focus a canvas object in
        // this pass. Its remaining text events still belong to that field.
        let was_busy =
            self.chrome.keyboard_busy() || (self.editing.is_none() && ui.ctx().text_edit_focused());
        if matches!(
            self.chrome.panel,
            Some(DrawerTab::Presentations | DrawerTab::WorkArea)
        ) {
            self.chrome.decks = self.decks();
        }
        let motion_owner = self.chrome.button_editor.as_ref().map(|(id, _)| *id);
        #[cfg(target_arch = "wasm32")]
        let demo_save_failed = self.local_copy.is_some() && self.save_failure.is_some();
        #[cfg(not(target_arch = "wasm32"))]
        let demo_save_failed = false;
        let command = self.chrome.draw(
            ui.ctx(),
            &BoardView {
                hud: &self.hud,
                available: &available,
                active: self.gesture.tool,
                elements: &elements,
                selection: &self.selection,
                selection_rect,
                rotation_angle: self.gesture.rotation_owner(&self.selection).and_then(|id| {
                    elements.iter().find(|e| e.id == id).map(|e| {
                        self.gesture
                            .multi_rotation
                            .as_ref()
                            .map_or(e.rotation, |m| m.angle)
                    })
                }),
                people: &people,
                local_name,
                role,
                can_share_edit,
                can_share_admin,
                owner_name,
                #[cfg(target_arch = "wasm32")]
                room_save_status: self
                    .collab
                    .as_ref()
                    .and_then(|session| session.save_status(&self.doc)),
                #[cfg(not(target_arch = "wasm32"))]
                room_save_status: None,
                read_only,
                in_room,
                #[cfg(target_arch = "wasm32")]
                multiplayer: account::can_use_multiplayer(),
                #[cfg(not(target_arch = "wasm32"))]
                multiplayer: true,
                #[cfg(target_arch = "wasm32")]
                hosted_account: account::hosted(),
                #[cfg(not(target_arch = "wasm32"))]
                hosted_account: false,
                temporary_demo: self.demo,
                demo_save_failed,
            },
        );
        if self
            .chrome
            .button_editor
            .as_ref()
            .is_some_and(|(id, _)| Some(*id) != motion_owner)
            && let Err(message) = self.keep_demo_copy()
        {
            self.chrome.close_motion();
            self.fail(message);
        }
        // Escape dismisses the active menu before it cancels a canvas gesture or edit.
        if popup_open {
            ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        }
        let dragging = ui.ctx().dragged_id().is_some() || ui.ctx().drag_stopped_id().is_some();
        self.reflect_workspace(windows, source_page, dragging);
        let draft = std::mem::replace(&mut self.chrome.controls, controls);
        if draft.panel != controls.panel {
            self.send(BoardCommand::Panel { tab: draft.panel });
        }
        if let Some((id, name)) = self.chrome.name_edit.take() {
            self.send(BoardCommand::NameElement {
                id: id.into(),
                name,
            });
        }
        if let Some(action) = self.chrome.deck_action.take()
            && let Err(e) = self.execute(BoardCommand::Deck { action })
        {
            self.fail(e);
        }
        if draft.timer != controls.timer {
            let seconds = draft.timer.map_or(0, |t| {
                t.saturating_duration_since(Instant::now())
                    .as_secs_f32()
                    .ceil() as u32
            });
            self.send(BoardCommand::Timer { seconds });
        }
        // A panel or timer change must not send a drawing mutation to a viewer.
        if draft != self.chrome.controls {
            self.send(BoardCommand::Settings {
                dark: None,
                form: (draft.form != controls.form).then_some(draft.form),
                defaults: (draft.drawing != controls.drawing).then_some(draft.drawing),
                pen: None,
                pattern: None,
                route: None,
                sticky: None,
                repeat: (draft.repeat != controls.repeat).then_some(draft.repeat),
                minimap: (draft.minimap != controls.minimap).then_some(draft.minimap),
                fill: None,
                grid: None,
                reduced_motion: (draft.reduced_motion != controls.reduced_motion)
                    .then_some(draft.reduced_motion),
            });
        }
        self.sync_tabs();
        self.console_vars
            .retain(|id, _| self.chrome.macros.console.tabs.contains(*id));
        self.run_hud_command(command);
        self.macro_action();
        if self.chrome.workspace.apply {
            self.apply_workspace_code();
            ui.ctx().request_repaint();
            return;
        }
        if self.chrome.workspace.needs_board() && self.chrome.workspace.board.is_none() {
            ui.ctx().request_repaint();
        }
        self.project_action(ui.ctx());
        if let Some(action) = self.chrome.work_action.take() {
            if let Err(message) = self.run_work_action(action) {
                self.fail(message);
            }
            ui.ctx().request_repaint();
            self.paint(renderer, ui, viewport, &elements, None);
            return;
        }
        if self.draw_fill_editor(ui.ctx(), &elements) {
            self.paint(renderer, ui, viewport, &elements, None);
            return;
        }
        if !read_only {
            if !was_busy && !self.chrome.keyboard_busy() {
                self.handle_shortcuts(ui.ctx());
            }
        } else {
            self.gesture.tool = Tool::Pan;
        }
        let response = ui.interact(
            viewport.rect,
            egui::Id::unique("e6_canvas"),
            egui::Sense::click_and_drag(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Canvas, true, "e6paint board canvas")
        });
        // Tool-appropriate cursor (Miro convention); space+drag overrides to grab
        // inside handle_canvas_gesture.
        if response.hovered() {
            response.ctx.set_cursor_icon(match self.gesture.tool {
                Tool::Select => egui::CursorIcon::Default,
                Tool::Pan => egui::CursorIcon::Grab,
                Tool::Text => egui::CursorIcon::Text,
                Tool::Pen
                | Tool::Bezier
                | Tool::Line
                | Tool::Comment
                | Tool::Eraser
                | Tool::Rect
                | Tool::Ellipse
                | Tool::Connector
                | Tool::Sticky
                | Tool::Frame => egui::CursorIcon::Crosshair,
                Tool::Image => egui::CursorIcon::Default,
            });
        }
        if response.drag_started() || response.clicked() {
            let tracking = matches!(
                self.chrome.panel,
                Some(DrawerTab::Scenes | DrawerTab::Presentations | DrawerTab::WorkArea)
            ) && viewport.rect.width() >= 700.;
            if !tracking
                && !matches!(
                    self.chrome.panel,
                    None | Some(DrawerTab::Code | DrawerTab::Layers)
                )
            {
                self.send(BoardCommand::Panel { tab: None });
            }
            if self.editing.is_some() {
                self.send(BoardCommand::FinishEditing {});
            }
        }
        if !self.pinch(&response, viewport) {
            if !read_only {
                self.context_menu(&response, viewport, &elements);
            }
            self.handle_camera_input(&response, viewport);
            self.handle_canvas_gesture(&response, viewport);
        }
        let elements = if response.clicked()
            || response.dragged()
            || response.drag_stopped()
            || ui.input(|i| i.pointer.primary_released())
            || command != HudCommand::None
        {
            self.doc.elements()
        } else {
            elements
        };
        self.reveal_editor(viewport, &elements);
        self.paint(renderer, ui, viewport, &elements, response.hover_pos());
        if self.chrome.minimap
            && !(self.chrome.panel == Some(DrawerTab::Help)
                && e6_ui::compact_landscape(viewport.rect.size()))
        {
            self.draw_minimap(ui, viewport, &elements);
        } else {
            self.map_drag = None;
        }
        self.draw_text_editor(ui.ctx(), viewport);
    }
}

#[cfg(test)]
mod announcement_tests {
    use super::*;

    #[test]
    fn announcements_cover_selected_and_empty_states() {
        assert_eq!(
            BoardApi::board_announcement(0, 0),
            "0 elements on the board, nothing selected"
        );
        assert_eq!(
            BoardApi::board_announcement(11, 0),
            "11 elements on the board, nothing selected"
        );
        assert_eq!(
            BoardApi::board_announcement(11, 1),
            "11 elements on the board, 1 element selected"
        );
        assert_eq!(
            BoardApi::board_announcement(11, 3),
            "11 elements on the board, 3 elements selected"
        );
    }

    #[test]
    fn announcements_are_stable_for_unchanged_state() {
        // The updater announces only on change; identical states must produce
        // identical summaries so the region is not re-read every frame.
        assert_eq!(
            BoardApi::board_announcement(5, 2),
            BoardApi::board_announcement(5, 2)
        );
    }
}
