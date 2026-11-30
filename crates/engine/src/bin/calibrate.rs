//! The calibration harness that ADR 0001 requires.
//!
//! The Quality Floor numbers in `presets.rs` are provisional. This tool exists
//! to replace them with numbers measured on *your* corpus, because published
//! SSIMULACRA2 thresholds are calibrated on other people's images and other
//! people's eyes. A floor copied from a blog post is a guess wearing a decimal
//! point.
//!
//! Usage:
//!
//! ```text
//! cargo run --release -p file-compressor-engine --bin calibrate -- <corpus> [out-dir]
//! ```
//!
//! It produces two things in `out-dir` (default `calibration-out`):
//!
//! * `report.csv` — every source × quality × chroma combination with its byte
//!   count, saving and worst-tile SSIMULACRA2 score. This is the numeric curve.
//! * `sheet-<name>-<chroma>.png` — for six rungs spanning the interesting range,
//!   a 4× crop of the *worst-scoring region* of the source beside the same crop
//!   of the encode. This is the part a human has to do: look, and find the
//!   lowest score you cannot see a difference at.
//!
//! The sheet deliberately shows the worst region rather than the centre, because
//! the centre of a photo is usually the easiest part and the failure is usually
//! in a high-frequency corner.
//!
//! Nothing here is on the shipping path. It reads files, writes reports, and
//! touches no network.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use image::{Rgb, RgbImage};
use jpeg_encoder::{ColorType, Encoder, SamplingFactor};

use file_compressor_engine::quality;

/// The full sweep written to the CSV.
const QUALITIES: [u8; 14] = [97, 95, 92, 90, 88, 85, 82, 80, 77, 75, 72, 70, 65, 60];

/// The rungs drawn into the visual sheet: enough to bracket the decision, few
/// enough that one image is still a single glance.
const SHEET_QUALITIES: [u8; 6] = [95, 90, 85, 80, 75, 70];

/// Candidate floors, so the summary can answer "what would a floor of N choose?"
const CANDIDATE_FLOORS: [f64; 5] = [94.0, 92.0, 90.0, 88.0, 86.0];

/// Side of the 1:1 window shown in the sheet, before zoom.
const CROP: u32 = 200;
/// Nearest-neighbour magnification. 4× is enough to see ringing and blocking
/// without inventing detail that is not in the file.
const ZOOM: u32 = 4;
const MARGIN: u32 = 8;
const LABEL_SCALE: u32 = 2;
const LABEL_HEIGHT: u32 = 7 * LABEL_SCALE + 6;

fn main() {
    let mut args = std::env::args().skip(1);

    let corpus = match args.next() {
        Some(path) => PathBuf::from(path),
        None => {
            eprintln!(
                "usage: calibrate <corpus-dir> [out-dir]\n\n\
                 Point <corpus-dir> at photos, screenshots, scans and text renders — \
                 the four kinds of file this product has to be safe on."
            );
            std::process::exit(2);
        }
    };

    let out_dir = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("calibration-out"));

    if let Err(err) = run(&corpus, &out_dir) {
        eprintln!("calibration failed: {err}");
        std::process::exit(1);
    }
}

fn run(corpus: &Path, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let files = collect_images(corpus)?;
    if files.is_empty() {
        return Err(format!("no .jpg, .jpeg or .png files under {}", corpus.display()).into());
    }

    std::fs::create_dir_all(out_dir)?;

    println!("Calibrating on {} files", files.len());
    println!("Writing to {}\n", out_dir.display());

    let mut csv = String::new();
    writeln!(
        csv,
        "file,kind,width,height,quality,chroma,bytes,source_bytes,saved_pct,score,worst_x,worst_y"
    )?;

    for path in &files {
        match calibrate_one(path, out_dir, &mut csv) {
            Ok(()) => {}
            Err(err) => eprintln!("  skipped {}: {err}", path.display()),
        }
    }

    let csv_path = out_dir.join("report.csv");
    std::fs::write(&csv_path, csv)?;

    println!("\nReport: {}", csv_path.display());
    println!(
        "Now open the sheets and find the lowest score where you cannot see the \
         difference at 4×. That score is the floor."
    );

    Ok(())
}

