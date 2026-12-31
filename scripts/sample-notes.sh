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

Sketched the capture panel on paper. One text box, nothing else. #design

## 11:40

Capture panel, first pass:

- [x] Global hotkey
- [x] Append to today's note
- [ ] Remember unsent text

## 14:32

Call with Sam: **budget approved**, start on the 6th. See [[Project kickoff]]. #work/clients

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

#work/projects #design
EOF2

note "Reading/Reading list.md" 1 0930 <<'EOF2'
---
tags: [reading]
---
# Reading list

Three books to get through before the end of January, and two that can wait.

- [ ] The Design of Everyday Things
- [ ] A Philosophy of Software Design
- [x] The Pragmatic Programmer
EOF2

note "Personal/Blog ideas.md" 4 1115 <<'EOF2'
# Blog ideas

First impressions of GPUI. Why notes should be plain files. A year of daily notes.

#writing #Design
EOF2

note "Personal/Home network.md" 7 2005 <<'EOF2'
# Home network

VLAN plan for the office, and what to do about the garage access point. Ticket #123 is the
switch. #home
EOF2

note "Work/Clients/Northwind.md" 9 1000 <<'EOF2'
---
status: active
tags:
  - work/clients
---
# Northwind

Renewal is due in March. Ask about the reporting add-on.
EOF2

# Tags (decision 31): what is a tag and what is not.
note "Reading/Tags tour.md" 0 1450 <<'EOF2'
---
tags: [sample]
---
# Tags tour

A tag is a hash and a name: #reading, or nested, #work/projects. In **bold** it is still
one: **#design**. In a task:

- [ ] Write the release notes #writing
- [x] Draw the chips #design

## Not tags

