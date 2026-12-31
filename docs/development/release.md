# Russ.MD — building, signing and releasing the app

How `Russ.MD.app` is put together, checked and signed, as far as that has been built. It was written on 20 December 2026 with the first bundle, the part of milestone 8 that [`milestones-8-and-9.md`](milestones-8-and-9.md) calls 8b. [The plan](plan.md) is the authority for what the app does; this page is the working reference for the scripts in `scripts/`, the files in `packaging/` and the three workflows in `.github/workflows/`.

What exists: a bundle that assembles and runs on this Mac, a workflow started by hand that hands back a signed and notarised disk image, and a release workflow that a version tag starts. The format check, clippy and the tests run on this Mac before each push, and not on GitHub: a workflow that ran them on every push was removed on 20 December 2026 at the user's word (section 4). The first release, 0.0.1, is prepared up to its tag: the version is set, its notes are written, and the bundle carries the licence notices of every crate it is built from (sections 1 and 8). What does not exist yet: an update notice. Nothing here creates a tag; pushing one is the release.

**The signed build works.** The user added the six secrets on 20 December 2026, and run 50609011901 built the app, signed it with the Developer ID certificate, had Apple notarise the app and then the disk image, stapled both, and passed every check, on the runner and again on this Mac (section 10). It took three tries to get the secrets right, and the workflow now tries them in about a minute before building, so that a wrong one costs a minute and not a quarter of an hour.

**The release workflow has not run.** It runs only when a version tag is pushed, and none has been. Section 8 describes it, and the steps before 0.0.1 is released.

## 1. The bundle

GPUI has no bundler and GPUI Kit's packaging guide builds the bundle by hand, so `scripts/bundle.sh` does the same with tools that are part of macOS. No bundling tool was added.

```
Russ.MD.app/
└── Contents/
    ├── Info.plist            from packaging/Info.plist, with the version written in
    ├── MacOS/
    │   ├── russmd            the app
    │   ├── russmd-mcp        the MCP server, signed on its own first
    │   └── russmd-cli        the command, signed on its own too
    ├── PlugIns/
    │   └── Share.appex/      Russ.MD in the Share menu of other apps: a bundle of its own, signed on its own
    │       └── Contents/
    │           ├── Info.plist           from packaging/Share-Info.plist, with the version written in
    │           ├── MacOS/russmd-share   its program
    │           └── Resources/
    │               ├── Icon.png         the app's icon at 64 pixels, for the top of its box
    │               └── SharePage.js     what Safari runs in the page that is shared, to learn its title
    ├── Resources/
    │   ├── AppIcon.icns      from packaging/AppIcon.icns
    │   ├── completions/      the command's completions for zsh, bash and fish, which it writes itself
    │   └── THIRD-PARTY-NOTICES.txt   the licence notices, written by scripts/notices.py
    └── _CodeSignature/       written by codesign
```

- **Where the MCP server is.** `russmd-mcp` sits beside `russmd` in `Contents/MacOS`, because that is where the app looks for it: `core::clients::Server::beside` takes the folder of the running program. Connect in Settings → AI access writes that full path into a client's configuration. If the app is moved afterwards the pane says the client is set up to start another copy and offers Repair, which rewrites the path. Both were seen with a bundle moved from one folder under `target/` to another (the plan, the milestone 8b note).
- **The command** is `russmd-cli` in the bundle, since the app's program is `russmd`. The cask links it as `russmd`, with its completions (the plan, section 3.30). The link goes on working when the app updates itself, because the new copy is put at the same path.
- **The Share extension** is `Share.appex`, with `russmd-share` from `crates/share` in it (the plan, section 3.17). It is Rust like the rest and needs no Xcode. macOS finds it when the app is opened for the first time, and leaves it off until the user turns it on. Its identifier is `md.russ.RussMD.Share`: it has to begin with the app's, and must not change, because macOS keeps under it whether it is on.
- **The bundle identifier is `md.russ.RussMD`** (decision 9). It must not change once the app is in use. macOS files what a person has granted the app under it: access to Documents, Desktop and the other protected folders, the entry in Login Items, and the app's saved state and preferences. An app that comes back under another identifier is a stranger to all of them.
- **The version** is the workspace's, from the root `Cargo.toml`, written over `CFBundleShortVersionString` and `CFBundleVersion` as the bundle is assembled, and `russmd-mcp --version` gives the same. It is 0.0.1, the first release's, which the user chose on 20 December 2026 ("lets roll our first 0.0.1 release"); `packaging/Info.plist` says the same so as not to mislead. `CFBundleVersion` is the version too, with no build number of its own: Homebrew compares the cask's version, the app has no updater that would read a build number, and each release has a version of its own.
- **The licence notices.** `Contents/Resources/THIRD-PARTY-NOTICES.txt` gives, for each of the 602 crates the four programs are built from, its version, its licence, where its source is and the licence files it is published with, and names first the four crates under the Mozilla Public License 2.0 with where their source can be had, as that licence asks (decision 19 of the plan). `scripts/notices.py` writes it from the locked dependencies each time the bundle is made, so it cannot fall behind `Cargo.lock`, and stops the bundle if a crate is under a licence that is not on its list of permissive ones. A crate published without a licence file is given the standard text of the licence its manifest names: MIT, with its authors as the holders, or Apache-2.0 from `packaging/licences/`. A crate with neither a file nor one of those two stops it, for a person to look at.
- **Apple silicon only.** The programs are built for `arm64` and the scripts refuse anything else. A universal build was dropped on 22 December 2026 (decision 44 in the plan).
- **macOS 15 or later** (`LSMinimumSystemVersion`), which is what GPUI Kit asks for. The programs themselves are built for macOS 11 and later, Rust's default; the bundle is the stricter of the two.
- **What the app opens.** `CFBundleDocumentTypes` offers it for markdown files with the rank `Alternate`, so that installing it does not change which app opens them; `UTImportedTypeDeclarations` says what a markdown file is on a Mac where nothing else has; and `CFBundleURLTypes` gives it `russmd://` addresses (the plan, section 3.17).
- **No App Transport Security exception.** Whether the app may fetch an image over plain `http` is the user's question and is open (the plan, section 7). Until it is answered nothing lets plain `http` through, and `scripts/verify.sh` fails a bundle whose `Info.plist` has an exception.
- **Six usage descriptions**, for the Desktop, Documents and Downloads folders, a sync service's folder, network volumes and removable volumes. macOS shows the matching one the first time the app reads a notes folder in such a place. Their wording has not been seen in a real prompt: that takes the signed app and a notes folder in one of those places.
- **Not sandboxed.** The App Sandbox is for the Mac App Store. The app reads a notes folder anywhere the user chooses, and Connect writes other programs' configuration files, neither of which fits inside it.

