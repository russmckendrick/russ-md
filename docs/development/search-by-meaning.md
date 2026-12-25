# Search by meaning

What it would take for Russ.MD to find a note about "holiday plans" when asked about "the trip in June". Asked for by the user on 25 December 2026 as something to be written up and not built. Nothing here is decided. The recommendation is at the end.

## What it is

The search today looks for the words that were typed, in titles and text, and ranks what it finds (section 3.8 of the [plan](plan.md)). Search by meaning turns each passage of a note into a list of a few hundred numbers with an embedding model, does the same to the question, and compares them. Passages about the same thing come out close together whatever words they use.

It would add to the word search and not replace it. A name, a reference number or an exact phrase is found better by its words.

```mermaid
flowchart LR
    note["A note is saved"] --> parts["Cut at its headings"]
    parts --> model["Embedding model<br/>on this Mac"]
    model --> store["Numbers, in the app's caches"]
    ask["What was typed"] --> words["Word search, as now"]
    ask --> model2["The same model"]
    model2 --> near["Nearest passages"]
    store --> near
    words --> both["One ranked list"]
    near --> both
```

## Who would use it

- **AI assistants**, through `search_notes`. They ask in their own words, which are seldom the note's. This is where it would help most. An assistant can also try several searches by itself, which hides much of the need.
- **A person** in the search panel, when they remember what a note was about and not what it said.
- **Related notes** in the info panel, which would be new.

## The models

Sizes and licences are from the models' pages on Hugging Face, read on 25 December 2026.

| Model | Licence | File | Languages | Notes |
|-------|---------|------|-----------|-------|
| macOS: `NLEmbedding` | Part of macOS | None | English alone on this Mac | Nothing to bundle or download |
| macOS: `NLContextualEmbedding` | Part of macOS | None in the app; macOS fetches it | 20 with one model | Gives a vector for each word piece, to be averaged |
| `potion-base-8M` | MIT | 30 MB | English | A table of word vectors: no neural network to run |
| `all-MiniLM-L6-v2` | Apache-2.0 | 91 MB, or 23 MB in 8-bit | English | Old, small and well understood |
| `bge-small-en-v1.5` | MIT | 134 MB | English | |
| `multilingual-e5-small` | MIT | 471 MB | Many | |
| `potion-multilingual-128M` | MIT | 512 MB | Many | A table of word vectors |
| `embeddinggemma-300m` | Gemma's own terms | 1,212 MB | Many | Not a permissive licence, so ruled out |

For comparison, the maths fonts added on the same day are about half a megabyte.

### What macOS has already

Both of Apple's were tried on this Mac with six short notes and six questions that share no words with them, such as "heating repair" for a note about a boiler and a plumber. This is far too small to be a measure of quality. It is enough to say whether either is good enough to use without looking further.

| | Right note first | Time for a passage |
|---|---|---|
| `NLEmbedding`, English sentences | 1 of 6 | 4.8 ms |
| `NLContextualEmbedding`, averaged | 3 of 6 | 7.4 ms |

With the second, the scores of the right note and a wrong one were often within two hundredths of each other, so there is no score below which the app could say that nothing was found. "Bread recipe" found neither the baking note first nor second with either. They cost nothing to ship and are not good enough.

The other models have not been tried. That needs them downloaded.

## Running a model

- **A word-vector table** (`potion`) needs a tokeniser and a lookup, a few hundred lines or the MIT `model2vec` crate. It would take microseconds for a passage.
- **A small neural network** (MiniLM, `bge-small`) needs something to run it: `candle`, in Rust, or ONNX Runtime through `ort`, which is a C++ library to build, sign and notarise with the app. `candle` fits the way the app is built better.
- `core` must stay free of Tokio, and `crates/web` must not get any of it. It would be a feature that is off there, as drawing maths is.

## Size and time

With 384 numbers to a passage and one byte for each, a passage takes 384 bytes. A folder of 2,000 notes with five passages each is about 4 MB. Comparing a question with 10,000 passages one after another takes a few milliseconds, so no vector database is needed.

The first reading of such a folder at 5 ms a passage would be under a minute in the background. After that, only what changed is read again, as the index does now. The numbers can always be made again, so they belong in `~/Library/Caches/Russ.MD/`, never in the notes folder.

## Privacy

- **Everything stays on the Mac.** A service on the web would be sent every note, and is ruled out.
- **The numbers are the notes in another form.** Something of a passage can be recovered from them. They would be kept as carefully as the text the app holds, and deleted when the feature is turned off or the notes folder is changed.
- **Private folders** must be left out for assistants at the point of search, by path, on every call, as `search_notes` does now (section 3.10 of the plan). A passage from one must not affect what an assistant is told, not even as "one more result".
- **Notes in iCloud** that are not on the Mac are not fetched to be read.
- **A model that is downloaded** is a request to a server that says somebody uses the app. It would happen only when the user turns the feature on, from the app's own GitHub release, checked against a checksum as an update is.

## The options

| | What it means | For | Against |
|---|---|---|---|
| A. Do nothing yet | Keep the word search | Nothing to carry; assistants already search several ways | The gap stays |
| B. Bundle a word-vector table | `potion-base-8M` in the app | Works at once, offline, for everybody; very fast | 30 MB more to download with every update; English only; the weakest kind of model |
| C. Offer a small network as a download | A switch in Settings that fetches `all-MiniLM-L6-v2` or `bge-small` once | Nothing for those who do not want it | A download to host and check; code to run it; English only |
| D. Offer a multilingual one | The same with `multilingual-e5-small` | Notes in any language | Half a gigabyte |

## Recommendation

**A for now, with a test that would decide between B and C.**

1. Make a test from sample notes: about 200, with 50 questions and the note each should find. Run the word search on it first. If that finds most of them in its first five, stop there.
2. Improve the word search with what the test shows. Matching "invoices" to "invoice" and allowing for a slip in typing may be worth more than any model, and cost nothing to download. (Built on 25 December 2026, decision 65 of the plan. A set of 24 searches that found nothing before, for other forms of a word and for slips, now finds the right note first each time. Those were picked because they failed, so they say nothing about how often a real search does, and none is about meaning: the test in step 1 is still to be made.)
3. Try `potion-base-8M` and `all-MiniLM-L6-v2` on the same test, mixed with the word search. Build B or C only if one finds clearly more.
4. If it is built, start with `search_notes` for assistants, where a wrong extra result does least harm, and then the search panel.

To begin, the user would have to agree to the two models being downloaded to this Mac for the test, 121 MB together.
