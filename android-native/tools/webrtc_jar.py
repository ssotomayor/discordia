"""Finds the WebRTC Java jar webrtc-sys built beside its native library, as
scripts/build-android.py does for the Dioxus APK, and checks the same classes;
with --apk, checks that a built APK's DEX carries them.

    python3 android-native/tools/webrtc_jar.py <cargo build dir> <destination jar>
    python3 android-native/tools/webrtc_jar.py --apk <apk>
"""
import hashlib
import importlib.util
from pathlib import Path
import shutil
import sys
import zipfile

ROOT = Path(__file__).resolve().parents[2]


def build_android():
    spec = importlib.util.spec_from_file_location("build_android", ROOT / "scripts" / "build-android.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def required_classes():
    return build_android().REQUIRED_WEBRTC_CLASSES


def verify_apk(apk):
    dioxus = build_android()
    classes = set()
    with zipfile.ZipFile(apk) as archive:
        for name in archive.namelist():
            if name.endswith(".dex"):
                classes.update(dioxus.dex_classes(archive.read(name)))
    missing = [name for name in dioxus.REQUIRED_WEBRTC_CLASSES if ("L" + name.removesuffix(".class") + ";").encode() not in classes]
    if missing:
        raise SystemExit(f"webrtc_jar: {apk} is missing {missing}")


def matching_jar(build):
    candidates = {}
    # Cargo 1.100 moved a build script's stdout from <pkg>-<hash>/output to <pkg>/<hash>/run/stdout.
    outputs = [*build.glob("webrtc-sys-*/output"), *build.glob("webrtc-sys/*/run/stdout")]
    for output in outputs:
        for line in output.read_text(encoding="utf-8", errors="replace").splitlines():
            if "rustc-link-search=native=" not in line:
                continue
            jar = Path(line.split("rustc-link-search=native=", 1)[1]).parent / "libwebrtc.jar"
            if jar.is_file():
                candidates[hashlib.sha256(jar.read_bytes()).hexdigest()] = jar
    if len(candidates) != 1:
        raise SystemExit(f"webrtc_jar: expected one WebRTC Java jar under {build}, found {len(candidates)}")
    jar = next(iter(candidates.values()))
    with zipfile.ZipFile(jar) as archive:
        missing = set(required_classes()) - set(archive.namelist())
    if missing:
        raise SystemExit(f"webrtc_jar: {jar} is missing {sorted(missing)}")
    return jar


def main():
    if len(sys.argv) == 3 and sys.argv[1] == "--apk":
        verify_apk(Path(sys.argv[2]))
        return
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    build, destination = Path(sys.argv[1]), Path(sys.argv[2])
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(matching_jar(build), destination)


if __name__ == "__main__":
    main()
