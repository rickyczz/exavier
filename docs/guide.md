# Exavier user guide

[Overview](../README.md) · v1.0 source candidate (not released) · [Shortcuts](#shortcuts) · [Privacy and recovery](#privacy-and-recovery)

## Start here

1. This is an unreleased v1.0 source candidate. Do not install until release security checks have passed.
2. After a release is verified, run `Exavier.exe` next to `WebView2Loader.dll`. Only use the approved release. It uses the Microsoft [Evergreen WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). No administrator privileges, Rust installation or local server are required to run it.
3. The 316 px panel opens with **Keep awake**, **Sound**, **System** and **Network**. Open **Settings → Features** to add or uninstall tools, including the defaults. Bundled tools work offline. **Settings → Downloads** manages the optional video encoder and English word tracker.
4. Use **Settings → General** to select a light, dark, system or solid background. The app and island each have their own color picker. **Panel layout** lets you move or hide tabs, adjust panel size, change the opening view and save up to eight named layouts.
5. Drag the header to move the panel. Click outside or use the close button to minimize it into a small island at the top of the screen. Select the Exavier logo on the island to restore the panel. Pin the panel to keep it open when switching apps.
6. Left-click the tray icon to toggle the panel. Check the tray overflow if Windows hides it. Right-click for shortcuts and Quit. Running the executable again brings back the existing panel.
7. To start automatically, enable **Settings → General → Launch at sign-in**. **Start in the tray** keeps the panel hidden on launch. If you move the app to a different folder, turn Launch at sign-in off and back on from the new copy.

## Dynamic Island

Click the readout or chevron to expand. Use the pin to keep the island open, and the up arrow to collapse it. The grip moves the island to any point on a display. Exavier saves that position and keeps the island inside the work area when its size changes.

Under **Settings → Dynamic Island**, choose a screen, select one of nine anchors or lock your custom position. Drag **Expanded width** to see the actual window resize from 332 to 640 logical pixels. On a smaller screen Windows limits its width to available space. The preview ends a few seconds after release.

Select a clock, CPU load, network speed, volume, Keep awake status or just the logo for the compact view. Turn on **Show activity** to see music, a timer or stopwatch, and a running AI tool together. The island widens as activities start and shrinks when they finish.

For music and a countdown, install **Timers** under **Settings → Features**. Include **Now playing** and **Timers** under **Settings → Dynamic Island → Island sections**. Start a timer in Keep awake and play a song on this PC. Click the track to expand the player with timer controls, or click the countdown to expand the timer with a small player. You can pause either one independently. A paused timer stays visible until reset. Optional gestures support scrolling, horizontal swipes and Shift plus the wheel.

## Shortcuts

| Default shortcut | Action |
| --- | --- |
| `Ctrl+Alt+Space` | Toggle the tray panel |
| `Ctrl+Alt+K` | Open Command bar when installed |
| `Ctrl+Alt+V` | Open Quick panel when installed |
| `Ctrl+Alt+R` | Open the radial menu after you install it |
| `Ctrl+1` through `Ctrl+8` | Switch between visible tabs |
| `Ctrl+,` | Open General settings |
| `Esc` | Go back or hide the current surface |

Change or clear shortcuts in **Settings → Shortcuts**. Windows may reserve some combinations. Conflicts appear beside the affected shortcut.

If a feature needs a companion, the **Setup needed** label opens the missing choices. Usage alerts need a processor or memory reading. The live meter needs Dynamic Island and its Now playing section. You decide which additional tools to install.

## Sound and Spotify

Start playback on this PC. Exavier automatically prefers an active Spotify desktop session. The player appears in Sound and on the island when a [Windows media session](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssession) is available. Artwork, seek, previous, play, pause, next, shuffle and repeat depend on what the player shares with Windows. No Spotify password or developer key is required.

Expand **Output** to see the microphone and device selector. Select an app icon to mute or unmute it. Exavier uses its Windows icon where available and a fallback when it cannot read that icon. Under **Settings → Sound**, choose Compact rows, App icons or Detailed. Detailed rows include output routing. Use the section arrows to collapse the player, devices and mixer independently.

Under **Settings → Sound**, select **Prefer Spotify**, **Spotify only**, **Windows current** or a detected app. Launch Spotify or its web player here if needed. If the desktop handler is unavailable, Connect falls back to the web player and selects Windows current. Browsers can expose a single shared session. Remote devices, Spotify account data, queue editing and catalog searches are outside the local transport.

Under **Settings → Sound**, install and enable **Device priority** to rank up to 12 outputs and 12 inputs. Apply now uses the first connected item in each list. Exavier switches automatically when the highest available choice changes. Starting the app or editing a list leaves your current choice alone. Device rankings stay on this PC and are excluded from backups.

## AI usage

Open **Settings → AI usage**, install the feature, enable access and choose the local tools you use. Exavier reads supported usage metadata for Codex, Claude Code, OpenCode, GitHub Copilot CLI and Cursor. Click the file icon to choose one specific log or OpenCode database when automatic discovery misses it.

Choose a provider or **All sources**. **Today** lists each session with its first and last recorded activity in local time, token count and cost since midnight. Select **Show more sessions** for older entries. The **7 days** and **30 days** rows open the matching usage and cost breakdowns. Both periods include today.

Expand the cost row for the USD breakdown. Exavier uses amounts reported by the local tool first, including an explicit zero. Where a price is missing, it estimates the API equivalent of input, cache reads, cache writes and output for recognized models. **Partial** shows how many records could be priced. **Cost unavailable** means there was insufficient information.

These are local estimates. Your subscription may cover usage. Credits, service tiers, tool fees, taxes and discounts can change the actual charge. The bundled standard text API rates were checked on December 26, 2026 against [OpenAI](https://developers.openai.com/api/docs/pricing), [Anthropic](https://platform.claude.com/docs/en/about-claude/pricing) and [Google](https://ai.google.dev/gemini-api/docs/pricing). Calculations stay on this PC. Only limits reported by the tool appear, and project names are hidden by default.

## Calendar

Open **Settings → Calendar**, install Calendar and choose one read-only source. Use a shared link for automatic refresh or a local file for a private export.

- In [Google Calendar](https://support.google.com/calendar/answer/37648), open the calendar’s settings and find **Integrate calendar**. Copy **Secret address in iCal format** into Exavier. Keep the link private. Some organizations disable this option.
- For [Apple Calendar](https://support.apple.com/en-gb/guide/icloud/-mm6b1a9479/icloud), use a public iCloud calendar link beginning with `webcal://` or `https://`. Anyone with a public link can read the calendar. Use a local export to avoid publishing a private calendar.
- For a local file, select **Choose file** and pick a UTF-8 `.ics` export. Exavier sees updates saved to that file. A one-time export does not track account changes on its own.

Choose a day to see events in your local time. The reader checks a remote link every 15 minutes and a file every minute while Calendar is enabled. **Refresh** checks immediately. A failed refresh leaves the last events in memory. A replacement is saved only after a successful read. **Disconnect** removes the protected link or path without changing the source calendar. This connection does not edit events, send invitations or sign in to an account.

## File converter

Install **Settings → Clipboard & files → File converter**. Choose the source and destination formats, select an input file, then save a new copy. Conversion stays on this PC.

| Input | Output |
| --- | --- |
| CSV or TSV | JSON or the other table format |
| JSON array of flat objects | CSV or TSV |
| Markdown | Plain text or a self-contained HTML page |
| Plain text | Rich text or a self-contained HTML page |

Use UTF-8 input up to 4 MB. Tables need a unique, nonempty header row or matching object keys. Table-to-JSON keeps values as strings. Spreadsheet exports reject formula-like text. Markdown export keeps link and image labels as text and escapes raw HTML. **Image tools** and **Video converter** are separate options.

## Other tools

- **App switcher** searches windows and can filter by display. Enable **Live previews** to see a temporary [Windows thumbnail](https://learn.microsoft.com/en-us/windows/win32/dwm/thumbnail-ovw) when hovering or using Tab. Windows must have room beside, above or below the panel. The preview closes on exit, scroll, movement or dismissal.
- **Window layout** works on the selected app. Try a half, corner, third, sixth, center, fill or next display. Undo restores the placement before the first snap. Windows may restrict elevated or fixed-size targets.
- **Utilities → Shelf** accepts files, text and links. Drop files from Explorer or use Add file. Copy references back to Explorer or select a filename to reveal it. Removing a reference leaves the original untouched.
- **Utilities → Teleprompter** accepts UTF-8 scripts. Brackets mark stage cues. Timed mode works offline. Voice mode advances while you speak. Words mode needs the optional English download. Play requests microphone access in voice and word modes. Use Space to pause, arrow keys to step and Home to restart.
- **Settings → Window controls → Mouse** lets you install and change scroll speed. Windows pointer settings return to their prior values when you disable the feature or exit.

## Network

The panel and island show download and upload speeds plus the amount received and sent this session. Reset the session totals with the circular arrow. The monitor sends only these four aggregate readings to the interface.

## Privacy and recovery

This build uses `%LOCALAPPDATA%\Exavier\Compact\settings.json`. It leaves previous versions’ files in their existing folders. Notes, snippets and the last script are plain text inside `library.json` in the same folder. The WebView2 profile and any optional packages live there too. Keep sensitive material out of shared backups. Clipboard history and Shelf references are held in memory for this session. Turning them off clears their contents.

The AI reader runs only after activation. It reads local records to extract usage and activity. Exavier does not upload prompts, scripts, screenshots or microphone audio. The app requests optional downloads when selected and reads the single Google or iCloud feed you connect. Windows protects the saved calendar link or file path in `calendar.dat` for your user account. Calendar events are kept in memory. Disable or uninstall Calendar to pause refresh and keep the saved connection, or disconnect first to forget it. Windows, the WebView2 runtime, browsers and linked applications have their own network and privacy settings.

**Settings → Backup & restore** exports preferences. Notes, scripts, history, downloaded files, custom source paths, calendar connections and the main panel coordinates are excluded. Layouts include the relative island position. Imported settings leave calendar sync and sensitive watchers off. To recover from an unreadable settings file, quit Exavier and rename `settings.json` to `settings.previous.json`. Preserve `library.json`.

To remove Exavier, disable launch at sign-in, quit it, and remove the extracted folder. Keep the local data folder if you want your documents. Removing the data folder also removes saved work and installed packages.

## Launch options

The same executable accepts `--panel`, `--settings`, `--sound`, `--ai`, `--quick`, `--command`, `--reader` and `--quit`. These route to the running instance when present. `--reader` opens the script editor. `--ai` opens the consent page until AI access is enabled.

See [PORT.md](../PORT.md) for the feature map, Windows differences and build instructions. The proposed source archive would be `Exavier-1.0.0-Source.zip` once verification is complete. Keep it with the binary when sharing this release. See [LICENSE](../LICENSE) and [THIRD_PARTY.md](../THIRD_PARTY.md).
