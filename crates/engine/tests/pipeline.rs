//! End-to-end tests against real files on disk.
//!
//! These are the tests that matter: they exercise the promise, not the parts.
//! A compressed JPG must be smaller *and* score above its floor. A PNG must
//! decode to identical pixels. A bad file must not stop a Batch.

use std::fs::File;
use std::path::{Path, PathBuf};

use file_compressor_engine::{
    compress_batch, compress_file, compress_pairs_with_progress, Calibration, Mode, Options,
    Outcome, Preset,
};
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ImageEncoder, RgbImage};
use jpeg_encoder::{ColorType, Encoder, SamplingFactor};

/// A deterministic, textured image. The high-frequency detail is deliberate: it
/// gives the JPEG encoder real work, so savings are not an artefact of a blank
/// canvas.
fn textured(width: u32, height: u32) -> RgbImage {
    RgbImage::from_fn(width, height, |x, y| {
        let base = (x * 3 + y * 2) % 200;
        let noise = (x.wrapping_mul(7919).wrapping_add(y.wrapping_mul(104_729)) % 17) as u32;
        image::Rgb([
            (base + noise).min(255) as u8,
            ((base / 2 + 40 + noise) % 256) as u8,
            ((255 - base / 2 + noise) % 256) as u8,
        ])
    })
}

fn write_jpeg(path: &Path, image: &RgbImage, quality: u8) {
    let file = File::create(path).expect("create jpeg");
    let mut encoder = Encoder::new(file, quality);
    encoder.set_sampling_factor(SamplingFactor::F_1_1);
    encoder
        .encode(
            image.as_raw(),
            u16::try_from(image.width()).unwrap(),
            u16::try_from(image.height()).unwrap(),
            ColorType::Rgb,
        )
        .expect("encode jpeg");
}

/// A deliberately bloated PNG: fast deflate, no filtering. oxipng has obvious
/// work to do, so the test does not depend on the image crate's tuning.
fn write_bloated_png(path: &Path, image: &RgbImage) {
    let file = File::create(path).expect("create png");
    PngEncoder::new_with_quality(file, CompressionType::Fast, FilterType::NoFilter)
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            image::ExtendedColorType::Rgb8,
        )
        .expect("encode png");
}

fn lossy(preset: Preset) -> Options {
    Options {
        mode: Mode::Lossy,
        preset,
        strip_metadata: false,
    }
}

fn temp_dir() -> tempfile::TempDir {
    tempfile::tempdir().expect("temp dir")
}

#[test]
fn a_jpeg_comes_out_smaller_and_clears_its_floor() {
    let dir = temp_dir();
    let source = dir.path().join("photo.jpg");
    write_jpeg(&source, &textured(640, 480), 98);
    let original = std::fs::read(&source).unwrap();

    let row = compress_file(&source, &lossy(Preset::VisuallyLossless));

    assert_eq!(row.outcome, Outcome::Compressed, "notes: {:?}", row.notes);
    assert_eq!(row.mode, Mode::Lossy);
    assert_eq!(row.preset, Some(Preset::VisuallyLossless));
    assert_eq!(row.calibration, Calibration::Provisional);

    let output = row.output.clone().expect("an Output File path");
    assert!(output.exists(), "the Output File was not written");
    assert_eq!(
        output.file_name().unwrap().to_string_lossy(),
        "photo.min.jpg"
    );

    assert!(row.output_bytes.unwrap() < row.source_bytes);
    let score = row.score.expect("a measured score");
    let floor = row.floor.expect("a floor");
    assert!(score >= floor, "score {score:.3} did not clear {floor:.3}");
    assert_eq!(std::fs::read(&source).unwrap(), original);
}

#[test]
fn the_source_file_is_never_touched() {
    let dir = temp_dir();
    let source = dir.path().join("photo.jpg");
    write_jpeg(&source, &textured(320, 240), 96);
    let before = std::fs::read(&source).unwrap();

    let _ = compress_file(&source, &lossy(Preset::Compact));

    assert_eq!(std::fs::read(&source).unwrap(), before);
}