fn calibrate_one(
    path: &Path,
    out_dir: &Path,
    csv: &mut String,
) -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    let decoded = if kind_is_jpeg(path) {
        file_compressor_engine::jpeg::decode_rgb(&bytes)?
    } else {
        image::load_from_memory(&bytes)?.to_rgb8()
    };
    let (width, height) = decoded.dimensions();

    if width < 8 || height < 8 {
        return Err("too small to score".into());
    }

    let stem = sanitise(
        path.file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "image".to_string()),
    );
    let display = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| stem.clone());
    let kind = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    println!(
        "  {} ({}x{}, {})",
        path.file_name().unwrap_or_default().to_string_lossy(),
        width,
        height,
        kind
    );

    // One entry per (quality, chroma) that we want to remember for the summary.
    let mut rows: Vec<Row> = Vec::new();

    for &quality in &QUALITIES {
        for chroma in [Chroma::FourFourFour, Chroma::FourTwoZero] {
            let encoded = encode(&decoded, quality, chroma)?;
            let decoded_again = file_compressor_engine::jpeg::decode_rgb(&encoded)?;

            // A floor of negative infinity disables the early exit, so the score
            // is the true worst tile and not the first one to fail.
            let score = quality::measure(&decoded, &decoded_again, f64::NEG_INFINITY)?;

            let saved = 1.0 - encoded.len() as f64 / bytes.len() as f64;

            writeln!(
                csv,
                "{},{},{},{},{},{},{},{},{:.2},{:.3},{},{}",
                path.display(),
                kind,
                width,
                height,
                quality,
                chroma.label(),
                encoded.len(),
                bytes.len(),
                saved * 100.0,
                score.worst,
                score.worst_at.0,
                score.worst_at.1
            )?;

            rows.push(Row {
                quality,
                chroma,
                bytes: encoded.len(),
                saved,
                score: score.worst,
                worst_at: score.worst_at,
            });
        }
    }

    summarise(&rows);

    for chroma in [Chroma::FourFourFour, Chroma::FourTwoZero] {
        write_sheet(&decoded, &stem, &display, chroma, &rows, out_dir)?;
    }

    Ok(())
}

#[derive(Debug, Clone, Copy)]
struct Row {
    quality: u8,
    chroma: Chroma,
    bytes: usize,
    saved: f64,
    score: f64,
    worst_at: (u32, u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Chroma {
    FourFourFour,
    FourTwoZero,
}

impl Chroma {
    const fn label(self) -> &'static str {
        match self {
            Chroma::FourFourFour => "444",
            Chroma::FourTwoZero => "420",
        }
    }

    const fn sampling(self) -> SamplingFactor {
        match self {
            Chroma::FourFourFour => SamplingFactor::F_1_1,
            Chroma::FourTwoZero => SamplingFactor::F_2_2,
        }
    }
}

fn encode(rgb: &RgbImage, quality: u8, chroma: Chroma) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let (width, height) = rgb.dimensions();
    let mut buffer = Vec::new();
    {
        let mut encoder = Encoder::new(&mut buffer, quality);
        encoder.set_sampling_factor(chroma.sampling());
        encoder.set_optimized_huffman_tables(true);
        encoder.encode(
            rgb.as_raw(),
            u16::try_from(width)?,
            u16::try_from(height)?,
            ColorType::Rgb,
        )?;
    }
    Ok(buffer)
}

/// Print, for each candidate floor, the rung that floor would select.
///
/// This is the question the CSV answers numerically: if the floor were 92, what
/// would the app actually hand you?
fn summarise(rows: &[Row]) {
    println!("    floor  picks            saved     score");

    for floor in CANDIDATE_FLOORS {
        // The product picks the smallest file that clears the floor, which is
        // the lowest quality, not the highest.
        let best = rows
            .iter()
            .filter(|row| row.score >= floor)
            .min_by_key(|row| row.bytes);

        match best {
            Some(row) => {
                let verdict = if row.saved <= 0.0 {
                    "  <- Already Optimal"
                } else {
                    ""
                };
                println!(
                    "    {floor:>5.0}  q{:<3} {:<3}      {:>6.1}%   {:.2}{verdict}",
                    row.quality,
                    row.chroma.label(),
                    row.saved * 100.0,
                    row.score
                );
            }
            None => println!("    {floor:>5.0}  nothing clears this floor"),
        }
    }

    println!();
}

