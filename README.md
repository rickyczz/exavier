<p align="center">
  <img src="docs/exavier.png" width="116" alt="Exavier app icon">
</p>

<h1 align="center">Exavier</h1>

<p align="center">
  A Windows tray app that keeps your music, timers and system stats in reach.<br>
  Pick the tools you want. Pin them anywhere on your desktop.
</p>

<p align="center">
  <strong><a href="https://github.com/rickyczz/exavier/raw/refs/heads/downloads/v0.4.1/Exavier-0.4.1-Windows-x64.zip">Download for Windows x64</a></strong> ·
  <a href="#install">Install</a> ·
  <a href="#features">Features</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="docs/guide.md">User guide</a> ·
  <a href="docs/changes.md">Changelog</a>
</p>
<p align="center">
<script type="text/javascript" src="https://cdnjs.buymeacoffee.com/1.0.0/button.prod.min.js" data-name="bmc-button" data slug="cokefiener" data-color="#FFDD00" data-emoji=""  data-font="Cookie" data-text="Buy me a coffee" data-outline-color="#000000" data-font-color="#000000" data-coffee-color="#ffffff" ></script>
</p>

<p align="center">
  <a href="https://github.com/rickyczz/exavier/releases/latest"><img src="https://img.shields.io/github/v/release/rickyczz/exavier?label=release&amp;color=1679ed" alt="Latest release"></a>
  <a href="#features"><img src="https://img.shields.io/badge/features-51-1679ed" alt="51 selectable features"></a>
  <a href="#install"><img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-1679ed" alt="Windows 10 and 11 x64"></a>
  <a href="PORT.md#build-on-windows-x64"><img src="https://img.shields.io/badge/built%20with-Rust-353b45" alt="Built with Rust"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-1679ed" alt="GPL version 3 or later"></a>
</p>

<p align="center">
  <a href="docs/sound.png"><img src="docs/sound.png" width="23%" alt="Spotify playback and per-app sound sliders"></a>
  <a href="docs/system.png"><img src="docs/system.png" width="23%" alt="CPU, GPU, battery and memory graphs"></a>
  <a href="docs/windows.png"><img src="docs/windows.png" width="23%" alt="App switching, window layouts and controls"></a>
  <a href="docs/focus.png"><img src="docs/focus.png" width="23%" alt="Keep awake and a 25-minute focus timer"></a>
</p>

## Your desktop island

Start a focus timer, put on a playlist and tuck the panel away. The island widens to show the track and the countdown side by side. Click the song to skip a track or the countdown to pause the timer. Both stay in view.

<p align="center">
  <img src="docs/music-timer.png" width="344" alt="Compact island with album art, track title and time remaining">
</p>
<p align="center">
  <img src="docs/music-timer-open.png" width="390" alt="Expanded island with playback controls and an independent timer">
</p>

Drag the island to any display or pick an anchor in **Settings → Dynamic Island**. Change its color, preview the expanded width and choose what appears when nothing is playing.

## Install

