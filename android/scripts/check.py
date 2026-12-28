#!/usr/bin/env python3
"""Checks `just check` makes on resources and on the built APK.

Usage: check.py resources <res dir> <kotlin dir> | check.py help <help dir> <kotlin dir>
     | check.py apk <apk> <aapt2>
"""
import re
import subprocess
import sys
import tomllib
import zipfile
import xml.etree.ElementTree as ET
from pathlib import Path

LOCALES = ["values", "values-en", "values-fr"]
INDIC = re.compile("[\u0660-\u0669\u06f0-\u06f9]")
# %d, %1$d, %.1f ...: these format a number with the locale's digits.
NUMERIC_FORMAT = re.compile(r"%(\d+\$)?[-+ #0,(]*\d*(\.\d+)?[dfeg]")
ABIS = ["arm64-v8a", "armeabi-v7a", "x86_64"]


def keys(file):
    """Name of every string resource, with the number of items of an array."""
    found = {}
    for element in ET.parse(file).getroot():
        if element.tag in ("string", "string-array", "plurals"):
            if element.get("translatable") == "false":
                continue
            size = len(element) if element.tag == "string-array" else 0
            found[element.get("name")] = (element.tag, size)
    return found


def resources(res, kotlin):
    problems = []
    names = {d: {f.name for f in (res / d).glob("strings*.xml")} for d in LOCALES}
    for file in sorted(set().union(*names.values())):
        missing = [d for d in LOCALES if file not in names[d]]
        if missing:
            problems.append(f"{file} is missing in {', '.join(missing)}")
            continue
        base = keys(res / "values" / file)
        for locale in LOCALES[1:]:
            other = keys(res / locale / file)
            for key in sorted(base.keys() ^ other.keys()):
                where = "values" if key in base else locale
                problems.append(f"{file}: '{key}' is only in {where}")
            for key in sorted(base.keys() & other.keys()):
                if base[key] != other[key]:
                    problems.append(f"{file}: '{key}' differs in {locale}")

    for file in sorted([*res.rglob("*.xml"), *kotlin.rglob("*.kt")]):
        for number, line in enumerate(file.read_text(encoding="utf-8").splitlines(), 1):
            if INDIC.search(line):
                problems.append(f"{file}:{number}: Arabic-Indic digits")
            if file.name.startswith("strings") and NUMERIC_FORMAT.search(line):
                problems.append(f"{file}:{number}: pass numbers as %s, already formatted")
    return problems


def help_pages(folder, kotlin):
    """Every screen has a help page, and the pages use 0-9. help.py checks the rest."""
    screens = set(tomllib.loads((folder / "help.toml").read_text(encoding="utf-8"))["screens"])
    routes = set()
    for file in kotlin.rglob("*.kt"):
        text = file.read_text(encoding="utf-8")
        # A More entry, or one of the tabs.
        routes.update(re.findall(r'\bMoreEntry\(\s*(?:route\s*=\s*)?"([a-z0-9-]+)"', text))
        routes.update(re.findall(r'\("([a-z]+)", R\.string\.tab_', text))
    problems = [f"help.toml: no page for the screen '{r}'" for r in sorted(routes - screens - {"help", "more"})]
    for file in sorted((folder / "pages").glob("*.md")):
        if INDIC.search(file.read_text(encoding="utf-8")):
            problems.append(f"{file}: Arabic-Indic digits")
    return problems


def apk(path, aapt2):
    problems = []
    with zipfile.ZipFile(path) as archive:
        entries = set(archive.namelist())
    for abi in ABIS:
        if f"lib/{abi}/libsamt_android.so" not in entries:
            problems.append(f"{path.name}: no libsamt_android.so for {abi}")
    permissions = subprocess.run(
        [aapt2, "dump", "permissions", str(path)], capture_output=True, text=True, check=True
    ).stdout
    if "android.permission.INTERNET" in permissions:
        problems.append(f"{path.name}: asks for the INTERNET permission")
    return problems


def main():
    what, *args = sys.argv[1:]
    if what == "resources":
        problems = resources(Path(args[0]), Path(args[1]))
    elif what == "help":
        problems = help_pages(Path(args[0]), Path(args[1]))
    elif what == "apk":
        problems = apk(Path(args[0]), args[1])
    else:
        sys.exit(__doc__)
    for problem in problems:
        print(problem)
    print(f"{what}: {'FAILED' if problems else 'ok'}")
    sys.exit(bool(problems))


if __name__ == "__main__":
    main()
