#!/usr/bin/env python3

from __future__ import annotations

import importlib.util
import json
import tempfile
import unittest
from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path

SCRIPT = Path(__file__).with_name("interim_scribe.py")
SPEC = importlib.util.spec_from_file_location("interim_scribe", SCRIPT)
assert SPEC and SPEC.loader
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class InterimScribeTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.invoke("--root", str(self.root), "init", "--workspace-id", "recro")
        self.invoke(
            "--root", str(self.root), "partnership-add",
            "--id", "qrypt", "--name", "Qrypt", "--kind", "client",
        )
        self.invoke(
            "--root", str(self.root), "engagement-add",
            "--id", "platform", "--partnership", "qrypt",
            "--title", "Platform Enablement", "--status", "active",
        )

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def invoke(self, *args: str) -> int:
        with redirect_stdout(StringIO()):
            return MODULE.main(list(args))

    def read(self, relative: str) -> dict:
        return json.loads((self.root / relative).read_text())

    def test_hierarchy_activity_and_validation(self) -> None:
        self.assertEqual(
            self.invoke(
                "--root", str(self.root), "workstream-add",
                "--engagement", "platform", "--id", "delivery", "--title", "Delivery",
            ),
            0,
        )
        self.assertEqual(
            self.invoke(
                "--root", str(self.root), "repository-add",
                "--engagement", "platform", "--name", "mono",
                "--url", "https://github.com/example/mono", "--access", "read-only",
                "--workstream", "delivery",
            ),
            0,
        )
        self.assertEqual(
            self.invoke(
                "--root", str(self.root), "activity-add",
                "--id", "activity-1", "--engagement", "platform",
                "--workstream", "delivery", "--occurred-at", "2026-07-13T17:00:00-04:00",
                "--author", "chris", "--work-item", "Reviewed release plan",
                "--deliverable", "Recorded rollout decision", "--repository", "mono",
            ),
            0,
        )
        self.assertEqual(self.invoke("--root", str(self.root), "validate"), 0)
        records = list((self.root / ".scribe-interim/activities").rglob("*.json"))
        self.assertEqual(len(records), 1)
        activity = json.loads(records[0].read_text())
        self.assertEqual(activity["occurred_at"], "2026-07-13T21:00:00Z")
        self.assertEqual(activity["workstream_id"], "delivery")

    def test_duplicate_ids_do_not_overwrite(self) -> None:
        args = (
            "--root", str(self.root), "activity-add",
            "--id", "same", "--engagement", "platform",
            "--occurred-at", "2026-07-13T17:00:00Z", "--author", "chris",
            "--work-item", "First",
        )
        self.assertEqual(self.invoke(*args), 0)
        self.assertEqual(self.invoke(*args), 2)
        records = list((self.root / ".scribe-interim/activities").rglob("*.json"))
        self.assertEqual(len(records), 1)
        self.assertEqual(json.loads(records[0].read_text())["work_items"], ["First"])

    def test_unknown_repository_is_rejected(self) -> None:
        code = self.invoke(
            "--root", str(self.root), "activity-add",
            "--id", "bad-repo", "--engagement", "platform",
            "--occurred-at", "2026-07-13T17:00:00Z", "--author", "chris",
            "--work-item", "Worked", "--repository", "not-associated",
        )
        self.assertEqual(code, 2)
        self.assertEqual(list((self.root / ".scribe-interim/activities").rglob("*.json")), [])

    def test_report_is_deterministic_and_refuses_overwrite(self) -> None:
        self.invoke(
            "--root", str(self.root), "activity-add",
            "--id", "activity-2", "--engagement", "platform",
            "--occurred-at", "2026-07-10T12:00:00Z", "--author", "will",
            "--work-item", "Validated architecture", "--note", "No blockers",
        )
        report_args = (
            "--root", str(self.root), "report", "--engagement", "platform",
            "--start", "2026-07-07", "--end", "2026-07-13", "--type", "war",
            "--output", "reports/war.md",
        )
        self.assertEqual(self.invoke(*report_args), 0)
        content = (self.root / "reports/war.md").read_text()
        self.assertIn("# Weekly Action Report: Platform Enablement", content)
        self.assertIn("Validated architecture", content)
        self.assertEqual(self.invoke(*report_args), 2)

    def test_path_traversal_id_is_rejected(self) -> None:
        code = self.invoke(
            "--root", str(self.root), "partnership-add",
            "--id", "../escape", "--name", "Escape", "--kind", "client",
        )
        self.assertEqual(code, 2)
        self.assertFalse((self.root.parent / "escape.json").exists())

    def test_validate_detects_broken_workstream_and_supersedes_links(self) -> None:
        activity = {
            "schema_version": 1,
            "id": "broken",
            "engagement_id": "platform",
            "workstream_id": "missing",
            "occurred_at": "2026-07-13T17:00:00Z",
            "author": "chris",
            "work_items": ["Worked"],
            "stakeholder_interactions": [],
            "deliverables": [],
            "notes": [],
            "repositories_touched": [],
            "supersedes": "not-found",
        }
        path = self.root / ".scribe-interim/activities/2026/07/broken.json"
        path.parent.mkdir(parents=True)
        path.write_text(json.dumps(activity))
        self.assertEqual(self.invoke("--root", str(self.root), "validate"), 1)


if __name__ == "__main__":
    unittest.main()
