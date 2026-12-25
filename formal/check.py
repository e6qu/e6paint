#!/usr/bin/env python3
"""Replay Lean proofs, compare production decisions and check interleaved histories."""

import hashlib
import os
import re
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from urllib.request import urlopen

import guard


FORMAL = Path(__file__).resolve().parent
TARGET = FORMAL.parent / "target" / "formal"
TLC_URL = "https://github.com/tlaplus/tlaplus/releases/download/v1.7.4/tla2tools.jar"
TLC_SHA256 = "936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88"


def tlc_jar():
    provided = os.environ.get("TLA2TOOLS_JAR")
    path = Path(provided).resolve() if provided else TARGET / "tla2tools.jar"
    if not provided and not path.exists():
        with urlopen(TLC_URL, timeout=30) as release:
            payload = release.read(4 * 1024 * 1024)
        if hashlib.sha256(payload).hexdigest() != TLC_SHA256:
            raise SystemExit("TLC download differs from the pinned release")
        path.write_bytes(payload)
    if hashlib.sha256(path.read_bytes()).hexdigest() != TLC_SHA256:
        raise SystemExit(f"TLC jar at {path} differs from the pinned release")
    return path


def rows(output):
    table = {}
    for line in output.splitlines():
        gate, event, next_gate, effect = line.split("\t")
        key = (gate, event)
        if key in table or not all(word.isascii() and word.isalpha()
                                   for word in (gate, event, next_gate, effect)):
            raise SystemExit(f"Invalid policy decision: {line}")
        table[key] = (next_gate, effect)
    if not table:
        raise SystemExit("The probe produced no decisions")
    return table


def write_tla(path, module, table):
    by_gate = {}
    for (gate, event), (next_gate, effect) in sorted(table.items()):
        by_gate.setdefault(gate, []).append(
            f'{event} |-> [gate |-> "{next_gate}", effect |-> "{effect}"]'
        )
    mappings = ",\n".join(f"    {gate} |-> [{', '.join(entries)}]"
                          for gate, entries in by_gate.items())
    path.write_text(f"---- MODULE {module} ----\nRustStep == [\n{mappings}\n]\n====\n")


def tlc_command(jar, name):
    return ["java", "-Xmx384m", "-XX:+UseParallelGC", "-cp", str(jar),
            "tlc2.TLC", "-workers", "1", f"{name}.tla"]