### The scripts

Each runs on this Mac with the Command Line Tools alone, whose Python runs `scripts/notices.py`, and writes only under `target/`. None installs anything. The one exception is `scripts/vendor.sh`, which writes only under `vendor/`, as the user asked on 20 December 2026.

| Script | What it does | What it uses |
|--------|--------------|--------------|
| `scripts/bundle.sh` | Writes the licence notices, builds the four programs in release mode, or takes built ones with `--bin-dir`, assembles the bundle and signs it: ad hoc by default, with a Developer ID given `--identity` | `cargo`, `python3`, `plutil`, `codesign`, `file` |
| `scripts/notices.py` | Writes the third-party licence notices from `cargo metadata`, under `target/` | `cargo`, `python3` and its standard library |
| `scripts/dmg.sh` | Packs the bundle in a compressed disk image with a link to the Applications folder, and writes its SHA-256 checksum beside it | `hdiutil`, `ditto`, `shasum`, `codesign` |
| `scripts/verify.sh` | Checks a bundle or a disk image; with `--notarised`, that it is signed with a Developer ID, notarised and stapled | `codesign`, `spctl`, `stapler`, `hdiutil`, `plutil`, `lipo`, `otool`, `shasum` |
| `scripts/notarise.sh` | Sends one file to Apple's notary service, waits, and prints the service's log | `notarytool` |
| `scripts/make-icon.sh` | Makes `packaging/AppIcon.icns` from the artwork | `sips`, `iconutil` |
| `scripts/vendor.sh` | Puts a patched crate in `vendor/`: the published crate, from Cargo's download cache or crates.io, with its patches from `patches/<crate>/` applied. It stops if a patch does not apply ([vendor/README.md](../../vendor/README.md)) | `tar`, `git`; for a download `curl`, `shasum`, `python3` |

`scripts/bundle.sh` and `scripts/dmg.sh` refuse an output folder outside `target/`, so that a slip cannot put a bundle in `/Applications`.

An image is named as the app's only when it is signed. `scripts/dmg.sh` without `--identity` writes `Russ.MD-<version>-arm64-UNSIGNED.dmg` on a volume called "Russ.MD UNSIGNED"; with one it writes `Russ.MD-<version>-arm64.dmg`. `scripts/verify.sh` fails an unsigned image that does not say so in its name.

### Trying it on this Mac

```sh
scripts/bundle.sh                    # release build, then target/bundle/Russ.MD.app, signed ad hoc
scripts/verify.sh                    # checks it
scripts/dmg.sh                       # target/bundle/Russ.MD-0.0.1-arm64-UNSIGNED.dmg and its checksum
scripts/verify.sh target/bundle/Russ.MD-0.0.1-arm64-UNSIGNED.dmg
```

To run the app from the bundle without touching real notes or real client configuration, give it the same options as any development run (`AGENTS.md`). A release build behaves as the installed app does, so the options matter:

```sh
scripts/sample-notes.sh
target/bundle/Russ.MD.app/Contents/MacOS/russmd --notes target/sample-notes \
    --data-dir target/dev-data --clients-home target/dev-home --no-hotkeys
```

An ad hoc signature is good for the Mac that made it and nowhere else. Opening the bundle from the Finder runs it as the installed app, against the real settings: do that only with the signed app, when it is meant.

### What `scripts/verify.sh` checks

First, whatever it is given: that `Cargo.lock` builds `gpui-base`, and the `accesskit_macos` that GPUI's macOS platform uses, from the patched copies in `vendor/` and not from crates.io; and that each copy holds its patches, which it finds by undoing them, last first, on a temporary copy. Cargo takes a crate from crates.io with only a warning when the lock file asks for a version that `vendor/` does not have, so without these a build could lose the patches without failing ([vendor/README.md](../../vendor/README.md)). The same lock-file check runs with `cargo test`. The workflows on GitHub build from the checkout, which holds `vendor/`, so they fetch nothing more for it.

Then, always: `Info.plist` is a property list with the right identifier, program and package type, a version, an icon that is in the bundle, the entry in the Services menu and no App Transport Security exception; the Share extension's own `Info.plist` has the app's version, the right identifier, and the class that macOS starts it by; the licence notices and the command's shell completions are in the bundle; the four programs are there, built for Apple silicon alone, use only libraries that are part of macOS, and ask for no newer macOS than the bundle says; the app's signature verifies with everything inside it (`codesign --verify --deep --strict`), and the server's, the command's and the extension's verify on their own; each has its own identifier (`md.russ.RussMD`, `md.russ.RussMD.mcp`, `md.russ.RussMD.cli`, `md.russ.RussMD.Share`) and the hardened runtime; none has an entitlement but the extension, which has the sandbox and nothing else; the app's program starts and prints its usage; the server gives the bundle's version, and answers a client's first message from inside the bundle; and the command gives the version too, and reads an empty notes folder through a link, as Homebrew has it.

With `--notarised`, also: both are signed with a Developer ID Application certificate, by the same team, with a secure timestamp; a ticket is stapled to the app (`stapler validate`); Gatekeeper accepts it (`spctl -a -t execute`); and Apple confirms it has notarised the app, and the server, the command and the extension on their own (`codesign --verify -R=notarized --check-notarization`), which needs the network.

