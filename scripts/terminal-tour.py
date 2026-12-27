#!/usr/bin/env python3
"""Records the tour of the terminal version that is on russ.md, and its still in the guide.

It types the same keys at the same pace each time, once in Pro Light and once in Pro Dark,
into a shell recorded by terminal-svg (https://github.com/russmckendrick/terminal-svg). Of
each it writes an animated SVG, and a PNG of the last frame. At the end it looks in the notes
for what was typed, so that a key that went astray stops it.

The notes are the ones scripts/screenshots.mjs uses, made afresh under target/, with settings
of their own. The real notes and settings are never opened: `russmd` in the recorded shell
is a script that names the sample folders, and nothing else called russmd is on its path.

Usage: scripts/terminal-tour.py [--binary target/debug/russmd-cli] [--mode light|dark]

It writes terminal-tour-light.svg, terminal-light.png and the same in dark to
target/terminal-tour/. Look at all four before copying them to docs/images/.
"""

import argparse
import datetime
import fcntl
import gzip
import json
import multiprocessing
import os
import pty
import select
import shutil
import struct
import subprocess
import sys
import termios
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "target", "terminal-tour")
COLS, ROWS = 120, 32

KEYS = {
    "enter": "\r", "esc": "\x1b", "tab": "\t", "up": "\x1b[A", "down": "\x1b[B",
    "right": "\x1b[C", "left": "\x1b[D", "end": "\x05", "bottom": "\x1b[1;5F", "space": " ",
}


def key(name, wait=0.45):
    return [(KEYS.get(name, name), wait)]


def words(text, pace=0.055, wait=0.5):
    """Typed at an even pace, with a little longer after a space, as a person would."""
    keys = [(c, pace * (1.7 if c == " " else 1)) for c in text]
    return keys[:-1] + [(keys[-1][0], wait)]


def rest(seconds):
    return [("", seconds)]


# What is pressed, and how long after it the next key waits.
TOUR = [
    # From the command line first, and then the terminal version with that todo in it.
    rest(0.9),
    words("russmd todo Test the rollback"), key("enter", 1.4),
    words("russmd"), key("enter", 2.2),
    # It is done, so tick it.
    key("tab", 0.4), key("tab", 0.8), key("space", 1.4),
    # Write in the note: a table from the slash list, two columns by three rows.
    key("e", 0.9), key("bottom", 0.4), key("enter", 0.2), key("enter", 0.4),
    words("/", wait=1.1), words("tab", 0.16, 0.8), key("enter", 1.0), key("left", 0.9), key("enter", 0.8),
    words("Costs"), key("tab", 0.25), words("2027", wait=0.35), key("tab", 0.25),
    words("Hosting"), key("tab", 0.25), words("2,900", wait=0.35), key("tab", 0.25),
    words("Training"), key("tab", 0.25), words("1,500", wait=0.8),
    key("esc", 2.0),
    # The map of the notes, and one of them with what it is linked to.
    key("5", 2.0), key("right", 0.7), key("enter", 2.2),
    # The todos of every note, by month and as a list.
    key("2", 2.2), key("D", 2.0),
    # Search, and back to today.
    key("3", 0.8), key("/", 0.6), words("hosting", 0.12, 1.8), key("esc", 0.5),
    key("1", 3.0),
]


def theme(mode):
    """The shell's own colours, from the theme that the terminal version is in."""
    with open(os.path.join(ROOT, "crates/core/themes", f"pro-{mode}.json"), encoding="utf-8") as file:
        c = json.load(file)["colours"]
    plain = {
        "black": c["panel"], "red": c["keyword"], "green": c["string"], "yellow": c["type"],
        "blue": c["accent"], "magenta": c["keyword"], "cyan": c["function"], "white": c["muted"],
    }
    lines = [f'name = "pro-{mode}"', "[colors]", f'foreground = "{c["fg"]}"', f'background = "{c["bg"]}"']
    lines += [f'{name} = "{value}"' for name, value in plain.items()]
    lines += [f'bright_{name} = "{c["muted"] if name == "black" else value}"' for name, value in plain.items()]
    return "\n".join(lines) + "\n"


def prepare(run, binary, mode):
    notes, data = os.path.join(run, "notes"), os.path.join(run, "data")
    for folder in ("bin", "home", "data/clients"):
        os.makedirs(os.path.join(run, folder))
    subprocess.run(
        ["node", "--input-type=module", "-e", """
import { writeFileSync } from 'node:fs';
import { folders, writePlans } from './scripts/screenshot-notes.mjs';
const [notes, data] = process.argv.slice(1);
writePlans(notes);
writeFileSync(data + '/folders.json', JSON.stringify({roots: {[notes]: {folders}}}));
""", notes, data], cwd=ROOT, check=True)
    with open(os.path.join(data, "settings.json"), "w", encoding="utf-8") as file:
        json.dump({"terminal_theme": f"pro-{mode}", "todos_by_week": False}, file)
    day = datetime.date.today()
    today = os.path.join(notes, "Daily", f"{day}.md")
    with open(today, "w", encoding="utf-8") as file:
        file.write(f"# {day:%A} {day.day} {day:%B %Y}\n\n## Todo\n\n- [ ] Book the room for Thursday\n- [x] Read the quotes\n\n"
                   "## 09:15\n\nTalked through [[Project kickoff]] with Priya. The move is **on time**.\n\n"
                   "## 11:40\n\nCame back to [[The Checklist Manifesto]]. ==Short lists, made by the people who use them.==\n")
    shell = os.path.join(run, "bin", "russmd")
    with open(shell, "w", encoding="utf-8") as file:
        file.write(f'#!/bin/sh\nexec "{binary}" --notes "{notes}" --data-dir "{data}" --clients-home "{data}/clients" "$@"\n')
    os.chmod(shell, 0o755)
    with open(os.path.join(run, "theme.toml"), "w", encoding="utf-8") as file:
        file.write(theme(mode))
    return today


