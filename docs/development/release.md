# Russ.MD — building and signing the app

How `Russ.MD.app` is put together, checked and signed, as far as that has been built. It was written on 20 December 2026 with the first bundle, the part of milestone 8 that [`milestones-8-and-9.md`](milestones-8-and-9.md) calls 8b. [The plan](plan.md) is the authority for what the app does; this page is the working reference for the scripts in `scripts/`, the files in `packaging/` and the two workflows in `.github/workflows/`.

What exists: a bundle that assembles and runs on this Mac, checks that run on GitHub for every push, and a workflow started by hand that hands back a signed and notarised disk image. What does not exist yet, and belongs to the release part of milestone 8: a release cut from a version tag, a GitHub Release, the Homebrew cask and an update notice. Nothing here creates a tag or publishes anything.

**The signed half of the signing workflow has never run.** The six secrets it needs are not in the repository; adding them is the user's to do (section 6). It has been run twice on GitHub: once with the secrets absent, to see it stop and say which are missing, and once as an unsigned proof, which runs the same build, assembly, disk image and checks without a certificate. Section 9 says exactly what that leaves unproven.

## 1. The bundle

GPUI has no bundler and GPUI Kit's packaging guide builds the bundle by hand, so `scripts/bundle.sh` does the same with tools that are part of macOS. No bundling tool was added.

```
Russ.MD.app/
└── Contents/
    ├── Info.plist            from packaging/Info.plist, with the version written in
    ├── MacOS/
    │   ├── russmd            the app
    │   └── russmd-mcp        the MCP server, signed on its own first
    ├── Resources/
    │   └── AppIcon.icns      from packaging/AppIcon.icns
    └── _CodeSignature/       written by codesign
```

- **Where the MCP server is.** `russmd-mcp` sits beside `russmd` in `Contents/MacOS`, because that is where the app looks for it: `core::clients::Server::beside` takes the folder of the running program. Connect in Settings → AI access writes that full path into a client's configuration. If the app is moved afterwards the pane says the client is set up to start another copy and offers Repair, which rewrites the path. Both were seen with a bundle moved from one folder under `target/` to another (the plan, the milestone 8b note).
- **The bundle identifier is `md.russ.RussMD`** (decision 9). It must not change once the app is in use. macOS files what a person has granted the app under it: access to Documents, Desktop and the other protected folders, the entry in Login Items, and the app's saved state and preferences. An app that comes back under another identifier is a stranger to all of them.
- **The version** is the workspace's, from the root `Cargo.toml`, written over `CFBundleShortVersionString` and `CFBundleVersion` as the bundle is assembled. It is `0.0.0` today, and `russmd-mcp --version` gives the same. A build number that rises with each build is a decision for the release part.
- **Apple silicon only.** Both programs are built for `arm64` and the scripts refuse anything else. A universal build is open question 2 in the plan.
- **macOS 15 or later** (`LSMinimumSystemVersion`), which is what GPUI Kit asks for. The programs themselves are built for macOS 11 and later, Rust's default; the bundle is the stricter of the two.
- **No App Transport Security exception.** Whether the app may fetch an image over plain `http` is the user's question and is open (the plan, section 7). Until it is answered nothing lets plain `http` through, and `scripts/verify.sh` fails a bundle whose `Info.plist` has an exception.
- **Six usage descriptions**, for the Desktop, Documents and Downloads folders, a sync service's folder, network volumes and removable volumes. macOS shows the matching one the first time the app reads a notes folder in such a place. Their wording has not been seen in a real prompt: that takes the signed app and a notes folder in one of those places.
- **Not sandboxed.** The App Sandbox is for the Mac App Store. The app reads a notes folder anywhere the user chooses, and Connect writes other programs' configuration files, neither of which fits inside it.

### The scripts

Each runs on this Mac with the Command Line Tools alone and writes only under `target/`. None installs anything.

