#!/usr/bin/env python3
"""Films the tour of the Mac app that is on russ.md, and takes its first frame as a still.

It does the same things at the same pace each time, once in Pro Light and once in Pro Dark,
in a copy of the app with its test driver, which films its own window: nothing else on the
screen is in the film, and the keyboard and the pointer are not taken. The driver does not
show a pointer, so one is drawn on the film where the driver's was. At the end it looks in
the notes for what was done, so that a click or a key that went astray stops it.

The notes are the ones scripts/screenshots.mjs uses, made afresh under target/, with settings
of their own. The real notes and settings are never opened.

Usage: scripts/app-tour.py [--mode light|dark] [--sheet]

It needs ffmpeg, and writes app-tour-light.mp4, app-tour-light.png and the same in dark to
target/app-tour/. --sheet also puts a frame of every second on one picture, to look over.
"""

import argparse
import datetime
import json
import multiprocessing
import os
import shutil
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "target", "app-tour")
# Built apart from the usual one, and optimised, so that every frame is filmed.
BUILD = os.path.join(ROOT, "target", "tour-build")
WIDTH, HEIGHT = 1260, 860  # The window, in points, as in scripts/screenshots.mjs.
FILM = (1600, 1092)  # The film, in pixels: the size of the screenshots, to an even number.
FPS = 30
FADE = 0.5  # From the last frame to the first, as the film goes round.
START = (1010, 660)


def tour(app, today):
    """What is done, in points of the window, and for how long each thing stays."""
    app.rest(1.0)
    # Tick a todo in today's note.
    app.click(557, 201, after=1.2)
    # Select a sentence, and highlight it from the bar that comes up.
    app.drag((837, 445), (1174, 445), after=0.7)
    app.click(936, 411, after=1.0)
    # A table from the slash list, two columns by three rows.
    app.click(1010, 690, after=0.2)
    app.keys("secondary-down", "enter", "enter", after=0.3)
    app.write("/", after=1.1)
    app.write("tab", pace=0.14, after=0.5)
    app.keys("enter", after=0.5)
    app.click(620, 602, after=0.7)
    for cell in ("Costs", "2027", "Hosting", "2,900", "Training"):
        app.write(cell, after=0.15)
        app.keys("tab", after=0.1)
    app.write("1,500", after=1.0)
    # The map of the notes, and what one of them is linked to.
    app.click(66, 227, after=1.9)
    app.click(396, 346, after=2.3)
    # The todos of every note, then the week, with one of them put off until today.
    app.click(59, 163, after=1.0)
    app.click(1197, 24, after=1.0)
    app.drag((760, row(late(today), today)), (780, row(today, today)), seconds=0.9, after=1.4)
    # A note from a template.
    app.keys("secondary-alt-n", after=1.1)
    app.click(381, 422, after=0.8)
    app.write("Supplier call", after=0.5)
    app.click(700, 412, after=0.3)
    app.write("Send the quote", after=1.0)
    # Back to today, with the pointer where it began.
    app.click(60, 67, after=0.5)
    app.glide(*START)
    app.rest(1.2)


def late(today):
    """A day of this week other than today, and before it when there is one."""
    return today + datetime.timedelta({0: 2, 1: -1}.get(today.weekday(), -2))


def row(day, today):
    """The middle of a day's row in the week. Today's holds two todos, the others one or none."""
    y = 195 + 54 * day.weekday()
    return y + (22 if day == today else 43 if day > today else 0)


