---
status: accepted
---

# Tauri for the desktop shell, Rust for the engine

The compression engine is C/C++ in practice (libjxl, libjpeg-turbo/mozjpeg, oxipng, qpdf or Ghostscript), so the shell must ship those binaries cleanly on Windows and still port to macOS and Linux later. Tauri gives a 5–10 MB installer, native-speed Rust for orchestration, and one codebase that crosses platforms without a rewrite.

Trade-off accepted: a Rust learning curve, and a weaker PDF story than .NET or the JVM — expect to shell out to `qpdf` and Ghostscript rather than stay pure Rust.

Two consequences worth naming now:

- SSIMULACRA2 has no drop-in in `sharp`/libvips, so every stack needed a native addon or a bundled CLI; that is what made Tauri competitive rather than merely smaller. Whether we link a Rust port or drive libjxl over FFI must be settled by a spike that proves bit-exact agreement with libjxl, because a metric that disagrees with the reference is not a metric.
- Explorer integration (right-click "Compress with…") is a Windows-only shell feature. It is worth building, but it must live behind a platform-specific boundary so it cannot leak into the shared core.
