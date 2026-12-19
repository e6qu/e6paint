//! Recovery decisions shared by the GUI hosts and the formal conformance check.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Gate {
    Loading,
    #[default]
    Ready,
    Protected,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Event {
    Loaded,
    MissingPrimary,
    MissingCopy,
    Failed,
    Autosave,
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    Ignore,
    Install,
    Seed,
    Protect,
    Write,
    Reset,
}

pub(crate) fn transition(gate: Gate, event: Event) -> (Gate, Effect) {
    match (gate, event) {
        (Gate::Loading, Event::Loaded) => (Gate::Ready, Effect::Install),
        (Gate::Loading, Event::MissingPrimary) => (Gate::Ready, Effect::Seed),
        (Gate::Loading, Event::MissingCopy | Event::Failed) => (Gate::Protected, Effect::Protect),
        (Gate::Ready, Event::Autosave) => (Gate::Ready, Effect::Write),
        (Gate::Ready | Gate::Protected, Event::Reset) => (Gate::Ready, Effect::Reset),
        (Gate::Loading, Event::Autosave | Event::Reset)
        | (Gate::Protected, Event::Autosave)
        | (
            Gate::Ready | Gate::Protected,
            Event::Loaded | Event::MissingPrimary | Event::MissingCopy | Event::Failed,
        ) => (gate, Effect::Ignore),
    }
}
