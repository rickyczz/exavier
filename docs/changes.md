# Exavier changelog

## 1.0.0 — unreleased security review candidate

- About displays Exavier v1.0; package and executable metadata retain SemVer 1.0.0.
- Explicitly restrict WebView2 initial navigation to the bundled local document.
- Retain read-sharing locks and reject reparse points before optional speech/video runtime loading. Exclusively create scratch files to avoid overwriting pre-existing paths.
- Upgrade bundled SQLite to resolve RUSTSEC-2026-0459 and ZIP handling to a patched version with header consistency verification. Native checks required before release.
- This is not a claim that the earlier Defender detection was incorrect or that a release is safe.

## [0.4.1](https://github.com/rickyczz/exavier/releases/tag/v0.4.1) · December 26, 2026 (archived; do not download while detection is under review)

- The island widens when a song and a timer are active. Open either one to control it while the other stays visible. A running AI tool can appear beside both.
- **AI usage** groups today’s activity by session and shows token counts and USD costs for today, 7 days and 30 days. It uses reported costs first and estimates the rest where a rate is available.
- **Network** keeps upload and download graphs and session totals. Local addresses have been removed.
- Public Windows builds remap local project and profile paths in Rust diagnostics.

## 0.4.0 · Windows preview

- Introduced the compact tray panel with configurable tabs, a movable desktop island and a feature catalog.
- Added Spotify and Windows media controls, per-app audio, live system graphs and a focus timer.
- Added separate app and island colors, saved layouts and a live width preview.
- Added a single read-only calendar source and local file conversion.

See the [user guide](guide.md) for setup and the [Windows port guide](../PORT.md) for supported features and limits.