/// Draw the visual sheet: the source crop beside each rung's crop, at 4×.
fn write_sheet(
    source: &RgbImage,
    stem: &str,
    display: &str,
    chroma: Chroma,
    rows: &[Row],
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let rungs: Vec<&Row> = rows
        .iter()
        .filter(|row| row.chroma == chroma && SHEET_QUALITIES.contains(&row.quality))
        .collect();

    if rungs.is_empty() {
        return Ok(());
    }

    let (width, height) = source.dimensions();
    let window_w = CROP.min(width);
    let window_h = CROP.min(height);
    let column = window_w * ZOOM;

    let sheet_w = column * 2 + MARGIN * 3;
    let row_h = LABEL_HEIGHT + window_h * ZOOM + MARGIN;
    let sheet_h = row_h * (rungs.len() as u32 + 1) + MARGIN;

    let mut sheet = RgbImage::from_pixel(sheet_w, sheet_h, Rgb([18, 20, 24]));
    let text = Rgb([225, 230, 238]);
    let muted = Rgb([150, 160, 175]);

    // Header: which file and which chroma.
    draw_text(
        &mut sheet,
        MARGIN,
        MARGIN,
        LABEL_SCALE,
        &format!("{} {}  {}x{}", display, chroma.label(), width, height),
        text,
    );
    draw_text(
        &mut sheet,
        MARGIN + column + MARGIN,
        MARGIN,
        LABEL_SCALE,
        "source",
        muted,
    );

    for (index, row) in rungs.iter().enumerate() {
        let top = MARGIN + row_h * (index as u32 + 1);
        let (origin_x, origin_y) = window_origin(row.worst_at, width, height, window_w, window_h);

        let label = format!(
            "q{:<3} {:>5.1}% {}KB",
            row.quality,
            row.saved * 100.0,
            row.bytes / 1024
        );
        draw_text(&mut sheet, MARGIN, top, LABEL_SCALE, &label, text);

        // The reference crop, magnified with nearest neighbour so no smoothing
        // of our own hides the encoder's damage.
        let reference = image::imageops::crop_imm(source, origin_x, origin_y, window_w, window_h)
            .to_image();
        let reference = image::imageops::resize(&reference, column, window_h * ZOOM, image::imageops::FilterType::Nearest);
        blit(&mut sheet, &reference, MARGIN, top + LABEL_HEIGHT);

        // The same window from the encode at this rung.
        let encoded = encode(source, row.quality, row.chroma)?;
        let distorted = file_compressor_engine::jpeg::decode_rgb(&encoded)?;
        let crop = image::imageops::crop_imm(&distorted, origin_x, origin_y, window_w, window_h)
            .to_image();
        let crop = image::imageops::resize(&crop, column, window_h * ZOOM, image::imageops::FilterType::Nearest);
        blit(
            &mut sheet,
            &crop,
            MARGIN * 2 + column,
            top + LABEL_HEIGHT,
        );
    }

    let name = format!("sheet-{}-{}.png", stem, chroma.label());
    sheet.save(out_dir.join(name))?;
    Ok(())
}

/// Position the 1:1 window so it contains the worst-scoring pixel and stays
/// inside the image.
fn window_origin(
    worst_at: (u32, u32),
    width: u32,
    height: u32,
    window_w: u32,
    window_h: u32,
) -> (u32, u32) {
    let x = worst_at
        .0
        .saturating_sub(window_w / 2)
        .min(width.saturating_sub(window_w));
    let y = worst_at
        .1
        .saturating_sub(window_h / 2)
        .min(height.saturating_sub(window_h));
    (x, y)
}

fn blit(dst: &mut RgbImage, src: &RgbImage, x: u32, y: u32) {
    let (dst_w, dst_h) = dst.dimensions();
    let (src_w, src_h) = src.dimensions();

    for sy in 0..src_h {
        let ty = y + sy;
        if ty >= dst_h {
            break;
        }
        for sx in 0..src_w {
            let tx = x + sx;
            if tx >= dst_w {
                break;
            }
            dst.put_pixel(tx, ty, *src.get_pixel(sx, sy));
        }
    }
}

fn fill_rect(dst: &mut RgbImage, x: u32, y: u32, w: u32, h: u32, colour: Rgb<u8>) {
    let (dst_w, dst_h) = dst.dimensions();
    for py in y..(y + h).min(dst_h) {
        for px in x..(x + w).min(dst_w) {
            dst.put_pixel(px, py, colour);
        }
    }
}

fn draw_text(dst: &mut RgbImage, x: u32, y: u32, scale: u32, text: &str, colour: Rgb<u8>) {
    let mut cursor = x;

    for ch in text.chars() {
        let pattern = glyph(ch);
        for (row, bits) in pattern.iter().enumerate() {
            for column in 0..5u32 {
                if bits & (1 << (4 - column)) != 0 {
                    fill_rect(
                        dst,
                        cursor + column * scale,
                        y + row as u32 * scale,
                        scale,
                        scale,
                        colour,
                    );
                }
            }
        }
        cursor += 6 * scale;
    }
}

