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
            with mock.patch.object(backup, "decrypt_and_check") as decrypt:
                with self.assertRaisesRegex(RuntimeError, "checksum mismatch"):
                    backup.verify(args)
                decrypt.assert_not_called()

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
            with mock.patch.object(backup, "decrypt_and_check", return_value="plain-digest") as decrypt:
                backup.verify(args)
                decrypt.assert_called_once_with(bundle.resolve() / "database.dump.age", Path("key.txt"))


if __name__ == "__main__":
    unittest.main()
