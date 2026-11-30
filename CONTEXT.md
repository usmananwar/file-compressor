# File Compressor

A desktop app that shrinks PDF, PNG and JPG files, first on Windows and later on other platforms.

## Language

**Source File**:
The original file the user hands to the app, in one of the supported File Types.
_Avoid_: input, original, target

**Output File**:
The compressed file the app produces from a Source File.
_Avoid_: result, destination, compressed copy

**File Type**:
One of the formats the app accepts today: PDF, PNG, JPG.
_Avoid_: format, extension, mime

**Compression Mode**:
The per-file choice of whether the Output File may differ in content from the Source File.
_Avoid_: level, preset, profile, strength

**Lossless Mode**:
A Compression Mode in which the Output File decodes to exactly the same content as the Source File, even though its bytes differ.
_Avoid_: optimize, max compression, best quality

**Lossy Mode**:
A Compression Mode in which the Output File may decode to different content than the Source File, provided it still clears the Quality Floor of the chosen Quality Preset.
_Avoid_: smart compression, auto, aggressive

**Quality Preset**:
A named choice available in Lossy Mode that sets how hard the encoder hunts for size, never how much visible quality may be lost.
_Avoid_: level, strength, compression level, mode

**Quality Floor**:
The perceptual score an Output File must reach or exceed before the app will accept it as the result of a Quality Preset.
_Avoid_: quality target, threshold, score, metric

**Protected Content**:
The parts of a Source File that no compression run may alter: PDF text, vectors, links and form fields; PNG transparency; EXIF orientation; and the ICC colour profile.
_Avoid_: metadata, extras, attachments, fidelity, side data

**Strippable Metadata**:
Data that does not affect how a file renders — GPS position, camera model, author, timestamps — and may be removed only when the user opts in.
_Avoid_: EXIF, properties, tags

**Text Layer**:
The selectable, searchable text a PDF page carries, independent of what is drawn on that page.
_Avoid_: OCR text, embedded text, content, words

**Text Page**:
A PDF page whose visible content is drawn from text and vectors.
_Avoid_: normal page, vector page, digital page

**Scanned Page**:
A PDF page whose visible content is one full-page image, whether or not a Text Layer sits beneath it.
_Avoid_: image page, bitmap page, photo page

**Page Class**:
The label a PDF page gets — Text Page or Scanned Page — which is decided by what is visible, not by whether text exists.
_Avoid_: page type, kind, category

**Flatten**:
Replacing a PDF page with a single rendered bitmap and discarding every other object on that page.
_Avoid_: rasterize, burn in, bake, render out

**In-Place Re-encode**:
Replacing one image object inside a PDF page with a recompressed version of itself, leaving every other object on the page untouched.
_Avoid_: flatten, swap, substitute, rewrite

**Already Optimal**:
The result of a run whose best Output File would not be strictly smaller than its Source File, in which case no Output File is written.
_Avoid_: skipped, failed, no change, unchanged, no-op

**Output Name**:
The name given to an Output File — the Source File's name with a suffix inserted before the extension that marks it as compressed.
_Avoid_: filename, target, destination, new name

**Local-Only Processing**:
The property that every run completes on the user's own machine, with no Source File or Output File ever leaving it.
_Avoid_: offline mode, on-device, privacy mode, local mode

**Verified**:
The state of an Output File that has been measured against its own promise — the Quality Floor in Lossy Mode, decoded-content identity in Lossless Mode — and passed.
_Avoid_: passed, ok, valid, checked, good

**Run Report**:
The record shown after a run, holding one row per Source File with its sizes, savings, preset and verification state.
_Avoid_: results, log, summary, output list

**Batch**:
A set of Source Files submitted to the app together in a single run.
_Avoid_: queue, list, job, group, selection

**Batch Default**:
The Compression Mode and Quality Preset applied to every Source File in a Batch, which any individual file may override.
_Avoid_: global setting, default mode, preset

**Screenshot-Like**:
An image dominated by flat colour regions and sharp edges — a captured user interface rather than a photograph — which the app treats as text-bearing.
_Avoid_: screenshot, UI image, graphic, vector

**Outcome**:
The final state recorded for a Source File in a Run Report — Compressed, Already Optimal, or Failed.
_Avoid_: result, status, state, verdict

**Failed**:
The outcome of a Source File the app could not process at all, recorded with a plain-language reason.
_Avoid_: error, broken, skipped, invalid

**Visually Lossless**:
The strictest Quality Preset, whose Quality Floor sits at the point SSIMULACRA2 stops reporting a perceptible difference.
_Avoid_: high quality, best quality, max, lossless

**Compact**:
A Quality Preset that spends more encoding effort than Visually Lossless — tighter chroma subsampling and a DPI cap on scans — while staying above the visibility threshold.
_Avoid_: balanced, medium, normal, standard

**Tiny**:
The most aggressive Quality Preset: maximum encoder effort and the lowest Quality Floor that still sits above the visibility threshold.
_Avoid_: smallest, aggressive, extreme, max

## Relationships