/// A 5×7 bitmap font. This exists so the report has no font dependency and no
/// platform text rendering to disagree with itself.
///
/// Every glyph the labels need is present, because a sheet that cannot print its
/// own filename is a sheet you lose track of once six of them are open. Anything
/// unmapped renders as `?` rather than silently vanishing.
const FONT: &[(char, [u8; 7])] = &[
    (' ', [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000]),
    ('.', [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100]),
    ('-', [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000]),
    ('_', [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111]),
    ('=', [0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000]),
    (':', [0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000]),
    ('%', [0b11001, 0b11010, 0b00100, 0b00100, 0b01000, 0b01011, 0b10011]),
    ('?', [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b00000, 0b00100]),
    ('0', [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110]),
    ('1', [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110]),
    ('2', [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111]),
    ('3', [0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110]),
    ('4', [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010]),
    ('5', [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110]),
    ('6', [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110]),
    ('7', [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000]),
    ('8', [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110]),
    ('9', [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100]),
    ('A', [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001]),
    ('B', [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110]),
    ('C', [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110]),
    ('D', [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110]),
    ('E', [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111]),
    ('F', [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000]),
    ('G', [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111]),
    ('H', [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001]),
    ('I', [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110]),
    ('J', [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100]),
    ('K', [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001]),
    ('L', [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111]),
    ('M', [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001]),
    ('N', [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001]),
    ('O', [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110]),
    ('P', [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000]),
    ('Q', [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101]),
    ('R', [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001]),
    ('S', [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110]),
    ('T', [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100]),
    ('U', [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110]),
    ('V', [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100]),
    ('W', [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001]),
    ('X', [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001]),
    ('Y', [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100]),
    ('Z', [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111]),
    ('a', [0b00000, 0b00000, 0b01110, 0b00001, 0b01111, 0b10001, 0b01111]),
    ('b', [0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b11110]),
    ('c', [0b00000, 0b00000, 0b01110, 0b10000, 0b10000, 0b10001, 0b01110]),
    ('d', [0b00001, 0b00001, 0b01111, 0b10001, 0b10001, 0b10001, 0b01111]),
    ('e', [0b00000, 0b00000, 0b01110, 0b10001, 0b11111, 0b10000, 0b01110]),
    ('f', [0b00110, 0b01001, 0b01000, 0b11100, 0b01000, 0b01000, 0b01000]),
    ('g', [0b00000, 0b01111, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110]),
    ('h', [0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b10001]),
    ('i', [0b00100, 0b00000, 0b01100, 0b00100, 0b00100, 0b00100, 0b01110]),
    ('j', [0b00010, 0b00000, 0b00110, 0b00010, 0b00010, 0b10010, 0b01100]),
    ('k', [0b10000, 0b10000, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010]),
    ('l', [0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110]),
    ('m', [0b00000, 0b00000, 0b11010, 0b10101, 0b10101, 0b10101, 0b10101]),
    ('n', [0b00000, 0b00000, 0b11110, 0b10001, 0b10001, 0b10001, 0b10001]),
    ('o', [0b00000, 0b00000, 0b01110, 0b10001, 0b10001, 0b10001, 0b01110]),
    ('p', [0b00000, 0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000]),
    ('q', [0b00000, 0b01111, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001]),
    ('r', [0b00000, 0b00000, 0b10110, 0b11001, 0b10000, 0b10000, 0b10000]),
    ('s', [0b00000, 0b00000, 0b01111, 0b10000, 0b01110, 0b00001, 0b11110]),
    ('t', [0b01000, 0b01000, 0b11100, 0b01000, 0b01000, 0b01001, 0b00110]),
    ('u', [0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b10011, 0b01101]),
    ('v', [0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100]),
    ('w', [0b00000, 0b00000, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010]),
    ('x', [0b00000, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b00000]),
    ('y', [0b00000, 0b10001, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110]),
    ('z', [0b00000, 0b00000, 0b11111, 0b00010, 0b00100, 0b01000, 0b11111]),
];

fn glyph(ch: char) -> [u8; 7] {
    FONT.iter()
        .find(|(candidate, _)| *candidate == ch)
        .map(|(_, pattern)| *pattern)
        .unwrap_or([0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b00000, 0b00100])
}

fn kind_is_jpeg(path: &Path) -> bool {
    matches!(
        path.extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .as_deref(),
        Some("jpg") | Some("jpeg")
    )
}

fn collect_images(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];

    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let extension = path
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if matches!(extension.as_str(), "jpg" | "jpeg" | "png") {
                found.push(path);
            }
        }
    }

    found.sort();
    Ok(found)
}

/// Keep sheet filenames predictable across platforms.
fn sanitise(name: String) -> String {
    name.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect()
}