#[test]
fn every_preset_keeps_the_same_promise() {
    let dir = temp_dir();
    let source = dir.path().join("photo.jpg");
    write_jpeg(&source, &textured(400, 300), 98);

    for preset in [Preset::VisuallyLossless, Preset::Compact, Preset::Tiny] {
        let row = compress_file(&source, &lossy(preset));
        if row.outcome != Outcome::Compressed {
            continue;
        }
        let score = row.score.unwrap();
        let floor = row.floor.unwrap();
        assert!(
            score >= floor,
            "{:?} produced {score:.3} against a {floor:.3} floor",
            preset
        );
    }
}

#[test]
fn a_png_is_repacked_with_identical_pixels() {
    let dir = temp_dir();
    let source = dir.path().join("graphic.png");
    write_bloated_png(&source, &textured(256, 256));

    let row = compress_file(&source, &lossy(Preset::Tiny));

    assert_eq!(row.mode, Mode::Lossless, "PNG must fall back to Lossless");
    assert_eq!(row.preset, None, "a Quality Preset has no meaning here");
    assert!(
        row.notes
            .iter()
            .any(|note| note.contains("Packed without changing a single pixel")),
        "the downgrade must be explained, notes: {:?}",
        row.notes
    );

    if let Some(output) = &row.output {
        let before = image::load_from_memory(&std::fs::read(&source).unwrap())
            .unwrap()
            .to_rgba16();
        let after = image::load_from_memory(&std::fs::read(output).unwrap())
            .unwrap()
            .to_rgba16();
        assert_eq!(before.as_raw(), after.as_raw(), "decoded pixels changed");
    }
}

#[test]
fn re_running_a_batch_is_idempotent() {
    let dir = temp_dir();
    let source = dir.path().join("graphic.png");
    write_bloated_png(&source, &textured(128, 128));

    let first = compress_file(&source, &lossy(Preset::Compact));
    let output = first.output.clone().expect("first run writes");
    let first_bytes = std::fs::read(&output).unwrap();

    let second = compress_file(&source, &lossy(Preset::Compact));
    assert_eq!(second.output.as_ref(), Some(&output));
    assert_eq!(std::fs::read(&output).unwrap(), first_bytes);
}

#[test]
fn a_file_that_cannot_be_improved_is_already_optimal() {
    let dir = temp_dir();
    let source = dir.path().join("graphic.png");
    write_bloated_png(&source, &textured(512, 512));

    // One full-strength pass leaves nothing for a second pass to gain.
    let first = compress_file(&source, &lossy(Preset::Tiny));
    let optimized = first.output.expect("the first pass must write");

    let row = compress_file(&optimized, &lossy(Preset::Tiny));

    assert_eq!(row.outcome, Outcome::AlreadyOptimal, "notes: {:?}", row.notes);
    assert!(row.output.is_none(), "nothing may be written");
    assert!(!row.notes.is_empty(), "the user deserves a reason");
}

#[test]
fn an_unknown_file_type_fails_with_a_plain_reason() {
    let dir = temp_dir();
    let source = dir.path().join("notes.txt");
    std::fs::write(&source, b"just some text").unwrap();

    let row = compress_file(&source, &lossy(Preset::Compact));

    assert_eq!(row.outcome, Outcome::Failed);
    assert!(row.output.is_none());
    assert!(
        row.notes[0].contains("not a PDF, PNG or JPG"),
        "reason was: {:?}",
        row.notes
    );
}

#[test]
fn lossless_mode_on_a_jpeg_fails_loudly_instead_of_quietly_degrading() {
    let dir = temp_dir();
    let source = dir.path().join("photo.jpg");
    write_jpeg(&source, &textured(200, 200), 90);

    let row = compress_file(
        &source,
        &Options {
            mode: Mode::Lossless,
            preset: Preset::VisuallyLossless,
            strip_metadata: false,
        },
    );

    assert_eq!(row.outcome, Outcome::Failed);
    assert!(
        row.notes[0].contains("Lossy Mode"),
        "the reason must tell the user what to do: {:?}",
        row.notes
    );
}

