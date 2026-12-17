# Build Ritual for Mac

[← Ritual](../README.md) · [Release checklist](../QA.md) · [Mac workflow](../.github/workflows/macos.yml)

Use the current checkout to work on Ritual. To reproduce the first public alpha, use the [tagged source and its own README](https://github.com/Enixes/Ritual/tree/v0.1.0-alpha.1#build-on-a-mac). During development, the package version can still match the previous release. Record the commit and any local changes when sharing results.

## Prepare a Mac

- **Xcode or Command Line Tools** with Swift and the macOS 26 SDK or newer. Direct image input also requires the macOS 27 SDK, Swift 6.4 or newer, macOS 27 or later at runtime and a model that supports images.
- **Node.js 22.14+** with npm. The Mac workflow uses Node 22.
- **Stable Rust** with Cargo. The repository provides the Tauri CLI through npm.

Check the selected toolchain and install the locked JavaScript dependencies from the repository root.

```sh
xcrun --sdk macosx --show-sdk-version
xcrun swiftc --version
node --version
rustc --version
cargo --version
npm ci
```

The [Mac bundle configuration](../src-tauri/tauri.macos.conf.json) sets a deployment target of macOS 11. That value alone doesn’t establish compatibility across older releases. The Mac workflow runs on macOS 26. Voice capture and Note insights each check for macOS 26 and their own device capabilities at runtime.

> [!IMPORTANT]
> Development and packaged builds share the app identifier `app.ritual.desktop`. They can reopen the same folder and settings. Use a separate Mac account for first-launch checks and a disposable folder for write tests. Quit other copies through **Quit Ritual** in the menu bar. Closing the window leaves the process running.

## Run and test

```sh
npm run tauri dev
```

Tauri starts Vite and the Mac process together. A browser running Vite alone has no native bridge for vault writes, global shortcuts or speech.

| Command                                   | What it checks                                                                              |
| ----------------------------------------- | ------------------------------------------------------------------------------------------- |
| `npm test`                                | Node tests using TypeScript stripping, then the locked Rust test suite                      |
| `npm run build`                           | TypeScript and the production Vite bundle                                                   |
| [Swift checks](../QA.md#build-and-verify) | The listening panel, silent audio, transcription failures and empty input for Note insights |

The default Swift checks use synthetic inputs. Run the optional panel, speech, mixed-language and model checks separately on a suitable Mac. Use the [manual walkthrough](../QA.md#open-and-write) to verify keyboard focus, permissions, saves and recovery.

## Build a local app

```sh
npm run tauri build -- --bundles app
app=src-tauri/target/release/bundle/macos/Ritual.app
codesign --verify --deep --strict "$app"
open "$app"
```

The build runs the frontend production build, compiles Rust and the in-process Swift bridge, then creates an ad hoc signed app. The signing check verifies the bundle’s signature. This workflow doesn’t use a Developer ID or submit the app for Apple notarization.

## Find the code

| Area                     | Start here                                                                                                                                                                                                                                                                                                                                         |
| ------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Mac launch and windows   | [Rust entry point](../src-tauri/src/lib.rs) selects [Mac startup](../src-tauri/src/mac.rs). [React entry point](../src/main.tsx) loads the writing workspace for the main and Quick Note windows.                                                                                                                                                  |
| Editor and setup         | [Writing](../src/writing/Writing.tsx) coordinates saves, navigation and shortcuts. [Editor](../src/writing/Editor.tsx) renders Markdown with CodeMirror. [Session](../src/writing/session.ts) preserves drafts and position. [Setup](../src/writing/SetupWizard.tsx) owns the first run.                                                           |
| Markdown and dates       | [Vault](../src-tauri/src/vault.rs) checks paths and writes files. [Ledger](../src-tauri/src/mac/ledger.rs) tracks journal entries and versions. [Tasks](../src-tauri/src/tasks.rs) edits checkboxes. [Ledger views](../src/writing/Ledger.tsx) render Today and Calendar.                                                                          |
| Voice capture            | [Rust capture state](../src-tauri/src/mac/voice.rs) owns holds, retries and vault writes. [Swift](../src-tauri/src/mac/Voice.swift) handles audio, transcription, clippings and Apple frameworks. [Listening](../src-tauri/src/mac/Listening.swift) draws the pointer panel. [build.rs](../src-tauri/build.rs) compiles both Swift files together. |
| Commands and suggestions | [Spoken commands](../src-tauri/src/mac/ledger/voice_tasks.rs) recognize explicit requests. [Insight sources](../src-tauri/src/mac/ledger/insights.rs) select saved prose. [Analysis](../src/writing/useInsights.ts) and [review](../src/writing/TodayInsights.tsx) connect it to Today.                                                            |

The Mac startup path runs independently of the [Windows capture archive](../WINDOWS_HANDOFF.md). Some compatibility modules compile in the shared test suite.

## Preserve the writing

When changing capture or storage, follow a thought all the way to disk.

1. **A typed edit** enters the window’s save queue. The app retains the draft until a write succeeds and compares the previous content before replacing a note. Check a second editor’s change with both conflict choices.
2. **A shortcut hold** gets an ID, folder and speech language. The native panel stays out of the way of the front app. Release stops audio before transcription. A retry reuses the recorded destination and checks existing bytes.
3. **A successful capture** writes any PNG and the transcript before optional model work. A direct task uses the recording day and a stable task ID. If its write fails, the saved note survives. Test a retry with a blocked `Daily/` folder.
4. **A model result** must respect later edits. A changed or opened note gets a separate clipping suggestion. Reviewable tasks keep their source quote and require approval. Test with Apple Intelligence disabled as well.

See [the folder layout](guide.md#inside-your-notes-folder) before changing a file format.

## From a build to an alpha

The [Mac workflow](../.github/workflows/macos.yml) tests branches and pull requests, runs the listening and voice checks, builds the app and checks its signature, microphone description, audio input entitlement, version and arm64 architecture. The **Ritual-Mac** artifact contains the ZIP and its SHA-256 file. The separate insights check in [QA](../QA.md) is a local step.

For an authorized release, align the versions in [package.json](../package.json), [Cargo.toml](../src-tauri/Cargo.toml), [tauri.conf.json](../src-tauri/tauri.conf.json) and their lockfiles. Include `releases/v<version>.md` in the tagged commit. A matching `vX.Y.Z-alpha.N` tag push triggers prerelease publication after verification. A main-branch commit containing `[publish-alpha]` retries publication from the existing tag. It builds the tagged tree, so edits made later on main stay out of that release.

[First alpha installation and checksum](../releases/v0.1.0-alpha.1.md) · [Product direction](../VISION.md)
