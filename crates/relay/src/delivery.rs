//! A lost committed update breaks the subscriber's causal stream.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Lane {
    Updates,
    Presence,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Interruption {
    Lagged,
    Closed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Disposition {
    Rejoin,
    Continue,
    Stop,
}

pub(crate) fn interrupted(lane: Lane, interruption: Interruption) -> Disposition {
    match (lane, interruption) {
        (Lane::Updates, Interruption::Lagged) => Disposition::Rejoin,
        (Lane::Presence, Interruption::Lagged) => Disposition::Continue,
        (_, Interruption::Closed) => Disposition::Stop,
    }
}