class App:
    """The app with its driver, and where its pointer has been since the film began."""

    def __init__(self, binary, mode, notes, data):
        self.errors = open(os.path.join(data, "errors.log"), "w", encoding="utf-8")
        self.process = subprocess.Popen(
            [binary, "--notes", notes, "--data-dir", data, "--clients-home", os.path.join(data, "clients"),
             "--no-hotkeys", "--theme", f"pro-{mode}", "--glass", "100"],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.errors, text=True,
            env={**os.environ, "GPUI_KIT_DRIVER": "stdin", "GPUI_KIT_DRIVER_SIZE": f"{WIDTH}x{HEIGHT}"})
        self.x, self.y = START
        self.began = None
        self.path, self.presses = [], []

    def say(self, command):
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()
        reply = json.loads(self.process.stdout.readline() or '{"ok": false, "error": "the app has gone"}')
        if not reply["ok"]:
            sys.exit(f"app-tour: {command}: {reply}")
        return reply

    def now(self):
        return time.monotonic() - self.began

    def film(self, path):
        self.say(f"move {self.x} {self.y}")
        self.say(f"record start '{path}' fps={FPS}")
        self.began = time.monotonic()
        self.path.append((0.0, self.x, self.y))

    def cut(self):
        length = self.now()
        reply = self.say("record stop")
        self.say("quit")
        self.process.wait(20)
        return length, reply

    def rest(self, seconds):
        time.sleep(seconds)

    def glide(self, x, y, seconds=None):
        """Moves as a hand does: slowly away, slowly up to it, and a little longer when it is far."""
        from_x, from_y = self.x, self.y
        far = ((x - from_x) ** 2 + (y - from_y) ** 2) ** 0.5
        seconds = seconds or 0.35 + far / 2200
        start = time.monotonic()
        while True:
            done = min((time.monotonic() - start) / seconds, 1.0)
            eased = done * done * done * (done * (done * 6 - 15) + 10)
            self.x, self.y = from_x + (x - from_x) * eased, from_y + (y - from_y) * eased
            self.say(f"move {self.x:.1f} {self.y:.1f}")
            self.path.append((self.now(), self.x, self.y))
            if done == 1.0:
                return
            time.sleep(0.008)

    def click(self, x, y, after):
        self.glide(x, y)
        self.rest(0.12)
        self.presses.append((self.now(), self.now() + 0.16))
        self.say(f"click {x} {y}")
        self.rest(after)

    def drag(self, begin, end, after, seconds=0.8):
        self.glide(*begin)
        self.rest(0.12)
        pressed = self.now()
        self.say(f"down {begin[0]} {begin[1]}")
        self.rest(0.1)
        self.glide(*end, seconds)
        self.rest(0.15)
        self.say(f"up {end[0]} {end[1]}")
        self.presses.append((pressed, self.now()))
        self.rest(after)

    def keys(self, *names, after):
        for name in names:
            self.say(f"key {name}")
            self.rest(0.06)
        self.rest(after)

    def write(self, text, after, pace=0.055):
        """Typed at an even pace, with a little longer after a space, as a person would."""
        for letter in text:
            self.say(f'type "{letter}"')
            self.rest(pace * (1.7 if letter == " " else 1))
        self.rest(after)


