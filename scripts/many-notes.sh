#!/bin/sh
# Writes a large notes folder for timing the index, the search and the palette.
#
# AGENTS.md: never develop against real notes. This writes only under target/, which is
# not tracked, and refuses any other destination. The notes are made up from a short
# list of words by a fixed sequence, so two runs write the same folder.
#
# Usage: scripts/many-notes.sh [how many] [folder under target/]
#        (default: 3000 notes in target/many-notes)

set -eu

cd "$(dirname "$0")/.."
count="${1:-3000}"
dest="${2:-target/many-notes}"
case "$dest" in
    target/*) ;;
    *) echo "many-notes: the folder must be under target/" >&2; exit 1 ;;
esac
case "$dest" in
    *..*) echo "many-notes: the folder must be under target/" >&2; exit 1 ;;
esac
case "$count" in
    ''|*[!0-9]*) echo "many-notes: how many must be a number" >&2; exit 1 ;;
esac

rm -rf "$dest"
for folder in Daily Inbox Work/Clients Work/Projects Personal Reading Archive/2024 Archive/2025; do
    mkdir -p "$dest/$folder"
done

awk -v count="$count" -v dest="$dest" '
function next_number(limit) {
    seed = (seed * 1103515245 + 12345) % 2147483648
    return int(seed / 65536) % limit
}
function word() { return words[next_number(word_count) + 1] }
function title_of(n,    a, b) {
    # The same title each time it is asked for, so a link names a real note.
    a = (n * 7 + 3) % word_count + 1
    b = (n * 13 + 5) % word_count + 1
    return sprintf("%s %s %04d", toupper(substr(words[a], 1, 1)) substr(words[a], 2), words[b], n)
}
BEGIN {
    seed = 20261219
    word_count = split("capture panel hotkey reading sync budget renewal client meeting agenda " \
        "garden network backup invoice draft review release plan sketch idea window theme " \
        "paper glass margin serif accent folder daily inbox archive search palette link " \
        "heading table diagram picture task list quote code journal travel recipe book " \
        "podcast lecture course exam project kickoff workstream owner deadline estimate " \
        "contract proposal supplier warranty garage battery router cable printer monitor", words, " ")
    folder_count = split("Inbox Work/Clients Work/Projects Personal Reading Archive/2024 Archive/2025", folders, " ")
    for (n = 1; n <= count; n++) {
        file = dest "/" folders[n % folder_count + 1] "/" title_of(n) ".md"
        printf "# %s\n\n", title_of(n) > file
        paragraphs = 3 + next_number(6)
        for (p = 1; p <= paragraphs; p++) {
            if (p == 2) printf "## %s %s\n\n", word(), word() > file
            sentences = 2 + next_number(4)
            for (s = 1; s <= sentences; s++) {
                length_of = 6 + next_number(12)
                line = ""
                for (w = 1; w <= length_of; w++) line = line (w > 1 ? " " : "") word()
                printf "%s%s. ", toupper(substr(line, 1, 1)), substr(line, 2) > file
            }
            printf "\n\n" > file
            if (next_number(3) == 0) {
                printf "See [[%s]] and [[%s|the other one]].\n\n", \
                    title_of(next_number(count) + 1), title_of(next_number(count) + 1) > file
            }
            if (next_number(5) == 0) {
                printf "- [ ] %s %s\n- [x] %s %s\n\n", word(), word(), word(), word() > file
            }
        }
        close(file)
    }
}'

echo "many-notes: wrote $(find "$dest" -name '*.md' | wc -l | tr -d ' ') notes to $dest"
