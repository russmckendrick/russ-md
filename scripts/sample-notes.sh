#!/bin/sh
# Writes a small sample notes folder for running a development build against.
#
# AGENTS.md: never develop against real notes. This writes only under target/, which is
# not tracked, and refuses any other destination.
#
# Usage: scripts/sample-notes.sh [folder under target/]   (default: target/sample-notes)

set -eu

cd "$(dirname "$0")/.."
dest="${1:-target/sample-notes}"
case "$dest" in
    target/*) ;;
    *) echo "sample-notes: the folder must be under target/" >&2; exit 1 ;;
esac
case "$dest" in
    *..*) echo "sample-notes: the folder must be under target/" >&2; exit 1 ;;
esac

rm -rf "$dest"
mkdir -p "$dest/Daily" "$dest/Inbox" "$dest/Work/Clients" "$dest/Work/Projects" \
    "$dest/Personal" "$dest/Reading" "$dest/assets"

# note <path> <days ago> <HHMM> : the text comes from standard input.
note() {
    cat > "$dest/$1"
    touch -t "$(date -v-"$2"d +%Y%m%d)$3" "$dest/$1"
}

day() { date -v-"$1"d +%Y-%m-%d; }
long_day() { date -v-"$1"d "+%A %-d %B %Y"; }

note "Daily/$(day 0).md" 0 1432 <<EOF2
# $(long_day 0)

## 09:15

Sketched the capture panel on paper. One text box, nothing else.

## 11:40

Capture panel, first pass:

- [x] Global hotkey
- [x] Append to today's note
- [ ] Remember unsent text

## 14:32

Call with Sam: **budget approved**, start on the 6th. See [[Project kickoff]].

\`\`\`rust
fn today(vault: &Path) -> PathBuf {
    vault.join("Daily").join(format!("{}.md", date()))
}
\`\`\`
EOF2

note "Daily/$(day 1).md" 1 1610 <<EOF2
# $(long_day 1)

## 16:10

Retro notes: the release went out a day late but nothing broke.
EOF2

for ago in 2 3 4 5; do
    note "Daily/$(day $ago).md" $ago 1800 <<EOF2
# $(long_day $ago)

## 09:00

Stand-up, then heads down.
EOF2
done

note "Work/Projects/Project kickoff.md" 0 1402 <<'EOF2'
# Project kickoff

Agreed the scope with Sam. Three workstreams, one owner each, weekly check-in on Thursdays.

## Workstreams

- Capture: the panel and the hotkey
- Reading: the rendered view
- Sync: staying out of the way of iCloud
EOF2

note "Reading/Reading list.md" 1 0930 <<'EOF2'
# Reading list

Three books to get through before the end of January, and two that can wait.

- [ ] The Design of Everyday Things
- [ ] A Philosophy of Software Design
- [x] The Pragmatic Programmer
EOF2

note "Personal/Blog ideas.md" 4 1115 <<'EOF2'
# Blog ideas

First impressions of GPUI. Why notes should be plain files. A year of daily notes.
EOF2

note "Personal/Home network.md" 7 2005 <<'EOF2'
# Home network

VLAN plan for the office, and what to do about the garage access point.
EOF2

note "Work/Clients/Northwind.md" 9 1000 <<'EOF2'
---
status: active
---
# Northwind

Renewal is due in March. Ask about the reporting add-on.
EOF2

note "Inbox/Call with Sam.md" 0 1100 <<'EOF2'
# Call with Sam

Budget approved. Start on the 6th.
EOF2

note "Inbox/Renew the domain.md" 2 0815 <<'EOF2'
Renew the russ.md domain before Friday
EOF2

note "Inbox/Garage door.md" 3 1930 <<'EOF2'
# Garage door

The remote needs a new battery, CR2032.
EOF2

# A long note, to see that a big file opens and scrolls.
{
    echo "# Long note"
    echo
    i=1
    while [ $i -le 400 ]; do
        echo "Paragraph $i. The quick brown fox jumps over the lazy dog, and then does it again to be sure it was not a fluke the first time."
        echo
        i=$((i + 1))
    done
} > "$dest/Work/Long note.md"
touch -t "$(date -v-12d +%Y%m%d)0900" "$dest/Work/Long note.md"

echo "sample-notes: wrote $(find "$dest" -name '*.md' | wc -l | tr -d ' ') notes to $dest"
