import os
import sqlite3
import tempfile
import unittest
from pathlib import Path
from unittest.mock import call, patch

from deploy import acr_update as deploy

SHA = "a"*40
PAIR = SHA + " sha256:" + "b"*64 + " sha256:" + "c"*64
OLD = PAIR.replace(SHA, "d"*40)


class AcrUpdate(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.state = Path(folder.name)
        for context in (patch.object(deploy, "STATE", self.state),
                        patch.dict(os.environ, dict(REGISTRY_PREFIX="example.org/test",
                                   SITE_URL="https://example.org", STAGE_ONLY="1",
                                   INKWELL_DATA_DIR=folder.name), clear=True)):
            context.start()
            self.addCleanup(context.stop)

    def test_backup(self):
        with self.assertRaises(RuntimeError):
            deploy.backup(self.state)
        db = sqlite3.connect(self.state / "inkwell.db")
        self.addCleanup(db.close)
        db.execute("PRAGMA journal_mode=WAL")
        db.execute("CREATE TABLE site_visits AS SELECT 42 AS id")
        db.execute("CREATE TABLE users(role TEXT)")
        db.commit()
        with self.assertRaisesRegex(RuntimeError, "administrator"):
            deploy.backup(self.state)
        db.execute("INSERT INTO users VALUES ('admin')")
        db.commit()
        deploy.backup(self.state)
        saved = sqlite3.connect(next(self.state.glob("backup-*.db")))
        self.addCleanup(saved.close)
        self.assertEqual(saved.execute("SELECT * FROM site_visits").fetchall(), [(42,)])

    @patch.object(deploy, "guard")
    @patch.object(deploy, "run")
    def test_reject_mismatched_image(self, run, guard):
        run.side_effect = ["", "wrong"]
        with self.assertRaisesRegex(RuntimeError, "Unexpected backend"):
            deploy.stage("example.org/test", PAIR)
        self.assertEqual(run.call_count, 2)

    @patch.object(deploy, "guard")
    @patch.object(deploy, "run")
    def test_stage_and_pending(self, run, guard):
        run.side_effect = ["", PAIR, "", "", "example.org/test/inkwell-backend@" + PAIR.split()[1],
                           "", "", "example.org/test/inkwell-frontend@" + PAIR.split()[2], ""]
        deploy.update()
        self.assertEqual(run.call_count, 9)
        self.assertFalse((self.state / "current").exists())
        (self.state / "pending").touch()
        with self.assertRaisesRegex(RuntimeError, "pending"):
            deploy.update()

    @patch.object(deploy, "health")
    @patch.object(deploy, "compose")
    @patch.object(deploy, "run")
    def test_first_switch_restarts_git_deploy(self, run, compose, health):
        compose.side_effect = [RuntimeError("failed"), ""]
        with self.assertRaisesRegex(RuntimeError, "failed"):
            deploy.switch(PAIR, "")
        self.assertEqual(compose.call_args, call(SHA, "down"))
        self.assertEqual(run.call_args_list, [call("docker", "stop", *reversed(deploy.LEGACY)),
                                             call("docker", "start", *deploy.LEGACY)])
        health.assert_called_once()
        self.assertTrue((self.state / "pending").exists())

    @patch.object(deploy, "start")
    @patch.object(deploy, "run", return_value="")
    def test_compatible_fallback(self, run, start):
        start.side_effect = [RuntimeError("failed"), None]
        with self.assertRaisesRegex(RuntimeError, "failed"):
            deploy.switch(PAIR, "", "d"*40)
        self.assertEqual(start.call_args_list, [call(SHA), call("d"*40)])
        self.assertTrue((self.state / "pending").exists())

    @patch.object(deploy, "start")
    def test_rollback(self, start):
        start.side_effect = [RuntimeError("failed"), None]
        with self.assertRaisesRegex(RuntimeError, "failed"):
            deploy.switch(PAIR, OLD)
        self.assertEqual(start.call_args_list, [call(SHA), call("d"*40)])
        self.assertTrue((self.state / "pending").exists())

    @patch.object(deploy, "start")
    def test_success(self, start):
        deploy.switch(PAIR, OLD)
        self.assertFalse((self.state / "pending").exists())
        self.assertEqual((self.state / "current").read_text(), PAIR)
        self.assertEqual((self.state / "previous").read_text(), OLD)
