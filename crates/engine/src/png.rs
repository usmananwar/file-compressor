//! Lossless PNG re-packing through oxipng.
//!
//! PNG has no Lossy Mode in this version (ADR 0007: `libimagequant` is GPL-3.0
//! or commercial, which a permissively licensed app cannot link). So every PNG
//! takes this path, and the result is verified by decoding both sides and
//! comparing pixels at 16-bit precision — a check that also catches the
//! bit-depth reductions oxipng performs, which are lossless but easy to get
//! wrong in a library upgrade.

use image::{GenericImageView, ImageFormat};
use indexmap::IndexSet;
use oxipng::{Options, StripChunks};

use crate::error::EngineError;
use crate::presets::{png_timeout, PresetSpec};

/// Chunks that affect how a PNG renders. Everything else is Strippable Metadata.
const KEEP_WHEN_STRIPPING: [[u8; 4]; 9] = [
    *b"iCCP", // ICC colour profile — Protected Content
    *b"sRGB", // standard colour space
    *b"cICP", // coding-independent code points
    *b"gAMA", // gamma
    *b"cHRM", // chromaticity
    *b"pHYs", // pixel density, i.e. DPI
    *b"acTL", // APNG animation control
    *b"fcTL", // APNG frame control
    *b"fdAT", // APNG frame data
];

pub fn compress(
    source_bytes: &[u8],
    spec: PresetSpec,
    strip_metadata: bool,
) -> Result<Vec<u8>, EngineError> {
    let mut opts = Options::from_preset(spec.png_effort);

    // Never change interlacing: it does not change the pixels, but it does
    // change how the file is consumed, and that is not ours to decide.
    opts.interlace = None;

    opts.strip = if strip_metadata {
        StripChunks::Keep(KEEP_WHEN_STRIPPING.into_iter().collect::<IndexSet<_>>())
    } else {
        StripChunks::None
    };

    opts.timeout = Some(png_timeout(spec.preset));

    let out = oxipng::optimize_from_memory(source_bytes, &opts)
        .map_err(|err| EngineError::Encode(format!("oxipng could not re-pack this PNG: {err}")))?;

    verify_identical(source_bytes, &out)?;
    Ok(out)
}

/// Decoded-content identity, which is what Lossless Mode promises.
fn verify_identical(source: &[u8], output: &[u8]) -> Result<(), EngineError> {
    let before = image::load_from_memory_with_format(source, ImageFormat::Png)
        .map_err(|err| EngineError::decode("source PNG", err))?;
    let after = image::load_from_memory_with_format(output, ImageFormat::Png)
        .map_err(|err| EngineError::decode("output PNG", err))?;

    if before.dimensions() != after.dimensions() {
        return Err(EngineError::Verification(format!(
            "dimensions changed from {}x{} to {}x{}",
            before.width(),
            before.height(),
            after.width(),
            after.height()
        )));
    }

    // 16-bit comparison, so a 16-to-8-bit reduction cannot pass as "identical".
    if before.to_rgba16().as_raw() != after.to_rgba16().as_raw() {
        return Err(EngineError::Verification(
            "decoded pixels differ from the source".to_string(),
        ));
    }

    Ok(())
}
