---
status: accepted
---

# One simple setting, gated for readability not invisibility

The first build asked the user to choose Lossy or Lossless, pick one of three presets, and understand a Batch Default with per-file overrides. It also set the quality bar so high that an ordinary JPG usually failed the gate: re-encoding at a score above 92 was larger than the original, so the app reported *Already Optimal* and wrote nothing. That is technically correct and practically useless — the user's one goal is a smaller file.

Decision: the app has one action. Drop files, press Compress, get `.min` copies. The UI no longer mentions modes, presets, batches, Quality Floors or SSIMULACRA2. The engine still has those concepts internally, but they are implementation details, not questions for the user.

The default gate moves from 92 to **70 SSIMULACRA2**, with a quality search from 60 to 95. This is a *readability* threshold, not a "nobody can tell" threshold. On a noisy 800×600 test photo, q82 scores 73 and saves 23%; q80 scores 65 and saves 36%. A floor of 70 lands on q82. ADR 0006 still describes the three hidden advanced rungs; it no longer describes the default.

The default searches **both 4:2:0 and 4:4:4** and keeps the smallest result that clears the floor. One real 14.4 MB colour document scan scores about 45 with 4:2:0 at every quality, so a single-chroma search reported it as already optimal; with 4:4:4 the same file scores 71 at q70 and saves 80%. Photos take the 4:2:0 path, scans take the 4:4:4 path, and the user does not have to know either exists. Advanced rungs keep their explicitly chosen chroma mode.

Two things made this possible and are worth recording together:

1. `image` 0.25 mis-decodes 4:2:0 JPEGs written by `jpeg-encoder` — the same bytes look correct in Windows Photo Viewer and in `jpeg-decoder`, but come out green through `image`. Every 4:2:0 encode therefore scored about −1000 and was rejected. The engine now decodes JPEGs with `jpeg-decoder`, the decoder the encoder's own tests use. Without this fix, no amount of tuning the floor would have made JPGs compress.
2. A regression test checks that a subsampled JPEG keeps its average colour, so a decoder change cannot silently reintroduce the bug.

Trade-off accepted: the strict "visually lossless" promise from ADR 0001 and ADR 0006 is no longer the default. A determined user could still see a difference at 100% zoom. In exchange the tool does the job it was opened for. The badge now says *Done* with a plain "quality checked" note, and the raw score stays available on hover.

If a user later wants a stricter mode, it can be added back as an explicit option without changing the default. That is an addition, not a reversal of this decision.
