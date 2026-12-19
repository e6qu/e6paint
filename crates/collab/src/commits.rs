//! Single-flight delivery of edits with relay acknowledgments.

struct Pending<T> {
    id: u64,
    revision: u64,
    value: T,
}

/// Tracks the local revision covered by a commit acknowledgment.
/// The counter survives reconnects so a retired acknowledgment cannot confirm a later edit.
pub struct Commits<T> {
    confirmed: u64,
    last_id: u64,
    pending: Option<Pending<T>>,
}

impl<T> Default for Commits<T> {
    fn default() -> Self {
        Self {
            confirmed: 0,
            last_id: 0,
            pending: None,
        }
    }
}

impl<T> Commits<T> {
    pub fn start(&mut self, revision: u64, value: T) -> Result<u64, &'static str> {
        if self.pending.is_some() {
            return Err("A room update is already awaiting confirmation");
        }
        let id = self
            .last_id
            .checked_add(1)
            .ok_or("Room update IDs are exhausted")?;
        self.last_id = id;
        self.pending = Some(Pending {
            id,
            revision,
            value,
        });
        Ok(id)
    }

    /// Retire the matching send and return its update cursor to the caller.
    pub fn confirm(&mut self, id: u64) -> Option<T> {
        if self.pending.as_ref()?.id != id {
            return None;
        }
        let pending = self.pending.take()?;
        self.confirmed = self.confirmed.max(pending.revision);
        Some(pending.value)
    }

    pub fn confirmed(&self) -> u64 {
        self.confirmed
    }

    pub fn awaiting(&self) -> Option<&T> {
        self.pending.as_ref().map(|pending| &pending.value)
    }

    pub fn disconnect(&mut self) {
        self.pending = None;
    }
}
