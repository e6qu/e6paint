#[path = "../crates/collab/src/session.rs"]
mod session;

use session::{Event, Phase, transition};

fn main() {
    for phase in [
        Phase::Disconnected,
        Phase::AwaitSnapshot,
        Phase::AwaitWelcome,
        Phase::Viewer,
        Phase::Writer,
    ] {
        for event in [
            Event::Connect,
            Event::SnapshotApplied,
            Event::ReadWelcome,
            Event::WriteWelcome,
            Event::Disconnect,
            Event::Send,
        ] {
            let (next, action) = transition(phase, event);
            assert_eq!(
                next.is_ready(),
                matches!(next, Phase::Viewer | Phase::Writer)
            );
            println!("{phase:?}\t{event:?}\t{next:?}\t{action:?}");
        }
    }
}
