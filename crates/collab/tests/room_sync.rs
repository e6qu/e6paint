//! Exercise the client side of the RoomSync stale-receipt trace with real keys.
use e6_collab::{
    commits::Commits,
    outbox::{Records, can_leave},
    session::{Action, Event, Phase, transition},
};

#[test]
fn old_receipt_during_retry_cannot_release_a_newer_edit() -> Result<(), &'static str> {
    let mut records = Records::default();
    let mut sends = Commits::default();
    let mut phase = Phase::Disconnected;
    let mut apply = |event| {
        let (next, action) = transition(phase, event);
        phase = next;
        action
    };
    for event in [Event::Connect, Event::SnapshotApplied, Event::WriteWelcome] {
        assert_eq!(apply(event), Action::Accept);
    }
    records.retain("first".into());
    assert_eq!(apply(Event::Send), Action::Push);
    let old = sends.start(1, records.capture())?;
    records.retain("later".into());
    assert_eq!(apply(Event::Disconnect), Action::Accept);
    sends.disconnect();
    assert_eq!(apply(Event::Connect), Action::Accept);
    assert_eq!(apply(Event::WriteWelcome), Action::Refuse);
    assert_eq!(apply(Event::Send), Action::Refuse);
    assert_eq!(apply(Event::SnapshotApplied), Action::Accept);
    assert_eq!(apply(Event::WriteWelcome), Action::Accept);
    assert_eq!(apply(Event::Send), Action::Push);
    let retry = sends.start(2, records.capture())?;
    assert_ne!(old, retry);
    records.retain("newest".into());
    assert_eq!(sends.confirm(old), None);
    assert_eq!(sends.confirmed(), 0);
    assert_eq!(
        sends.awaiting().ok_or("retry was retired")?,
        &["first", "later"]
    );
    records.confirm(sends.confirm(retry).ok_or("missing retry")?);
    assert_eq!(sends.confirmed(), 2);
    assert_eq!(records.ready_to_delete(), ["first", "later"]);
    assert_eq!(records.capture(), ["newest"]);
    assert!(!can_leave(3, sends.confirmed(), 2, false, false, false));
    assert!(can_leave(3, sends.confirmed(), 3, false, false, false));
    assert_eq!(sends.confirm(retry), None);
    Ok(())
}