def record(run, cast):
    env = {
        "PATH": f"{run}/bin:/usr/bin:/bin", "HOME": f"{run}/home", "LANG": "en_GB.UTF-8",
        "TERM": "xterm-256color", "COLORTERM": "truecolor", "PS1": r"\[\e[34m\]$\[\e[0m\] ",
        "BASH_SILENCE_DEPRECATION_WARNING": "1", "HISTFILE": "/dev/null",
    }
    recorder = shutil.which("terminal-svg")
    if not recorder:
        sys.exit("terminal-tour: install terminal-svg first: https://github.com/russmckendrick/terminal-svg")
    child, screen = pty.fork()
    if child == 0:
        os.chdir(run)
        os.execve(recorder, [recorder, "rec", "-c", str(COLS), "-r", str(ROWS), "--cast", cast, "-o", cast + ".svg",
                             "--", "/bin/bash", "--noprofile", "--norc", "-i"], env)
    fcntl.ioctl(screen, termios.TIOCSWINSZ, struct.pack("HHHH", ROWS, COLS, 0, 0))

    def listen(until):
        while (left := until - time.monotonic()) > 0:
            if select.select([screen], [], [], left)[0]:
                try:
                    os.read(screen, 65536)
                except OSError:
                    return

    at = time.monotonic() + 1.0
    listen(at)
    for text, wait in (step for steps in TOUR for step in steps):
        os.write(screen, text.encode())
        at += wait
        listen(at)
    # Leave the terminal version and the shell. What this shows is cut from the recording.
    for text in ("\x1b", "\x1b", "q", "exit\r"):
        os.write(screen, text.encode())
        listen(time.monotonic() + 0.8)
    for _ in range(50):
        if os.waitpid(child, os.WNOHANG)[0]:
            return
        listen(time.monotonic() + 0.2)
    os.kill(child, 15)
    sys.exit("terminal-tour: the shell did not end")


def make(binary, mode):
    run, cast, svg = (os.path.join(OUT, name) for name in (mode, f"tour-{mode}.cast", f"terminal-tour-{mode}.svg"))
    shutil.rmtree(run, ignore_errors=True)
    today = prepare(run, binary, mode)
    record(run, cast)
    os.remove(cast + ".svg")
    with open(today, encoding="utf-8") as file:
        text = file.read()
    for typed in ("- [x] Test the rollback\n", "| Costs | 2027 |\n", "| Training | 1,500 |"):
        if typed not in text:
            sys.exit(f"terminal-tour: a key went astray in {mode}. Today's note does not have {typed.strip()!r}:\n{text}")
    # The recorder starts a little after the clock here, so stop short of the keys that leave.
    length = 0.6 + sum(wait for steps in TOUR for _, wait in steps)
    look = ["-t", os.path.join(run, "theme.toml"), "--title", "russmd", "--margin", "0", "--no-shadow"]
    still = os.path.join(OUT, f"terminal-{mode}.png")
    for made in (["-o", svg, "--no-embed-source", "--idle-time-limit", "10", "--from", "0.9", "--to", f"{length:.2f}"],
                 ["-o", still, "--scale", "1.5", "--at", f"{length:.2f}"]):
        subprocess.run(["terminal-svg", cast, *look, *made], check=True, stdout=subprocess.DEVNULL)
    with open(svg, "rb") as file:
        sent = len(gzip.compress(file.read()))
    print(f"{svg}: {length:.0f} seconds, {os.path.getsize(svg) // 1024} KB, {sent // 1024} KB compressed")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--binary", help="a russmd-cli that is built already")
    parser.add_argument("--mode", choices=("light", "dark"), help="only this one")
    options = parser.parse_args()
    binary = options.binary
    if not binary:
        subprocess.run(["cargo", "build", "--locked", "-p", "russmd-cli"], cwd=ROOT, check=True)
        binary = os.path.join(ROOT, "target/debug/russmd-cli")
    os.makedirs(OUT, exist_ok=True)
    # Each has notes and settings of its own, so the two are recorded at once.
    runs = [multiprocessing.Process(target=make, args=(os.path.abspath(binary), mode))
            for mode in ([options.mode] if options.mode else ["light", "dark"])]
    for run in runs:
        run.start()
    for run in runs:
        run.join()
    sys.exit(any(run.exitcode for run in runs))


if __name__ == "__main__":
    main()
