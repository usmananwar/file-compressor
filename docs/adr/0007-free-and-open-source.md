---
status: accepted
---

# Free, open source, permissively licensed

The differentiator is trust: a compressor that handles wedding photos and signed contracts wins by being *provably* incapable of uploading them. Open source is the strongest form of that proof — stronger than any privacy policy — and it also removes payment infrastructure, licence servers and piracy handling from the build.

Decision: MIT OR Apache-2.0, following the Rust convention. Source public, binaries free, distributed via GitHub Releases and winget. A code-signing certificate is still worth buying, because an unsigned installer undermines the same trust the licence is meant to earn.

Trade-off accepted: no revenue, and anyone may fork and sell it.

This is the least reversible decision in the project — a published MIT snapshot stays MIT forever. It also settles the PNG question by elimination: `libimagequant` is GPL-3.0 or commercial, and neither is compatible with a permissive licence, so PNG ships lossless-only.

Escape hatch, if lossy PNG ever becomes essential: build a *separate* GPL-3.0 variant that links `libimagequant`, while keeping the permissive core. That is a distribution decision, not a relicence, and it keeps the main product usable by people whose employers forbid GPL software.