#[test]
fn one_bad_file_does_not_stop_the_batch() {
    let dir = temp_dir();
    let good = dir.path().join("photo.jpg");
    write_jpeg(&good, &textured(320, 240), 97);
    let bad = dir.path().join("broken.jpg");
    std::fs::write(&bad, b"not an image at all").unwrap();

    let report = compress_batch(
        &[bad.clone(), good.clone()],
        &lossy(Preset::VisuallyLossless),
    );

    assert_eq!(report.rows.len(), 2);
    assert_eq!(report.failed(), 1);
    assert_eq!(report.compressed(), 1);
    assert_eq!(report.rows[0].source, bad);
    assert_eq!(report.rows[1].source, good);
    assert!(report.bytes_saved() > 0);
}

#[test]
fn the_default_setting_actually_shrinks_a_jpeg() {
    let dir = temp_dir();
    let source = dir.path().join("photo.jpg");
    // A photo-like image: smooth tones with a little grain, the way a camera
    // produces them. `textured()` above is deliberately much harsher and is
    // used for the strict rungs.
    let photo = RgbImage::from_fn(640, 480, |x, y| {
        let grain = (x.wrapping_mul(7919).wrapping_add(y.wrapping_mul(104_729)) % 5) as i32 - 2;
        image::Rgb([
            ((30 + 150 * x / 640) as i32 + grain).clamp(0, 255) as u8,
            ((40 + 130 * y / 480) as i32 + grain).clamp(0, 255) as u8,
            ((80 + 100 * (x + y) / 1120) as i32 + grain).clamp(0, 255) as u8,
        ])
    });
    write_jpeg(&source, &photo, 90);
    let before = std::fs::read(&source).unwrap().len();

    let row = compress_file(&source, &Options::default());

    assert_eq!(row.outcome, Outcome::Compressed, "notes: {:?}", row.notes);
    assert_eq!(row.preset, Some(Preset::Readable));
    assert!(
        row.output_bytes.unwrap() < before as u64,
        "{} bytes was not smaller than {before}",
        row.output_bytes.unwrap()
    );
}

#[test]
fn a_colour_scan_shrinks_even_when_subsampling_is_rejected() {
    // Document scans can score below the floor at every quality with 4:2:0,
    // while 4:4:4 clears it and saves a lot. The default must try both.
    let dir = temp_dir();
    let source = dir.path().join("scan.jpg");
    let scan = RgbImage::from_fn(600, 840, |x, y| {
        let ink = y % 24 < 6 && x % 120 > 10 && x % 120 < 110;
        let tint = (x % 7) as u8 * 3;
        if ink {
            image::Rgb([30 + tint, 28, 25])
        } else {
            image::Rgb([250, 246, 235])
        }
    });
    write_jpeg(&source, &scan, 95);

    let row = compress_file(&source, &Options::default());

    assert_eq!(row.outcome, Outcome::Compressed, "notes: {:?}", row.notes);
    assert!(row.output_bytes.unwrap() < row.source_bytes);
}

#[test]
fn a_subsampled_jpeg_decodes_with_its_colours_intact() {
    // Regression: `image` 0.25 decodes some 4:2:0 JPEGs as solid green, which
    // made every subsampled encode fail the Quality Floor and left JPGs
    // untouched. The engine must use a decoder that agrees with other viewers.
    let source = textured(64, 64);
    let mut bytes = Vec::new();
    {
        let mut encoder = Encoder::new(&mut bytes, 85);
        encoder.set_sampling_factor(SamplingFactor::F_2_2);
        encoder
            .encode(source.as_raw(), 64, 64, ColorType::Rgb)
            .unwrap();
    }

    let decoded = file_compressor_engine::jpeg::decode_rgb(&bytes).unwrap();

    let mean = |image: &RgbImage, channel: usize| -> f64 {
        image.pixels().map(|p| u32::from(p[channel])).sum::<u32>() as f64
            / (image.width() * image.height()) as f64
    };

    for channel in 0..3 {
        let delta = (mean(&source, channel) - mean(&decoded, channel)).abs();
        assert!(delta < 8.0, "channel {channel} changed by {delta:.1}");
    }
}