A heading's own marks, `#inline code`, a [#label](https://example.com/page#fragment),
[[Project kickoff#Workstreams]], a bare https://example.com/page#section, C# and F#m,
issue #123 and a #/slash. A colour as a tag is one: #fff; in code it is not: `#fff`.

```
#fenced is code
```
EOF2

note "Inbox/Call with Sam.md" 0 1100 <<'EOF2'
# Call with Sam

Budget approved. Start on the 6th. Next: [[Project kickoff#Workstreams|the three workstreams]].
EOF2

# Wiki links in every form (milestone 5): by file name, with shown text, to a heading,
# with a folder, to a daily note by its date, to a note that does not exist yet, and
# the places a link is only text. Two notes are called Ideas, in different folders.
note "Work/Ideas.md" 5 1010 <<'EOF2'
# Ideas

Work ideas. The other note of this name is [[Personal/Ideas]].
EOF2

note "Personal/Ideas.md" 6 1010 <<'EOF2'
# Ideas

Personal ideas. See also [[Blog ideas]] and [[Home network]].
EOF2

note "Reading/Links tour.md" 0 1445 <<EOF2
---
related: "[[Northwind]]"
---
# Links tour

A link by file name: [[Project kickoff]]. The same with other words: [[Project kickoff|the kickoff]].
To a heading: [[Project kickoff#Workstreams]]. Whatever its case: [[northwind]].

- With a folder, where two notes share a name: [[Work/Ideas]] and [[Personal/Ideas]]
- To a daily note by its date: [[$(day 1)]]
- To a note that is not there yet: [[Launch checklist]]
- [ ] A task with a link: [[Reading list]]

Not links: \`[[Project kickoff]]\` in code, and the one in the front matter above.

\`\`\`
[[Project kickoff]] in a code block
\`\`\`
EOF2

note "Inbox/Renew the domain.md" 2 0815 <<'EOF2'
Renew the russ.md domain before Friday
EOF2

note "Inbox/Garage door.md" 3 1930 <<'EOF2'
# Garage door

The remote needs a new battery, CR2032.
EOF2

# Everything the read view draws, in one note (milestone 3). It is the newest note, so
# it is the one a fresh launch opens.
note "Reading/Read view tour.md" 0 1500 <<'EOF2'
# Read view tour

One note with everything the read view draws. Text can be **strong**, *emphasised*, ~~struck through~~ or `inline code`, and a line can hold a [web link](https://example.com/notes), a [link to another note](../Work/Projects/Project%20kickoff.md), a [link to a note that is not there](Missing.md) and an address such as <mailto:sam@example.com>.

## Tasks

- [x] Book the room for Thursday
- [ ] Send the agenda to **Sam**
- [x] A done task that runs on long enough to wrap onto a second line of the column, so the line through it can be seen on both
- [ ] A task with tasks under it
  - [x] The first of them
  - [ ] The second of them

## Lists

- Capture: the panel and the hotkey
- Reading: the rendered view
  - Tables and code
  - Diagrams
    - In theme colours
- Sync: staying out of the way of iCloud

1. Open the note
2. Press ⌘E
3. Read it

## A quotation

> Notes are plain files in a folder you choose.
> Nothing else is written there.
>
> — the plan, section 2

## A table

| Milestone | Size | What it brings |
|-----------|:----:|----------------|
| Writing | L | Editing, autosave, organising, spelling |
| Reading | M | This view |
| Capture | M | The panel and the hotkey |

## Code

```rust
/// Where today's note lives.
fn today(vault: &Path) -> PathBuf {
    let name = format!("{}.md", date());
    vault.join("Daily").join(name)
}
```

```python
def word_count(path: str) -> int:
    """Count the words in a note."""
    with open(path, encoding="utf-8") as note:
        return sum(len(line.split()) for line in note)
```

```json
{ "theme": "pro-light", "glass": 70, "spelling": true }
```

```bash
scripts/sample-notes.sh && cargo run -- --notes target/sample-notes
```

```
A block with no language named
is shown as it is written.
```

## Images

A picture from the `assets` folder:

![A sketch of the window](../assets/sketch.png)

A vector picture:

![The mark](../assets/mark.svg)

A picture that is not there, and one on the web, which is not fetched:

![A missing picture](../assets/not-there.png)

![A picture on the web](https://example.com/picture.png)

### A third-level heading

A rule follows, then a footnote.[^1]

---

## A diagram

```mermaid
flowchart LR
    edit["Edit"] -- "⌘E" --> read["Read"]
    read -- "⌘E" --> edit
```

[^1]: Footnotes are collected at the end of the note.
EOF2

# The sample picture: 480 by 240, drawn for this script.
base64 --decode > "$dest/assets/sketch.png" <<'EOF2'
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
AElFTkSuQmCC
EOF2

cat > "$dest/assets/mark.svg" <<'EOF2'
<svg xmlns="http://www.w3.org/2000/svg" width="160" height="64" viewBox="0 0 160 64">
  <rect x="1" y="1" width="158" height="62" rx="12" fill="#ece4d8" stroke="#a0968a"/>
  <rect x="14" y="12" width="60" height="40" rx="6" fill="#fcfbf8"/>
  <path d="M22 24h44M22 32h36M22 40h28" stroke="#26221e" stroke-width="2" stroke-linecap="round"/>
  <circle cx="118" cy="32" r="14" fill="#2f5aa8"/>
</svg>
EOF2

# One of everything, for looking at an export (milestone 6): common markdown, code in
# several languages, images and diagrams.
note "Reading/Kitchen sink.md" 0 1505 <<'EOF2'
---
tags: [sample, export]
author: Sam Okafor
checked: 2026-12-19
views:
  - Read
  - Inline
---

# Kitchen sink

One of everything a note can hold, for checking how it reads and how it exports. This
paragraph has **strong text**, *emphasis*, ***both at once***, ~~struck text~~, `inline
code`, a [link to the web](https://example.com/guide), a bare address
<https://example.com>, a [[Reading list]] wiki link and a footnote.[^first] Press
<kbd>⌘</kbd><kbd>E</kbd> to switch views.

## Headings

### A third-level heading

#### A fourth-level heading

Text under the smallest heading, to show the spacing above and below it.

## Lists

- A plain item
- An item with children
  - A child item
  - Another, with a grandchild
    - As deep as lists go here
- A last item, long enough to wrap on to a second line so that the hanging indent of a
  wrapped list item can be seen in the page

1. First, read the note
2. Then export it
3. Then look at the result

### Tasks

- [x] Write the kitchen sink note
- [x] Export it as a web page
- [ ] Export it as a PDF
- [ ] Read both through

## Quotes

> A note is a file in a folder you chose. Nothing else is needed to read it.
>
> A second paragraph in the same quote, with `code` and a [link](https://example.com).

## Callouts

> [!NOTE]
> Useful to know, even when only skimming. It can hold **strong text**, `code` and a
> [link](https://example.com).

> [!TIP]
> A better way to do something:
>
> - Press `⌘K` for any command
> - Press `⌘J` for today :sparkles:

> [!IMPORTANT]
> What has to be known to get this done.

> [!WARNING]
> What needs attention now to avoid a problem.

> [!CAUTION]
> What could go wrong if this is done.

## Emoji

Shipped :tada: and on its way :rocket:, with a :+1: from everyone. A time such as 10:30:45
and code such as `:tada:` stay as they are.

## A table

| Item | Kind | Size | Kept |
|:-----|:----:|-----:|------|
| `sketch.png` | PNG | 1.5 KB | Yes |
| `mark.svg` | SVG | 0.4 KB | Yes |
| A longer name to wrap | Text | 12 KB | **No** |

---

## Code

Rust:

```rust
use std::collections::HashMap;

/// Counts the words in a note.
fn word_count(text: &str) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for word in text.split_whitespace() {
        *counts.entry(word.to_lowercase()).or_insert(0) += 1;
    }
    counts
}
```

Python:

```python
from pathlib import Path

def titles(folder: str) -> list[str]:
    """The first line of every note in a folder."""
    return [p.read_text().splitlines()[0] for p in Path(folder).glob("*.md")]
```

TypeScript:

```typescript
interface Note {
  title: string;
  modified: Date;
}

const newest = (notes: Note[]): Note | undefined =>
  [...notes].sort((a, b) => b.modified.getTime() - a.modified.getTime())[0];
```

Shell:

```bash
#!/bin/sh
for note in "$HOME"/Notes/*.md; do
    echo "$(head -n 1 "$note") ($(wc -w < "$note") words)"
done
```

SQL:

```sql
SELECT folder, COUNT(*) AS notes
FROM note
WHERE modified > '2026-12-01'
GROUP BY folder
ORDER BY notes DESC;
```

YAML:

```yaml
theme: pro-light
accent: ink-blue
export_in_current_theme: false
```

A block with no language, and a line longer than the page is wide, to show wrapping:

```
plain text in a code block: nothing here is coloured, and this line goes on and on past the edge of the measure to show what happens to a long line
```

## Images

A PNG from `assets/`:

![A sketch of a window with a sidebar](../assets/sketch.png)

An SVG, with a title:

![The sample mark](../assets/mark.svg "The sample mark")

An image that is not there, and one on the web, which is never fetched:

![A missing picture](../assets/not-there.png)

![A picture on the web](https://example.com/picture.png)

## Diagrams

A flowchart:

```mermaid
flowchart LR
    paste["Paste or drop"] --> assets["assets/"]
    url["Add by address"] --> fetch["Fetch once"] --> assets
    assets --> link["Markdown link in the note"]
    link --> read["Read view"]
    link --> export["HTML and PDF export"]
```

A sequence diagram:

```mermaid
sequenceDiagram
    participant U as User
    participant A as App
    participant W as Web view
    U->>A: Export as PDF
    A->>A: Write the note as a web page
    A->>W: Load the page
    W-->>A: Printed to a file
    A-->>U: Show in Finder
```

A state diagram:

```mermaid
stateDiagram-v2
    [*] --> Editing
    Editing --> Reading: ⌘E
    Reading --> Editing: ⌘E
    Editing --> Saved: pause
    Saved --> Editing: typing
```

A pie chart:

```mermaid
pie title Notes by folder
    "Work" : 12
    "Personal" : 7
    "Reading" : 5
    "Inbox" : 3
```

A class diagram:

```mermaid
classDiagram
    class Note {
        +String title
        +Path file
        +export() Page
    }
    class Page {
        +String html
        +int diagrams
    }
    Note --> Page : becomes
```

A diagram that does not parse, to show what an export does with it:

```mermaid
flowchart LR
    a --> 
    --> b[
```

## The end

A closing paragraph after everything else, with one more footnote.[^second]

[^first]: Footnotes are gathered at the end of the page, in the order they are cited.
[^second]: The second footnote, with a [link](https://example.com/footnote) in it.
EOF2

# Several kinds of Mermaid diagram, and one that does not parse.
note "Work/Projects/Diagrams.md" 0 1455 <<'EOF2'
# Diagrams

Each fenced block marked `mermaid` is drawn in the read view, in the theme's colours.

## Flowchart

```mermaid
flowchart TD
    change["A file changes on disk"] --> open{"Is it the open note?"}
    open -- No --> refresh["Update the sidebar and note list"]
    open -- Yes --> dirty{"Unsaved edits in the app?"}
    dirty -- No --> reload["Reload in place, keep the cursor"]
    dirty -. Yes .-> conflict["Keep the version on disk<br/>Save a conflict copy"]
```

## Sequence

```mermaid
sequenceDiagram
    actor User
    participant A as Assistant
    participant S as russmd-mcp
    participant F as Notes folder
    User->>A: What did I agree with Sam?
    A->>S: search_notes
    S->>F: read
    S-->>A: matching lines, with paths
    A-->>User: The answer, naming the note
    Note over S,F: Atomic writes only
```

## Class

```mermaid
classDiagram
    class Vault {
        +PathBuf root
        +scan() Vec~Note~
        +watch()
    }
    class Note {
        +String title
        +PathBuf path
        +rename()
    }
    Vault "1" --> "*" Note : holds
```

## State

```mermaid
stateDiagram-v2
    [*] --> Clean
    Clean --> Dirty : edit
    Dirty --> Saving : pause in typing
    Saving --> Clean : written
    Dirty --> Conflict : changed on disk
    Conflict --> Clean : conflict copy saved
```

## Entities

```mermaid
erDiagram
    FOLDER ||--o{ NOTE : contains
    NOTE ||--o{ TASK : has
    NOTE {
        string title
        string path
        date modified
    }
    TASK {
        string text
        bool done
    }
```

## Gantt

```mermaid
gantt
    title Milestones
    dateFormat YYYY-MM-DD
    section Daily notes
    Folder and shell :done, m1, 2027-01-04, 14d
    Writing          :done, m2, after m1, 21d
    Reading          :active, m3, after m2, 14d
    section Complete
    Search and links :m5, after m3, 14d
    AI access        :crit, m7, after m5, 14d
```

## Pie

```mermaid
pie title Notes by folder
    "Daily" : 60
    "Projects" : 25
    "Inbox" : 15
```

## A diagram that does not parse

```mermaid
flowchart TD
    start["Start here" --> finish
    finish --> start
```

Text after the broken diagram still reads.
EOF2

# A long note, to see that a big file opens and scrolls: 400 paragraphs, with a heading,
# tasks and code every twenty and a diagram every hundred.
{
    echo "# Long note"
    echo
    i=1
    while [ $i -le 400 ]; do
        echo "Paragraph $i. The quick brown fox jumps over the lazy dog, and then does it again to be sure it was not a fluke the first time."
        echo
        if [ $((i % 20)) -eq 0 ]; then
            echo "## Section $((i / 20))"
            echo
            echo "- [x] Read as far as paragraph $i"
            echo "- [ ] Read the next twenty"
            echo
            echo '```rust'
            echo "const PARAGRAPH: usize = $i;"
            echo '```'
            echo
        fi
        if [ $((i % 100)) -eq 0 ]; then
            echo '```mermaid'
            echo 'flowchart LR'
            echo "    a[\"Paragraph $((i - 99))\"] --> b[\"Paragraph $i\"]"
            echo '```'
            echo
        fi
        i=$((i + 1))
    done
} > "$dest/Work/Long note.md"
touch -t "$(date -v-12d +%Y%m%d)0900" "$dest/Work/Long note.md"

echo "sample-notes: wrote $(find "$dest" -name '*.md' | wc -l | tr -d ' ') notes to $dest"
