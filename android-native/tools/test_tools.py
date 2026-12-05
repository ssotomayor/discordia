import importlib.util
import os
from pathlib import Path
import struct
import tempfile
import unittest
import zipfile
from unittest.mock import patch


def module(name):
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(name + ".py"))
    loaded = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(loaded)
    return loaded


signing = module("sign_release")
jars = module("webrtc_jar")


def jni_dex(defined):
    descriptor = b"Llivekit/org/jni_zero/JniZero;"
    data = bytearray(152)
    data[:8] = b"dex\n035\0"
    struct.pack_into("<II", data, 0x38, 1, 112)
    struct.pack_into("<II", data, 0x40, 1, 116)
    struct.pack_into("<II", data, 0x60, int(defined), 120)
    struct.pack_into("<I", data, 112, 152)
    data.extend(bytes([len(descriptor)]) + descriptor + b"\0")
    return data


class ToolTests(unittest.TestCase):
    def test_a_class_counts_only_when_the_dex_defines_it(self):
        for defined in (False, True):
            with tempfile.TemporaryDirectory() as folder:
                apk = Path(folder) / "app.apk"
                with zipfile.ZipFile(apk, "w") as archive:
                    archive.writestr("classes.dex", jni_dex(defined))
                with patch.object(jars, "REQUIRED_WEBRTC_CLASSES", ("livekit/org/jni_zero/JniZero.class",)):
                    if defined:
                        jars.verify_apk(apk)
                    else:
                        with self.assertRaisesRegex(SystemExit, "JniZero"):
                            jars.verify_apk(apk)

    def test_java_artifact_is_found_in_both_cargo_build_layouts(self):
        for layout in ("webrtc-sys-test/output", "webrtc-sys/d1c9050a94a318a8/run/stdout"):
            with tempfile.TemporaryDirectory() as folder:
                root = Path(folder)
                library = root / "webrtc/lib"
                library.mkdir(parents=True)
                jar = library.parent / "libwebrtc.jar"
                with zipfile.ZipFile(jar, "w") as archive:
                    for name in jars.REQUIRED_WEBRTC_CLASSES:
                        archive.writestr(name, b"test")
                build = root / "build"
                build.mkdir()
                with self.assertRaises(SystemExit):
                    jars.matching_jar(build)
                output = build / layout
                output.parent.mkdir(parents=True)
                output.write_text(f"cargo:rustc-link-search=native={library}\n", encoding="utf-8")
                self.assertEqual(jars.matching_jar(build), jar)

    def test_invalid_dex_is_rejected(self):
        for data in (b"", b"dex\n035\0", jni_dex(True)[:140]):
            with self.assertRaises(RuntimeError):
                jars.dex_classes(data)

    def test_certificate_mismatch_cannot_publish_an_apk(self):
        self.check_signing("b" * 64, succeeds=False)

    def test_aligned_apk_is_published_only_after_certificate_verification(self):
        self.check_signing("a" * 64, succeeds=True)

    def check_signing(self, actual, succeeds):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            certificate = root / "certificate.sha256"
            certificate.write_text("a" * 64, encoding="utf-8")
            output = root / "release.apk"
            calls = []

            def run(command, **kwargs):
                calls.append(command)
                if "sign" in command:
                    Path(command[command.index("--out") + 1]).write_bytes(b"signed")

            def verify(command, **kwargs):
                calls.append(command)
                return f"Signer #1 certificate SHA-256 digest: {actual}\n"

            with patch.dict(os.environ, {"ANDROID_KEYSTORE_PASSWORD": "test-store-secret", "ANDROID_KEY_PASSWORD": "test-key-secret"}), patch.object(signing.subprocess, "run", side_effect=run), patch.object(signing.subprocess, "check_output", side_effect=verify):
                if succeeds:
                    signing.sign_apk(root / "input.apk", output, root / "key.jks", "discordia", certificate, root)
                else:
                    with self.assertRaises(ValueError):
                        signing.sign_apk(root / "input.apk", output, root / "key.jks", "discordia", certificate, root)
            self.assertEqual(output.exists(), succeeds)
            self.assertIn("-f", calls[0])
            self.assertIn("sign", calls[1])
            self.assertIn("verify", calls[2])
            self.assertNotIn("test-store-secret", str(calls))
            self.assertNotIn("test-key-secret", str(calls))
            if succeeds:
                self.assertIn("-c", calls[3])


if __name__ == "__main__":
    unittest.main()
