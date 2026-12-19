import Std

inductive Gate
  | Loading | Ready | Protected
  deriving DecidableEq, Repr

inductive Event
  | Loaded | MissingPrimary | MissingCopy | Failed | Autosave | Reset
  deriving DecidableEq, Repr

inductive Effect
  | Ignore | Install | Seed | Protect | Write | Reset
  deriving DecidableEq, Repr

def step : Gate → Event → Gate × Effect
  | .Loading, .Loaded => (.Ready, .Install)
  | .Loading, .MissingPrimary => (.Ready, .Seed)
  | .Loading, .MissingCopy | .Loading, .Failed => (.Protected, .Protect)
  | .Ready, .Autosave => (.Ready, .Write)
  | .Ready, .Reset | .Protected, .Reset => (.Ready, .Reset)
  | gate, _ => (gate, .Ignore)

theorem write_iff_ready_autosave (gate : Gate) (event : Event) :
    (step gate event).2 = .Write ↔ gate = .Ready ∧ event = .Autosave := by
  cases gate <;> cases event <;> decide

theorem seed_iff_missing_primary (gate : Gate) (event : Event) :
    (step gate event).2 = .Seed ↔ gate = .Loading ∧ event = .MissingPrimary := by
  cases gate <;> cases event <;> decide

theorem failed_restore_protects :
    step .Loading .Failed = (.Protected, .Protect) ∧
    step .Loading .MissingCopy = (.Protected, .Protect) := by
  decide

theorem explicit_reset_reopens :
    step .Protected .Reset = (.Ready, .Reset) ∧
    step .Ready .Autosave = (.Ready, .Write) := by
  decide

-- Each observed action before the first reset ignores the request and remains protected.
def follow (gate : Gate) : List Event → List (Gate × Effect)
  | [] => []
  | event :: rest =>
    let next := step gate event
    next :: follow next.1 rest

theorem protected_until_reset (events : List Event) (beforeReset : Event.Reset ∉ events) :
    follow .Protected events = events.map (fun _ => (.Protected, .Ignore)) := by
  induction events with
  | nil => rfl
  | cons event rest ih =>
    have tail : Event.Reset ∉ rest := fun found => beforeReset (List.mem_cons_of_mem _ found)
    cases event with
    | Reset => exact False.elim (beforeReset (List.mem_cons_self ..))
    | Loaded | MissingPrimary | MissingCopy | Failed | Autosave =>
        exact congrArg (List.cons (.Protected, .Ignore)) (ih tail)
