# Third-party notices

File Compressor is licensed under MIT OR Apache-2.0. Those two texts are in
`LICENSE-MIT` and `LICENSE-APACHE` at the repository root. This file records the
licences of the components that ship with the application. It is a notice, not
legal advice.

## Bundled binary

- **qpdf 12.4.2** (`src-tauri/resources/qpdf/`), Apache-2.0. Used for lossless
  PDF repacking and verification. Its copyright notice and licence text are in
  `src-tauri/resources/qpdf/LICENSE.txt`.

## Rust dependencies with non-standard terms

- **jpeg-encoder 0.7.1** is licensed `(MIT OR Apache-2.0) AND IJG`. The IJG terms
  apply to the IJG-derived portions of the encoder, and are reproduced in
  `licenses/IJG.txt`. They require acknowledgement in documentation — this file
  is that acknowledgement — and prohibit using the JPEG name to imply that this
  application is endorsed by the Independent JPEG Group.
- The webview stack pulls in **cssparser**, **cssparser-macros**, **selectors**,
  **dtoa-short** and **option-ext**, which are MPL-2.0. MPL-2.0 is file-level
  copyleft: if you modify those files, the modified files must stay under MPL.
  Unmodified use in a binary is fine, and the sources are public in the crates.io
  packages locked in `Cargo.lock`.

No AGPL, GPL-only or SSPL component is linked into or bundled with the app. ADR
0005 explains why: Ghostscript and MuPDF were rejected for that reason.

## Checking this yourself

The full dependency licence list comes from Cargo metadata:

```powershell
$json = cargo metadata --format-version 1 | ConvertFrom-Json
$json.packages | Select-Object name, version, license | Sort-Object name
```

The Node side has one development-only package, `@tauri-apps/cli` (Apache-2.0 /
MIT). It is not part of the shipped binary.

## Assets

The application icon was generated for this project from simple shapes. The
bitmap font in the calibration harness is a standard 5×7 pattern written for
this repository. Neither is third-party artwork.
