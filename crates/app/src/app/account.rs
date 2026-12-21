//! Connect the web account controls to the editor's existing board snapshots.

use super::BoardApi;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = e6paintHostedAccount)]
    pub(super) fn hosted() -> bool;
    #[wasm_bindgen(js_namespace = window, js_name = e6paintCanUseMultiplayer)]
    pub(super) fn can_use_multiplayer() -> bool;
    #[wasm_bindgen(js_namespace = window, js_name = e6paintTakeAccountSave)]
    fn take_save() -> bool;
    #[wasm_bindgen(js_namespace = window, js_name = e6paintSaveAccountBoard)]
    fn save_board(snapshot: &[u8]);
    #[wasm_bindgen(js_namespace = window, js_name = e6paintAccountSaveError)]
    fn save_error(message: &str);
}

impl BoardApi {
    pub(super) fn save_account_board_if_requested(&self) {
        if !take_save() {
            return;
        }
        if !can_use_multiplayer() {
            save_error("Sign in with Shauth to save a board to your account.");
            return;
        }
        if self.restore_error.is_some() || (self.room_first && self.collab.is_none()) {
            save_error("Open a board before saving to your account.");
            return;
        }
        match self.doc.snapshot() {
            Ok(snapshot) => save_board(&snapshot),
            Err(error) => save_error(&format!("Could not prepare the account board. {error}")),
        }
    }
}