- A compression run takes exactly one **Source File** and produces at most one **Output File**
- A run ends either with a written **Output File** or with an **Already Optimal** result, never both
- **Already Optimal** is not a failure
- Every **Source File** in a Batch ends with exactly one **Outcome**
- A **Failed** Source File produces no **Output File** and never aborts the Batch
- **Already Optimal** and **Failed** are distinct **Outcomes**
- A **Source File** is never modified, moved or deleted by any run
- An **Output File** sits in the same folder as its **Source File** and carries an **Output Name**
- An existing file at the same **Output Name** is replaced by a later run, so re-running a **Batch** is idempotent
- Every run is **Local-Only Processing**, and a run requires no network connection
- Every written **Output File** is **Verified**
- A **Run Report** has exactly one row per **Source File** in the run
- A **Screenshot-Like** image defaults to **Lossless Mode**, and reaches **Lossy Mode** only through an explicit override
- A JPG **Source File** defaults to **Lossy Mode** with the **Visually Lossless** Quality Preset
- Every **Source File** has exactly one **File Type**
- Every **Source File** in a run has exactly one **Compression Mode**
- A **Batch Default** sets the Compression Mode and Quality Preset for every file in a **Batch**, and any single file may override it
- **Lossless Mode** and **Lossy Mode** are the only two **Compression Modes**
- A **Quality Preset** exists only inside **Lossy Mode**, and each one sets exactly one **Quality Floor**
- Every **Quality Floor** sits above the visibility threshold, so **Verified** means the same thing under every **Quality Preset**
- An Output File produced in **Lossy Mode** must clear the **Quality Floor** of the chosen **Quality Preset**
- When a **File Type** cannot honour the chosen **Compression Mode**, the run either falls back to the *stricter* of the two modes with a note, or reports **Failed** with a reason; it never falls back to the weaker one
- **Protected Content** survives every run in both **Compression Modes**; only image sample data may change
- **Strippable Metadata** is disjoint from **Protected Content**, and never affects whether an Output File clears its **Quality Floor**
- Every PDF page has exactly one **Page Class**, and every **Text Layer** is **Protected Content**
- A **Text Page** is never **Flattened** and never re-encoded as a whole
- A **Scanned Page** is handled by **In-Place Re-encode**, so a Text Layer beneath it survives
- **Flatten** is never performed by the app, on any page of any class
- The **Quality Floor** is judged only on the image data the run actually re-encodes

## Example dialogue

> **Dev:** "If the user picks **Lossless Mode** for a PNG, can the **Output File** still be a different size in bytes?"
> **Domain expert:** "Yes — that's the whole point. Lossless means the pixels are identical when decoded, not that the file is byte-identical. We're allowed to re-pack the same image more efficiently."

> **Dev:** "If the 'Visually lossless' **Quality Preset** produces a file that scores just under its **Quality Floor**, do we ship it anyway?"
> **Domain expert:** "No. That's the difference between us and a slider. The floor is a gate, not a suggestion — we step the quality back up and encode again, and if the result still isn't smaller we report the file as **Already Optimal** and write nothing."

> **Dev:** "An OCR'd scan is a photo with invisible text under it. Which pipeline gets it?"
> **Domain expert:** "The image one. It's a **Scanned Page** because that's what you see. We **In-Place Re-encode** the image and the **Text Layer** never notices — it's positioned in page space, not in the image's pixel grid."

> **Dev:** "And a page with a real text layer plus a small logo in the corner?"
> **Domain expert:** "That's a **Text Page**. The logo gets re-encoded, the text does not, and we never **Flatten** it."

> **Dev:** "I dropped a folder of JPGs with **Lossless Mode** selected. Nothing came out. Is that a bug?"
> **Domain expert:** "It's the rule working. There is no lossless JPEG re-encode here, so the only alternatives are re-encoding lossily — which breaks the one promise that mode makes — or writing nothing. So the file is **Failed**, the note names the fix, and the other files in the **Batch** still run."
> **Dev:** "And the same folder with **Lossy Mode** selected, where half the files are PNG?"
> **Domain expert:** "Those come back **Compressed** and **Verified**, with a note saying PNG was optimised losslessly. Falling back to a stricter mode is honest; falling back to a weaker one would not be."

## Flagged ambiguities

- "without losing naked eye details" is operationalized as a **Quality Floor** computed by SSIMULACRA2, but the actual floor values are not yet calibrated against a real file corpus.
- "EXIF" is ambiguous in everyday use: it holds orientation (**Protected Content**) and GPS/camera data (**Strippable Metadata**) in the same block, so the word alone must never be used to mean either.
- **"Visually Lossless" is not "Lossless Mode"** — one is a Quality Preset inside Lossy Mode, the other is a Compression Mode. The UI must never shorten either to "lossless", and this confusion is guaranteed if we do.
- The three rungs are named, but their **Quality Floor** values are unset pending calibration, and the rung names are UI copy that may change.
- **PNG is lossless-only in v1.** Palette quantization needs `libimagequant` (GPL-3.0 or commercial), which a permissively licensed project cannot use, so PNG has no **Lossy Mode** until a licence decision changes that.
- **The UI exposes none of this vocabulary.** Compression Mode, Quality Preset, Batch Default and Quality Floor are engine concepts only (ADR 0009). The user drops files and presses one button. Do not put these words back into the UI without an explicit product decision.