Given a disk image it checks the image first (intact, its checksum, its signature or its UNSIGNED name, and with `--notarised` its ticket and Gatekeeper's answer), then opens it read-only without showing it in the Finder and runs all of the above on the app inside, which is the copy a person receives.

On this Mac it passes the ad hoc bundle on 28 checks and the unsigned image on those and four of its own; it was 24 until the licence notices were added with 0.0.1, and 25 until the three checks of the patched crates were added on 20 December 2026. With an unpatched lock file and an unpatched copy of `gpui-base`, in a scratch copy of the repository, it failed those two checks and passed the rest. With `--notarised` it fails the bundle on the ten checks that should fail and the image on those and six of its own, and on no other.

## 2. The icon

`packaging/AppIcon.icns` is committed. `scripts/make-icon.sh` made it from `assets/brand/icon/icon-default.svg`: `sips` draws the SVG at the ten sizes of an icon set, from 16 to 1024 pixels, and `iconutil` packs them into one file. Both are part of macOS and need no Xcode. It is run again only when the artwork changes.

While the app runs it puts a drawing of its own in the Dock in place of that icon: the notebook in the accent chosen in Settings, light or dark (`crates/app/src/dock_icon.rs`, design section 14.3). Those drawings are compiled into the program from `assets/brand/icon/accents/`, so the bundle, its icon and its signature are not changed by it, and the Finder and Launchpad always show the graphite notebook.

That file is the icon for macOS before 26, and what later versions show for an app with nothing newer. It carries the stand-in shadow that the artwork has, and it is one appearance: it does not change in dark mode, and macOS makes no clear or tinted version of it.

**The Icon Composer file is not made, and was dropped on 22 December 2026** (decision 44 in the plan), so the app keeps its `.icns`. What was found about it stays here in case it is taken up again. The layered icon macOS 26 and later can show, with dark, clear and tinted appearances, is an Icon Composer document (`.icon`), built from the layers in `assets/brand/icon/layers/`. It is authored by hand in the Icon Composer app, which has no documented command line. That could not be done in this part and is left; `assets/brand/icon/README.md` lists what is ready for it. Icon Composer is a separate download from Apple that asks for macOS 26.4 or later and does not need Xcode, so it can be installed on this Mac.

**The runner's Xcode can compile one.** This was asked once, by a step in the unsigned proof run that has since been taken out of the workflow. Xcode 26.6 on the `macos-26` runner has Icon Composer inside it, at `Xcode.app/Contents/Applications/Icon Composer.app`, with a command line tool of its own called `ictool`. Its `actool` compiled an icon written by hand for the question, an `icon.json` and one SVG layer taken from the project's artwork, and gave no warning:

```sh
xcrun actool Probe.icon --compile <folder> --app-icon Probe --platform macosx --target-device mac \
    --minimum-deployment-target 15.0 --output-partial-info-plist <file>
```

It wrote an `Assets.car`, which is what macOS 26 and later read the layered icon from, and an `.icns` for earlier versions, and named the two `Info.plist` keys to set, `CFBundleIconName` and `CFBundleIconFile`. What it drew was not looked at, and the `icon.json` was a guess at the format that `actool` accepted, so this shows that the compiling can be done on the runner and says nothing about how an icon will look. `actool` is part of Xcode and is not on this Mac. So once there is an Icon Composer file, the signed build can compile it on the runner and put `Assets.car` in `Contents/Resources`, and a bundle assembled on this Mac will go on using the committed `.icns`. That step is not written, because there is no file to compile yet.

## 3. Signing

`scripts/bundle.sh` signs from the inside out: `russmd-mcp` first, with the identifier `md.russ.RussMD.mcp`, then `russmd-cli`, with `md.russ.RussMD.cli`, then the Share extension, with the one entitlement it needs, and then the bundle, whose signature is that of its main program `russmd` and seals `Info.plist` and the icon. `--deep` is not used for signing; it is used only to verify. Every program gets the hardened runtime, and with a Developer ID a secure timestamp from Apple. Notarisation requires all three: a Developer ID signature, the hardened runtime and the timestamp.

### Entitlements: none, but for the Share extension

**The extension** has `app-sandbox`, from `packaging/Share.entitlements`. macOS refuses one that is not sandboxed, with "plug-ins must be sandboxed" in its log ([spike 7](spikes.md#spike-7-shortcuts-and-the-share-menu)). It is given nothing else, so it cannot reach the notes, any other file or the network, and hands what is shared to the app. `scripts/verify.sh` fails a bundle in which it has more, or in which any other program has one at all.

**The app.** The hardened runtime takes away a short list of abilities unless an entitlement gives one back. The app was read for each, and needs none. An ad hoc bundle with the hardened runtime and no entitlements was run on this Mac: the window drew, notes opened and saved, the read view and its diagrams drew, Settings opened, and Connect and Repair wrote a stand-in client configuration.

| Entitlement | What it allows | Why the app does not need it |
|-------------|----------------|------------------------------|
| `cs.allow-jit`, `cs.allow-unsigned-executable-memory` | Making machine code at run time | The app makes none. GPUI compiles its Metal shaders at start-up (`runtime_shaders`), which is done by Metal's own compiler service and not in the app's memory. The web view that draws a PDF export runs its JavaScript engine in WebKit's own processes |
| `cs.disable-library-validation` | Loading libraries signed by someone else | Everything is linked into the programs. `scripts/verify.sh` fails a build that uses a library from outside macOS, and nothing is loaded by name at run time |
| `cs.allow-dyld-environment-variables`, `cs.disable-executable-page-protection` | Debugging aids | Not wanted in a shipped app |
| `cs.debugger`, `get-task-allow` | Debugging, and being debugged | Notarisation refuses an app with `get-task-allow` |
| `automation.apple-events` | Sending Apple events to other apps | The app sends none. It opens links and reveals files through the system's own calls, which are not Apple events |
| `device.camera`, `device.audio-input`, `personal-information.*` | Camera, microphone, contacts, calendars, photos, location | The app uses none of them |

What the app does do needs permission of another kind or none: reading a notes folder in Documents, Desktop, Downloads or a sync service's folder is asked of the user by macOS, with the usage descriptions in `Info.plist`; the system-wide shortcuts, the menu bar icon, the spelling checker, fetching an image, starting the `claude` command for Connect and registering to open at login need no entitlement outside the sandbox.

If a later feature needs one, it goes in a file under `packaging/` with its reason beside it, `scripts/bundle.sh` passes it to `codesign`, and `scripts/verify.sh` is changed to expect it, as was done for the extension.

## 4. The checks: on this Mac, not on GitHub

The format check, clippy with warnings as errors and the tests are run on this Mac before a commit is pushed, as `AGENTS.md` says:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

No workflow runs them, and no workflow starts on a push to a branch or on a pull request.

**The checks workflow, for the record.** From 20 December 2026 until later that day, `.github/workflows/checks.yml`, named "Checks", ran the same three on GitHub. A format job on `ubuntu-latest` ran `cargo fmt --all --check`, and when it passed a job on `macos-26` ran clippy, built the tests, kept what it had built in GitHub's `actions/cache`, and ran the tests. It started on every push to `main` that touched code and on pull requests, ignored pushes that touched only documents, packaging, scripts or the other two workflows, and was cancelled by a newer push. Clippy and the tests stayed on macOS because `crates/app` builds only there and `crates/core` compiles part of its code only on a Mac. From nothing the macOS job took about seven minutes; from its saved build, between 1 min 9 s and 1 min 21 s. Thirteen checks runs were made in all, ten passed and three cancelled, using about 38 macOS minutes; section 9 has those this part saw, and the saved cache on GitHub is left to expire.

**Why it was removed.** With two sessions pushing to `main` often, every push that touched code started a macOS run, and each macOS minute uses up the account's Actions allowance at about ten times the rate of Linux while the repository is private. The user asked on 20 December 2026 for the tests to be run on this Mac and then pushed, and for them to be taken out of the workflows. The workflow was deleted that day (`57a32a1`) and `AGENTS.md` changed to match (`93184b9`).

## 5. The signing workflow

`.github/workflows/signed-build.yml`, named "Signed build", is started by hand, or by the release workflow (section 8), and on its own releases nothing. On GitHub each workflow, job and step name starts with an emoji, at the user's request, as in their Token Use repository; the names are given here without them. It has one choice, `kind`:

- `signed`, the default: the app, signed and notarised, in a signed and notarised disk image.
- `secrets-check`: tries the six secrets and builds nothing. About a minute.
- `unsigned-proof`: the same build, assembly, disk image and checks with no certificate. It needs no secret. What it hands back is named UNSIGNED three times over and is not the app to install.

```mermaid
flowchart TD
    start["Run workflow, by hand,<br/>or called by a release"] --> kind{"kind"}
    kind -- "signed or secrets-check" --> pre["Linux, a few seconds:<br/>is each of the six secrets set?"]
    pre -- "one is missing" --> stop["Stops, naming each<br/>missing secret"]
    pre -- "all six set" --> try["macOS, about a minute:<br/>right form? certificate imports?<br/>signs? notary service accepts the key?"]
    try -- "no" --> stop2["Stops, saying which secret<br/>and what is wrong with it"]
    try -- "yes, secrets-check" --> done["Ends: nothing is built"]
    try -- "yes, signed" --> build["Fresh macOS runner: build russmd, russmd-mcp,<br/>russmd-cli and russmd-share, release,<br/>from main's cache"]
    kind -- "unsigned-proof" --> build
    build -- "signed" --> keychain["Certificate into a keychain<br/>made for this run"]
    keychain --> sign["Assemble; sign the server,<br/>then the app"]
    sign --> notary1["Notarise the app,<br/>staple the ticket"]
    notary1 --> verify1["Check the app, and the<br/>server on its own"]
    verify1 --> dmg["Disk image; sign it,<br/>notarise it, staple it"]
    dmg --> verify2["Check the image and<br/>the app inside it"]
    verify2 --> clean["Delete the keychain and the key,<br/>whatever happened above"]
    clean --> up["Attach the image and<br/>its checksum to the run"]
    build -- "unsigned-proof" --> adhoc["Assemble, signed ad hoc;<br/>check it"]
    adhoc --> udmg["Disk image named UNSIGNED;<br/>check it"]
    udmg --> uup["Attach it to the run,<br/>named UNSIGNED"]
```

The steps are thin: the work is in the scripts of section 1, and in `scripts/ci-keychain.sh`, which makes the keychain and deletes it again and refuses to run anywhere but on GitHub's runner. All of it except the certificate and the notary service can be run on this Mac first.

### Trying the secrets first

The first signed run built for twelve minutes and then found that the certificate's password was wrong. So a job of its own, "The secrets work", now runs before the build on a macOS runner that is thrown away when it ends:

1. It looks at each secret's form, writing nothing anywhere: the certificate is base64 text of a plausible size, the issuer ID has the shape of one, the key ID is a short run of letters and digits, and the key has the first line of a `.p8` file.
2. It imports the certificate into a keychain made for the job. If macOS refuses, it prints what macOS said, the decoded file's size, whether it begins as a `.p12` file does, and whether `openssl` can open it with the password, so that a wrong password and a wrong file can be told apart. None of that shows anything of the secrets.
3. It signs a small program, made there for the purpose, with the hardened runtime and a timestamp, and prints the certificate's name and team, which are in every signature the app will carry.
4. It asks the notary service for the team's list of past submissions, which the service gives only to a key it accepts. Nothing is sent to be notarised, and the list is not printed.
5. It deletes the keychain and the key file, whatever happened above.

### The cache

The release build keeps cargo's downloads and `target/release` between runs, with GitHub's own `actions/cache`, used in its two halves, `restore` and `save`, so that what is built is kept even if a later step fails, and keyed by the runner, the compiler and the lock file. It is saved straight after the build and before any secret reaches the runner, and only from a run on `main`. GitHub gives a run the caches of its own branch and of `main`, never those of a pull request, so a signed build from `main` and a release from a tag both start from what `main` built, and nothing built on another branch can end up inside the signed app. Russ.MD's own three crates are always built again. Without a cache the release build takes about twelve minutes. The first signed build from `main` after this was added will save the cache, and none has run since; how much it saves has not been measured.

### How the secrets are handled

- They are referred to by name. No step prints one, and no step turns on shell tracing.
- The first job runs on GitHub's cheapest runner and is told only whether each secret is set, as `true` or `false`. It stops the run before a macOS runner is started, and names each missing secret and what it is for in the run's summary and as an error on the run.
- They are tried on a runner of their own before anything is built, as above.
- **On the runner that builds the app, the programs are built before any secret is written.** Building runs the build scripts of every dependency, and nothing they run can find a certificate or a key that is not there yet.
- The certificate is decoded to a file readable only by the runner's user, imported into a keychain made for the run under the runner's temporary folder, and the file is deleted as that step ends, however it ends. The keychain is unlocked for the job and lets `codesign` use the key and nothing else.
- The notarising key is written to a file with permissions `600` under the runner's temporary folder, after the signing and just before it is needed. Its key ID and issuer ID are given only to the steps that notarise.
- A last step, which runs whether the steps before it worked or not, deletes the keychain, the certificate file if it is somehow still there, and the key file. It runs before the upload.
- The workflow can read the repository and nothing else. It uses four actions, all GitHub's own, all pinned to a commit: `actions/checkout`, `actions/cache` (its `restore` and `save` halves) and `actions/upload-artifact`.
- Only someone who can write to the repository can start it.

The job's log shows the name on the certificate and its team identifier, in what `codesign` and `spctl` print as evidence. Both are in the signature of the app itself and are not secret; they are visible to whoever can read the repository's Actions logs.

### Which tools come from Xcode

Nothing that runs on this Mac needs Xcode. On the runner, `codesign`, `security`, `spctl`, `hdiutil`, `ditto`, `plutil`, `shasum`, `sips` and `iconutil` are part of macOS; `notarytool`, `stapler`, `lipo`, `otool` and `cc` come from Xcode there, and from the Command Line Tools here. One line of the workflow, `xcodebuild -version`, exists only on a Mac with Xcode: it prints which Xcode the runner used. The Rust build needs neither, because GPUI Kit compiles its shaders at start-up (the plan, section 7).

## 6. The secrets

Six repository secrets, under Settings → Secrets and variables → Actions, for the signed build, and two more for the cask and website (section 8). The six are the names the user's Token Use repository uses, and a Developer ID certificate and an App Store Connect key belong to the developer account, not to one app, so the same certificate and key serve both. GitHub does not show a secret's value once saved, so they have to be entered again here from where they are kept.

**Adding them is the user's to do.** No session building this app has seen, asked for, created or set any of them, and none should: do not paste a value into a conversation. The user added the six on 20 December 2026.

| Secret | What it is | Where it comes from |
|--------|------------|---------------------|
| `APPLE_CERTIFICATE` | The Developer ID Application certificate with its private key, as a `.p12` file, encoded as base64 text | Keychain Access → My Certificates → the "Developer ID Application" entry → Export, as a `.p12` with a password. Then `base64 -i certificate.p12`, and the output is the secret |
| `APPLE_CERTIFICATE_PASSWORD` | The password given when that `.p12` was exported | Chosen at export |
| `KEYCHAIN_PASSWORD` | Any password. It locks the keychain the workflow makes for one run and deletes at the end | Made up; a long random one |
| `APPLE_API_ISSUER` | The issuer ID of the App Store Connect team: 36 characters in five groups | App Store Connect → Users and Access → Integrations → App Store Connect API, above the list of team keys |
| `APPLE_API_KEY` | The key ID of a team API key, alone: about ten letters and digits | The same page, in the key's row, and in the name of its file, `AuthKey_<ID>.p8` |
| `APPLE_API_PRIVATE_KEY` | Everything in that key's `.p8` file, from `-----BEGIN PRIVATE KEY-----` to `-----END PRIVATE KEY-----` | Downloaded once when the key was made |
| `HOMEBREW_TAP_TOKEN` | For releases only: a fine-grained token that can read and write the contents of the `homebrew-tap` repository, and nothing else | GitHub → Settings → Developer settings → Fine-grained tokens |
| `CLOUDFLARE_API_TOKEN` | Deploys the russ.md Worker and its assets | [Cloudflare Workers setup](site.md#publishing-with-an-app-release) |

Things about them that are easy to get wrong, the first two of which went wrong on the first tries:

- The password has to be the one that particular export was made with, with nothing before or after it. A password set again for an older export of the same certificate does not open the newer file.
- `APPLE_API_KEY` is the key's ID and not the key itself: the `.p8` text goes in `APPLE_API_PRIVATE_KEY`. Given the text, `notarytool` reads its first line as an unknown option.
- The certificate has to be a **Developer ID Application** one. An Apple Distribution certificate is for the App Store, a Developer ID Installer one signs installer packages, and an Apple Development one is for running on your own devices. The workflow says which kind it found if it is the wrong one.
- The `.p12` needs the private key in it. Exporting from "My Certificates" carries it; exporting the certificate alone from "Certificates" does not.
- The key must be a **team** key, which has an issuer ID. `notarytool` takes an individual key without one, and this workflow always gives one.

GitHub's macOS runners already hold Apple's Developer ID intermediate certificate (it is installed when the image is built), so the `.p12` does not need the chain in it.

From a terminal, each can be set without it passing through a shell history or a clipboard, by having `gh` read a file or ask for the value:

```sh
base64 -i certificate.p12 | gh secret set APPLE_CERTIFICATE
gh secret set APPLE_API_PRIVATE_KEY < AuthKey_XXXXXXXXXX.p8
gh secret set APPLE_CERTIFICATE_PASSWORD      # asks for the value
```

## 7. Running the signed build, and what comes back

1. Add the six secrets (section 6). To try them without building, run the workflow with `kind` set to `secrets-check`.
2. Start it: on GitHub, Actions → Signed build → Run workflow, with `kind` left at `signed`. Or from a terminal:

   ```sh
   gh workflow run signed-build.yml -f kind=signed
   ```

3. Wait. The run that worked took 13 minutes: 3 seconds on Linux for the secrets being set, 15 seconds on macOS for trying them, then 12 min 29 s on a second macOS runner, of which the release build from nothing was 10 min 48 s, signing the app 2 s, notarising and stapling it 33 s, its checks 3 s, the disk image with its signing, notarising and stapling 48 s, its checks 4 s and the upload 2 s. Apple answered in well under a minute both times; `scripts/notarise.sh` gives each up to 30 minutes, and the job is stopped at 90.
4. Fetch what it made. On the run's page it is under Artifacts, as `Russ.MD-<version>-arm64-signed-<commit>`. Or:

   ```sh
   gh run download <run id> --dir target/signed
   ```

   It holds `Russ.MD-<version>-arm64.dmg` and `Russ.MD-<version>-arm64.dmg.sha256`, and is kept for 14 days. The run's summary gives the same checksum. `gh run download` puts them in a folder named after the artefact.
5. Check it, if you like, on this Mac. This is what the workflow already did on the runner:

   ```sh
   scripts/verify.sh --notarised target/signed/Russ.MD-<version>-arm64-signed-<commit>/Russ.MD-<version>-arm64.dmg
   ```

6. Open the image and drag Russ.MD to Applications. The first time it is opened macOS should say that it was downloaded from the internet and that Apple checked it for malicious software, and offer Open. Any other dialog, such as one that says the app is damaged or cannot be checked, means the signing or the notarising did not do what it should, and is worth reporting as it reads.

The app opened this way is the real one: it uses the real settings in `~/Library/Application Support/Russ.MD/` and asks for a real notes folder. The checks that have waited for a signed app, and the steps for each, are in the plan's milestone 8b note: LanguageTool for Desktop in the editor and the capture panel, a real Claude Desktop and a real Claude Code, opening at login, the wording of the permission prompts, and an image over plain `http`.

### When it stops

| What the run says | What it means | What to do |
|-------------------|---------------|------------|
| "The secret … is missing" | That secret is not set in this repository | Add it and run again |
| "APPLE_CERTIFICATE is not a certificate", "APPLE_API_ISSUER is not an issuer ID", "APPLE_API_KEY is not a key ID", "APPLE_API_PRIVATE_KEY is not a key" | The secret is set and holds the wrong kind of thing | Set it again with what section 6 describes |
| "The certificate could not be imported", and the log says the password does not open the file | `APPLE_CERTIFICATE_PASSWORD` is not the password this `.p12` was exported with | Export the `.p12` again and set both secrets from that export |
| "The certificate could not be imported", and the log says the password opens it | The file is one macOS will not read | Export it again from My Certificates |
| "No usable Developer ID Application certificate" | The `.p12` holds another kind of certificate, one without its key, or one that has expired or been revoked; the run says which | Export the right one |
| "The notary service did not accept the key" | The three API secrets do not belong together, the key has been revoked, or an agreement in the developer account waits to be accepted; what `notarytool` said is in the log | Check the three, and the agreements in the developer account |
| "the file was not submitted" | The notary service refused the file, or could not be reached | Run again; if it says the same, read the log above it |
| "… was not notarised: the answer was "Invalid"" | Apple checked the app and objects to something | The notary service's log is printed just above, and names each file and what is wrong with it |
| A check in `scripts/verify.sh` says FAILED | The app was signed and notarised and is still not as it should be | The line names the check; nothing is uploaded |

If signing fails, the keychain and the key are deleted. The website inputs may already be attached to the run.

## 8. Releasing

`.github/workflows/release.yml`, named "Release", runs when a tag of the form `v<version>` is pushed, as in `v0.0.1`. Pushing the tag is the release: nothing in this repository creates one, and no session should without being asked.

```mermaid
flowchart TD
    tag["A tag v0.0.1 is pushed"] --> check["Linux: the tag is three numbers,<br/>matches Cargo.toml, is on main,<br/>and docs/releases/0.0.1.md exists"]
    check -- "no" --> stop["Stops before building,<br/>saying which"]
    check -- "yes" --> signed["The signed build, as in section 5"]
    signed --> publish["Linux: the GitHub Release,<br/>with the image and its checksum"]
    publish --> website["Linux builds the guide and release notes<br/>and deploys russ.md"]
    publish --> public{"Is the repository public,<br/>and HOMEBREW_TAP_TOKEN set?"}
    public -- "no" --> keep["The Release stands;<br/>the cask is not touched"]
    public -- "yes" --> cask["Casks/russ-md.rb in the tap,<br/>committed and pushed"]
```

For any release, before its tag:

1. Set `version` under `[workspace.package]` in the root `Cargo.toml` to the new version, and in `packaging/Info.plist` and `packaging/Share-Info.plist`, and commit them to `main` with the lock file it changes.
2. Write the release notes in `docs/releases/<version>.md`, from what `docs/releases/unreleased.md` has gathered since the last release, with the install lines and the known limits the last notes have, less those that "Tried with the installed app" in section 6 of [the plan](plan.md) says have been tried, and put `unreleased.md` back to its empty headings. The new file becomes the text of the GitHub Release, and the release stops without it. `unreleased.md` was started with 0.0.2, at the user's asking: "Moving forward we should track the changes in an unreleased.md file in the releases folder".
3. On this Mac, [refresh and review the screenshots](site.md#refreshing-the-screenshots-before-pushing), include them in the release commit and run the format check, clippy and the tests, and `scripts/bundle.sh` and `scripts/verify.sh`, which also writes the licence notices and so finds a new dependency under a licence the app may not use. Push `main`.
4. Tag that commit and push the tag.
5. After publication the website and cask jobs run independently. Check the download and the Releases link at [russ.md](https://russ.md/). Allow five minutes for the download cache to refresh.

### What the app's update check reads

Each copy of the app looks at the latest release through GitHub's API (the plan, section 3.15), so a release is also an update to everyone who has the app. It relies on what the workflow already makes, and changing any of it breaks updating for the copies already installed:

- The tag is `v` and three whole numbers. A draft or a pre-release is never offered.
- The disk image is named `Russ.MD-<version>-arm64.dmg`, and its SHA-256 is in a file of the same name with `.sha256` after it. A release without the checksum is announced but cannot be installed from the app.
- The image holds `Russ.MD.app` at its root, with `CFBundleShortVersionString` the release's version, signed by the same Developer ID team as the copies already out, and notarised. The app refuses anything else and leaves the installed copy alone.

A copy the cask installed is not replaced by the app: it is told of the release and given `brew upgrade --cask russ-md`, so the cask has to be updated for it to work.

### Releasing 0.0.1

The first three steps above are done for 0.0.1: the version is set, `docs/releases/0.0.1.md` is written, the tag job's checks pass when run on this Mac, and an unsigned bundle of 0.0.1 passed `scripts/verify.sh`. The user asked for the release on 20 December 2026: "lets roll our first 0.0.1 release". The first two steps below are the user's alone, since one is a secret and the other the repository's visibility; the tag can be pushed before either, and the Release is then made and the cask waits.

1. **Add the secret `HOMEBREW_TAP_TOKEN`.** On GitHub, under Settings → Developer settings → Personal access tokens → Fine-grained tokens, make a token whose only repository is `homebrew-tap`, with read and write access to its contents and nothing else. Add it to this repository under Settings → Secrets and variables → Actions → New repository secret, named `HOMEBREW_TAP_TOKEN` (section 6). Without it the Release is still made and the cask job stops, naming the secret.
2. **Decide how the cask's download is reached while the repository is private.** The cask tells Homebrew to download the disk image from the GitHub Release, and nobody else can download a private repository's Release files. There are two ways the workflow already handles:
   - Make the repository public first. Then the whole release runs through, the cask included, and from then on GitHub's standard runners cost nothing for it (section 9).
   - Push the tag while it is private. The Release is made, visible only to people with access to the repository, and the cask job stops at "See that people can download the Release", says the repository is private, and leaves the tap alone. Once the repository is public, run that job again: on the run's page, "Re-run failed jobs", or `gh run rerun <run id> --failed`. That takes about a minute on Linux and builds nothing again.

   A third, keeping the repository private and putting the disk image somewhere public, such as a second, public repository for releases, is not built: it would change `release.yml` and the cask's address.
3. **Push the tag** on the commit of `main` that has the version and the notes, which is `main` as it stands now:

   ```sh
   git tag v0.0.1
   git push origin v0.0.1
   ```

   That starts "Release" on GitHub. It checks the tag on Linux, then builds, signs and notarises on a macOS runner, about 14 billed macOS minutes, $0.87 while the repository is private (section 9), then publishes the Release and the cask. If the tag job stops, nothing was built and the tag can be deleted and pushed again on a corrected commit. If a later job stops, "When it stops" in section 7 applies, and the run can be started again from its page.

After it has run, worth doing by hand: see the Release page has `Russ.MD-0.0.1-arm64.dmg` and its checksum and the notes; see `Casks/russ-md.rb` in the tap; and, once the repository is public, `brew install --cask russmckendrick/tap/russ-md` on a Mac and open the app. That last step installs the real app into `/Applications`, which no session does.

What it does:

- **The tag job**, on the cheapest Linux runner, checks the tag, the version, that the tagged commit is on `main`, and the notes, and stops before anything is built if one is wrong.
- **The build** is the signing workflow of section 5, called with `signed`, with the six secrets passed on to it. Run from a tag, it starts from `main`'s cache and saves none of its own.
- **The publish job** is the only job in any workflow here that may write to the repository (`contents: write`, given to that job alone). It fetches the disk image, checks it against its checksum, and creates the Release with `gh release create --verify-tag`, so a tag that is not on GitHub cannot be released.
- **The website job** calls [Deploy website](site.md#deploying-the-website-on-its-own) with the version from the tag. It uses the notes rendered by the Mac build and the screenshots in the tag. It waits for the published assets, builds Astro on Linux and deploys with Wrangler. See [publishing with an app release](site.md#publishing-with-an-app-release) for the Cloudflare secret and retry instructions.
- **The cask job** writes `Casks/russ-md.rb` in the user's `homebrew-tap` repository, beside the casks of their other apps and in the same form, and pushes it with `HOMEBREW_TAP_TOKEN`. The cask names the disk image's URL on the Release and its SHA-256, asks for Apple silicon and macOS 15 (Sequoia) or later, and on `brew uninstall --zap` deletes the app's settings, cache and preferences file and nothing in the notes folder. Since milestone 16 it also links the command as `russmd`, with its completions. That form is the one the user's azdocs cask has, and it was first written for this app with 0.0.10. With 0.0.12 it was seen to link the command. The completions have not been tried.

**The cask waits for the repository to be public.** Homebrew downloads the disk image from the Release, and the files of a private repository's Release cannot be downloaded by anyone else. So while the repository is private the cask job stops, says why, and leaves the tap alone; the Release itself is made. The user will make the repository public when they are ready. Once it is, the cask job can be run again from the release's run page. It also stops if `HOMEBREW_TAP_TOKEN` is not set.

The release workflow uses `actions/checkout`, `actions/download-artifact` and the `gh` command that is on GitHub's Linux runners; no third-party action. Token Use's workflow uses `softprops/action-gh-release` for the Release, which is not used here.

**It has run.** 0.0.1 was released with it on 20 December 2026, with the repository public and the token set: the tag job passed, the signed build was notarised, the Release has the disk image and its checksum, and the cask in the tap was written, in 15 minutes 39 seconds. Before that the tag job's shell was run on this Mac as `v0.0.1`, `v0.1` and `v0.2.0`, and passed the first and refused the other two, naming each fault.

## 9. What it costs

Read from GitHub's documentation on 20 December 2026. Prices change; this is what was found that day.

| Runner | Label used here | Price a minute |
|--------|-----------------|----------------|
| Linux, 1 core | `ubuntu-slim` | $0.002 |
| Linux, 2 cores | `ubuntu-latest` | $0.006 |
| macOS, Apple silicon, 3 cores | `macos-26` | $0.062 |

- The repository is private, so its minutes are charged to its owner's account. A public repository's runs on standard runners cost nothing, which will apply when the repository is made public (the plan, section 10).
- Each job is rounded up to a whole minute.
- A plan's included use is an amount of money each month and not a count of macOS minutes: $12 on GitHub Free and $18 on GitHub Pro, which is 2,000 and 3,000 minutes at the two-core Linux price. Spent on macOS alone that is about 193 and about 290 minutes a month. Which plan the account is on was not looked up.
- A macOS minute costs a little over ten times a two-core Linux minute. The table of multipliers GitHub used to publish was not found on the pages read, so the figures above are prices and not multipliers.
- Stored artefacts and caches count against separate allowances: 500 MB of artefact storage on Free and 1 GB on Pro, and 10 GB of cache for each repository. The signed image is kept 14 days and the unsigned proof 3; each is about 35 MB.

What the runs made for this part took, measured from their own times:

| Run | What ran | How it ended | Billed, about |
|-----|----------|--------------|---------------|
| Signed build, `signed`, no secrets | The Linux job alone, 3 seconds | Stopped as intended, naming all six secrets | 1 minute of `ubuntu-slim` |
| Checks, the push that added the workflow | Format, 13 seconds. macOS job: clippy 2 min 44 s from nothing, then cancelled 1 min 20 s into the tests by a newer push | Cancelled; format and clippy had passed | 1 Linux minute, 5 macOS |
| Signed build, `unsigned-proof` | macOS job, 16 min 14 s: the release build 15 min 18 s, the bundle and its checks 8 s, the image and its checks 24 s, the upload 2 s | Passed | 17 macOS minutes |
| Checks, a push by the session building the settings | Format, 11 seconds. macOS job, 6 min 45 s from nothing: clippy 2 min 52 s, the tests 3 min 34 s; cancelled by a newer push while the cache was being saved | Shown as cancelled; all three checks had passed | 1 Linux minute, 7 macOS |
| Checks, that session's next push | Format, 11 seconds. macOS job, 7 min 4 s from nothing: clippy 2 min 56 s, the tests 3 min 36 s, saving the cache 21 s | Passed; an 800 MB cache saved | 1 Linux minute, 8 macOS |
| Checks, the push that moved the cache's saving | Format, 10 seconds. macOS job, 1 min 21 s from the saved build: bringing it back 24 s, clippy 19 s, building the tests 22 s, running them 7 s | Passed | 1 Linux minute, 2 macOS |
| Checks, the next push by the session building the settings | macOS job, 1 min 9 s from the saved build | Passed | 1 Linux minute, 2 macOS |
| Signed build, `signed`, with the secrets | 12 minutes of building, then the certificate would not import; nothing was said of why | Failed: the certificate's password was wrong | 1 `ubuntu-slim` minute, 13 macOS |
| `secrets-check`, the same secrets | Trying them, 11 seconds | Failed: the password does not open the file | 1 `ubuntu-slim` minute, 1 macOS |
| Signed build, the password set again | Trying them, 9 seconds; the build skipped | Failed: still not the password of that export | 1 `ubuntu-slim` minute, 1 macOS |
| Signed build, the certificate exported again | Trying them, 10 seconds: the certificate imported and signed; the build skipped | Failed: `APPLE_API_KEY` held the key's text and not its ID | 1 `ubuntu-slim` minute, 1 macOS |
| Signed build, `APPLE_API_KEY` set again | Trying them, 15 seconds, then building, signing and notarising, 12 min 29 s | Passed; the signed image attached | 1 `ubuntu-slim` minute, 14 macOS |
| Checks, the two pushes that changed the checks workflow's ignored paths and names | macOS jobs from the saved build | Passed | 2 Linux minutes, 4 macOS |

Thirteen runs: about 75 macOS minutes, 7 Linux minutes and 6 on the small Linux runner, which is about $4.70 at the prices above. Trying the secrets before building turned three failures that would each have cost 13 macOS minutes into three that cost one.

**What a run costs now.** The checks no longer run on GitHub (section 4), so nothing runs unless someone starts it: a signed build, a `secrets-check` or a release.

| | macOS time | About |
|---|---|---|
| A `secrets-check` | under 20 seconds, billed as 1 | $0.07 |
| A signed build, or a release, from nothing | 13 minutes and the two waits on Apple, billed as 14 | $0.87 |
| A signed build, or a release, from `main`'s cache | not yet measured | less |

On GitHub Free's $12 a month that is about thirteen signed builds from nothing, and half as many again on GitHub Pro. The checks were what made most of the cost: thirteen runs in one day, one for each push that touched code, came to about 38 macOS minutes, and the table above shows only those this part saw.

## 10. What has and has not been proven

Proven on this Mac: the bundle assembles from a release build, runs under its own name with its icon, finds `russmd-mcp` inside itself and keeps finding it after being moved, the server answers from there, the disk image and its checksum are made, and `scripts/verify.sh` passes what it should and fails what it should.

Proven in a real run on GitHub:

- The checks workflow, while it existed, passed: the format check on Linux, then clippy and the tests on `macos-26`. It was removed the same day (section 4).
- The signing workflow with no secret set stops after three seconds on Linux, before a macOS runner is started, with one error for each of the six secrets by name and a summary that says none of them is set. Nothing is attached to the run.
- As an unsigned proof, the release build of both programs completes from clean on the runner, and the bundle, its checks, the image and its checks all pass.
- Trying the secrets finds a wrong password, tells it from a wrong file, and finds a key ID that holds the key's text, each in under twenty seconds and before any building.
- **Signed** (run 50609011901, on `d093fa0`): the certificate imports into a keychain made for the run and `codesign` finds it there; both programs and the disk image are signed with the Developer ID Application certificate of team 478SKTUXHT with a secure timestamp; the notary service accepts the app and then the image, in about half a minute and under a minute; both tickets are stapled; every `--notarised` check passes on the runner; the keychain and the key are deleted; and the artefact comes back as `Russ.MD-0.0.0-arm64-signed-d093fa0`, 35 MB, holding the image and its checksum.
- The runner had macOS 26.7.3, Xcode 26.6 and Rust 1.100.1, and its Gatekeeper reports that assessments are enabled, so `spctl` there is a real check.

Proven on this Mac with the signed image downloaded from that run: the checksum matches, and `scripts/verify.sh --notarised` passes all 42 checks of the image and the app inside it. Among them Gatekeeper on macOS 27.3 accepts the image and the app as "Notarized Developer ID", Apple confirms over the network that the app, the MCP server and the image are notarised, the stapled tickets validate, and the server inside the app answers a client. The image was opened read-only by the checks and not installed.

Not proven:

- What a person sees on opening the app downloaded from the internet: the image was not opened in the Finder and the app was not copied to Applications here, which `AGENTS.md` leaves to the user. A file fetched with `gh` carries the quarantine flag as a browser download does, so Gatekeeper's answer above is the answer it gives a download.
- The release workflow, the GitHub Release and the cask (section 8): no tag has been pushed.
- The licence notices made on the runner. `scripts/notices.py` needs Python, which the runner's image lists among its tools; it has run only on this Mac.
- The signing workflow's cache: added after the run that worked, and not yet saved or used.

## 11. Left for later

- The programs are not stripped. `russmd` is 98 MB and `strip` takes about 15% off it; the disk image is 35 MB. Whether to strip, and whether to keep the symbols for reading a crash report, is a decision for the release.
- `hdiutil create` prints a warning on macOS 27.3 that the way it is called is deprecated. It works there and on the runner's macOS 26; it will want looking at when the runner moves.
- The Icon Composer icon (section 2) and a universal build are not on this list: both were dropped on 22 December 2026 (decision 44 in the plan). The update check is built (section 8).
- The bundled themes checked against their sources, with each theme's licence recorded, which the design document asks for before release (section 5.6).
