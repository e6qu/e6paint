#[path = "../crates/relay/src/delivery.rs"]
mod delivery;

use delivery::{Interruption, Lane, interrupted};

fn main() {
    for lane in [Lane::Updates, Lane::Presence] {
        for event in [Interruption::Lagged, Interruption::Closed] {
            println!(
                "{lane:?}\t{event:?}\t{lane:?}\t{:?}",
                interrupted(lane, event)
            );
        }
    }
}
