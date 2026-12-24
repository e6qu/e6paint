#[path = "../crates/collab/src/commits.rs"]
mod commits;

use commits::Commits;

fn main() -> Result<(), &'static str> {
    for state in ["Idle", "First", "Following", "Replay", "Retry", "Already"] {
        for (event, id) in [("Old", 0), ("One", 1), ("Two", 2), ("Later", 3)] {
            let mut commits = Commits::default();
            if state != "Idle" {
                assert_eq!(commits.start(1, "first")?, 1);
            }
            if matches!(state, "Following" | "Already") {
                assert_eq!(commits.confirm(1), Some("first"));
            }
            if matches!(state, "Replay" | "Retry") {
                commits.disconnect();
            }
            if matches!(state, "Following" | "Replay" | "Retry" | "Already") {
                let revision = if matches!(state, "Following" | "Retry") {
                    2
                } else {
                    1
                };
                assert_eq!(commits.start(revision, "second")?, 2);
            }
            let prior = commits.awaiting().copied();
            let effect = match commits.confirm(id) {
                Some(cursor) => {
                    assert_eq!(Some(cursor), prior);
                    assert_eq!(commits.awaiting(), None);
                    "Confirm"
                }
                None => {
                    assert_eq!(commits.awaiting().copied(), prior);
                    "Ignore"
                }
            };
            let revision = match commits.confirmed() {
                0 => "Zero",
                1 => "First",
                2 => "Second",
                _ => return Err("Unexpected confirmed revision"),
            };
            println!("{state}\t{event}\t{revision}\t{effect}");
        }
    }
    Ok(())
}
