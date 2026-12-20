//! Schedule committed updates and connection replies ahead of cursor traffic.

use std::time::Duration;

use axum::extract::ws::Message;
use futures_util::{Sink, SinkExt};
use tokio::sync::{broadcast::error::RecvError, mpsc, watch};

use crate::{
    delivery::{Disposition, Interruption, Lane, interrupted},
    room::{PeerId, RoomBroadcast},
};

pub(crate) const SEND_DEADLINE: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub(crate) enum Outgoing {
    Frame(Message),
    Rejoin(u64),
    End,
}

pub(crate) async fn next(
    peer: &PeerId,
    updates: &mut RoomBroadcast,
    presence: &mut RoomBroadcast,
    local: &mut mpsc::Receiver<Message>,
    mut people: Option<&mut watch::Receiver<Vec<crate::people::Person>>>,
) -> Outgoing {
    enum Ready {
        Local(Option<Message>),
        Shared(Lane, Result<(PeerId, axum::body::Bytes), RecvError>),
        Roster(Result<(), watch::error::RecvError>),
    }

    loop {
        let reliable = async {
            tokio::select! {
                reply = local.recv() => Ready::Local(reply),
                update = updates.recv() => Ready::Shared(Lane::Updates, update),
            }
        };
        let ready = tokio::select! {
            biased;
            item = reliable => item,
            item = async {
                match people.as_deref_mut() {
                    Some(receiver) => receiver.changed().await,
                    None => std::future::pending().await,
                }
            } => Ready::Roster(item),
            cursor = presence.recv() => Ready::Shared(Lane::Presence, cursor),
        };
        match ready {
            Ready::Local(reply) => return reply.map_or(Outgoing::End, Outgoing::Frame),
            Ready::Roster(result) => {
                if result.is_err() {
                    return Outgoing::End;
                }
                if let Some(receiver) = people.as_deref_mut() {
                    let payload = serde_json::to_vec(&*receiver.borrow_and_update());
                    match payload {
                        Ok(bytes) => {
                            return Outgoing::Frame(Message::Binary(
                                crate::wrap(crate::room::TAG_ROSTER, &bytes).into(),
                            ));
                        }
                        Err(error) => {
                            log::error!("Could not encode the room roster: {error}");
                            return Outgoing::End;
                        }
                    }
                }
            }
            Ready::Shared(_, Ok((sender, bytes))) if sender != *peer => {
                return Outgoing::Frame(Message::Binary(bytes));
            }
            Ready::Shared(_, Ok(_)) => {}
            Ready::Shared(lane, Err(error)) => {
                let (interruption, missed) = match error {
                    RecvError::Lagged(count) => (Interruption::Lagged, count),
                    RecvError::Closed => (Interruption::Closed, 0),
                };
                match interrupted(lane, interruption) {
                    Disposition::Continue => {}
                    Disposition::Rejoin => return Outgoing::Rejoin(missed),
                    Disposition::Stop => return Outgoing::End,
                }
            }
        }
    }
}

pub(crate) async fn send(
    sink: &mut (impl Sink<Message, Error = axum::Error> + Unpin),
    message: Message,
    deadline: Duration,
) -> Result<(), String> {
    tokio::time::timeout(deadline, sink.send(message))
        .await
        .map_err(|_| format!("Socket write exceeded {deadline:?}"))?
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Bytes;
    use tokio::sync::broadcast;

    #[tokio::test]
    async fn reliable_frames_go_first_and_presence_lag_keeps_the_socket()
    -> Result<(), Box<dyn std::error::Error>> {
        let me = PeerId::mint();
        let other = PeerId::mint();
        let (updates, mut update_rx) = broadcast::channel(2);
        let (presence, mut presence_rx) = broadcast::channel(2);
        let (local, mut local_rx) = mpsc::channel(1);

        for cursor in ["behind", "recent", "latest"] {
            presence.send((other.clone(), Bytes::from_static(cursor.as_bytes())))?;
        }
        let edit = Message::Binary(Bytes::from_static(b"edit"));
        let receipt = Message::Binary(Bytes::from_static(b"receipt"));
        updates.send((other, Bytes::from_static(b"edit")))?;
        local.send(receipt.clone()).await?;

        let Outgoing::Frame(first) =
            next(&me, &mut update_rx, &mut presence_rx, &mut local_rx, None).await
        else {
            return Err("Missing first reliable frame".into());
        };
        let Outgoing::Frame(second) =
            next(&me, &mut update_rx, &mut presence_rx, &mut local_rx, None).await
        else {
            return Err("Missing second reliable frame".into());
        };
        assert!(first == edit && second == receipt || first == receipt && second == edit);
        let Outgoing::Frame(cursor) =
            next(&me, &mut update_rx, &mut presence_rx, &mut local_rx, None).await
        else {
            return Err("Presence lag stopped the subscriber".into());
        };
        assert_eq!(cursor, Message::Binary(Bytes::from_static(b"recent")));
        Ok(())
    }

    #[tokio::test]
    async fn a_gap_in_committed_updates_requires_a_snapshot()
    -> Result<(), Box<dyn std::error::Error>> {
        let me = PeerId::mint();
        let other = PeerId::mint();
        let (updates, mut update_rx) = broadcast::channel(2);
        let (_presence, mut presence_rx) = broadcast::channel(2);
        let (_local, mut local_rx) = mpsc::channel(1);
        for change in ["first", "second", "third"] {
            updates.send((other.clone(), Bytes::from_static(change.as_bytes())))?;
        }
        assert!(matches!(
            next(&me, &mut update_rx, &mut presence_rx, &mut local_rx, None).await,
            Outgoing::Rejoin(1)
        ));
        Ok(())
    }

    #[tokio::test]
    async fn a_stalled_sink_expires() -> Result<(), Box<dyn std::error::Error>> {
        use std::future::pending;
        let sink =
            futures_util::sink::unfold((), |(), _: Message| pending::<Result<(), axum::Error>>());
        tokio::pin!(sink);
        match send(&mut sink, Message::Close(None), Duration::from_millis(1)).await {
            Err(error) => assert!(error.contains("Socket write exceeded"), "{error}"),
            Ok(()) => return Err("The stalled sink accepted a frame".into()),
        }
        Ok(())
    }
}
