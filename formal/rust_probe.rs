#[path = "../crates/app/src/storage/recovery.rs"]
mod recovery;

use recovery::{Event, Gate, transition};

fn main() {
    for gate in [Gate::Loading, Gate::Ready, Gate::Protected] {
        for event in [
            Event::Loaded,
            Event::MissingPrimary,
            Event::MissingCopy,
            Event::Failed,
            Event::Autosave,
            Event::Reset,
        ] {
            let (next, effect) = transition(gate, event);
            println!("{gate:?}\t{event:?}\t{next:?}\t{effect:?}");
        }
    }
}