1. Download the **[Windows x64 ZIP](https://github.com/rickyczz/exavier/raw/refs/heads/downloads/v0.4.1/Exavier-0.4.1-Windows-x64.zip)**. Quit any running copy of Exavier.
2. Extract the whole folder and run `Exavier.exe`. Keep `WebView2Loader.dll` beside it.
3. Press `Ctrl` + `Alt` + `Space` to open the panel. To start it with Windows, turn on **Settings → General → Launch at sign-in**.

Exavier runs on Windows 10 and 11 x64 with the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). The portable build is unsigned. The [release page](https://github.com/rickyczz/exavier/releases/tag/v0.4.1) links to the [SHA-256 checksums](https://github.com/rickyczz/exavier/raw/refs/heads/downloads/v0.4.1/SHA256SUMS.txt) and [matching source ZIP](https://github.com/rickyczz/exavier/raw/refs/heads/downloads/v0.4.1/Exavier-0.4.1-Source.zip).

## Features

Start with **Keep awake**, **Sound**, **System** and **Network**. In **Settings → Features**, pick from 51 tools or apply a bundle. Removing a tool stops it and hides its controls. Its preferences stay on your PC.

<p align="center">
  <a href="docs/features.png"><img src="docs/features.png" width="740" alt="Features settings with Essentials, Windows, and Battery and quiet bundles"></a>
</p>

| Tool | What you can do |
| --- | --- |
| [Sound and Spotify](docs/guide.md#sound-and-spotify) | Turn a game down without lowering a call. Choose audio outputs, set device priorities and control a player through Windows. |
| [Desktop island](docs/guide.md#dynamic-island) | Keep music, timers and active AI tools visible together. Add calendar events, downloads or a live volume meter. |
| [System and network](docs/network.png) | Watch CPU, GPU and memory usage, check battery life and compare upload and download speeds. |
| [Window controls](docs/guide.md#other-tools) | Find a window by name, preview it, snap it to a corner or move it to another display. |
| [AI usage](docs/guide.md#ai-usage) | Review individual sessions and compare token counts and estimated API costs over 7 and 30 days. |
| [Calendar](docs/guide.md#calendar) | Follow one read-only calendar from Google, iCloud or a local iCalendar file. |
| [Clipboard and files](docs/guide.md#file-converter) | Save snippets, park files on a shelf, copy text from the screen and convert documents, tables or media locally. |
| [Presenter tools](docs/guide.md#other-tools) | Write a script and follow it in a floating teleprompter with timed, voice or word tracking. |
| [Shortcuts](docs/guide.md#shortcuts) | Open favorite tools from a quick panel, command bar or radial menu. |

### What did today’s AI sessions cost?

Enable the sources you use in **Settings → AI usage**. Exavier can read local usage records from Codex, Claude Code, OpenCode, GitHub Copilot CLI and Cursor. It uses the amount recorded by each tool first, then estimates API costs for supported models. Unpriced records still count toward token totals. Your plan may cover some or all of this usage.

<p align="center">
  <a href="docs/day-sessions.png"><img src="docs/day-sessions.png" width="250" alt="Today’s AI sessions with local times, token counts and costs"></a>
  &nbsp;&nbsp;
  <a href="docs/ai-cost-detail.png"><img src="docs/ai-cost-detail.png" width="250" alt="Seven-day USD breakdown by input, cached reads and output"></a>
</p>

<p align="center"><sub>All screenshots use sample data.</sub></p>

## Privacy

Exavier uses local Windows controls and requires no Exavier account. AI usage is opt-in. Scripts, notes and usage calculations stay on your computer. A connected calendar fetches its feed, and optional speech and video packages download when you request them.

Read the [storage and recovery guide](docs/guide.md#privacy-and-recovery) before sharing a backup. To uninstall, turn off **Launch at sign-in**, quit Exavier from the tray and remove the extracted folder. Your saved work stays in `%LOCALAPPDATA%\Exavier\Compact`.

## Build and contribute

On Windows x64 with Rust, the Visual Studio C++ build tools and Windows SDK installed, run the following from the repository root.

```powershell
.\scripts\build.ps1 -Test
.\target\release\Exavier.exe --settings
```

The [Windows build guide](PORT.md#build-on-windows-x64) covers packaging, the GNU toolchain and tests. To [report an issue](https://github.com/rickyczz/exavier/issues), include your Windows version, Exavier version and steps to reproduce. Remove personal details from screenshots and logs.

## Credits and license

Exavier is an independent Windows adaptation of [Vorssaint Utils](https://github.com/vorssaint/vorssaint-utils) with a Rust implementation and its own identity. The teleprompter builds on the earlier Exavier and [Textream](https://github.com/f/textream) workflows.

Released under the [GNU GPL v3 or later](LICENSE). See the [third-party credits and licenses](THIRD_PARTY.md).
