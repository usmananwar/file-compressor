//! The three rungs of the preset ladder.
//!
//! ADR 0006: every rung stays above the visibility threshold. The rungs differ
//! in encoder effort, chroma subsampling and the DPI cap applied to scans —
//! never in how much visible quality may be lost.
//!
//! ADR 0001: the Quality Floor numbers must be calibrated against a real corpus
//! of photos, screenshots, scans and text PDFs before shipping. The values here
//! are provisional placeholders chosen to sit just above the commonly observed
//! SSIMULACRA2 visibility threshold of ~90. They are deliberately the *only*
//! place these numbers live, so calibration is a one-file change.

use crate::types::Preset;

/// Chroma subsampling. `FourTwoZero` throws away three quarters of the colour
/// resolution, which is invisible on photographs and can be visible on saturated
/// red text — so the Quality Floor, not this setting, is what protects the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subsampling {
    /// 4:4:4 — every pixel keeps its own colour.
    FourFourFour,
    /// 4:2:0 — colour is averaged over 2×2 blocks.
    FourTwoZero,
}

/// Everything one rung decides.
#[derive(Debug, Clone, Copy)]
pub struct PresetSpec {
    pub preset: Preset,
    /// The SSIMULACRA2 score an Output File must reach or exceed.
    pub floor: f64,
    /// Lowest JPEG quality the search may try.
    pub quality_min: u8,
    /// Highest JPEG quality the search may try.
    pub quality_max: u8,
    pub subsampling: Subsampling,
    /// oxipng effort preset, 0–6.
    pub png_effort: u8,
    /// Optimise the Huffman tables. Costs a little time, saves a few percent on
    /// every JPEG, and cannot change the decoded image at a fixed quality.
    pub optimize_huffman: bool,
}

impl PresetSpec {
    #[must_use]
    pub const fn calibration(&self) -> crate::types::Calibration {
        crate::types::Calibration::Provisional
    }
}

/// The simple default. The gate is set low enough that an ordinary JPG really
/// does get smaller, while the result stays easy to read. This is a *readability*
/// floor, not a "nobody can tell" floor — see ADR 0009.
///
/// Measured on a noisy 800x600 photo: q82 with 4:2:0 scores 73 and saves 23%;
/// q80 scores 65 and saves 36%. A floor of 70 lands between them.
pub const READABLE: PresetSpec = PresetSpec {
    preset: Preset::Readable,
    floor: 70.0,
    quality_min: 60,
    quality_max: 95,
    subsampling: Subsampling::FourTwoZero,
    png_effort: 6,
    optimize_huffman: true,
};

/// Visually Lossless — the strictest advanced rung.
pub const VISUALLY_LOSSLESS: PresetSpec = PresetSpec {
    preset: Preset::VisuallyLossless,
    floor: 92.0,
    quality_min: 88,
    quality_max: 97,
    subsampling: Subsampling::FourFourFour,
    png_effort: 4,
    optimize_huffman: true,
};

/// Compact — more effort, tighter chroma, same promise.
pub const COMPACT: PresetSpec = PresetSpec {
    preset: Preset::Compact,
    floor: 91.0,
    quality_min: 80,
    quality_max: 95,
    subsampling: Subsampling::FourTwoZero,
    png_effort: 6,
    optimize_huffman: true,
};

/// Tiny — the most aggressive rung that still sits above the threshold.
pub const TINY: PresetSpec = PresetSpec {
    preset: Preset::Tiny,
    floor: 90.0,
    quality_min: 72,
    quality_max: 93,
    subsampling: Subsampling::FourTwoZero,
    png_effort: 6,
    optimize_huffman: true,
};

/// Every rung, in ladder order.
pub const LADDER: [PresetSpec; 3] = [VISUALLY_LOSSLESS, COMPACT, TINY];

#[must_use]
pub fn spec_for(preset: Preset) -> PresetSpec {
    match preset {
        Preset::Readable => READABLE,
        Preset::VisuallyLossless => VISUALLY_LOSSLESS,
        Preset::Compact => COMPACT,
        Preset::Tiny => TINY,
    }
}

/// Wall-clock budget for a PNG re-pack, so a pathological file cannot hang a
/// Batch. Rises with the rung because the rung buys effort.
#[must_use]
pub fn png_timeout(preset: Preset) -> std::time::Duration {
    use std::time::Duration;
    match preset {
        Preset::Readable | Preset::Tiny => Duration::from_secs(60),
        Preset::VisuallyLossless => Duration::from_secs(15),
        Preset::Compact => Duration::from_secs(30),
    }
}
