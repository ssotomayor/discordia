#!/usr/bin/env python3
"""Fails unless an APK is the release build of the app at the expected version.

The updater installs an APK only as `com.discordia.app` at a higher version code, so a debug
build, a wrong package or a default version would ship an update nobody's phone accepts.
"""
import argparse
import re
import subprocess
import sys
import zipfile
from pathlib import Path

PACKAGE = "com.discordia.app"
CORE = "lib/arm64-v8a/libdiscordia.so"


def problems(badging: str, names: set[str], version_code: str, version_name: str) -> list[str]:
    found = []
    package = re.search(r"^package: name='([^']*)' versionCode='([^']*)' versionName='([^']*)'", badging, re.MULTILINE)
    if package is None:
        return ["aapt2 printed no package line"]
    name, code, shown = package.groups()
    if name != PACKAGE:
        found.append(f"package is {name}, not {PACKAGE}")
    if code != version_code:
        found.append(f"versionCode is {code}, not {version_code}")
    if shown != version_name:
        found.append(f"versionName is {shown}, not {version_name}")
    if re.search(r"^application-debuggable", badging, re.MULTILINE):
        found.append("the APK is debuggable")
    abis = re.search(r"^native-code: (.*)$", badging, re.MULTILINE)
    if abis is None or abis.group(1).split() != ["'arm64-v8a'"]:
        found.append(f"native code is {abis.group(1) if abis else 'missing'}, not arm64-v8a alone")
    if CORE not in names:
        found.append(f"no {CORE}")
    return found


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--apk", required=True, type=Path)
    parser.add_argument("--aapt2", required=True, type=Path)
    parser.add_argument("--version-code", required=True)
    parser.add_argument("--version-name", required=True)
    args = parser.parse_args()
    badging = subprocess.check_output([str(args.aapt2), "dump", "badging", str(args.apk)], text=True)
    with zipfile.ZipFile(args.apk) as archive:
        names = set(archive.namelist())
    found = problems(badging, names, args.version_code, args.version_name)
    for problem in found:
        print(f"{args.apk}: {problem}", file=sys.stderr)
    if not found:
        print(f"{args.apk}: {PACKAGE} {args.version_name} ({args.version_code}), release, arm64-v8a")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
