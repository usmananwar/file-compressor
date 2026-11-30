//! Lossy JPEG re-encoding, gated on the Quality Floor.
//!
//! The search is the product. We do not pick a quality and hope; we binary
//! search for the *lowest* quality whose decoded result still clears the floor,
//! which is the smallest file the promise allows. If nothing clears the floor,
//! or everything that clears it is bigger than the source, the caller gets
//! `None` and the file is reported Already Optimal.
//!
//! Metadata is carried over deliberately: the EXIF block verbatim (it holds the
//! orientation tag, which is Protected Content) and the ICC profile re-chunked
//! by the encoder. Neither affects the score.

use image::RgbImage;
use jpeg_encoder::{ColorType, Encoder, SamplingFactor};

use crate::error::EngineError;
use crate::presets::{PresetSpec, Subsampling};
use crate::quality;
use crate::types::Preset;

/// One acceptable encode, ready to be compared against the Source File's size.
#[derive(Debug)]
pub struct Attempt {
    pub bytes: Vec<u8>,
    /// The worst-tile SSIMULACRA2 score of this encode.
    pub score: f64,
    pub quality: u8,
}

/// A JPEG's metadata, as much of it as we are obliged to preserve.
#[derive(Debug, Default)]
struct Metadata {
    /// The TIFF payload of the EXIF APP1 segment, without the `Exif\0\0` header.
    exif: Option<Vec<u8>>,
    /// The reassembled ICC profile from one or more APP2 segments.
    icc: Option<Vec<u8>>,
}

/// Find the smallest encode that clears the floor, or `None` if none does.
///
/// The simple default searches both chroma modes and keeps whichever result is
/// smaller. This matters for scans: 4:2:0 can score around 45 on a document even
/// at high quality, while 4:4:4 clears the same floor and still saves 50–80%.
/// A preset that explicitly names a chroma mode keeps its fixed behaviour.
pub fn compress(
    source_bytes: &[u8],
    source_rgb: &RgbImage,
    spec: PresetSpec,
) -> Result<Option<Attempt>, EngineError> {
    let metadata = extract_metadata(source_bytes);

    if spec.preset == Preset::Readable {
        let mut best: Option<Attempt> = None;

        for subsampling in [Subsampling::FourTwoZero, Subsampling::FourFourFour] {
            let mut variant = spec;
            variant.subsampling = subsampling;
            if let Some(attempt) = search(source_rgb, variant, &metadata)? {
                let smaller = best
                    .as_ref()
                    .is_none_or(|current| attempt.bytes.len() < current.bytes.len());
                if smaller {
                    best = Some(attempt);
                }
            }
        }

        return Ok(best);
    }

    search(source_rgb, spec, &metadata)
}

/// Binary search the quality range for one fixed chroma mode.
fn search(
    source_rgb: &RgbImage,
    spec: PresetSpec,
    metadata: &Metadata,
) -> Result<Option<Attempt>, EngineError> {
    let mut low = i32::from(spec.quality_min);
    let mut high = i32::from(spec.quality_max);
    let mut best: Option<Attempt> = None;

    while low <= high {
        let quality = u8::try_from((low + high) / 2).unwrap_or(spec.quality_max);

        let bytes = encode_at(source_rgb, quality, spec, metadata)?;
        let decoded = decode(&bytes)?;
        let measured = quality::measure(source_rgb, &decoded, spec.floor)?;

        if measured.passed {
            let smaller = best
                .as_ref()
                .is_none_or(|current| bytes.len() < current.bytes.len());
            if smaller {
                best = Some(Attempt {
                    bytes,
                    score: measured.worst,
                    quality,
                });
            }
            high = i32::from(quality) - 1;
        } else {
            low = i32::from(quality) + 1;
        }
    }

    Ok(best)
}

