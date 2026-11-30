# File Compressor

A small Windows app that makes JPG, PNG and PDF files smaller, on your own computer.

Drop files onto the window, press **Compress**, and each file gets a `.min` copy beside it. The original is never changed. Nothing is uploaded.

Files appear in a table immediately with their **current size**. Each row has an × button to remove it from the list; the header checkbox selects all rows, and **Remove selected** clears them. Removing a file from the list never deletes it from disk.

## Download

Get the latest Windows installer from the [Releases page](https://github.com/usmananwar/file-compressor/releases/latest):

```
https://github.com/usmananwar/file-compressor/releases/latest
```

- [`File.Compressor_0.1.0_x64-setup.exe`](https://github.com/usmananwar/file-compressor/releases/download/v0.1.0/File.Compressor_0.1.0_x64-setup.exe) — installer (recommended)
- [`File.Compressor_0.1.0_x64_en-US.msi`](https://github.com/usmananwar/file-compressor/releases/download/v0.1.0/File.Compressor_0.1.0_x64_en-US.msi) — MSI package

Both are 64-bit. The binaries are not code-signed yet, so Windows SmartScreen may warn on the first run. Build from source below if you would rather verify it yourself.

## System requirements

- **Windows 10 (64-bit) or Windows 11**
- **Microsoft Edge WebView2 Runtime** — included with Windows 11 and recent Windows 10 updates. If missing, install the [WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).
- About **50 MB** of disk space for the app, plus room for the `.min` copies next to your files
- No account and **no internet connection at runtime**

PDF support works out of the box: qpdf is bundled, so there is nothing else to install.

## What it does

- **JPG** is re-encoded at the smallest size that still scores above a readability floor. It tries both colour modes, so photos and document scans each get the best result: a 149 KB test photo came out at 116 KB (23% smaller), and a 14.4 MB colour scan came out at roughly 3 MB (about 80% smaller).
- **PNG** is repacked with exactly the same pixels.
- **PDF** is repacked without changing text, links, forms or images.
- If nothing smaller can be made, the file is reported as **Already small** and nothing is written.
- One bad file does not stop the rest.

The app does not ask about lossy, lossless, presets or batches. Those remain engine details; see ADR 0009 for why they were removed from the UI.

## Building from source

Prerequisites:

- [Rust](https://rustup.rs/) with the MSVC toolchain (`stable-x86_64-pc-windows-msvc`)
- Visual Studio 2022 Build Tools with the **Desktop development with C++** workload, so `link.exe` is available
- [Node.js](https://nodejs.org/) 18+ with npm
- Git

```powershell
npm install
npm run dev      # development window
npm run build    # installers land in target\release\bundle
cargo test -p file-compressor-engine
```

The engine can also be used on its own from Rust without the desktop shell:

```rust
use file_compressor_engine::{compress_batch, Options};

let report = compress_batch(&files, &Options::default());
```

## Decisions

| Decision | Recorded in |
|---|---|
| Quality is measured, not claimed | `docs/adr/0001-gate-lossy-on-ssimulacra2.md` |
| Tauri shell, Rust engine | `docs/adr/0002-tauri-rust-engine.md` |
| PDF pages are never flattened | `docs/adr/0003-never-flatten-pdf-pages.md` |
| No network at runtime | `docs/adr/0004-no-network-at-runtime.md` |
| License-clean codecs only, no AGPL | `docs/adr/0005-license-clean-codecs.md` |
| Advanced rungs stay visually lossless | `docs/adr/0006-all-presets-visually-lossless.md` |
| Free, open source, permissive licence | `docs/adr/0007-free-and-open-source.md` |
| Mode is a ceiling, not a floor | `docs/adr/0008-mode-is-a-ceiling.md` |
| One simple setting, readability gate | `docs/adr/0009-one-simple-setting.md` |
| Domain language (engine-facing) | `CONTEXT.md` |

## Calibration

The floor of 70 was measured with the bundled harness on a synthetic noisy photo, not on a real corpus. To replace it with a measured value:

```powershell
cargo run --release -p file-compressor-engine --bin calibrate -- <corpus-dir>
```

It writes `report.csv` and 4× before/after sheets of the worst-scoring region. Look at the sheets, find the lowest score where you cannot see a difference, and change `READABLE.floor` in `crates/engine/src/presets.rs`.

## Still open

- **PDF image re-encoding.** PDFs are currently repacked losslessly, which saves less than recompressing their images. This is the next big source of savings.
- **PNG stays pixel-identical.** Lossy PNG needs `libimagequant`, which is GPL-3.0 or commercial and incompatible with this project's licence.
- **JPEG metadata stripping.** EXIF orientation and GPS live in the same block, so stripping needs a real EXIF editor. Protected metadata is carried across untouched today.
- **Explorer right-click integration**, and code signing before release.

## Licence

MIT OR Apache-2.0 — `LICENSE-MIT` and `LICENSE-APACHE`. Bundled third-party components and their notices are listed in `THIRD-PARTY-NOTICES.md`. No AGPL component is bundled.

## Status

Working on Windows, not yet released. 29 engine tests pass, including regressions for 4:2:0 JPEG decoding and colour scans. MSI and NSIS installers build successfully. The default setting was verified end to end on a real JPG: 149,422 → 115,695 bytes.
