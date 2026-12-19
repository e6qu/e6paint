//! Permission to send edits belongs to a single connection.

/// Progress through the room handshake.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Disconnected,
    AwaitSnapshot,
    AwaitWelcome,
    Viewer,
    Writer,
}

/// Inputs to the handshake. `SnapshotApplied` is emitted by the caller after import succeeds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event {
    Connect,
    SnapshotApplied,
    ReadWelcome,
    WriteWelcome,
    Disconnect,
    Send,
}

/// The action granted to the caller.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    Accept,
    Refuse,
    Push,
}

impl Phase {
    /// Whether the current connection has a snapshot and an access grant.
    pub fn is_ready(self) -> bool {
        matches!(self, Self::Viewer | Self::Writer)
    }
}

/// Evaluate one input without performing network or document I/O.
pub fn transition(phase: Phase, event: Event) -> (Phase, Action) {
    use Phase::*;
    match (phase, event) {
        (_, Event::Connect) => (AwaitSnapshot, Action::Accept),
        (_, Event::Disconnect) => (Disconnected, Action::Accept),
        (AwaitSnapshot, Event::SnapshotApplied) => (AwaitWelcome, Action::Accept),
        (AwaitWelcome, Event::ReadWelcome) => (Viewer, Action::Accept),
        (AwaitWelcome, Event::WriteWelcome) => (Writer, Action::Accept),
        (Writer, Event::Send) => (Writer, Action::Push),
        _ => (phase, Action::Refuse),
    }
}
