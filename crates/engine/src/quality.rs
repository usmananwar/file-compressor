//! The Quality Floor, measured with SSIMULACRA2 (ADR 0001).
//!
//! Two choices here are worth understanding before changing them.
//!
//! **Tiles.** A 50-megapixel photo held as two f32 RGB buffers, plus the
//! intermediate linear-RGB and XYB copies, peaks in the gigabytes. So the image
//! is scored in overlapping 1024px tiles instead. This is not a shortcut: the
//! score reported is the *worst* tile, so a single bad region rejects the whole
//! encode. The gate is stricter than a whole-image score, never looser.
//!
//! **Early exit.** The first tile that falls under the floor stops the scan,
//! because one failure is already a failure. This is what keeps a rejected
//! quality level cheap.

use image::RgbImage;
use ssimulacra2::{compute_frame_ssimulacra2, ColorPrimaries, Rgb, TransferCharacteristic};

use crate::error::EngineError;

/// Side of one scoring tile.
const TILE_EDGE: u32 = 1024;
/// How much neighbouring tiles share, so an artifact on a seam is not missed.
const TILE_OVERLAP: u32 = 64;
/// SSIMULACRA2 refuses anything smaller than this.
const MIN_EDGE: u32 = 8;

/// The outcome of measuring one Output File against its Source File.
#[derive(Debug, Clone, Copy)]
pub struct Score {
    /// The lowest tile score. This is the number the floor is compared against.
    pub worst: f64,
    pub tiles: u32,
    pub passed: bool,
    /// Origin of the tile that produced `worst`. Under early exit this is the
    /// first tile that failed, not necessarily the global minimum — which is
    /// exactly what a caller who wants to look at the damage wants to see.
    pub worst_at: (u32, u32),
}

/// Score `distorted` against `reference` and compare the worst region to `floor`.
///
/// Both images must have identical dimensions, because SSIMULACRA2 compares
/// pixel for pixel. A dimension change is a design error, not a quality question.
pub fn measure(
    reference: &RgbImage,
    distorted: &RgbImage,
    floor: f64,
) -> Result<Score, EngineError> {
    if reference.dimensions() != distorted.dimensions() {
        return Err(EngineError::Quality(format!(
            "cannot compare a {}x{} image with a {}x{} image",
            reference.width(),
            reference.height(),
            distorted.width(),
            distorted.height()
        )));
    }

    let (width, height) = reference.dimensions();
    if width < MIN_EDGE || height < MIN_EDGE {
        return Err(EngineError::Quality(format!(
            "a {width}x{height} image is too small for SSIMULACRA2 to judge"
        )));
    }

    let xs = tile_starts(width);
    let ys = tile_starts(height);

    let mut worst = f64::INFINITY;
    let mut worst_at = (0, 0);
    let mut tiles = 0;

    for y in ys {
        for &x in &xs {
            let tile_w = TILE_EDGE.min(width - x);
            let tile_h = TILE_EDGE.min(height - y);

            let a = image::imageops::crop_imm(reference, x, y, tile_w, tile_h).to_image();
            let b = image::imageops::crop_imm(distorted, x, y, tile_w, tile_h).to_image();

            let score = score_pair(&a, &b)?;
            tiles += 1;
            if score < worst {
                worst = score;
                worst_at = (x, y);
            }

            if worst < floor {
                return Ok(Score {
                    worst,
                    tiles,
                    passed: false,
                    worst_at,
                });
            }
        }
    }

    Ok(Score {
        worst,
        tiles,
        passed: true,
        worst_at,
    })
}

/// Whole-image score, for tests and for images small enough to fit one tile.
pub fn measure_whole(reference: &RgbImage, distorted: &RgbImage) -> Result<f64, EngineError> {
    score_pair(reference, distorted)
}

fn score_pair(a: &RgbImage, b: &RgbImage) -> Result<f64, EngineError> {
    compute_frame_ssimulacra2(to_ssim_input(a)?, to_ssim_input(b)?)
        .map_err(|err| EngineError::Quality(err.to_string()))
}

fn to_ssim_input(image: &RgbImage) -> Result<Rgb, EngineError> {
    let data = image
        .pixels()
        .map(|p| {
            [
                f32::from(p[0]) / 255.0,
                f32::from(p[1]) / 255.0,
                f32::from(p[2]) / 255.0,
            ]
        })
        .collect::<Vec<_>>();

    Rgb::new(
        data,
        image.width() as usize,
        image.height() as usize,
        TransferCharacteristic::SRGB,
        ColorPrimaries::BT709,
    )
    .map_err(|err| EngineError::Quality(format!("could not prepare pixels for scoring: {err}")))
}

/// Tile origins along one axis. The final tile is pinned to the edge so the
/// right and bottom margins are always covered.
fn tile_starts(length: u32) -> Vec<u32> {
    if length <= TILE_EDGE {
        return vec![0];
    }

    let step = TILE_EDGE - TILE_OVERLAP;
    let last = length - TILE_EDGE;
    let mut starts: Vec<u32> = (0..=last).step_by(step as usize).collect();
    if starts.last().copied() != Some(last) {
        starts.push(last);
    }
    starts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(width: u32, height: u32) -> RgbImage {
        RgbImage::from_fn(width, height, |x, y| {
            image::Rgb([
                (x % 256) as u8,
                (y % 256) as u8,
                ((x + y) % 256) as u8,
            ])
        })
    }

    #[test]
    fn identical_images_score_one_hundred() {
        let a = gradient(64, 64);
        let score = measure_whole(&a, &a).unwrap();
        assert!(score > 99.0, "identical images scored {score}");
    }

    #[test]
    fn a_visible_difference_fails_a_high_floor() {
        let a = gradient(128, 128);
        let b = RgbImage::from_fn(128, 128, |x, y| {
            image::Rgb([((x * 3) % 256) as u8, (y % 256) as u8, 40])
        });
        let result = measure(&a, &b, 90.0).unwrap();
        assert!(!result.passed, "expected a failure, got {result:?}");
    }

    #[test]
    fn tile_starts_cover_both_edges() {
        assert_eq!(tile_starts(512), vec![0]);
        let starts = tile_starts(3000);
        assert_eq!(starts.first().copied(), Some(0));
        assert_eq!(starts.last().copied(), Some(3000 - TILE_EDGE));
    }

    #[test]
    fn dimension_mismatch_is_rejected() {
        let a = gradient(64, 64);
        let b = gradient(64, 32);
        assert!(measure(&a, &b, 90.0).is_err());
    }

    #[test]
    fn tiny_images_are_rejected_with_a_reason() {
        let a = gradient(4, 4);
        let err = measure(&a, &a, 90.0).unwrap_err();
        assert!(err.reason().contains("too small"));
    }
}