fn encode_at(
    rgb: &RgbImage,
    quality: u8,
    spec: PresetSpec,
    metadata: &Metadata,
) -> Result<Vec<u8>, EngineError> {
    let (width, height) = rgb.dimensions();
    if width > u32::from(u16::MAX) || height > u32::from(u16::MAX) {
        return Err(EngineError::TooLarge { width, height });
    }

    let sampling = match spec.subsampling {
        Subsampling::FourFourFour => SamplingFactor::F_1_1,
        Subsampling::FourTwoZero => SamplingFactor::F_2_2,
    };

    let mut buffer = Vec::new();
    {
        let mut encoder = Encoder::new(&mut buffer, quality);
        encoder.set_sampling_factor(sampling);
        encoder.set_optimized_huffman_tables(spec.optimize_huffman);

        if let Some(exif) = &metadata.exif {
            encoder
                .add_exif_metadata(exif)
                .map_err(|err| EngineError::Encode(format!("could not attach EXIF: {err}")))?;
        }
        if let Some(icc) = &metadata.icc {
            encoder
                .add_icc_profile(icc)
                .map_err(|err| EngineError::Encode(format!("could not attach ICC profile: {err}")))?;
        }

        encoder
            .encode(
                rgb.as_raw(),
                u16::try_from(width).unwrap_or(u16::MAX),
                u16::try_from(height).unwrap_or(u16::MAX),
                ColorType::Rgb,
            )
            .map_err(|err| EngineError::Encode(err.to_string()))?;
    }

    Ok(buffer)
}

/// Decode a JPEG with `jpeg-decoder`, not the `image` crate.
///
/// This is not a preference. `image` 0.25 mis-decodes 4:2:0 JPEGs written by
/// `jpeg-encoder` — the same bytes decode correctly in Windows Photo Viewer and
/// in `jpeg-decoder`, but come out solid green through `image`. That made the
/// Quality Floor reject *every* subsampled encode, so ordinary JPGs came back
/// "Already optimal" instead of smaller. `jpeg-decoder` is also what the
/// encoder's own test suite uses.
pub fn decode_rgb(bytes: &[u8]) -> Result<RgbImage, EngineError> {
    let mut decoder = jpeg_decoder::Decoder::new(bytes);
    decoder
        .read_info()
        .map_err(|err| EngineError::decode("JPEG", err))?;

    let info = decoder
        .info()
        .ok_or_else(|| EngineError::decode("JPEG", "no frame header"))?;

    if info.pixel_format != jpeg_decoder::PixelFormat::RGB24 {
        return Err(EngineError::decode(
            "JPEG",
            format!("unsupported pixel format {:?}", info.pixel_format),
        ));
    }

    let raw = decoder
        .decode()
        .map_err(|err| EngineError::decode("JPEG", err))?;

    RgbImage::from_raw(u32::from(info.width), u32::from(info.height), raw).ok_or_else(|| {
        EngineError::decode("JPEG", "the decoded data is not the expected size")
    })
}

fn decode(bytes: &[u8]) -> Result<RgbImage, EngineError> {
    decode_rgb(bytes)
}

/// A JPEG that never reaches its end-of-image marker is truncated.
///
/// This matters because the `image` decoder happily pads missing rows with grey
/// rather than failing. Without this check a half-downloaded photo would be
/// reported Already Optimal, which is a misdiagnosis: the file is broken, not
/// optimal. Nothing is written either way, so this is about telling the truth.
#[must_use]
pub fn is_truncated(bytes: &[u8]) -> bool {
    let Some(start) = scan_start(bytes) else {
        return true;
    };
    !bytes[start..]
        .windows(2)
        .any(|pair| pair[0] == 0xFF && pair[1] == 0xD9)
}

/// Offset of the first entropy-coded byte, i.e. just past the start-of-scan
/// header. Returns `None` if the segment table is malformed.
fn scan_start(bytes: &[u8]) -> Option<usize> {
    let mut cursor = 2; // past SOI

    while cursor + 4 <= bytes.len() {
        if bytes[cursor] != 0xFF {
            return None;
        }
        let marker = bytes[cursor + 1];

        if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            cursor += 2;
            continue;
        }
        if marker == 0xD9 {
            return None;
        }

        let length = usize::from(u16::from_be_bytes([bytes[cursor + 2], bytes[cursor + 3]]));
        if length < 2 {
            return None;
        }
        if marker == 0xDA {
            return Some(cursor + 2 + length);
        }

        cursor += 2 + length;
    }

    None
}

