#!/usr/bin/env python3
"""Check the Lean recovery policy and model the compiled Rust decisions with TLC."""

import hashlib
import os
import re
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from urllib.request import urlopen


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


def check_counterexample(command, work, invariant):
    result = subprocess.run(command, cwd=work, text=True,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if result.returncode == 0 or f"Invariant {invariant} is violated" not in result.stdout:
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
    (negative / "Receipt.lean").write_text(assumed)
    env = dict(os.environ, LEAN_PATH=str(negative))
    subprocess.run(lean + ["-o", "Receipt.olean", "Receipt.lean"],
                   cwd=negative, env=env, check=True)
    result = subprocess.run(lean + ["ReceiptAudit.lean"], cwd=lean_dir, env=env,
                            text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    expected = "depends on axioms: [Receipt.no_pending_receipt]"
    if result.returncode == 0 or expected not in result.stdout:
        print(result.stdout)
        raise SystemExit("The Lean audit did not reject replacing a receipt theorem with its axiom")
    print("Lean audit rejected a theorem restated as a custom axiom", flush=True)


def check_policy(work, jar, name, audit, lean_probe, rust_probe, *mutations):
    lean_dir = FORMAL / "lean"
    toolchain = (lean_dir / "lean-toolchain").read_text().strip()
    lean = ["elan", "run", "--install", toolchain, "lean", "-DwarningAsError=true"]
    env = dict(os.environ, LEAN_PATH=str(work))
    subprocess.run(lean + ["-o", str(work / f"{name}.olean"), f"{name}.lean"],
                   cwd=lean_dir, env=env, check=True)
    subprocess.run(lean + [audit], cwd=lean_dir, env=env, check=True)
    if name == "Receipt":
        check_axiom_audit(work, lean, lean_dir)
    expected = rows(subprocess.check_output(
        lean + ["--run", lean_probe], cwd=lean_dir, env=env, text=True))
    probe = work / f"{name}-probe"
    subprocess.run(["rustc", "--edition=2024", "-D", "warnings",
                    str(FORMAL / rust_probe), "-o", str(probe)], check=True)
    actual = rows(subprocess.check_output([probe], text=True))
    if expected != actual:
        for state, event in sorted(expected.keys() | actual.keys()):
            key = (state, event)
            if expected.get(key) != actual.get(key):
                print(f"{state} / {event}: Lean {expected.get(key)}, Rust {actual.get(key)}")
        raise SystemExit(f"The proved Lean {name} policy and Rust implementation disagree")
    print(f"{name}: Lean proofs checked and all {len(actual)} Rust decisions matched", flush=True)

    copy_model(work, name)
    module = f"Rust{name}"
    table_path = work / f"{module}.tla"
    write_tla(table_path, module, actual)
    command = tlc_command(jar, name)
    subprocess.run(command, cwd=work, check=True)
    for key, value, invariant in mutations:
        mutated = dict(actual)
        mutated[key] = value
        write_tla(table_path, module, mutated)
        check_counterexample(command, work, invariant)


def copy_model(work, name):
    for suffix in ("tla", "cfg"):
        filename = f"{name}.{suffix}"
        source = (FORMAL / "tla" / filename).read_text()
        forbidden = (
            r"(?m)^\s*(?:CONSTRAINTS?|ACTION_CONSTRAINTS?|SYMMETRY|VIEW)\b"
            if suffix == "cfg" else r"(?m)^\s*(?:ASSUMES?|AXIOMS?)\b"
        )
        if re.search(forbidden, source):
            raise SystemExit(f"{filename} contains a model assumption or state-space filter")
        (work / filename).write_text(source)


def check_storage_model(work, jar, name, witnesses, failures):
    copy_model(work, name)
    config_path = work / f"{name}.cfg"
    config = config_path.read_text()
    command = tlc_command(jar, name)
    subprocess.run(command, cwd=work, check=True)
    for witness in witnesses:
        config_path.write_text(config + f"\nINVARIANT {witness}\n")
        check_counterexample(command, work, witness)
    for setting, invariant in failures:
        config_path.write_text(config.replace(f"{setting} = FALSE", f"{setting} = TRUE"))
        check_counterexample(command, work, invariant)


def main():
    TARGET.mkdir(parents=True, exist_ok=True)
    jar = tlc_jar()
    with TemporaryDirectory(prefix="formal-", dir=TARGET) as temporary:
        work = Path(temporary)
        check_policy(work, jar, "Recovery", "Audit.lean", "Probe.lean", "rust_probe.rs",
                     (("Protected", "Autosave"), ("Protected", "Write"), "AutomaticWritesRespectRecovery"))
        check_policy(work, jar, "Handshake", "HandshakeAudit.lean", "HandshakeProbe.lean",
                     "handshake_probe.rs", (("AwaitWelcome", "Send"), ("AwaitWelcome", "Push"), "SendsRequireCurrentWriteGrant"))

        check_policy(work, jar, "Receipt", "ReceiptAudit.lean", "ReceiptProbe.lean",
                     "receipt_probe.rs", (("Replay", "One"), ("First", "Confirm"), "OnlyMatchingReceiptConfirms"))

        check_policy(work, jar, "Outbox", "OutboxAudit.lean", "OutboxProbe.lean",
                     "outbox_probe.rs", (("FirstInFlight", "First"), ("None", "PruneBoth"), "OnlyCoveredRecordsCanBePruned"))

        check_policy(work, jar, "Delivery", "DeliveryAudit.lean", "DeliveryProbe.lean",
                     "delivery_probe.rs",
                     (("Updates", "Lagged"), ("Updates", "Continue"), "EveryDeliveredEditIsNext"),
                     (("Presence", "Lagged"), ("Presence", "Rejoin"), "PresenceLagKeepsSocket"))

        check_policy(work, jar, "RoomAccess", "RoomAccessAudit.lean", "RoomAccessProbe.lean",
                     "access_probe.rs",
                     (("Viewer", "Edit"), ("Viewer", "Allow"), "OnlyWritersEdit"),
                     (("Admin", "Admin"), ("Admin", "Allow"), "OnlyOwnersInviteAdmins"),
                     (("Owner", "Owner"), ("Owner", "Allow"), "OwnerAccessStaysPrivate"))

        check_storage_model(work, jar, "RoomJournal", (
            "NoPendingWriteAfterAReceipt", "NoCheckpointAfterAReceipt",
            "NoCheckpointWithAQueuedReceipt", "NoNextWriteWithAQueuedReceipt",
        ), (
            ("EarlyBroadcast", "PublishedSurvivesRestart"),
            ("TornCheckpoint", "PublishedSurvivesRestart"),
            ("EarlyReceipt", "ConfirmedSurvivesRestart"),
        ))
        check_storage_model(work, jar, "RelayStorage", (
            "NoCheckpointDuringRead", "NoCommitDuringRead",
        ), (
            ("SplitRead", "RecoveryMatchesPinnedView"),
            ("KeepStaleFrame", "JoinMatchesCommittedHistory"),
        ))
        check_storage_model(work, jar, "CheckpointPrefix", (
            "NoEditWhileCheckpointQueued", "NoSupersededCheckpoint",
        ), (
            ("WritePastCutoff", "RecoveryRetainsCommittedHistory"),
            ("PrunePastCutoff", "RecoveryRetainsCommittedHistory"),
            ("ReplaceNewer", "CheckpointNeverRegresses"),
        ))


if __name__ == "__main__":
    main()
