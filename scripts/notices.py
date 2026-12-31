#!/usr/bin/env python3
"""Writes the third-party licence notices that go in Russ.MD.app.

The notices are made from the locked dependencies, as Cargo resolves them for Apple
silicon: every crate that `russmd`, `russmd-mcp`, `russmd-cli` and `russmd-share` are built from, procedural
macros included, and not the ones used only by build scripts or tests. For each crate the file
gives its version, the licence its manifest declares and where its source is, and the
licence files it is published with, word for word. A text that several crates share is
written once. A crate published with no licence file is given the text of the licence
its manifest names, from packaging/licences/ for Apache-2.0 and from this repository's
own LICENSE for MIT, with its authors as the holders of the copyright.

It stops, and writes nothing, if a crate's licence is not on the list of permissive
licences below, or if a crate with no licence file names a licence it has no text for.
Either needs a person to look at the crate (AGENTS.md: permissive licences only).

The crates under the Mozilla Public License 2.0 (decision 19 of the plan) are named
first, with where their source can be had, as that licence asks of a program that
contains them.

The colour themes that come with the app are other people's work too. Where each is from
and its licence are in packaging/licences/themes.json, which a test in crates/core holds
against the themes there are.

It uses Cargo and Python's standard library, and reads only what Cargo has already
downloaded. It writes one file, under target/.

With --website it writes the notices of the crates in the diagram editor on russ.md
(crates/web) instead, as Cargo resolves them for WebAssembly.

Usage: scripts/notices.py [--website] --out target/<folder>/THIRD-PARTY-NOTICES.txt
"""

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import textwrap

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TARGET = "aarch64-apple-darwin"
PROGRAMS = ("russmd-app", "russmd-mcp", "russmd-cli", "russmd-share")
WEB_TARGET = "wasm32-unknown-unknown"
WEB_PROGRAMS = ("russmd-web",)

# Licences a dependency may be used under. GPL, LGPL, AGPL and EPL are not here, and
# MPL-2.0 is accepted only because decision 19 of the plan accepts it.
ALLOWED = {
    "0BSD",
    "Apache-2.0",
    "Apache-2.0 WITH LLVM-exception",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "BSL-1.0",
    "CC0-1.0",
    "ISC",
    "MIT",
    "MIT-0",
    "MPL-2.0",
    "Unicode-3.0",
    "Unicode-DFS-2016",
    "Unlicense",
    "Zlib",
}
# Which of several licences offered with OR a crate is taken under, first first.
PREFERRED = ["MIT", "Apache-2.0", "Zlib", "BSD-3-Clause", "BSD-2-Clause", "ISC", "0BSD", "Unlicense"]
# The licences whose text can be written for a crate that publishes none.
STANDARD = ("MIT", "Apache-2.0")

LICENCE_FILE = re.compile(r"^(licen[cs]e|copying|notice|copyright|unlicense)", re.IGNORECASE)
FONT_LICENCE_FILE = re.compile(r"^(ofl|font_notice|licen[cs]e)", re.IGNORECASE)


def fail(message):
    print(f"notices: {message}", file=sys.stderr)
    sys.exit(1)


def tokens(expression):
    """Splits an SPDX expression into names, operators and brackets."""
    return re.findall(r"\(|\)|[^\s()]+", expression)


def parse(expression):
    """An SPDX expression as a tree: ("or", [...]), ("and", [...]) or a licence's name.

    The old form with `/` between licences, which some manifests still use, is read as
    OR, as Cargo reads it.
    """
    items = tokens(expression.replace("/", " OR "))
    at = 0

    def term():
        nonlocal at
        if at >= len(items):
            fail(f"the licence \"{expression}\" ends too soon")
        if items[at] == "(":
            at += 1
            inside = either()
            if at >= len(items) or items[at] != ")":
                fail(f"the licence \"{expression}\" has a bracket that is not closed")
            at += 1
            return inside
        name = items[at]
        at += 1
        if at + 1 < len(items) and items[at] == "WITH":
            name = f"{name} WITH {items[at + 1]}"
            at += 2
        return name

    def both():
        nonlocal at
        parts = [term()]
        while at < len(items) and items[at] == "AND":
            at += 1
            parts.append(term())
        return parts[0] if len(parts) == 1 else ("and", parts)

    def either():
        nonlocal at
        parts = [both()]
        while at < len(items) and items[at] == "OR":
            at += 1
            parts.append(both())
        return parts[0] if len(parts) == 1 else ("or", parts)

    tree = either()
    if at != len(items):
        fail(f"the licence \"{expression}\" could not be read")
    return tree


def chosen(tree):
    """The licences a crate is used under, or None if it cannot be used under any
    allowed combination. Of several offered with OR, the preferred one is taken."""
    if isinstance(tree, str):
        return [tree] if tree in ALLOWED else None
    kind, parts = tree
    if kind == "and":
        taken = []
        for part in parts:
            under = chosen(part)
            if under is None:
                return None
            taken += under
        return taken
    options = [under for under in (chosen(part) for part in parts) if under is not None]
    if not options:
        return None

    def rank(under):
        return min(PREFERRED.index(name) if name in PREFERRED else len(PREFERRED) for name in under)

    return min(options, key=lambda under: (rank(under), len(under)))


