"""Review boundaries for the small proof and model languages used here.

These checks defend against accidental weakening. Review changes to this file,
the runner and the independent statement audits as changes to the specification.
"""

import re


# Require every statement even if a proof and its corresponding audit disappear
# together. The types themselves live in the independent *Audit.lean files.
THEOREMS = {
    "Editor": "alignment_bounds distribution_anchors pivot_fixed rigid_turn full_turn turn_preserves_units group_preserves_members resize_by_modifier merge_cardinality split_requires_regions",
    "Recovery": "write_iff_ready_autosave seed_iff_missing_primary failed_restore_protects "
                "explicit_reset_reopens protected_until_reset",
    "Handshake": "edits_require_write_access snapshot_precedes_access connect_drops_previous_access",
    "Receipt": "no_pending_receipt wrong_receipt_preserves_batch "
               "matching_receipt_confirms_sent_revision edit_after_send_remains_unconfirmed",
    "Outbox": "deletion_requires_matching_receipt records_outside_send_are_retained "
              "unstored_edit_requires_warning unstored_initial_upload_requires_warning",
    "Delivery": "rejoin_iff_confirmed_gap presence_lag_continues closed_lane_stops",
    "RoomAccess": "only_writers_edit only_managers_share owner_cannot_be_invited",
    "RoomSync": "grant_survives_only_cursor_lag prune_iff_current_capture later_edit_stays_protected",
}

DECISIONS = {"Editor": 20, "Recovery": 18, "Handshake": 30, "Receipt": 24, "Outbox": 30,
             "Delivery": 4, "RoomAccess": 20, "RoomSync": 16}

INVARIANTS = {
    "Layout": "AllLayouts Aligned CenterSpacing GapSpacing",
    "Editor": "AllJourneys RotationUnits FreeUnlessConstrained MergeKeepsOne SelectionLifecycle",
    "Recovery": "TypeOK EveryEventEnabled GateTracksReadHistory AutomaticWritesRespectRecovery "
                "OnlyPrimaryAbsenceSeeds OnlyFirstSuccessfulReadInstalls FailuresAreVisible OnlyExplicitResetReopens",
    "Handshake": "EveryEventEnabled PhaseTracksCurrentConnection SendsRequireCurrentWriteGrant "
                 "OnlyOrderedHandshakeAccepted",
    "Receipt": "EveryEventEnabled OnlyMatchingReceiptConfirms ReceiptAdvancesOnlyItsRevision",
    "Outbox": "EveryEventEnabled OnlyCoveredRecordsCanBePruned LaterRecordsStayPending WarnUntilAnEditHasADurableCopy",
    "Delivery": "PolicyIsTotal TypeOK EveryDeliveredEditIsNext PresenceLagKeepsSocket ClosingEitherLaneStops",
    "RoomAccess": "OnlyWritersEdit OwnerAccessStaysPrivate OnlyOwnersInviteAdmins ManagersInviteGuests",
    "RoomJournal": "JournalFollowsCheckpoint PublishedSurvivesRestart ConfirmedSurvivesRestart",
    "RelayStorage": "RecoveryMatchesPinnedView JoinMatchesCommittedHistory",
    "CheckpointPrefix": "CheckpointNeverRegresses RecoveryRetainsCommittedHistory",
    "RoomSync": "FreshWriteAccess ReceiptIdentity ConfirmationBackedByDisk CapturedKeysOnly",
}

# Regression floors from complete, unfiltered TLC runs. Witnesses and
# mutation checks still have to pass when unrelated states are added.
MIN_STATES = {"Layout": 11, "Editor": 21, "Recovery": 19, "Handshake": 31, "Receipt": 30, "Outbox": 40,
              "Delivery": 541, "RoomAccess": 20, "RoomJournal": 225,
              "RoomSync": 1096, "RelayStorage": 1106, "CheckpointPrefix": 1403}

NEGATIVE_CASES = {"Layout": 3, "Editor": 6, "Recovery": 3, "Handshake": 2, "Receipt": 2, "Outbox": 3,
                  "Delivery": 3, "RoomAccess": 4, "RoomJournal": 7,
                  "RoomSync": 6, "RelayStorage": 4, "CheckpointPrefix": 5}

BOUNDS = {"Delivery": {"Limit": 4, "Capacity": 2}, "RoomJournal": {"Limit": 3},
          "RelayStorage": {"Limit": 3}, "CheckpointPrefix": {"Limit": 4}, "RoomSync": {"Limit": 2}}


def check_lean(name, model, audit, probe):
    # This project has no need for elaborator extensions or executable code in
    # proofs. Kernel replay and the imported type checks run separately.
    for source in (model, audit, probe):
        source = re.sub(r"(?m)^\s*--.*$", "", source)
        forbidden = re.search(
            r"\b(axiom|constant|sorry|admit|native_decide|unsafe|partial|"
            r"implemented_by|extern|set_option|run_tac|run_meta|macro|elab|syntax|notation|"
            r"initialize|meta|opaque|instance|mutual)\b|#(?:eval|reduce|compile)\b", source)
        if forbidden:
            raise ValueError(f"{name}: disallowed Lean construct {forbidden[0]!r}")
        imports = re.findall(r"(?m)^\s*import\s+([^\n]+)", source)
        if any(dep not in THEOREMS and dep != "Std" for dep in imports):
            raise ValueError(f"{name}: unreviewed Lean import {imports}")

    expected = sorted(THEOREMS[name].split())
    proofs = re.findall(r"(?m)^theorem (\w+)", model)
    statements = []
    for declaration in re.split(r"(?m)^example : ", audit)[1:]:
        block = declaration.split("\n\n", 1)[0].strip()
        match = re.search(r":=\s+(\w+)$", block)
        if not match:
            raise ValueError(f"{name}: audit must directly apply the named theorem")
        statements.append(match[1])
    checks = re.findall(r"(?m)^#guard_msgs in\n#print axioms (\w+)$", audit)
    if any(sorted(items) != expected for items in (proofs, statements, checks)):
        raise ValueError(f"{name}: proof, statement or axiom coverage differs from {expected}")


def check_model(name, source):
    if re.search(r"\b(?:ASSUMES?|AXIOMS?)\b", source):
        raise ValueError(f"{name}: unreviewed assumption")
    spec = (r"SessionSpec == Start /\ [][Advance]_allVars" if name == "RoomSync"
            else r"Spec == Init /\ [][Next]_vars")
    if source.splitlines().count(spec) != 1:
        raise ValueError(f"{name}: review the initial state, transition relation and stuttering")


def check_config(name, config):
    spec = "SessionSpec" if name == "RoomSync" else "Spec"
    allowed = {"SPECIFICATION " + spec, "CONSTANTS"}
    invariants = []
    bounds = {}
    for line in config.splitlines():
        line = line.strip()
        if line.startswith("INVARIANT "):
            invariants.append(line.removeprefix("INVARIANT "))
        elif m := re.fullmatch(r"(\w+) = (\d+)", line):
            if m[1] in bounds:
                raise ValueError(f"{name}: duplicate bound {m[1]}")
            bounds[m[1]] = int(m[2])
        elif line and line not in allowed and not re.fullmatch(r"\w+ = FALSE", line):
            raise ValueError(f"{name}: unsupported TLC directive {line}")
    if sorted(invariants) != sorted(INVARIANTS[name].split()) or bounds != BOUNDS.get(name, {}):
        raise ValueError(f"{name}: changed invariant set or model bounds")
    if config.splitlines().count("SPECIFICATION " + spec) != 1:
        raise ValueError(f"{name}: missing or duplicate specification")
