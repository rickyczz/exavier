# Credits and notices

Exavier for Windows is an independent adaptation. This v1.0.0 source candidate has not been released. It is distributed under the GNU General Public License, version 3 or later. See [LICENSE](LICENSE) for the full license and warranty disclaimer. The corresponding source archive includes the Rust application, embedded interface, tests, scripts and Cargo lockfile.

- [Vorssaint Utils](https://github.com/vorssaint/vorssaint-utils/tree/21781eed37f3344795974cf7c8a3cfc9eccc7e5a) © 2026 Vorssaint, GPL-3.0-or-later. The feature catalog, availability model, panel sections, layout proportions, island workflows and local agent readers informed this Windows implementation. On 26 December 2026 the Exavier contributors adapted those structures to Rust, Win32, Windows Runtime and an embedded web interface. The original project maintains its own [trademark policy](licenses/Vorssaint-Trademarks.md).
- Exavier Teleprompter (source revision `83c02bd9a70f561608ca0a57a93309c067f94454`) and the earlier Windows preview established the name and prompting workflow. The Windows voice and word tracking code uses WinMM and an optional Vosk module.
- [Textream](https://github.com/f/textream/tree/46d4c9fd2042a0e0a4c6d5e51cd0b05d7ae34b1a) © 2026 Fatih Kadir Akin, [MIT](licenses/Textream.txt). Prompting workflow reference.
- [Lucide](https://lucide.dev/) 1.96.0. Selected paths are bundled in `ui/icons.json`. See the [Lucide and Feather notices](licenses/Lucide.txt).
- [Lobe Icons](https://github.com/lobehub/lobe-icons) 1.107.0, [MIT](licenses/Lobe-Icons.txt). Selected provider artwork is embedded in `ui/providers.js`. Exavier adapts its sizing and gradient identifiers.
- [rrule 0.14.0](https://github.com/fmeringdal/rust-rrule/tree/3843456f739d399cfbeff81288c36a66e8e38b83) © 2021 Fredrik Meringdal and Ralph Bisschops. The [MIT license](licenses/RRule-MIT.txt) is included from the upstream workspace root.
- Rust, the Windows bindings, SQLite through rusqlite, and other build and runtime libraries are listed in [Rust dependency notices](licenses/Rust-Dependencies.txt). See also [Rust](licenses/Rust.txt), [Apache 2.0](licenses/Apache-2.0.txt), [winapi](licenses/Winapi.txt) and [LLVM-MinGW](licenses/LLVM-MinGW.txt).
- [webview2-rs](https://github.com/wravery/webview2-rs) © 2021 Bill Avery, [MIT](licenses/WebView2-Rust.txt). The Windows x64 loader in this build matches [Microsoft.Web.WebView2 1.0.3800.47](https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47). The Microsoft [license](licenses/WebView2-LICENSE.txt) and [notices](licenses/WebView2-NOTICE.txt) are included. The Evergreen runtime is a separate Windows component.
- Windows per-app audio policy interface identifiers and device-name conventions were cross-checked against [EarTrumpet interop](https://github.com/File-New-Project/EarTrumpet/tree/master/EarTrumpet/Interop/MMDeviceAPI). Exavier defines its own Rust calls and does not include EarTrumpet code or binaries.

## Optional packages

The application and source archives exclude the following downloads. Each is requested separately by the user and checked against pinned lengths and SHA-256 values in `src/speech.rs` or `src/video.rs`.

- [Vosk 0.3.45](https://pypi.org/project/vosk/0.3.45/) and [vosk-model-small-en-us-0.15](https://alphacephei.com/vosk/models) for offline English speech recognition. The runtime comes from the win_amd64 wheel. The model comes from Alpha Cephei. See [Vosk source](https://github.com/alphacep/vosk-api) and the [Apache 2.0 license](licenses/Apache-2.0.txt).
- [imageio-ffmpeg 0.8.2](https://pypi.org/project/imageio-ffmpeg/0.8.2/) supplies an optional Windows FFmpeg 9.0.2 executable for local media conversion. See [imageio-ffmpeg](https://github.com/imageio/imageio-ffmpeg), [FFmpeg](https://ffmpeg.org/) and the [FFmpeg licensing information](https://ffmpeg.org/legal.html) before redistributing third-party builds.

Vorssaint, Spotify, Windows, Microsoft Edge, provider names and other third-party marks identify their respective products. Exavier uses a distinct logo and has no endorsement from those projects.
