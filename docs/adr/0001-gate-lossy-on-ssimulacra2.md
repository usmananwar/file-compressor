---
status: accepted
---

# Gate lossy compression on SSIMULACRA2

We need a measurable definition of "visually lossless" so the Quality Floor is a checked property rather than a marketing claim. SSIMULACRA2 correlates best with human ratings among the practical options, and its 0–100 scale maps cleanly onto a floor (≈90 as the initial visually-lossless target).

Trade-off accepted: roughly 2–3× encode time and a libjxl C++ dependency, in exchange for a metric that does not certify visibly degraded images the way SSIM does.

Two obligations this creates:

- The floor must be calibrated on our own corpus of real files before release, not copied from a blog post.
- Screenshots of UI text need separate calibration, because every metric in this family is tuned on natural photographs and underweights text degradation.
