---
status: accepted
---

# No network at runtime

Offloading AVIF and JPEG XL encoding to a server would be faster than shipping native binaries to every machine, cheaper to operate than maintaining per-platform builds, and would give one codebase across Windows, macOS and Linux. We rejected it: the files people compress are personal photos, signed contracts and medical scans, and an upload makes privacy a disclaimer instead of a property.

Decision: every run completes locally, with no account and no upload. The compression engine is bundled.

Trade-off accepted: encodes are CPU-bound on the user's hardware, the installer carries the codec binaries, and there is no telemetry to tell us how the app is actually used.

This is a one-way door in commercial terms. A future cloud tier would have to be a separate, explicitly opted-in surface — it cannot be described as the same app, or the privacy claim stops being true for the product as a whole.