| Script | What it does | What it uses |
|--------|--------------|--------------|
| `scripts/bundle.sh` | Builds the two programs in release mode, or takes built ones with `--bin-dir`, assembles the bundle and signs it: ad hoc by default, with a Developer ID given `--identity` | `cargo`, `plutil`, `codesign`, `file` |
| `scripts/dmg.sh` | Packs the bundle in a compressed disk image with a link to the Applications folder, and writes its SHA-256 checksum beside it | `hdiutil`, `ditto`, `shasum`, `codesign` |
| `scripts/verify.sh` | Checks a bundle or a disk image; with `--notarised`, that it is signed with a Developer ID, notarised and stapled | `codesign`, `spctl`, `stapler`, `hdiutil`, `plutil`, `lipo`, `otool`, `shasum` |
| `scripts/notarise.sh` | Sends one file to Apple's notary service, waits, and prints the service's log | `notarytool` |
| `scripts/make-icon.sh` | Makes `packaging/AppIcon.icns` from the artwork | `sips`, `iconutil` |

`scripts/bundle.sh` and `scripts/dmg.sh` refuse an output folder outside `target/`, so that a slip cannot put a bundle in `/Applications`.

An image is named as the app's only when it is signed. `scripts/dmg.sh` without `--identity` writes `Russ.MD-<version>-arm64-UNSIGNED.dmg` on a volume called "Russ.MD UNSIGNED"; with one it writes `Russ.MD-<version>-arm64.dmg`. `scripts/verify.sh` fails an unsigned image that does not say so in its name.

### Trying it on this Mac

```sh
scripts/bundle.sh                    # release build, then target/bundle/Russ.MD.app, signed ad hoc
scripts/verify.sh                    # checks it
scripts/dmg.sh                       # target/bundle/Russ.MD-0.0.0-arm64-UNSIGNED.dmg and its checksum
scripts/verify.sh target/bundle/Russ.MD-0.0.0-arm64-UNSIGNED.dmg
```

To run the app from the bundle without touching real notes or real client configuration, give it the same options as any development run (`AGENTS.md`). A release build behaves as the installed app does, so the options matter:

```sh
scripts/sample-notes.sh
target/bundle/Russ.MD.app/Contents/MacOS/russmd --notes target/sample-notes \
    --data-dir target/dev-data --clients-home target/dev-home --no-hotkeys
```

An ad hoc signature is good for the Mac that made it and nowhere else. Opening the bundle from the Finder runs it as the installed app, against the real settings: do that only with the signed app, when it is meant.

### What `scripts/verify.sh` checks

Always: `Info.plist` is a property list with the right identifier, program and package type, a version, an icon that is in the bundle and no App Transport Security exception; both programs are there, built for Apple silicon alone, use only libraries that are part of macOS, and ask for no newer macOS than the bundle says; the app's signature verifies with everything inside it (`codesign --verify --deep --strict`), and the server's verifies on its own; each has its own identifier (`md.russ.RussMD`, `md.russ.RussMD.mcp`), the hardened runtime and no entitlements; the app's program starts and prints its usage; the server gives the bundle's version, and answers a client's first message from inside the bundle.

With `--notarised`, also: both are signed with a Developer ID Application certificate, by the same team, with a secure timestamp; a ticket is stapled to the app (`stapler validate`); Gatekeeper accepts it (`spctl -a -t execute`); and Apple confirms it has notarised the app, and the server on its own (`codesign --verify -R=notarized --check-notarization`), which needs the network.

