#[path = "../crates/collab/src/commits.rs"]
mod commits;
#[path = "../crates/collab/src/outbox.rs"]
mod outbox;

use commits::Commits;
use outbox::{Records, can_leave};

fn main() -> Result<(), &'static str> {
    let events = [("Old", 0), ("First", 1), ("Next", 2)];
    for state in ["FirstInFlight", "Disconnected", "Retry", "FirstConfirmed"] {
        for (event, id) in events {
            let mut commits = Commits::default();
            let mut records = Records::default();
            records.retain("First".into());
            assert_eq!(commits.start(1, records.capture())?, 1);
            records.retain("Later".into());
            if state == "FirstConfirmed" {
                records.confirm(commits.confirm(1).ok_or("Missing first send")?);
                let deleted = records.ready_to_delete();
                assert_eq!(deleted, ["First"]);
                records.deleted(&deleted);
            }
            if matches!(state, "Disconnected" | "Retry") {
                commits.disconnect();
            }
            if state == "Retry" {
                assert_eq!(commits.start(2, records.capture())?, 2);
            }
            if let Some(keys) = commits.confirm(id) {
                records.confirm(keys);
            }
            let pending = records.capture();
            assert_eq!(records.has_pending(), !pending.is_empty());
            let gate = match pending.as_slice() {
                [first, later] if first == "First" && later == "Later" => "Both",
                [later] if later == "Later" => "Later",
                [] => "None",
                _ => return Err("Unexpected pending record set"),
            };
            let deleted = records.ready_to_delete();
            let effect = match deleted.as_slice() {
                [first, later] if first == "First" && later == "Later" => "PruneBoth",
                [first] if first == "First" => "PruneFirst",
                [] => "Keep",
                _ => return Err("Unexpected delete record set"),
            };
            assert!(commits.confirmed() <= 2);
            assert_eq!(
                commits.awaiting().is_some(),
                state == "FirstInFlight" && id != 1 || state == "Retry" && id != 2
            );
            println!("{state}\t{event}\t{gate}\t{effect}");
        }
    }
    for (state, revision, relay, device, open, initial, initial_on_device) in [
        ("Volatile", 2, 1, 0, false, false, false),
        ("Local", 2, 1, 2, false, false, false),
        ("Relay", 2, 2, 0, false, false, false),
        ("Initial", 0, 0, 0, false, true, false),
        ("InitialStored", 0, 0, 0, false, true, true),
        ("Gesture", 2, 2, 2, true, false, false),
    ] {
        for (event, _) in events {
            let effect = if can_leave(revision, relay, device, open, initial, initial_on_device) {
                "Leave"
            } else {
                "Warn"
            };
            println!("{state}\t{event}\t{state}\t{effect}");
        }
    }
    Ok(())
}
