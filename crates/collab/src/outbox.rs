//! An update receipt covers exactly the record keys attached to its send.

use std::collections::BTreeSet;

#[derive(Default)]
pub struct Records {
    pending: BTreeSet<String>,
    confirmed: BTreeSet<String>,
}

impl Records {
    pub fn retain(&mut self, key: String) {
        self.pending.insert(key);
    }

    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Take the send's immutable set before later edits can add records.
    pub fn capture(&self) -> Vec<String> {
        self.pending.iter().cloned().collect()
    }

    pub fn confirm(&mut self, keys: Vec<String>) {
        for key in keys {
            if self.pending.remove(&key) {
                self.confirmed.insert(key);
            }
        }
    }

    pub fn ready_to_delete(&self) -> Vec<String> {
        self.confirmed.iter().cloned().collect()
    }

    pub fn deleted(&mut self, keys: &[String]) {
        for key in keys {
            self.confirmed.remove(key);
        }
    }
}

/// A tab may leave when every current edit is covered by one durable copy.
/// A newly shared board can need an initial upload even with no local revisions.
pub fn can_leave(
    revision: u64,
    confirmed: u64,
    staged: u64,
    open_transaction: bool,
    initial_upload: bool,
    staged_initial: bool,
) -> bool {
    !open_transaction && revision <= confirmed.max(staged) && (!initial_upload || staged_initial)
}
