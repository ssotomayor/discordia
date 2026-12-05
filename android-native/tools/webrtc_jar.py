"""Finds the WebRTC Java jar webrtc-sys built beside its native library and
checks its classes; with --apk, checks that a built APK's DEX carries them.

    python3 android-native/tools/webrtc_jar.py <cargo build dir> <destination jar>
    python3 android-native/tools/webrtc_jar.py --apk <apk>
"""
import hashlib
from pathlib import Path
import shutil
import struct
import sys
import zipfile

REQUIRED_WEBRTC_CLASSES = (
    "livekit/org/jni_zero/JniZero.class",
    "livekit/org/jni_zero/CommonApis.class",
    "livekit/org/webrtc/ContextUtils.class",
    "livekit/org/webrtc/HardwareVideoEncoderFactory.class",
    "livekit/org/webrtc/ScreenCapturerAndroid.class",
    "livekit/org/webrtc/Camera2Enumerator.class",
    "livekit/org/webrtc/SurfaceTextureHelper.class",
    "livekit/org/webrtc/SurfaceViewRenderer.class",
)


def dex_classes(data):
    try:
        if len(data) < 112 or not data.startswith(b"dex\n"):
            raise ValueError("invalid header")
        strings = struct.unpack_from("<I", data, 0x3C)[0]
        types = struct.unpack_from("<I", data, 0x44)[0]
        count, definitions = struct.unpack_from("<II", data, 0x60)
        if definitions + count * 32 > len(data):
            raise ValueError("invalid class table")
        classes = set()
        for index in range(count):
            type_index = struct.unpack_from("<I", data, definitions + index * 32)[0]
            string_index = struct.unpack_from("<I", data, types + type_index * 4)[0]
            offset = struct.unpack_from("<I", data, strings + string_index * 4)[0]
            for _ in range(5):
                byte = data[offset]
                offset += 1
                if byte < 128:
                    break
            else:
                raise ValueError("invalid string length")
            end = data.index(b"\0", offset)
            classes.add(data[offset:end])
        return classes
    except (IndexError, ValueError, struct.error) as error:
        raise RuntimeError(f"Invalid APK DEX: {error}") from error


def verify_apk(apk):
    classes = set()
    with zipfile.ZipFile(apk) as archive:
        for name in archive.namelist():
            if name.endswith(".dex"):
                classes.update(dex_classes(archive.read(name)))
    missing = [name for name in REQUIRED_WEBRTC_CLASSES if ("L" + name.removesuffix(".class") + ";").encode() not in classes]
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
        missing = set(REQUIRED_WEBRTC_CLASSES) - set(archive.namelist())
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
