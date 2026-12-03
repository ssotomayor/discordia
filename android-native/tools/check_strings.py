#!/usr/bin/env python3
"""Fails when a string the Kotlin UI translates is not a key of client/locales/messages.json.

Scans t("…"), plural("…", "…") and StringKey("…") literals under app/src/main.
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCES = ROOT / "android-native/app/src/main"
CATALOG = ROOT / "client/locales/messages.json"

# Shown untranslated by the Dioxus client too; drop an entry once the catalog has its key.
UNTRANSLATED = {
    "Offline — {0}": "members.rs formats the offline heading with format!, not text()",
    "Direct": "home.rs passes the Social tab chips' labels as plain strings",
    "Friends": "home.rs passes the Social tab chips' labels as plain strings",
}

LITERAL = r'"((?:[^"\\]|\\.)*)"'
CALLS = [
    re.compile(r"\bt\(\s*" + LITERAL),
    re.compile(r"\bStringKey\(\s*" + LITERAL),
    re.compile(r"\bplural\(\s*" + LITERAL + r"\s*,\s*" + LITERAL),
]
ESCAPES = {"n": "\n", "t": "\t", "r": "\r", '"': '"', "'": "'", "\\": "\\", "$": "$"}


def unescape(literal: str) -> str:
    if "${" in literal or re.search(r"(?<!\\)\$[A-Za-z_]", literal):
        raise ValueError("string template in a translation key")

    def replace(match: re.Match) -> str:
        code = match.group(1)
        if code.startswith("u"):
            return chr(int(code[1:], 16))
        return ESCAPES[code]

    return re.sub(r"\\(u[0-9a-fA-F]{4}|.)", replace, literal)


def keys_in(path: Path):
    text = path.read_text(encoding="utf-8")
    for pattern in CALLS:
        for match in pattern.finditer(text):
            line = text.count("\n", 0, match.start()) + 1
            for literal in match.groups():
                yield line, literal


def main() -> int:
    catalog = json.loads(CATALOG.read_text(encoding="utf-8"))
    failures = []
    found = 0
    for path in sorted(SOURCES.rglob("*.kt")):
        for line, literal in keys_in(path):
            where = f"{path.relative_to(ROOT)}:{line}"
            try:
                key = unescape(literal)
            except (ValueError, KeyError) as error:
                failures.append(f"{where}: {literal!r}: {error}")
                continue
            found += 1
            if key not in catalog and key not in UNTRANSLATED:
                failures.append(f"{where}: no catalog key {key!r}")
    stale = [key for key in UNTRANSLATED if key in catalog]
    failures += [f"UNTRANSLATED lists {key!r}, which the catalog now has" for key in stale]
    for failure in failures:
        print(failure, file=sys.stderr)
    if found == 0:
        print(f"no translated strings found under {SOURCES}", file=sys.stderr)
        return 1
    print(f"{found} translated strings checked, {len(failures)} problems")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
