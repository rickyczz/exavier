# Windows port and build guide

## What maps across

The reference is [Vorssaint Utils at 21781ee](https://github.com/vorssaint/vorssaint-utils/tree/21781eed37f3344795974cf7c8a3cfc9eccc7e5a). The teleprompter follows the earlier Exavier Teleprompter fork. This release contains 51 entries in `ui/catalog.json`. It is a Windows implementation with its own identity and a subset of the full macOS inventory.

| Reference area | Windows implementation | Limits and differences |
| --- | --- | --- |
| Features, permissions and settings | Bundles, feature search and filters, individual install and activation, offline tools, optional packages, JSON backup | Removing a bundled feature hides its tools and stops its service. Its code stays inside the executable. Bundles preserve downloaded files. |
| Menu panel | 316 logical pixels by default, four initial tabs and eight reorderable sections, persistent header and footer, adjustable width, height cap, labels, icons, colors, tray information and eight saved layouts | A rounded Win32 popup uses the active display's work area. Closing an unpinned panel or changing focus minimizes it to a movable island. A separate position lock keeps the island at its chosen anchor. |
| Window management | Search with app icons, display filters, optional live switcher previews, activation, minimize, maximize, restore, close with confirmation, 21 layout choices, next display and undo | Minimized and protected windows may have no preview. macOS Dock behavior, Spaces ordering, auto-quit policies and system-wide quit protection are absent. |
| Mouse and keyboard | Focus after pointer dwell, scroll speed, pointer acceleration, configurable shortcuts and reusable text snippets | No system-wide keystroke recorder, global text expansion, key remapping, button debounce or scroll interception. |
| Files | Searchable clipboard history with pins, auto-clear, plain-text paste, Shelf, link cleanup, recent downloads, notes, snippets and local table or document conversion | Clipboard history is text-only and starts on activation. Shelf references are temporary. Finder patches and disk-image installers do not apply. |
| Sound | Core Audio mixer, Windows app icons, three layouts, collapsible groups, system and per-app volume, mute, input and output selectors, device priority, app output routing, microphone controls and pinned mixer rows | Hardware and Windows determine supported endpoints. App routing uses a versioned, undocumented interface and falls back to Windows Volume mixer. Some apps need playback restarted. There is no amplification above 100% or virtual audio driver. |
| Now playing | Spotify-first selection, Spotify-only selection, current Windows media, specific apps, artwork, seek, transport, shuffle, repeat and an optional peak meter | Uses metadata supplied through Windows media sessions. No account login, remote queue, online lyrics or playback history service. |
| Island and AI | The island shows concurrent music, timer and AI activity with individual controls. It also supports pinning, gestures, calendars, local AI cost estimates, Bluetooth accessories, recent downloads and notes. | Accessory batteries depend on exposed device properties. No system notification scraping, webcam, screen watcher or mascot. |
| Calendar | One Google or public iCloud subscription, or a local iCalendar file. Read-only event list with day markers, provider time zones, common recurring rules, exceptions and all-day events | No account sign-in or write-back. Sync covers the previous 12 months, the current month and the next 18. More details below. |
| Energy and monitoring | Keep awake, timed focus, stopwatch, compatible display brightness, CPU, GPU engines, RAM, network, storage, battery, device lists, threshold alerts and tray percentages | Keep awake prevents idle sleep. Lid-close and power-button policy still applies. Metrics unavailable on a machine stay blank. No fan control, kernel driver or Apple sensor APIs. |
| Tools | Command bar, favorite panel, radial menu, calculator, unit conversion, scratchpad, teleprompter, color picker, Windows OCR, image conversion, optional video conversion | Snipping Tool handles screenshots and screen recording. Available capture functions depend on the installed Windows release. |
| System maintenance | Search and sort registered desktop apps, open Windows uninstall controls, cleanup, Store and update pages | Removal and updates run in their native Windows interfaces. No unattended deletion of leftover files, package manager, port manager or forced process termination. |

See the [user guide](docs/guide.md) for controls. The app is unsigned. Test a release on the intended machine before relying on a hardware integration.

## Local storage and calendar

The 0.4 application class and the `Exavier\Compact` profile are separate from older previews. Stop old versions before use to avoid shortcut conflicts. The new profile starts with the compact defaults. The saved layout manager stores visual settings including colors, fold states, island sections and a monitor-relative drag position.

`src/calendar.rs` uses current-user Windows DPAPI to store one calendar link or path in `calendar.dat`. `src/download.rs` accepts HTTPS requests for supported Google Calendar and iCloud publishing endpoints. Calendar fetches disable cookies, authentication and redirects. `src/ical.rs` reads UTF-8 calendar data up to 8 MB. A worker holds the agenda in memory and sends just the selected month to the UI. A canceled or stale worker cannot overwrite a later choice. Activity stops when the feature is off.

The reader supports local, UTC and IANA time zones, a small set of Windows zone aliases, ordinary daily to yearly recurrence, exception dates and individual replacements. Sub-daily or unusual rules, custom VTIMEZONE definitions and every possible provider extension are outside this implementation. Bounded expansion limits large calendars to 24,000 input events, 12,000 expanded occurrences and 600 entries per month. Unsupported rules can appear as single occurrences.

`src/converter.rs` accepts bounded UTF-8 input and creates separate local outputs through the Windows file picker. It limits conversion to 100,000 records, 512 columns and a 24 MB output. Markdown rendering suppresses image and link destinations. Relational joins, nested JSON, PDF editing and office suite formats are outside its scope.

## Local usage readers

| Tool | Automatic discovery |
| --- | --- |
| Codex | `CODEX_HOME\sessions` or `%USERPROFILE%\.codex\sessions` |
| Claude Code | `CLAUDE_CONFIG_DIR\projects` or `%USERPROFILE%\.claude\projects` |
| OpenCode | `XDG_DATA_HOME\opencode\opencode.db` or `%USERPROFILE%\.local\share\opencode\opencode.db` |
| Copilot CLI | `COPILOT_HOME\session-state` or `%USERPROFILE%\.copilot\session-state`, with `events.jsonl` |
| Cursor | `%USERPROFILE%\.cursor\projects`, with `agent-transcripts` JSONL files |

One manually chosen local file can replace discovery for each provider. JSONL reads are incremental. A bounded scan considers up to 1,000 recent files per provider, skips lines larger than 2.5 MB and avoids following symbolic links. OpenCode is queried read-only with a 60,000-row cap. The three time spans use local calendar dates. Model names, reported limits, token counters, task times and optional project names are derived from supported records. Missing counters are never inferred from message text. Counts can be incomplete if logs rotate, a provider changes format or an account uses other machines. A running task expires after 30 minutes without activity.

### Pricing

`src/usage/pricing.rs` contains the offline USD rate table and public price references. Each local record carries either a reported amount, an estimate for a recognized model or no price. The reader selects the most complete copy of a repeated record before aggregating each period, preferring a reported amount at equal token counts. For individual requests, context thresholds include cached input. Cumulative counters without prompt boundaries use the short-context reference rate. Where a write lifetime is missing, the estimate uses the short write rate. Usage with only an undifferentiated token total or without a matching rate stays unpriced. The UI aggregates the same fields across selected providers and rounds the total after summing.

Today's sessions group the same deduplicated records by provider and local session identifier, counting only activity since local midnight. Anonymous records without a stable session key are grouped together. The interface receives time bounds, counts and cost coverage without the session identifiers. Up to 250 recent entries per provider are displayed. Totals include all entries. Run `cargo run --locked --example usage_totals` to print a local summary of enabled sources without project names or conversation content.

## Source layout

- `src/main.rs`, `shell.rs`, `desktop.rs`, `preview.rs` and `web.rs` handle the process, tray, native windows, DPI, shortcuts and the local WebView2 bridge. Windows policy and services live in Rust.
- `src/host.rs`, `actions.rs` and `services.rs` route validated messages, preferences, workers, timers and lifecycle changes.
- `src/audio.rs`, `routing.rs`, `media.rs`, `monitor.rs`, `accessories.rs`, `usage.rs` and `programs.rs` read Windows and local providers.
- `src/ocr.rs`, `download.rs`, `speech.rs` and `video.rs` handle local OCR and optional packages. Rust owns native file selection and limits external launches to known destinations.
- `ui/` contains the embedded HTML, CSS, JavaScript, feature inventory and icons. The executable loads these resources locally. The interface has no server or external scripts.
- `tests/` contains the isolated native window tests, package test, synthetic UI fixtures and browser regression tests.

## Build on Windows x64

Install current stable Rust for Windows x64 and the Visual Studio C++ build tools and Windows SDK for the MSVC target. The shipped package was built with Rust 1.101.0 for `x86_64-pc-windows-gnu` and the UCRT x64 LLVM-MinGW 20261215 distribution. Use one toolchain consistently. The Cargo lockfile pins Rust packages.

```powershell
.\scripts\build.ps1 -Test
.\target\release\Exavier.exe --settings
```

The build script uses your installed toolchain. For the optional local GNU setup, use a Rust GNU installation in `.build\cargo` and `.build\rustup`, and extract LLVM-MinGW as `.build\llvm-mingw-20261215-ucrt-x86_64`. The helper configures Clang and links the GNU support libraries for that environment. The toolchain directories are excluded from the source archive. Use `-Offline` after dependencies are cached.

### Release integrity

The v1.0 source candidate is not a downloadable release. The 0.4.1 Defender detection requires vendor review; do not restore, run or redistribute flagged packages and do not weaken antivirus settings. Before preparing a new release, use a clean review-approved commit and a verified Rust/LLVM toolchain, record exact versions and source commit, audit the locked dependency tree, compile and exercise the reviewed candidate in an isolated environment with Defender enabled, and generate matching checksums and license notices. Scan the exact final artifacts and obtain the independent detection review before publishing. Use versioned immutable release assets where available; do not use the mutable downloads branch for new binaries. Authenticode signing establishes publisher identity, not absence of malware.

Packaging now requires a fresh locked target and rejects an existing version output directory, including attempts to skip the build. Keep prior releases and their source/checksum evidence unchanged.

Release builds remap the project, Cargo and user profile paths in Rust diagnostics. For a separate release folder, use `./scripts/package.ps1 -OutputRoot dist/public`. The versioned archives and `SHA256SUMS.txt` are written below that directory.

Node.js is required only for packaging notices or running UI development tests. The UI ships prebuilt. To regenerate optional icon assets, install Sharp 0.35.6 for Node and unpack lucide-static 1.96.0 under `.build\lucide\package` before running `node scripts/assets.cjs`.

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
.\scripts\package.ps1 -Verify
```

Keep other Exavier instances closed for the package test. It runs the extracted build with its own temporary settings, disabled log readers and empty global shortcuts. The application test closes its own windows on completion.

## Extended tests

- `cargo test --locked --lib live_public_google -- --ignored --nocapture` makes one anonymous HTTPS request to Google's public US holiday calendar. All other calendar tests use synthetic data.
- `scripts\test-ui.ps1 -Offline -Full` exercises the full layout and interaction matrix, including the compact panel, live width preview, calendar and file conversions. Packaging produces the portable Windows and matching source archives in `dist\1.0.0`.

- With a local Playwright installation and Microsoft Edge, run `.\scripts\test-ui.ps1 -Full`. These tests use synthetic data and an offline browser profile. PNGs are written to `test-output`.
- Run `cargo test --test desktop exercise_snap_and_restore -- --ignored --nocapture` on an interactive desktop to exercise all 21 layouts, undo, live preview placement, focus and dismissal against a disposable app window.
- Build with `.\scripts\build.ps1 -DebugBuild`, then run `.\target\debug\Exavier.exe --smoke`. This captures local app windows in a temporary profile. These images can show actual device and media names. Keep them private.
- The ignored library tests exercise an isolated media session, OCR on a generated test image, installed app metadata, hardware enumeration and verified optional packs. Supply the exact pinned archives as `.build\speech.zip`, `.build\english.zip` and `.build\current-video.zip` in the order listed in [THIRD_PARTY.md](THIRD_PARTY.md). Use `cargo test --locked --lib -- --include-ignored --skip live_public_google`. The tests never open a microphone or play a song.