/// Walk the JPEG marker segments and collect EXIF and ICC.
///
/// Deliberately dumb: it reads the segment table, stops at the first scan, and
/// does not interpret TIFF. That is enough to move Protected Content across
/// unchanged, which is all it has to do.
fn extract_metadata(bytes: &[u8]) -> Metadata {
    let mut metadata = Metadata::default();
    let mut icc_parts: Vec<(u8, Vec<u8>)> = Vec::new();
    let mut cursor = 2; // past SOI

    while cursor + 4 <= bytes.len() {
        if bytes[cursor] != 0xFF {
            break;
        }
        let marker = bytes[cursor + 1];

        // Standalone markers carry no length.
        if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            cursor += 2;
            continue;
        }
        // Start of scan: compressed data follows, and nothing we need is past it.
        if marker == 0xDA || marker == 0xD9 {
            break;
        }

        let length = usize::from(u16::from_be_bytes([bytes[cursor + 2], bytes[cursor + 3]]));
        if length < 2 || cursor + 2 + length > bytes.len() {
            break;
        }
        let payload = &bytes[cursor + 4..cursor + 2 + length];

        if marker == 0xE1 {
            if let Some(tiff) = payload.strip_prefix(b"Exif\0\0") {
                metadata.exif = Some(tiff.to_vec());
            }
        } else if marker == 0xE2 {
            if let Some(rest) = payload.strip_prefix(b"ICC_PROFILE\0") {
                if rest.len() > 2 {
                    icc_parts.push((rest[0], rest[2..].to_vec()));
                }
            }
        }

        cursor += 2 + length;
    }

    if !icc_parts.is_empty() {
        icc_parts.sort_by_key(|(sequence, _)| *sequence);
        let mut profile = Vec::new();
        for (_, part) in icc_parts {
            profile.extend_from_slice(&part);
        }
        metadata.icc = Some(profile);
    }

    metadata
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A JPEG header with an EXIF segment and a two-part ICC profile, no image
    /// data. Enough to exercise the segment walker.
    fn synthetic_jpeg() -> Vec<u8> {
        let mut bytes = vec![0xFF, 0xD8];

        let exif_payload = b"Exif\0\0MM\0*FAKE-TIFF";
        bytes.extend_from_slice(&[0xFF, 0xE1]);
        bytes.extend_from_slice(&((exif_payload.len() + 2) as u16).to_be_bytes());
        bytes.extend_from_slice(exif_payload);

        for (sequence, body) in [(2u8, &b"SECOND"[..]), (1u8, &b"FIRST"[..])] {
            let mut payload = b"ICC_PROFILE\0".to_vec();
            payload.push(sequence);
            payload.push(2);
            payload.extend_from_slice(body);

            bytes.extend_from_slice(&[0xFF, 0xE2]);
            bytes.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
            bytes.extend_from_slice(&payload);
        }

        bytes.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x02]);
        bytes
    }

    #[test]
    fn exif_is_captured_without_its_header() {
        let metadata = extract_metadata(&synthetic_jpeg());
        assert_eq!(metadata.exif.as_deref(), Some(&b"MM\0*FAKE-TIFF"[..]));
    }

    #[test]
    fn icc_parts_are_reassembled_in_sequence_order() {
        let metadata = extract_metadata(&synthetic_jpeg());
        assert_eq!(metadata.icc.as_deref(), Some(&b"FIRSTSECOND"[..]));
    }

    #[test]
    fn a_jpeg_without_metadata_yields_nothing() {
        let metadata = extract_metadata(&[0xFF, 0xD8, 0xFF, 0xDA, 0x00, 0x02]);
        assert!(metadata.exif.is_none());
        assert!(metadata.icc.is_none());
    }
}