def pointer(scale, pressed):
    """The pointer, as rows of RGBA: a dark arrow with a light edge, and a ring while it is pressed."""
    size, middle = round(44 * scale), 22 * scale
    arrow = [(0, 0), (0, 16.6), (3.9, 13.1), (6.5, 19.2), (9.3, 18), (6.8, 12.1), (12, 11.7)]
    arrow = [(middle + x * scale * 1.15, middle + y * scale * 1.15) for x, y in arrow]
    edges = list(zip(arrow, arrow[1:] + arrow[:1]))

    def at(x, y):
        inside, near = False, 1e9
        for (ax, ay), (bx, by) in edges:
            if (ay > y) != (by > y) and x < (bx - ax) * (y - ay) / (by - ay) + ax:
                inside = not inside
            along = max(0, min(1, ((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / ((bx - ax) ** 2 + (by - ay) ** 2)))
            near = min(near, ((x - ax - along * (bx - ax)) ** 2 + (y - ay - along * (by - ay)) ** 2) ** 0.5)
        if inside and near > 0.55 * scale:
            return (20, 22, 28, 255)
        if near <= 0.75 * scale:
            return (255, 255, 255, 255)
        far = ((x - middle) ** 2 + (y - middle) ** 2) ** 0.5 / scale
        if pressed and far < 17:
            return (110, 130, 170, 120 if far > 15.5 else 60)
        return (0, 0, 0, 0)

    def pixel(x, y):
        # Sixteen places in each, so that the edges are smooth.
        spots = [at(x + (i + 0.5) / 4, y + (j + 0.5) / 4) for i in range(4) for j in range(4)]
        whole = sum(spot[3] for spot in spots)
        colour = [round(sum(spot[c] * spot[3] for spot in spots) / whole) if whole else 0 for c in range(3)]
        return bytes([*colour, round(whole / 16)])

    return size, b"".join(pixel(x, y) for y in range(size) for x in range(size))


def track(app, length, scale):
    """Where the two pointers go in each frame, for ffmpeg's sendcmd. One is always out of sight."""
    lines, last = [], 0
    for frame in range(round(length * FPS) + 1):
        t = frame / FPS
        while last + 1 < len(app.path) and app.path[last + 1][0] <= t:
            last += 1
        (t0, x0, y0), (t1, x1, y1) = app.path[last], app.path[min(last + 1, len(app.path) - 1)]
        # Between two places it was on its way, unless it was at rest there.
        part = (t - t0) / (t1 - t0) if 0 < t1 - t0 < 0.1 else 0
        x, y = ((a + (b - a) * part) * scale - 22 * scale for a, b in ((x0, x1), (y0, y1)))
        down = any(a <= t <= b for a, b in app.presses)
        for name, seen in (("up", not down), ("down", down)):
            lines.append(f"{t:.4f} overlay@{name} x {x if seen else -999:.0f}, overlay@{name} y {y if seen else -999:.0f};")
    return "\n".join(lines) + "\n"


def ffmpeg(*arguments, cwd=OUT):
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", *map(str, arguments)], check=True, cwd=cwd)


def finish(app, run, mode, length, raw, sheet):
    """Draws the pointer on the film, fades its end into its beginning, and makes it the size it is shown at."""
    probe = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v", "-show_entries", "stream=width",
                            "-of", "csv=p=0", raw], check=True, capture_output=True, text=True)
    scale = int(probe.stdout.strip()) / WIDTH
    pictures = []
    for name, pressed in (("up", False), ("down", True)):
        size, pixels = pointer(scale, pressed)
        path = os.path.join(run, f"pointer-{name}.rgba")
        with open(path, "wb") as file:
            file.write(pixels)
        pictures += ["-f", "rawvideo", "-pix_fmt", "rgba", "-s", f"{size}x{size}", "-i", path]
    with open(os.path.join(run, "track.txt"), "w", encoding="utf-8") as file:
        file.write(track(app, length, scale))
    film, still = (os.path.join(OUT, f"app-tour-{mode}.{kind}") for kind in ("mp4", "png"))
    # The driver's film does not say how its colours are written. Say so, or a browser shows them a little off.
    ffmpeg("-i", raw, *pictures, "-filter_complex",
           "[0:v]sendcmd=f=track.txt,scale=in_color_matrix=bt601:in_range=tv,format=gbrp[film];"
           "[film][1:v]overlay@up=-999:-999:format=gbrp:eof_action=repeat[one];"
           "[one][2:v]overlay@down=-999:-999:format=gbrp:eof_action=repeat,"
           f"scale={FILM[0]}:{FILM[1]}:flags=lanczos,fps={FPS},split=3[all][one][again];"
           "[one]trim=end_frame=1[still];"
           f"[again]trim=end_frame=1,loop=loop={round(FADE * FPS)}:size=1,setpts=N/{FPS}/TB,fps={FPS}[first];"
           f"[all][first]xfade=duration={FADE}:offset={length - FADE:.3f},"
           "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p[film]",
           "-map", "[still]", "-frames:v", "1", "-update", "1", still,
           "-map", "[film]", "-c:v", "libx264", "-preset", "veryslow", "-crf", "24", "-tune", "animation",
           "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv",
           "-movflags", "+faststart", film, cwd=run)
    if sheet:
        ffmpeg("-i", film, "-vf", "fps=1,scale=480:-1,tile=5x9:padding=6", "-frames:v", "1",
               os.path.join(OUT, f"sheet-{mode}.png"))
    return film