Given a disk image it checks the image first (intact, its checksum, its signature or its UNSIGNED name, and with `--notarised` its ticket and Gatekeeper's answer), then opens it read-only without showing it in the Finder and runs all of the above on the app inside, which is the copy a person receives.

On this Mac it passes the ad hoc bundle on 24 checks and the unsigned image on those and four of its own. With `--notarised` it fails the bundle on the ten checks that should fail and the image on those and six of its own, and on no other.

## 2. The icon

`packaging/AppIcon.icns` is committed. `scripts/make-icon.sh` made it from `assets/brand/icon/icon-default.svg`: `sips` draws the SVG at the ten sizes of an icon set, from 16 to 1024 pixels, and `iconutil` packs them into one file. Both are part of macOS and need no Xcode. It is run again only when the artwork changes.

That file is the icon for macOS before 26, and what later versions show for an app with nothing newer. It carries the stand-in shadow that the artwork has, and it is one appearance: it does not change in dark mode, and macOS makes no clear or tinted version of it.

**The Icon Composer file is not made.** The layered icon macOS 26 and later can show, with dark, clear and tinted appearances, is an Icon Composer document (`.icon`), built from the layers in `assets/brand/icon/layers/`. It is authored by hand in the Icon Composer app, which has no documented command line. That could not be done in this part and is left; `assets/brand/icon/README.md` lists what is ready for it. Icon Composer is a separate download from Apple that asks for macOS 26.4 or later and does not need Xcode, so it can be installed on this Mac.

**The runner's Xcode can compile one.** This was asked once, by a step in the unsigned proof run that has since been taken out of the workflow. Xcode 26.6 on the `macos-26` runner has Icon Composer inside it, at `Xcode.app/Contents/Applications/Icon Composer.app`, with a command line tool of its own called `ictool`. Its `actool` compiled an icon written by hand for the question, an `icon.json` and one SVG layer taken from the project's artwork, and gave no warning:

```sh
xcrun actool Probe.icon --compile <folder> --app-icon Probe --platform macosx --target-device mac \
    --minimum-deployment-target 15.0 --output-partial-info-plist <file>
```

It wrote an `Assets.car`, which is what macOS 26 and later read the layered icon from, and an `.icns` for earlier versions, and named the two `Info.plist` keys to set, `CFBundleIconName` and `CFBundleIconFile`. What it drew was not looked at, and the `icon.json` was a guess at the format that `actool` accepted, so this shows that the compiling can be done on the runner and says nothing about how an icon will look. `actool` is part of Xcode and is not on this Mac. So once there is an Icon Composer file, the signed build can compile it on the runner and put `Assets.car` in `Contents/Resources`, and a bundle assembled on this Mac will go on using the committed `.icns`. That step is not written, because there is no file to compile yet.

## 3. Signing

`scripts/bundle.sh` signs from the inside out: `russmd-mcp` first, with the identifier `md.russ.RussMD.mcp`, then the bundle, whose signature is that of its main program `russmd` and seals `Info.plist` and the icon. `--deep` is not used for signing; it is used only to verify. Both programs get the hardened runtime, and with a Developer ID a secure timestamp from Apple. Notarisation requires all three: a Developer ID signature, the hardened runtime and the timestamp.

### Entitlements: none

The hardened runtime takes away a short list of abilities unless an entitlement gives one back. The app was read for each, and needs none. An ad hoc bundle with the hardened runtime and no entitlements was run on this Mac: the window drew, notes opened and saved, the read view and its diagrams drew, Settings opened, and Connect and Repair wrote a stand-in client configuration.

| Entitlement | What it allows | Why the app does not need it |
|-------------|----------------|------------------------------|
| `cs.allow-jit`, `cs.allow-unsigned-executable-memory` | Making machine code at run time | The app makes none. GPUI compiles its Metal shaders at start-up (`runtime_shaders`), which is done by Metal's own compiler service and not in the app's memory. The web view that draws a PDF export runs its JavaScript engine in WebKit's own processes |
| `cs.disable-library-validation` | Loading libraries signed by someone else | Everything is linked into the two programs. `scripts/verify.sh` fails a build that uses a library from outside macOS, and nothing is loaded by name at run time |
| `cs.allow-dyld-environment-variables`, `cs.disable-executable-page-protection` | Debugging aids | Not wanted in a shipped app |
| `cs.debugger`, `get-task-allow` | Debugging, and being debugged | Notarisation refuses an app with `get-task-allow` |
| `automation.apple-events` | Sending Apple events to other apps | The app sends none. It opens links and reveals files through the system's own calls, which are not Apple events |
| `device.camera`, `device.audio-input`, `personal-information.*` | Camera, microphone, contacts, calendars, photos, location | The app uses none of them |

What the app does do needs permission of another kind or none: reading a notes folder in Documents, Desktop, Downloads or a sync service's folder is asked of the user by macOS, with the usage descriptions in `Info.plist`; the system-wide shortcuts, the menu bar icon, the spelling checker, fetching an image, starting the `claude` command for Connect and registering to open at login need no entitlement outside the sandbox.

If a later feature needs one, it goes in a file under `packaging/` with its reason beside it, `scripts/bundle.sh` passes it to `codesign`, and `scripts/verify.sh`, which today fails a bundle that has any, is changed to expect it.

## 4. The checks workflow

`.github/workflows/checks.yml`, named "Checks", runs what `AGENTS.md` asks for before a commit.

| Job | Runner | What it runs |
|-----|--------|--------------|
| Format | `ubuntu-latest` | `cargo fmt --all --check` |
| Clippy and tests | `macos-26` | `cargo clippy --workspace --all-targets --locked -- -D warnings`, then the tests are built (`cargo test --workspace --locked --no-run`), what was built is kept for the next run, and the tests are run (`cargo test --workspace --locked`) |

- It runs on a push to `main` and on a pull request.
- A push that touches only `docs/**`, the top-level markdown files, `packaging/**`, `scripts/**` or the signing workflow starts nothing: none of the three checks reads those. A push that touches anything else as well is checked.
- A newer push to the same branch or pull request cancels a run still going.
- It can read the repository and nothing else (`permissions: contents: read`), and it uses no secret.
- Warnings are errors for clippy only. They are not made errors for the compiler as a whole, because a debug build prints a linker warning about the size of a section that is not the project's to fix.
- The second job starts only if the first passes, so a push that is not formatted costs a few seconds on Linux and no macOS time.
- The runner's own Rust is used and its version printed. Nothing pins the compiler, so when GitHub's image moves to a newer Rust than the one on this Mac, clippy may find something new. On 20 December 2026 the image had Rust 1.100.1 and this Mac 1.100.0.

**What stays on macOS, and why.** The task of running these for less was looked at honestly. The format check needs no Mac and moved to Linux. Clippy and the tests cannot follow without losing checks: `crates/app` builds only on macOS, and `crates/core` compiles its code for the Trash, for notes still in the cloud, for fetching an image and for the paper size only on a Mac, with a stand-in elsewhere, so on Linux clippy would read the stand-ins and those tests would not run. The macOS job has to build `core` and `mcp` anyway to build the app, so their tests cost it seconds.

**The cache.** The job keeps cargo's downloads and the build folder between runs with GitHub's own `actions/cache`, keyed by the runner's system, the compiler's version and the lock file; a run whose lock file is new starts from the latest cache for the same compiler. The action is used in its two halves, `restore` and `save`, with the save placed after the tests are built and before they are run. Used whole, the action saves only when the job has ended and passed, and the first two runs here showed what that costs: each was cancelled by a newer push after its building was done, kept nothing, and left the next run to build every crate again. Saved early, a run that is cancelled or fails during the tests still leaves its build behind. A run that is given back the cache for its own lock file saves nothing. `Swatinem/rust-cache` is the usual choice and prunes what it keeps, and it is LGPL-3.0. The project keeps to permissive licences, and with GitHub's own action no workflow here runs third-party code at all. The build is made without debugging information, which takes the build folder from 4.8 GB to 3 GB on this Mac. A lock file that changes leaves the old dependencies' output in the cache it starts from; GitHub drops a cache nobody has used for seven days and the oldest when a repository passes 10 GB, and deleting the caches by hand resets it.

## 5. The signing workflow

`.github/workflows/signed-build.yml`, named "Signed build", is started by hand and releases nothing. It has one choice, `kind`:

- `signed`, the default: the app, signed and notarised, in a signed and notarised disk image.
- `unsigned-proof`: the same build, assembly, disk image and checks with no certificate. It needs no secret. What it hands back is named UNSIGNED three times over and is not the app to install.

```mermaid
flowchart TD
    start["Run workflow, by hand"] --> kind{"kind"}
    kind -- "signed" --> pre["Linux, a few seconds:<br/>is each of the six secrets set?"]
    pre -- "one is missing" --> stop["Stops, naming each<br/>missing secret"]
    pre -- "all six set" --> form["macOS: do the secrets<br/>have the right form?"]
    form -- "no" --> stop2["Stops, saying which<br/>and what it should hold"]
    form -- "yes" --> build["Build russmd and russmd-mcp,<br/>release, from clean"]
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

The steps are thin: the work is in the scripts of section 1, so that all of it except the certificate and the notary service can be run on this Mac first.

### How the secrets are handled

- They are referred to by name. No step prints one, and no step turns on shell tracing.
- The first job runs on GitHub's cheapest runner and is told only whether each secret is set, as `true` or `false`. It stops the run before a macOS runner is started, and names each missing secret and what it is for in the run's summary and as an error on the run.
- On the macOS runner the secrets are first looked at for form only, with nothing written anywhere: that the certificate is base64 text of a plausible size, the issuer ID has the shape of one, and the key has the first line of a `.p8` file. A wrong value pasted into the wrong secret is caught here, before a quarter of an hour of building.
- **The programs are built before any secret is written to the runner.** Building runs the build scripts of every dependency, and nothing they run can find a certificate or a key that is not there yet.
- The certificate is decoded to a file readable only by the runner's user, imported into a keychain made for the run under the runner's temporary folder, and the file is deleted as that step ends, however it ends. The keychain is unlocked for the job and lets `codesign` use the key and nothing else.
- The notarising key is written to a file with permissions `600` under the runner's temporary folder, after the signing and just before it is needed. Its key ID and issuer ID are given only to the two steps that notarise.
- A last step, which runs whether the steps before it worked or not, deletes the keychain, the certificate file if it is somehow still there, and the key file. It runs before the upload.
- The workflow can read the repository and nothing else. It uses two actions, both GitHub's own, both pinned to a commit: `actions/checkout` and `actions/upload-artifact`.
- Only someone who can write to the repository can start it.

The job's log shows the name on the certificate and its team identifier, in what `codesign` and `spctl` print as evidence. Both are in the signature of the app itself and are not secret; they are visible to whoever can read the repository's Actions logs.

### Which tools come from Xcode

Nothing that runs on this Mac needs Xcode. On the runner, `codesign`, `security`, `spctl`, `hdiutil`, `ditto`, `plutil`, `shasum`, `sips` and `iconutil` are part of macOS; `notarytool`, `stapler`, `lipo` and `otool` come from Xcode there, and from the Command Line Tools here. One line of the workflow, `xcodebuild -version`, exists only on a Mac with Xcode: it prints which Xcode the runner used. The Rust build needs neither, because GPUI Kit compiles its shaders at start-up (the plan, section 7).

## 6. The secrets

Six repository secrets, under Settings → Secrets and variables → Actions. They are the same six names the user's Token Use repository uses, and a Developer ID certificate and an App Store Connect key belong to the developer account, not to one app, so the same certificate and key serve both. GitHub does not show a secret's value once saved, so they have to be entered again here from where they are kept.

**Adding them is the user's to do.** No session building this app has seen, asked for, created or set any of them, and none should: do not paste a value into a conversation.

| Secret | What it is | Where it comes from |
|--------|------------|---------------------|
| `APPLE_CERTIFICATE` | The Developer ID Application certificate with its private key, as a `.p12` file, encoded as base64 text | Keychain Access → My Certificates → the "Developer ID Application" entry → Export, as a `.p12` with a password. Then `base64 -i certificate.p12`, and the output is the secret |
| `APPLE_CERTIFICATE_PASSWORD` | The password given when that `.p12` was exported | Chosen at export |
| `KEYCHAIN_PASSWORD` | Any password. It locks the keychain the workflow makes for one run and deletes at the end | Made up; a long random one |
| `APPLE_API_ISSUER` | The issuer ID of the App Store Connect team: 36 characters in five groups | App Store Connect → Users and Access → Integrations → App Store Connect API, above the list of team keys |
| `APPLE_API_KEY` | The key ID of a team API key | The same page, in the key's row |
| `APPLE_API_PRIVATE_KEY` | Everything in that key's `.p8` file, from `-----BEGIN PRIVATE KEY-----` to `-----END PRIVATE KEY-----` | Downloaded once when the key was made |

Three things about them that are easy to get wrong:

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

1. Add the six secrets (section 6).
2. Start it: on GitHub, Actions → Signed build → Run workflow, with `kind` left at `signed`. Or from a terminal:

   ```sh
   gh workflow run signed-build.yml -f kind=signed
   ```

3. Wait. The unsigned proof took 16 minutes on the runner, 15 of them the release build, which is made from clean every time. The signed build does the same and then waits on Apple twice, once for the app and once for the image. How long those waits are has not been seen: `scripts/notarise.sh` gives each up to 30 minutes, and the job is stopped at 90.
4. Fetch what it made. On the run's page it is under Artifacts, as `Russ.MD-<version>-arm64-signed-<commit>`. Or:

   ```sh
   gh run download <run id> --dir target/signed
   ```

   It holds `Russ.MD-<version>-arm64.dmg` and `Russ.MD-<version>-arm64.dmg.sha256`, and is kept for 14 days. The run's summary gives the same checksum.
5. Check it, if you like, on this Mac. This is what the workflow already did on the runner:

   ```sh
   scripts/verify.sh --notarised target/signed/Russ.MD-0.0.0-arm64.dmg
   ```

6. Open the image and drag Russ.MD to Applications. The first time it is opened macOS should say that it was downloaded from the internet and that Apple checked it for malicious software, and offer Open. Any other dialog, such as one that says the app is damaged or cannot be checked, means the signing or the notarising did not do what it should, and is worth reporting as it reads.

The app opened this way is the real one: it uses the real settings in `~/Library/Application Support/Russ.MD/` and asks for a real notes folder. The checks that have waited for a signed app, and the steps for each, are in the plan's milestone 8b note: LanguageTool for Desktop in the editor and the capture panel, a real Claude Desktop and a real Claude Code, opening at login, the wording of the permission prompts, and an image over plain `http`.

### When it stops

| What the run says | What it means | What to do |
|-------------------|---------------|------------|
| "The secret … is missing" | That secret is not set in this repository | Add it and run again |
| "APPLE_CERTIFICATE is not a certificate", "APPLE_API_ISSUER is not an issuer ID", "APPLE_API_PRIVATE_KEY is not a key" | The secret is set and holds the wrong kind of thing | Set it again with what section 6 describes |
| "The certificate could not be imported" | Almost always, `APPLE_CERTIFICATE_PASSWORD` is not the password the `.p12` was exported with | Set the password again, or export the `.p12` again |
| "No usable Developer ID Application certificate" | The `.p12` holds another kind of certificate, one without its key, or one that has expired or been revoked; the run says which | Export the right one |
| "the file was not submitted" | The notary service refused the key, or could not be reached | Check the three API secrets belong together and the key has not been revoked |
| "… was not notarised: the answer was "Invalid"" | Apple checked the app and objects to something | The notary service's log is printed just above, and names each file and what is wrong with it |
| A check in `scripts/verify.sh` says FAILED | The app was signed and notarised and is still not as it should be | The line names the check; nothing is uploaded |

A run that fails after signing leaves nothing behind: the keychain and the key are deleted, and no artefact is attached.

## 8. What it costs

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

Six runs: 39 macOS minutes, 4 Linux minutes and 1 on the small Linux runner, which is about $2.45 at the prices above. Four were started by this part, two by hand and two by its own pushes, and two by pushes from the session building the settings.

**The checks run on every push to `main` that touches code.** With two sessions pushing often, that is the cost to watch.

| | macOS time | About |
|---|---|---|
| A checks run from the saved build | 1 min 21 s, billed as 2 | $0.13 |
| A checks run from nothing: the first after the runner's Rust moves, or after seven days with no run | 7 minutes, billed as 8 | $0.50 |
| A signed build | 17 minutes and Apple's two waits | $1.05 and up |

On GitHub Free's $12 a month that is about ninety checks runs from the saved build, or eleven signed builds, and half as many again on GitHub Pro. Three things keep it down. Two were seen working: a push that touches only documents, packaging or scripts starts nothing (three commits that touched only documents and one that touched only the signing workflow were pushed that day, and none started a run), and a newer push cancels the run before it. The third was not seen, because no unformatted push was made: the macOS job waits for the format check and does not start if it fails. A run whose lock file has changed starts from the last saved build and builds only what is new. Cancelling cuts both ways: the first two checks runs were cancelled after their building was done and kept nothing, which is why the cache is now saved before the tests run (section 4). That step was skipped in the one run made since, as it should be when the cache that came back is the one for this lock file; it has not yet been seen to save.

## 9. What has and has not been proven

Proven on this Mac: the bundle assembles from a release build, runs under its own name with its icon, finds `russmd-mcp` inside itself and keeps finding it after being moved, the server answers from there, the disk image and its checksum are made, and `scripts/verify.sh` passes what it should and fails what it should.

Proven in a real run on GitHub:

- The checks workflow passes: the format check on Linux, then clippy and the tests on `macos-26`.
- The signing workflow with no secret set stops after three seconds on Linux, before a macOS runner is started, with one error for each of the six secrets by name and a summary that says none of them is set. Nothing is attached to the run.
- As an unsigned proof, the release build of both programs completes from clean on the runner; `scripts/bundle.sh` assembles the bundle there; `scripts/verify.sh` passes it on all 24 checks, which include both programs starting and the server answering a client on the runner; `scripts/dmg.sh` makes the image; `scripts/verify.sh` passes the image and the app inside it; and the artefact comes back as `UNSIGNED-proof-of-assembly-Russ.MD-0.0.0-arm64-<commit>`, 35 MB, holding the image, its checksum and a note that says what it is.
- The runner's Gatekeeper reports that assessments are enabled, so `spctl` there will be a real check and not a formality.
- The runner had macOS 26.7.3, Xcode 26.6 and Rust 1.100.1.

Not proven, because it needs the secrets:

- Importing the certificate into the keychain, and `codesign` finding it there with `--keychain`.
- Signing with a Developer ID and a secure timestamp.
- Both submissions to the notary service, what `notarytool` prints as its answer, and fetching its log. `scripts/notarise.sh` was written from `notarytool`'s own help and Apple's documentation and has been run only as far as its refusals when the key is not set.
- Stapling the app and the image.
- Every `--notarised` check passing. Each has been seen to fail on an unsigned app, which shows the commands are accepted; none has been seen to pass.
- The certificate being of the right kind, the key being a team key, and the account's agreements with Apple being in order: a notarisation is refused if one is waiting to be accepted.

Not proven for other reasons: no pull request has been opened, so the checks have not run on one, and the step that keeps the checks' build before the tests run has not yet had anything to save (section 8).

The first signed run is therefore a test of those steps as much as a build. If it stops, the table in section 7 says what each message means, and the fix is most likely a line in `.github/workflows/signed-build.yml` or in a script.

## 10. Left for the release part

- A release from a version tag, the GitHub Release, and the Homebrew cask (decision 29). None is started.
- A real version, and a build number that rises with each build.
- The Icon Composer icon (section 2).
- The programs are not stripped. `russmd` is 98 MB and `strip` takes about 15% off it; the disk image is 35 MB. Whether to strip, and whether to keep the symbols for reading a crash report, is a decision for the release.
- `hdiutil create` prints a warning on macOS 27.3 that the way it is called is deprecated. It works there and on the runner's macOS 26; it will want looking at when the runner moves.
- An update notice, third-party licence notices in the bundle, and a universal build if Intel Macs are to be supported (the plan, section 10).