#[test]
fn each_file_can_override_the_batch_default() {
    let dir = temp_dir();
    let photo = dir.path().join("photo.jpg");
    write_jpeg(&photo, &textured(320, 240), 98);
    let graphic = dir.path().join("graphic.png");
    write_bloated_png(&graphic, &textured(128, 128));

    let default = lossy(Preset::VisuallyLossless);
    let items = vec![
        (photo.clone(), default.clone()),
        (
            graphic.clone(),
            Options {
                mode: Mode::Lossless,
                ..default.clone()
            },
        ),
    ];

    let report = compress_pairs_with_progress(&items, &mut |_| {});

    assert_eq!(report.rows.len(), 2);
    assert_eq!(report.rows[0].mode, Mode::Lossy);
    assert_eq!(report.rows[1].mode, Mode::Lossless);
}

#[test]
fn a_missing_file_is_a_row_not_a_crash() {
    let row = compress_file(PathBuf::from("no-such-file.png").as_path(), &lossy(Preset::Tiny));
    assert_eq!(row.outcome, Outcome::Failed);
    assert!(row.notes[0].contains("could not read"));
}

#[test]
fn a_truncated_jpeg_fails_without_writing_anything() {
    let dir = temp_dir();
    let source = dir.path().join("truncated.jpg");
    let mut bytes = Vec::new();
    {
        let encoder = Encoder::new(&mut bytes, 90);
        encoder
            .encode(textured(64, 64).as_raw(), 64, 64, ColorType::Rgb)
            .unwrap();
    }
    bytes.truncate(bytes.len() / 3);
    std::fs::write(&source, &bytes).unwrap();

    let row = compress_file(&source, &lossy(Preset::Tiny));
    assert_eq!(row.outcome, Outcome::Failed);
    assert!(row.output.is_none());
    assert!(!dir.path().join("truncated.min.jpg").exists());
}

/// A minimal, valid one-page PDF with a real text object. Built here with
/// computed xref offsets so the test needs no fixture file and no PDF library.
fn write_pdf(path: &Path) {
    let content = b"BT /F1 24 Tf 20 100 Td (Hello) Tj ET\n";

    let mut objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
          /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_vec(),
    ];
    let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    stream.extend_from_slice(content);
    stream.extend_from_slice(b"endstream");
    objects.push(stream);
    objects.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec());

    let mut bytes = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        bytes.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        bytes.extend_from_slice(object);
        bytes.extend_from_slice(b"\nendobj\n");
    }

    let xref = bytes.len();
    bytes.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    bytes.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    bytes.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );

    std::fs::write(path, bytes).unwrap();
}

#[test]
fn a_pdf_is_repacked_without_becoming_invalid() {
    let dir = temp_dir();
    let source = dir.path().join("report.pdf");
    write_pdf(&source);

    let row = compress_file(&source, &lossy(Preset::Compact));

    assert_ne!(row.outcome, Outcome::Failed, "notes: {:?}", row.notes);
    assert_eq!(row.mode, Mode::Lossless, "PDF cannot honour Lossy Mode");
    assert!(
        row.notes
            .iter()
            .any(|note| note.contains("Repacked without changing")),
        "the downgrade must be explained: {:?}",
        row.notes
    );
    if let Some(output) = &row.output {
        assert!(std::fs::read(output).unwrap().starts_with(b"%PDF"));
    }
}

#[test]
fn output_name_never_overwrites_a_differently_named_source() {
    let dir = temp_dir();
    let source = dir.path().join("already.min.jpg");
    write_jpeg(&source, &textured(200, 150), 98);

    let row = compress_file(&source, &lossy(Preset::VisuallyLossless));
    if let Some(output) = &row.output {
        assert_ne!(output, &source);
        assert_eq!(
            output.file_name().unwrap().to_string_lossy(),
            "already.min.min.jpg"
        );
    }
}
