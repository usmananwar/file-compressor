---
status: accepted
---

# Never flatten a PDF page

Flattening every page to a bitmap is how most PDF compressors reach 5–10× savings on scans, and it was the first instinct here. We rejected it: it deletes the text layer, links and form fields, and it makes most text PDFs 5–10× *larger*, because a 300 KB vector document becomes several megabytes of rasterised pages.

Instead, the app only ever re-encodes image objects **in place**, and Page Class is decided by what is visible rather than by whether text exists. That is what lets an OCR'd scan — a full-page photo with invisible text beneath it — get the big image win while keeping its searchable text, since PDF text is positioned in page space rather than in the image's pixel grid.

Trade-off accepted: we give up the single largest lever on scanned PDFs (downsampling a composite page as one unit), and we accept a weaker PDF story than the .NET or JVM ecosystems offer. In exchange, "the text is still there" becomes a property we can state without caveats.
