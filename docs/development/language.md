# The language file

Everything a person reads in the app and in the terminal version is in one file, [`crates/core/lang/en-GB.toml`](../../crates/core/lang/en-GB.toml). The user asked for it on 27 December 2026: "Don't forget all text should be in the TOML language file" (the plan, decision 89).

To change what something says, change it there and build. Nothing else has to change, unless a test says the old words.

## What it looks like

A section for each part of the app, and in it a key for each text:

```toml
[menus]
open-recent = "Open Recent"

[folders]
new-notes-begin-from = "New notes begin from {name}"

[explore]
without-links = { one = "1 note without links", other = "{count} notes without links" }
```

- `{name}` is filled in. It can go anywhere in the text, and more than once. Braces that are meant to be seen are written twice, `{{` and `}}`.
- A text that goes by a number has the two forms, `one` and `other`. The number is `{count}`. Either form can leave it out.
- `[common]` has what is said in more than one place, so that a command has one name wherever it is offered.
- `[doing]` has what was being done when something failed. Each finishes "could not …".

## How the code says it

`crates/core/build.rs` reads the file as `core` is built and makes a function of each text, in a module for its section, with hyphens as underscores:

```rust
use russmd_core::lang; // `crate::lang` in core

lang::menus::open_recent()                 // &'static str, and can stand in a `const`
lang::folders::new_notes_begin_from(name)  // String
lang::explore::without_links(count)        // String, from a usize
```

- What goes in the braces is given **in the order of the alphabet**, and the number of a counted text is given before the rest. So a text can be reworded, with its parts in another order, and the code stays as it is.
- A text that is missing, or is given too much or too little, does not compile. An editor shows the words at each use, because they are the function's documentation.
- What the code does not use is left out of what is built, so the diagram editor on russ.md does not carry the app's text.
- Do not tell two things apart by what they say. Where it cannot be helped, compare with the function: `day == lang::common::today()`.

## Adding a text

1. Look for it first. If `[common]` or the part of the app you are in has it, use that.
2. Add a line to the section it belongs to. Name the key after the words, or after what it is for if the words are few or likely to change.
3. Use its function, in the app and in the terminal version both.
4. Write a sentence as one text. Do not put it together from pieces in the code, and do not add an "s" to a word there.

`cargo test -p russmd-core --test language` fails when the source has words in it that look like text of the interface, and when a line of the file is not used by anything. Words that nobody reads, such as the name of a font, go in its list `NOT_SAID`.

## What is not in it

- **What is written to the disk and read again.** The names of the folders and notes the app makes (Inbox, Daily, New Folder), headings such as `## Highlights`, and the words after `every:`. In another language they would no longer find what is there.
- **Documents.** The text inside the ready-made templates, the assistant's instructions and the note on making a theme. Each is in the module that writes it.
- **Names.** Fonts, programs and services, and keys such as `esc`.
- **What only a developer or an assistant reads.** Messages to standard error, the options of the app's own program, and the descriptions of the MCP server's tools.
- **The user's guide and the website,** which are in `docs/guide` and `site`.

There is one language. A second would need a way to choose between them while the app runs, which `build.rs` and `lang.rs` have room for: the uses of a text would stay as they are.
