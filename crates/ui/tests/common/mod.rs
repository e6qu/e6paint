use e6_scene::{Aabb, Element, ElementId, ElementKind, Point, Size};
use e6_ui::{BoardView, Chrome, HudAvailability, HudCommand, HudState, Tool};
use egui_kittest::Harness;

pub struct Board {
    pub chrome: Chrome,
    pub active: Tool,
    pub command: HudCommand,
    pub can_undo: bool,
    pub read_only: bool,
    pub selected: bool,
    pub multiple: bool,
    pub third: bool,
}

impl Default for Board {
    fn default() -> Self {
        Self {
            chrome: Chrome::default(),
            active: Tool::Select,
            command: HudCommand::None,
            can_undo: true,
            read_only: false,
            selected: false,
            multiple: false,
            third: false,
        }
    }
}

pub fn board(state: Board) -> Harness<'static, Board> {
    Harness::builder()
        .with_size(egui::vec2(1280., 800.))
        .build_ui_state(
            |ui, state| {
                let rect = ui.available_rect_before_wrap();
                let hud = HudState {
                    title: "Untitled board".into(),
                    zoom: 1.,
                    visible_elements: 3,
                    total_elements: 3,
                    selected_elements: usize::from(state.selected),
                    frame_ms: 0.,
                    notice: None,
                    notice_until: None,
                };
                let available = HudAvailability {
                    can_undo: state.can_undo,
                    can_redo: state.can_undo,
                    has_selection: state.selected,
                    can_group: state.selected,
                    any_selected_locked: false,
                    sketch: false,
                    can_share_view: true,
                    can_present: true,
                    show_grid: true,
                };
                let element = Element::new(
                    ElementId::from_raw(1),
                    ElementKind::Sticky,
                    Aabb::from_min_size(Point::ZERO, Size::new(100., 100.)),
                    0xFFF7_E97B,
                );
                let mut selection = e6_editor::Selection::new();
                if state.selected {
                    selection.set([element.id]);
                    if state.multiple {
                        selection.toggle(ElementId::from_raw(2));
                        if state.third {
                            selection.toggle(ElementId::from_raw(3));
                        }
                    }
                }
                let command = state.chrome.draw(
                    ui.ctx(),
                    &BoardView {
                        hud: &hud,
                        available: &available,
                        active: state.active,
                        elements: &[
                            element,
                            Element::new(
                                ElementId::from_raw(2),
                                if state.multiple {
                                    ElementKind::Ellipse
                                } else {
                                    ElementKind::Frame
                                },
                                Aabb::from_min_size(Point::ZERO, Size::new(300., 200.)),
                                0,
                            ),
                            Element::new(
                                ElementId::from_raw(3),
                                ElementKind::Rect,
                                Aabb::from_min_size(Point::new(500., 100.), Size::new(60., 80.)),
                                0,
                            ),
                        ],
                        selection: &selection,
                        rotation_angle: None,
                        selection_rect: state.selected.then(|| {
                            egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(100.))
                        }),
                        people: &[],
                        local_name: "",
                        role: "",
                        can_share_edit: false,
                        can_share_admin: false,
                        owner_name: None,
                        room_save_status: None,
                        read_only: state.read_only,
                        in_room: false,
                        multiplayer: true,
                        hosted_account: false,
                        temporary_demo: false,
                        demo_save_failed: false,
                    },
                );
                if let HudCommand::Tool(tool) = command {
                    state.active = tool;
                }
                if command != HudCommand::None {
                    state.command = command;
                }
                assert_eq!(rect, ui.available_rect_before_wrap());
            },
            state,
        )
}
