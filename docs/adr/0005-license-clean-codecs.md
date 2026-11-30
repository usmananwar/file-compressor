---
status: accepted
---

# Only license-clean codecs, and no AGPL in the bundle

PDF tooling splits sharply on license. Ghostscript and MuPDF are the two most capable options and both are AGPL-3.0 (or a paid commercial licence), which is incompatible with shipping a closed-source installer. We chose `qpdf` (Apache-2.0) for structural work — object streams, unused objects, encryption detection — and `lopdf` (MIT) for replacing image XObjects in place. For images: jpegli/mozjpeg for JPEG, oxipng for PNG, libjxl for AVIF/JXL and for SSIMULACRA2.

Trade-off accepted: `qpdf` plus `lopdf` is materially more work than one Ghostscript invocation, and we lose Ghostscript's mature image downsampling, so DPI capping must be implemented ourselves.

Consequence that reaches the product, not just the code: palette quantization is the only real lossy-PNG lever, and `libimagequant` is GPL-3.0 or commercial. Until we either buy a licence or accept GPL for the whole app, **PNG has no lossy path** — which is tolerable, because lossy PNG is mostly a workaround for photos that should be JPEG anyway.

Escape hatch, if it ever matters: driving a *user-installed* Ghostscript is distribution-neutral and does not bundle AGPL code. It is acceptable only as an optional, never-bundled path, and it cannot be the default, because a compressor that silently depends on software the user may not have is worse than one that does less.