def metadata(target):
    try:
        out = subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target],
            cwd=ROOT,
            check=True,
            capture_output=True,
            text=True,
        ).stdout
    except FileNotFoundError:
        fail("cargo is not on the PATH")
    except subprocess.CalledProcessError as error:
        fail(f"cargo metadata failed:\n{error.stderr}")
    return json.loads(out)


def shipped(meta, programs):
    """The third-party packages the programs are built from, by id."""
    packages = {package["id"]: package for package in meta["packages"]}
    nodes = {node["id"]: node for node in meta["resolve"]["nodes"]}
    roots = [id for id, package in packages.items() if package["name"] in programs]
    if len(roots) != len(programs):
        fail(f"{' and '.join(programs)} not found in the workspace")
    seen = set()
    stack = list(roots)
    while stack:
        id = stack.pop()
        if id in seen:
            continue
        seen.add(id)
        for dependency in nodes[id]["deps"]:
            # Normal dependencies only: build scripts and tests are not in the app.
            if any(kind["kind"] is None for kind in dependency["dep_kinds"]):
                stack.append(dependency["pkg"])
    workspace = set(meta["workspace_members"])
    third = [packages[id] for id in seen if id not in workspace]
    return sorted(third, key=lambda package: (package["name"].lower(), package["version"]))


def read(path):
    with open(path, encoding="utf-8", errors="replace") as file:
        text = file.read()
    # Trailing spaces and blank lines at either end say nothing, and make two copies of
    # the same text look different.
    lines = [line.rstrip() for line in text.replace("\r\n", "\n").split("\n")]
    while lines and not lines[0]:
        lines.pop(0)
    while lines and not lines[-1]:
        lines.pop()
    return "\n".join(lines)


def published_texts(package):
    """The licence files a crate is published with, as (file name, text)."""
    folder = os.path.dirname(package["manifest_path"])
    names = sorted(name for name in os.listdir(folder) if LICENCE_FILE.match(name))
    found = []
    for name in names:
        path = os.path.join(folder, name)
        if os.path.isfile(path):
            found.append((name, read(path)))
    # Fonts that come inside a crate have a licence of their own, beside them.
    fonts = os.path.join(folder, "fonts")
    if os.path.isdir(fonts):
        for name in sorted(os.listdir(fonts)):
            if FONT_LICENCE_FILE.match(name):
                found.append((f"fonts/{name}", read(os.path.join(fonts, name))))
    named = package.get("license_file")
    if named:
        path = os.path.normpath(os.path.join(folder, named))
        if os.path.isfile(path) and os.path.basename(path) not in names:
            found.append((named, read(path)))
    return [(name, text) for name, text in found if text]


def mit_permission():
    """The MIT licence without its copyright line, from this repository's LICENSE."""
    text = read(os.path.join(ROOT, "LICENSE"))
    at = text.find("Permission is hereby granted")
    if at < 0:
        fail("LICENSE is not the MIT licence this script expects")
    return text[at:]


def standard_text(name, package):
    if name == "MIT":
        authors = ", ".join(re.sub(r"\s*<[^>]*>", "", author) for author in package.get("authors") or [])
        holders = authors or f"the authors of {package['name']}"
        return f"MIT License\n\nCopyright (c) {holders}\n\n{mit_permission()}"
    if name == "Apache-2.0":
        return read(os.path.join(ROOT, "packaging", "licences", "Apache-2.0.txt"))
    return None


def source_of(package):
    published = f"https://crates.io/crates/{package['name']}/{package['version']}"
    if (package.get("source") or "").startswith("registry+"):
        return published
    # A crate built from a patched copy in vendor/ (vendor/README.md).
    vendor = os.path.join(ROOT, "vendor") + os.sep
    if not package.get("source") and os.path.abspath(package["manifest_path"]).startswith(vendor):
        return f"{published}, with Russ.MD's changes, which are in patches/{package['name']}/ of Russ.MD's source"
    return package.get("source") or "not from a registry"


