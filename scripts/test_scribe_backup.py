import importlib.machinery
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest import mock


SCRIPT = Path(__file__).with_name("scribe-backup")
loader = importlib.machinery.SourceFileLoader("scribe_backup", str(SCRIPT))
spec = importlib.util.spec_from_loader(loader.name, loader)
backup = importlib.util.module_from_spec(spec)
loader.exec_module(backup)


class BackupTests(unittest.TestCase):
    def test_validate_media_requires_ext4_and_installation_label(self):
        with tempfile.TemporaryDirectory() as directory:
            media = Path(directory)
            with mock.patch.object(
                backup,
                "mount_properties",
                side_effect=[("ext4", "SCRIBE_BACKUP_lab", "/dev/sdb1"), ("ext4", "root", "/dev/sda1")],
            ):
                self.assertEqual(backup.validate_media(media, "lab"), media.resolve())

            with mock.patch.object(
                backup,
                "mount_properties",
                return_value=("exfat", "SCRIBE_BACKUP_lab", "/dev/sdb1"),
            ):
                with self.assertRaisesRegex(RuntimeError, "must be ext4"):
                    backup.validate_media(media, "lab")

            with mock.patch.object(
                backup,
                "mount_properties",
                return_value=("ext4", "WRONG", "/dev/sdb1"),
            ):
                with self.assertRaisesRegex(RuntimeError, "media label"):
                    backup.validate_media(media, "lab")

    def test_validate_media_rejects_root_device(self):
        with tempfile.TemporaryDirectory() as directory, mock.patch.object(
            backup,
            "mount_properties",
            side_effect=[("ext4", "SCRIBE_BACKUP_lab", "/dev/sda1"), ("ext4", "root", "/dev/sda1")],
        ):
            with self.assertRaisesRegex(RuntimeError, "root filesystem"):
                backup.validate_media(Path(directory), "lab")

    def test_verify_rejects_ciphertext_checksum_mismatch_before_decryption(self):
        with tempfile.TemporaryDirectory() as directory:
            bundle = Path(directory)
            encrypted = bundle / "database.dump.age"
            encrypted.write_bytes(b"tampered")
            (bundle / "manifest.json").write_text(
                json.dumps(
                    {
                        "format_version": backup.FORMAT_VERSION,
                        "files": {
                            "database.dump.age": {
                                "sha256": "0" * 64,
                                "plaintext_sha256": "1" * 64,
                                "bytes": len(b"tampered"),
                            }
                        },
                    }
                )
            )
            args = type("Args", (), {"bundle": bundle, "identity": Path("key.txt")})()
            with mock.patch.object(backup, "run") as run:
                with self.assertRaisesRegex(RuntimeError, "checksum mismatch"):
                    backup.verify(args)
                run.assert_not_called()

    def test_verify_checks_decrypted_dump_and_restore_catalog(self):
        with tempfile.TemporaryDirectory() as directory:
            bundle = Path(directory)
            encrypted = bundle / "database.dump.age"
            encrypted.write_bytes(b"encrypted")
            encrypted_digest = backup.sha256(encrypted)
            (bundle / "manifest.json").write_text(
                json.dumps(
                    {
                        "format_version": backup.FORMAT_VERSION,
                        "files": {
                            "database.dump.age": {
                                "sha256": encrypted_digest,
                                "plaintext_sha256": "plain-digest",
                                "bytes": len(b"encrypted"),
                            }
                        },
                    }
                )
            )
            args = type("Args", (), {"bundle": bundle, "identity": Path("key.txt")})()
            def fake_run(command, **kwargs):
                if "--output" in command:
                    output = Path(command[command.index("--output") + 1])
                    output.write_text("plain")
                return mock.Mock()

            with mock.patch.object(backup, "require_tool", side_effect=lambda name: name):
                with mock.patch.object(backup, "run", side_effect=fake_run):
                    with mock.patch.object(backup, "sha256", side_effect=[encrypted_digest, "plain-digest"]):
                        backup.verify(args)

    def test_empty_target_requires_exact_name_and_no_user_relations(self):
        with mock.patch.object(backup, "require_tool", return_value="psql"):
            with mock.patch.object(backup, "database_name", return_value="restore"):
                with mock.patch.object(backup.subprocess, "run", return_value=mock.Mock(stdout="0\n")):
                    backup.enforce_empty_target("postgresql://target", "restore")
            with mock.patch.object(backup, "database_name", return_value="production"):
                with self.assertRaisesRegex(RuntimeError, "expected explicit disposable"):
                    backup.enforce_empty_target("postgresql://target", "restore")
            with mock.patch.object(backup, "database_name", return_value="restore"):
                with mock.patch.object(backup.subprocess, "run", return_value=mock.Mock(stdout="1\n")):
                    with self.assertRaisesRegex(RuntimeError, "not empty"):
                        backup.enforce_empty_target("postgresql://target", "restore")


if __name__ == "__main__":
    unittest.main()
