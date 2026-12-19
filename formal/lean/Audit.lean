import Recovery

example : ∀ (gate : Gate) (event : Event),
    (step gate event).2 = .Write ↔ gate = .Ready ∧ event = .Autosave :=
  write_iff_ready_autosave

example : ∀ (gate : Gate) (event : Event),
    (step gate event).2 = .Seed ↔ gate = .Loading ∧ event = .MissingPrimary :=
  seed_iff_missing_primary

example : step .Loading .Failed = (.Protected, .Protect) ∧
    step .Loading .MissingCopy = (.Protected, .Protect) :=
  failed_restore_protects

example : step .Protected .Reset = (.Ready, .Reset) ∧
    step .Ready .Autosave = (.Ready, .Write) :=
  explicit_reset_reopens

example : ∀ (events : List Event), Event.Reset ∉ events →
    follow .Protected events = events.map (fun _ => (.Protected, .Ignore)) :=
  protected_until_reset

/-- info: 'write_iff_ready_autosave' depends on axioms: [propext] -/
#guard_msgs in
#print axioms write_iff_ready_autosave

/-- info: 'seed_iff_missing_primary' depends on axioms: [propext] -/
#guard_msgs in
#print axioms seed_iff_missing_primary

/-- info: 'failed_restore_protects' depends on axioms: [propext] -/
#guard_msgs in
#print axioms failed_restore_protects

/-- info: 'explicit_reset_reopens' depends on axioms: [propext] -/
#guard_msgs in
#print axioms explicit_reset_reopens

/-- info: 'protected_until_reset' depends on axioms: [propext] -/
#guard_msgs in
#print axioms protected_until_reset
