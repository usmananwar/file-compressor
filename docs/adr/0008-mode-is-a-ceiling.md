---
status: accepted
---

# Mode is a ceiling, not a floor

Mode says how much quality the user is willing to lose. Lossless means *none*: the output must decode to exactly the source's pixels. Lossy means *only what stays invisible*: the Quality Floor decides the rest.

That definition decides what happens when a format cannot honour the request, and there are three such cases today:

- **PNG in Lossy Mode** falls back to Lossless, with a note. PNG has no lossy path in this version (ADR 0007), and a lossless re-pack is strictly the safer thing to hand back. The user asked for smaller; they get smaller, and nothing changed that they can see.
- **PDF in Lossy Mode** does the same, for the same reason: image re-encoding inside PDFs is not implemented yet, so the structural repack runs and the note says so.
- **JPG in Lossless Mode** fails, with a reason and a remedy. There is no lossless JPEG re-encode without coefficient-domain transcoding, and every alternative is worse than saying so: silently re-encoding at quality 100 still loses quality, and silently doing nothing is indistinguishable from a bug.

The asymmetry is deliberate. A downgrade is safe when the fallback is *stricter* than what was asked for; it is dishonest when the fallback is *weaker*. So Lossy → Lossless is allowed and explained, and Lossless → Lossy is refused and explained.

Trade-off accepted: JPG files in Lossless Mode produce no output at all, which will read as a failure to someone who selected Lossless globally and dropped a folder of photos. The note names the fix ("switch this file to Lossy Mode"), and the alternative — a global Lossless mode that quietly destroys the thing it promises to preserve — is the failure this project exists to avoid.

When coefficient-domain JPEG transcoding arrives, the JPG case moves from the failure column to the fallback column and this ADR's second paragraph needs revisiting. The rule itself does not.