def prepare(run, today):
    notes, data = os.path.join(run, "notes"), os.path.join(run, "data")
    os.makedirs(os.path.join(data, "clients"))
    subprocess.run(
        ["node", "--input-type=module", "-e", """
import { writeFileSync } from 'node:fs';
import { folders, writePlans } from './scripts/screenshot-notes.mjs';
const [notes, data] = process.argv.slice(1);
writePlans(notes);
writeFileSync(data + '/folders.json', JSON.stringify({roots: {[notes]: {folders}}}));
""", notes, data], cwd=ROOT, check=True)
    with open(os.path.join(data, "settings.json"), "w", encoding="utf-8") as file:
        json.dump({"editor_style": "inline", "todos_by_week": True}, file)
    with open(os.path.join(notes, "Projects", "Project kickoff.md"), "w", encoding="utf-8") as file:
        file.write(f"# Project kickoff\n\n- [ ] Send the migration plan round due:{late(today)}\n")
    with open(os.path.join(notes, "Daily", f"{today}.md"), "w", encoding="utf-8") as file:
        file.write(f"# {today:%A} {today.day} {today:%B %Y}\n\n## Todo\n\n- [ ] Book the room for Thursday\n- [x] Read the quotes\n\n"
                   "## 09:15\n\nTalked through [[Project kickoff]] with Priya. The move is **on time**.\n\n"
                   "## 11:40\n\nCame back to [[The Checklist Manifesto]]. Short lists, made by the people who use them.\n")
    return notes, data


def make(binary, mode, sheet):
    run, today = os.path.join(OUT, mode), datetime.date.today()
    shutil.rmtree(run, ignore_errors=True)
    notes, data = prepare(run, today)
    app = App(binary, mode, notes, data)
    app.rest(2.0)
    raw = os.path.join(run, "raw.mp4")
    app.film(raw)
    tour(app, today)
    length, reply = app.cut()
    for note, done in (
        (f"Daily/{today}.md", ("- [x] Book the room for Thursday\n", "==Short lists, made by the people who use them.==",
                               "| Costs | 2027 |\n", "| Training | 1,500 |")),
        ("Projects/Project kickoff.md", (f"plan round due:{today}\n",)),
        ("Inbox/Supplier call.md", ("# Supplier call\n", "- [ ] Send the quote")),
    ):
        path = os.path.join(notes, note)
        text = open(path, encoding="utf-8").read() if os.path.exists(path) else ""
        for wanted in done:
            if wanted not in text:
                sys.exit(f"app-tour: something went astray in {mode}. {note} does not have {wanted.strip()!r}:\n{text}")
    film = finish(app, run, mode, length, raw, sheet)
    print(f"{film}: {length:.0f} seconds, {os.path.getsize(film) // 1024} KB, "
          f"{reply['duplicated']} of {reply['frames']} frames missed")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--mode", choices=("light", "dark"), help="only this one")
    parser.add_argument("--sheet", action="store_true", help="also a picture of every second")
    options = parser.parse_args()
    if not shutil.which("ffmpeg"):
        sys.exit("app-tour: install ffmpeg first: brew install ffmpeg")
    subprocess.run(["cargo", "build", "--locked", "-p", "russmd-app", "--features", "driver", "--target-dir", BUILD],
                   cwd=ROOT, check=True, env={**os.environ, "CARGO_PROFILE_DEV_OPT_LEVEL": "2", "CARGO_PROFILE_DEV_DEBUG": "0"})
    os.makedirs(OUT, exist_ok=True)
    # Each has notes and settings of its own, so the two are filmed at once.
    runs = [multiprocessing.Process(target=make, args=(os.path.join(BUILD, "debug", "russmd"), mode, options.sheet))
            for mode in ([options.mode] if options.mode else ["light", "dark"])]
    for run in runs:
        run.start()
    for run in runs:
        run.join()
    sys.exit(any(run.exitcode for run in runs))


if __name__ == "__main__":
    main()