def check_baseline(command, work, name):
    result = subprocess.run(command, cwd=work, text=True,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    print(result.stdout, flush=True)
    stats = re.search(r"([0-9,]+) distinct states found, 0 states left on queue", result.stdout)
    if (result.returncode or "Model checking completed. No error has been found." not in result.stdout
            or not stats):
        raise SystemExit(f"{name}: TLC did not complete the state graph")
    reached = int(stats[1].replace(",", ""))
    if reached < guard.MIN_STATES[name]:
        raise SystemExit(f"{name}: reached {reached} states, expected at least {guard.MIN_STATES[name]}")
    return reached


def check_counterexample(command, work, invariant):
    result = subprocess.run(command, cwd=work, text=True,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if (result.returncode != 12 or f"Invariant {invariant} is violated" not in result.stdout
            or "State 2:" not in result.stdout):
        print(result.stdout)
        raise SystemExit(f"TLC did not reject the unsafe variant of {invariant}")
    print(f"TLC rejected a violation of {invariant}", flush=True)


def check_axiom_audit(work, lean, lean_dir):
    negative = work / "axiom-mutation"
    negative.mkdir()
    original = (lean_dir / "Receipt.lean").read_text()
    assumed, count = re.subn(
        r"(?m)^theorem (no_pending_receipt[^:]*: Nat\)[^\n]*\n[^\n]*?) := rfl\n",
        lambda match: "axiom " + match[1] + chr(10),
        original,
    )
    if count != 1:
        raise SystemExit("Could not inject the receipt axiom used to test the audit")
    conditional, count = re.subn(
        r"(?m)^(theorem no_pending_receipt .*?\)) :\n    (.+) := rfl$",
        r"\1 (premise : \2) :\n    \2 := premise",
        original,
    )
    if count != 1:
        raise SystemExit("Could not inject the circular receipt hypothesis")
    env = dict(os.environ, LEAN_PATH=str(negative))
    for variant, expected in [
        (assumed, "depends on axioms: [Receipt.no_pending_receipt]"),
        (conditional, "Type mismatch"),
    ]:
        (negative / "Receipt.lean").write_text(variant)
        subprocess.run(lean + ["-o", "Receipt.olean", "Receipt.lean"],
                       cwd=negative, env=env, check=True)
        result = subprocess.run(lean + ["ReceiptAudit.lean"], cwd=lean_dir, env=env,
                                text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        if result.returncode == 0 or expected not in result.stdout or "no_pending_receipt" not in result.stdout:
            print(result.stdout)
            raise SystemExit(f"The Lean audit did not reject the unsafe variant with {expected}")
    print("Lean audit rejected a custom axiom and assuming the conclusion as a premise", flush=True)


def check_proofs(work):
    lean_dir = FORMAL / "lean"
    toolchain = (lean_dir / "lean-toolchain").read_text().strip()
    run = ["elan", "run", "--install", toolchain]
    lean = run + ["lean", "-DwarningAsError=true"]
    env = dict(os.environ, LEAN_PATH=str(work))
    for name in guard.THEOREMS:
        stem = "" if name == "Recovery" else name
        audit = f"{stem}Audit.lean"
        files = [f"{name}.lean", audit, f"{stem}Probe.lean"]
        guard.check_lean(name, *((lean_dir / path).read_text() for path in files))
        subprocess.run(lean + ["-o", str(work / f"{name}.olean"), files[0]],
                       cwd=lean_dir, env=env, check=True)
        subprocess.run(run + ["leanchecker", "-v", name], cwd=lean_dir, env=env, check=True)
        subprocess.run(lean + [audit], cwd=lean_dir, env=env, check=True)
        # Read the kernel dependency report independently of the expected
        # messages in the audit. An edited expectation cannot allow a new axiom.
        report = work / "Dependencies.lean"
        prefix = "" if name == "Recovery" else name + "."
        names = [prefix + thm for thm in guard.THEOREMS[name].split()]
        report.write_text(f"import {name}\n" + "".join(f"#print axioms {n}\n" for n in names))
        lines = subprocess.check_output(lean + [str(report)], cwd=lean_dir,
                                        env=env, text=True).splitlines()
        if len(lines) != len(names) or any(
                line not in {f"'{n}' does not depend on any axioms",
                             f"'{n}' depends on axioms: [propext]"}
                for n, line in zip(names, lines)):
            raise SystemExit(f"{name}: unexpected theorem dependencies {lines}")
    check_axiom_audit(work, lean, lean_dir)


def check_layout(work, jar, coverage, geometry, measured):
    examples = (FORMAL / "layout.tsv").read_text()
    if geometry != examples or measured != examples:
        raise SystemExit(f"Layout coordinates disagree. Lean\n{geometry}Rust\n{measured}")
    rows = {}
    for line in measured.splitlines():
        action, *coords = line.split("\t")
        if not re.fullmatch("[a-zA-Z]+", action) or action in rows or len(coords) != 4:
            raise SystemExit(f"Malformed layout measurement {line}")
        rows[action] = [int(x) for x in coords]

    def write_coordinates():
        fields = [f"{a} |-> <<{', '.join(map(str, xs))}>>" for a, xs in rows.items()]
        (work / "RustLayout.tla").write_text(
            "---- MODULE RustLayout ----\nRustStarts == [" + ",\n".join(fields) + "]\n====\n")

    copy_model(work, "Layout")
    command = tlc_command(jar, "Layout")
    write_coordinates()
    reached = check_baseline(command, work, "Layout")
    mutations = (("CenterV", "Left", "Aligned"),
                 ("DistributeH", "EqualGapsH", "CenterSpacing"),
                 ("EqualGapsV", "DistributeV", "GapSpacing"))
    for action, wrong, invariant in mutations:
        saved = rows[action]
        rows[action] = rows[wrong]
        write_coordinates()
        check_counterexample(command, work, invariant)
        rows[action] = saved
    write_coordinates()
    coverage["Layout"] = (reached, len(mutations))


def check_policy(work, jar, coverage, name, rust_probe, *mutations, composed=None):
    lean_dir = FORMAL / "lean"
    toolchain = (lean_dir / "lean-toolchain").read_text().strip()
    lean = ["elan", "run", "--install", toolchain, "lean", "-DwarningAsError=true"]
    env = dict(os.environ, LEAN_PATH=str(work))
    lean_probe = ("Probe" if name == "Recovery" else name + "Probe") + ".lean"
    expected = rows(subprocess.check_output(
        lean + ["--run", lean_probe], cwd=lean_dir, env=env, text=True))
    if name == "Editor":
        # Neither the implementation nor the proof generates the reviewed examples.
        contract = rows((FORMAL / "editor.tsv").read_text())
        if expected != contract:
            raise SystemExit("Editor: Lean changed the reviewed editing journeys")
        cargo = ["cargo", "run", "--locked", "--quiet", "-p", "e6-app",
                 "--features", "native-tools", "--example", "editor_probe"]
        actual = rows(subprocess.check_output(cargo, cwd=FORMAL.parent, text=True))
        geometry = subprocess.check_output(lean + ["--run", lean_probe, "layout"],
                                           cwd=lean_dir, env=env, text=True)
        measured = subprocess.check_output(cargo + ["--", "layout"], cwd=FORMAL.parent, text=True)
        check_layout(work, jar, coverage, geometry, measured)
    elif composed is None:
        probe = work / f"{name}-probe"
        subprocess.run(["rustc", "--edition=2024", "-D", "warnings",
                        str(FORMAL / rust_probe), "-o", str(probe)], check=True)
        actual = rows(subprocess.check_output([probe], text=True))
    else:
        actual = composed
    if len(actual) != guard.DECISIONS[name]:
        raise SystemExit(f"{name}: expected {guard.DECISIONS[name]} decisions, got {len(actual)}")
    if expected != actual:
        for state, event in sorted(expected.keys() | actual.keys()):
            key = (state, event)
            if expected.get(key) != actual.get(key):
                print(f"{state} / {event}: Lean {expected.get(key)}, Rust {actual.get(key)}")
        raise SystemExit(f"The proved Lean {name} policy and Rust implementation disagree")
    print(f"{name}: Lean proofs checked and all {len(actual)} Rust decisions matched", flush=True)

    if composed is not None:
        return actual
    copy_model(work, name)
    module = f"Rust{name}"
    table_path = work / f"{module}.tla"
    write_tla(table_path, module, actual)
    command = tlc_command(jar, name)
    reached = check_baseline(command, work, name)
    for key, value, invariant in mutations:
        if key not in actual or actual[key] == value:
            raise SystemExit(f"{name}: ineffective mutation for {key}")
        mutated = dict(actual)
        mutated[key] = value
        write_tla(table_path, module, mutated)
        check_counterexample(command, work, invariant)
        write_tla(table_path, module, actual)
    coverage[name] = (reached, len(mutations))
    return actual


def compose_grants(auth, session, stream):
    result = {}
    for (role, request), (_, permission) in auth.items():
        if request != "Edit":
            continue
        welcome = "WriteWelcome" if permission == "Allow" else "ReadWelcome"
        joined = session["AwaitWelcome", welcome][0]
        for (lane, event), (_, effect) in stream.items():
            phase = joined if effect == "Continue" else session[joined, "Disconnect"][0]
            result[role, lane + event] = (role, session[phase, "Send"][1])
    return result


def copy_model(work, name):
    for suffix in ("tla", "cfg"):
        filename = f"{name}.{suffix}"
        source = (FORMAL / "tla" / filename).read_text()
        if suffix == "cfg":
            guard.check_config(name, source)
        else:
            guard.check_model(name, source)
        (work / filename).write_text(source)


def check_storage_model(work, jar, coverage, name, witnesses, failures):
    copy_model(work, name)
    config_path = work / f"{name}.cfg"
    config = config_path.read_text()
    command = tlc_command(jar, name)
    reached = check_baseline(command, work, name)
    for witness in witnesses:
        config_path.write_text(config + f"\nINVARIANT {witness}\n")
        check_counterexample(command, work, witness)
    for setting, invariant in failures:
        if config.count(f"{setting} = FALSE") != 1:
            raise SystemExit(f"{name}: missing or ambiguous fault switch {setting}")
        config_path.write_text(config.replace(f"{setting} = FALSE", f"{setting} = TRUE"))
        check_counterexample(command, work, invariant)
    config_path.write_text(config)
    coverage[name] = (reached, len(witnesses) + len(failures))


def main():
    for suffix in ("tla", "cfg"):
        models = {path.stem for path in (FORMAL / "tla").glob(f"*.{suffix}")}
        if models != set(guard.INVARIANTS):
            raise SystemExit(f"Unpaired or unchecked models: {models ^ set(guard.INVARIANTS)}")
    TARGET.mkdir(parents=True, exist_ok=True)
    jar = tlc_jar()
    with TemporaryDirectory(prefix="formal-", dir=TARGET) as temporary:
        work = Path(temporary)
        check_proofs(work)
        coverage = {}
        check_policy(
            work, jar, coverage, "Editor", None,
            (("Separate", "Turn"), ("Separate", "GroupCenter"), "RotationUnits"),
            (("Grouped", "Turn"), ("Grouped", "OwnCenters"), "RotationUnits"),
            (("Grouped", "Stretch"), ("Grouped", "Proportional"), "FreeUnlessConstrained"),
            (("Separate", "Intersect"), ("Separate", "Rejected"), "MergeKeepsOne"),
            (("Joined", "Split"), ("Joined", "OneGroup"), "SelectionLifecycle"),
            (("Blank", "Undo"), ("Separate", "Deselected"), "SelectionLifecycle"),
        )
        check_policy(
            work, jar, coverage, "Recovery", "rust_probe.rs",
            (("Protected", "Autosave"), ("Protected", "Write"), "AutomaticWritesRespectRecovery"),
            (("Loading", "MissingCopy"), ("Protected", "Seed"), "OnlyPrimaryAbsenceSeeds"),
            (("Loading", "Failed"), ("Protected", "Ignore"), "FailuresAreVisible"),
        )
        session = check_policy(
            work, jar, coverage, "Handshake", "handshake_probe.rs",
            (("AwaitWelcome", "Send"), ("AwaitWelcome", "Push"), "SendsRequireCurrentWriteGrant"),
            (("AwaitSnapshot", "WriteWelcome"), ("AwaitSnapshot", "Accept"), "OnlyOrderedHandshakeAccepted"),
        )
        check_policy(
            work, jar, coverage, "Receipt", "receipt_probe.rs",
            (("Replay", "One"), ("First", "Confirm"), "OnlyMatchingReceiptConfirms"),
            (("Retry", "Two"), ("First", "Confirm"), "ReceiptAdvancesOnlyItsRevision"),
        )
        check_policy(
            work, jar, coverage, "Outbox", "outbox_probe.rs",
            (("FirstInFlight", "First"), ("None", "PruneBoth"), "OnlyCoveredRecordsCanBePruned"),
            (("FirstInFlight", "First"), ("None", "PruneFirst"), "LaterRecordsStayPending"),
            (("Volatile", "Old"), ("Volatile", "Leave"), "WarnUntilAnEditHasADurableCopy"),
        )
        stream = check_policy(
            work, jar, coverage, "Delivery", "delivery_probe.rs",
            (("Updates", "Lagged"), ("Updates", "Continue"), "EveryDeliveredEditIsNext"),
            (("Presence", "Lagged"), ("Presence", "Rejoin"), "PresenceLagKeepsSocket"),
            (("Presence", "Closed"), ("Presence", "Continue"), "ClosingEitherLaneStops"),
        )
        auth = check_policy(
            work, jar, coverage, "RoomAccess", "access_probe.rs",
            (("Viewer", "Edit"), ("Viewer", "Allow"), "OnlyWritersEdit"),
            (("Admin", "Admin"), ("Admin", "Allow"), "OnlyOwnersInviteAdmins"),
            (("Owner", "Owner"), ("Owner", "Allow"), "OwnerAccessStaysPrivate"),
            (("Editor", "Viewer"), ("Editor", "Allow"), "ManagersInviteGuests"),
        )

        check_storage_model(work, jar, coverage, "RoomJournal", (
            "NoPendingWriteAfterAReceipt", "NoCheckpointAfterAReceipt",
            "NoCheckpointWithAQueuedReceipt", "NoNextWriteWithAQueuedReceipt",
        ), (
            ("EarlyBroadcast", "PublishedSurvivesRestart"),
            ("TornCheckpoint", "PublishedSurvivesRestart"),
            ("EarlyReceipt", "ConfirmedSurvivesRestart"),
        ))
        check_policy(work, jar, coverage, "RoomSync", None, composed=compose_grants(auth, session, stream))
        check_storage_model(work, jar, coverage, "RoomSync", (
            "NoStaleDuringRetry", "NoRetryAfterCrash", "NoLaterEditRetained",
        ), (
            ("RemapStale", "ReceiptIdentity"),
            ("KeepGrant", "FreshWriteAccess"),
            ("EarlyReceipt", "ConfirmationBackedByDisk"),
        ))
        check_storage_model(work, jar, coverage, "RelayStorage", (
            "NoCheckpointDuringRead", "NoCommitDuringRead",
        ), (
            ("SplitRead", "RecoveryMatchesPinnedView"),
            ("KeepStaleFrame", "JoinMatchesCommittedHistory"),
        ))
        check_storage_model(work, jar, coverage, "CheckpointPrefix", (
            "NoEditWhileCheckpointQueued", "NoSupersededCheckpoint",
        ), (
            ("WritePastCutoff", "RecoveryRetainsCommittedHistory"),
            ("PrunePastCutoff", "RecoveryRetainsCommittedHistory"),
            ("ReplaceNewer", "CheckpointNeverRegresses"),
        ))

        if {name: counts[1] for name, counts in coverage.items()} != guard.NEGATIVE_CASES:
            raise SystemExit(f"Review missing models or changed negative controls: {coverage}")
        for name, (states, cases) in coverage.items():
            print(f"{name}: {states} states, {cases} expected counterexamples")


if __name__ == "__main__":
    main()
