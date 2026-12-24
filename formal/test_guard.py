"""Negative controls for changes that could make the formal gate vacuous."""

import unittest
from pathlib import Path

import guard


ROOT = Path(__file__).parent


class GuardTests(unittest.TestCase):
    def test_receipt_proofs_require_all_three_checks(self):
        model, audit, probe = ((ROOT / "lean" / f"Receipt{suffix}.lean").read_text()
                               for suffix in ("", "Audit", "Probe"))
        guard.check_lean("Receipt", model, audit, probe)
        for source in ("axiom shortcut : False", "example : False := by sorry",
                       "set_option debug.skipKernelTC true", "example : True := by native_decide"):
            with self.subTest(source=source), self.assertRaises(ValueError):
                guard.check_lean("Receipt", model + "\n" + source, audit, probe)
        for changed in (audit.replace("#print axioms no_pending_receipt", ""),
                        audit.replace("example :", "def omitted :", 1),
                        audit.replace(":=\n  no_pending_receipt", ":= by rfl")):
            with self.assertRaises(ValueError):
                guard.check_lean("Receipt", model, changed, probe)

    def test_tlc_cannot_hide_a_branch_or_drop_a_check(self):
        config = (ROOT / "tla/RoomSync.cfg").read_text()
        guard.check_config("RoomSync", config)
        for changed in (config.replace("Limit = 2", "Limit = 1"),
                        config.replace("INVARIANT ReceiptIdentity", ""),
                        config.replace("KeepGrant = FALSE", "KeepGrant = TRUE"),
                        config + "CHECK_DEADLOCK FALSE\n", config + "VIEW client\n",
                        config + "CONSTRAINT NeverRetry\n", config + "ACTION_CONSTRAINT NoCrash\n"):
            with self.assertRaises(ValueError):
                guard.check_config("RoomSync", changed)
        model = (ROOT / "tla/RoomSync.tla").read_text()
        guard.check_model("RoomSync", model)
        for changed in (model.replace("[Advance]", "[NoDrops]"), "ASSUME TRUE\n" + model):
            with self.assertRaises(ValueError):
                guard.check_model("RoomSync", changed)


if __name__ == "__main__":
    unittest.main()