def main():
    parser = argparse.ArgumentParser(description="Writes the third-party licence notices.")
    parser.add_argument("--out", required=True, help="the file to write, under target/")
    parser.add_argument("--website", action="store_true", help="for the diagram editor on russ.md")
    args = parser.parse_args()
    out = os.path.normpath(args.out)
    if not out.startswith("target" + os.sep) or ".." in out.split(os.sep):
        fail("the notices are only written under target/")

    meta = metadata(WEB_TARGET if args.website else TARGET)
    what = "The diagram editor on russ.md" if args.website else "Russ.MD"
    built = "WebAssembly" if args.website else "Apple silicon"
    version = next(p["version"] for p in meta["packages"] if p["name"] == "russmd-app")
    packages = shipped(meta, WEB_PROGRAMS if args.website else PROGRAMS)

    texts = {}  # digest -> [text, [users]]
    order = []
    entries = []
    refused = []
    for package in packages:
        label = f"{package['name']} {package['version']}"
        declared = package.get("license")
        if declared:
            under = chosen(parse(declared))
            if under is None:
                refused.append(f"{label}: {declared}")
                continue
        else:
            under = None
        found = published_texts(package)
        note = ""
        if not found:
            if under is None:
                refused.append(f"{label}: no licence is declared and no licence file is published")
                continue
            missing = [name for name in under if name not in STANDARD]
            if missing:
                refused.append(f"{label}: publishes no licence file, and there is no text here for {', '.join(missing)}")
                continue
            found = [(f"{name} (the licence's standard text)", standard_text(name, package)) for name in under]
            note = "It is published without a licence file, so the standard text of the licence its manifest names is given."
        refs = []
        for name, text in found:
            digest = hashlib.sha256(re.sub(r"\s+", " ", text).encode()).hexdigest()
            if digest not in texts:
                texts[digest] = [text, []]
                order.append(digest)
            texts[digest][1].append(label)
            refs.append((name, order.index(digest) + 1))
        entries.append((package, declared, under, refs, note))

    themes = []
    if not args.website:
        with open(os.path.join(ROOT, "packaging", "licences", "themes.json"), encoding="utf-8") as file:
            themes = json.load(file)
    for theme in themes:
        for source in theme["sources"]:
            name = source["licence"]
            if name not in STANDARD:
                refused.append(f"the theme {theme['name']}: there is no text here for {name}")
                continue
            # The copyright lines are given with the themes, so one text does for them all.
            text = mit_permission() if name == "MIT" else standard_text(name, None)
            digest = hashlib.sha256(re.sub(r"\s+", " ", text).encode()).hexdigest()
            if digest not in texts:
                texts[digest] = [text, []]
                order.append(digest)
            if "the colour themes" not in texts[digest][1]:
                texts[digest][1].append("the colour themes")
            source["text"] = order.index(digest) + 1

    if refused:
        fail(
            "these are not under a licence this app may use, or need looking at:\n  "
            + "\n  ".join(refused)
        )

    mpl = [entry for entry in entries if entry[2] and "MPL-2.0" in entry[2]]
    rule = "=" * 78
    lines = [
        "Russ.MD: third-party licence notices",
        rule,
        "",
        f"{what} {version} is built from the open-source Rust crates listed below. Each is",
        "used under the licence given with it. This file was made from the crates locked in",
        f"the app's Cargo.lock, as they are built for {built}.",
        "",
        "Russ.MD itself is under the MIT licence:",
        "",
        read(os.path.join(ROOT, "LICENSE")),
        "",
    ]
    if mpl:
        lines += [
            rule,
            "Crates under the Mozilla Public License 2.0",
            rule,
            "",
            "These crates are under the Mozilla Public License, version 2.0. Russ.MD uses them",
            "unmodified. Their source code is available from the addresses given, and the",
            "licence's text is with each of them below.",
            "",
        ]
        for package, _, _, _, _ in mpl:
            lines.append(f"  {package['name']} {package['version']}: {source_of(package)}")
            if package.get("repository"):
                lines.append(f"      also at {package['repository']}")
        lines.append("")
    lines += [rule, f"The crates ({len(entries)})", rule, ""]
    for package, declared, under, refs, note in entries:
        lines.append(f"{package['name']} {package['version']}")
        lines.append(f"  Licence: {declared or 'given in its licence file'}")
        if under and declared and " ".join(under) != declared:
            lines.append(f"  Used under: {' AND '.join(under)}")
        lines.append(f"  Source: {source_of(package)}")
        if package.get("repository"):
            lines.append(f"  Repository: {package['repository']}")
        if note:
            lines.append(f"  {note}")
        for name, number in refs:
            lines.append(f"  {name}: text {number} below")
        lines.append("")
    if themes:
        lines += [
            rule,
            f"The colour themes ({sum(len(theme['themes']) for theme in themes)})",
            rule,
            "",
            "Pro Light and Pro Dark were made for Russ.MD. The colours of the others were chosen",
            "from what these projects publish.",
            "",
        ]
        for theme in themes:
            lines.append(theme["name"])
            if theme.get("note"):
                lines += textwrap.wrap(theme["note"], 78, initial_indent="  ", subsequent_indent="  ")
            for source in theme["sources"]:
                lines.append(f"  Source: {source['address']}")
                if source["copyright"]:
                    lines.append(f"      {source['copyright']}")
                lines.append(f"      Licence: {source['licence']}, text {source['text']} below")
            lines.append("")
    lines += [rule, "The licence texts", rule, ""]
    for number, digest in enumerate(order, start=1):
        text, users = texts[digest]
        lines.append(f"Text {number}, for {', '.join(users)}")
        lines.append("-" * 78)
        lines.append(text)
        lines.append("")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with open(out, "w", encoding="utf-8") as file:
        file.write("\n".join(lines))
    print(f"notices: {out}: {len(entries)} crates, {sum(len(theme['themes']) for theme in themes)} themes, {len(order)} licence texts, {len(mpl)} under MPL-2.0")


if __name__ == "__main__":
    main()
