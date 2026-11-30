---
status: accepted
---

# Every preset stays visually lossless

Competing tools all ship an aggressive mode, and aggressive modes win benchmark tables. We deliberately do not: all three presets — Visually Lossless, Compact, Tiny — clear a Quality Floor above the visibility threshold, and differ only in encoder effort, chroma subsampling and the DPI cap applied to scans.

The reasoning is that the badge is the product. If Tiny allowed visible damage, "Verified" would mean three different things depending on a dropdown, and a user would have to remember which one they picked. With this rule it means exactly one thing, always, and the app can be recommended for someone's wedding photos without a caveat.

Trade-off accepted: we will lose "smallest output" comparisons, and users who genuinely want maximum compression at any cost have to go elsewhere. The spread between our presets is modest — roughly 10–20%, not 3×.

This is easy to revisit later as an *added* rung below Tiny, because adding a preset does not change what the existing three mean. It would be hard to revisit as a change to what Verified means, which is why the invariant is recorded here rather than left to UI copy.
