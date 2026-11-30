//! The compression engine.
//!
//! One entry point per file, one Batch runner, and no panics: every failure
//! becomes a row in the Run Report, because a Batch never aborts.
//!
//! The engine knows nothing about Tauri, windows or progress bars. It takes
//! paths and `Options` and returns `Row`s, which is what makes the whole thing
//! testable without a UI.

pub mod detect;
pub mod error;
pub mod jpeg;
pub mod naming;
pub mod pdf;
pub mod png;
pub mod presets;
pub mod quality;
pub mod types;

use std::path::{Path, PathBuf};
use std::time::Instant;

pub use error::EngineError;
pub use presets::{spec_for, PresetSpec, Subsampling, LADDER};
pub use types::{Calibration, FileType, Mode, Options, Outcome, Preset, Row, RunReport};

/// Everything the pipeline produced for one file, before the size comparison.
struct Produced {
    /// `None` means "nothing worth writing", not "nothing happened".
    bytes: Option<Vec<u8>>,
    score: Option<f64>,
    floor: Option<f64>,
    notes: Vec<String>,
}

impl Produced {
    fn lossless(bytes: Vec<u8>) -> Self {
        Self {
            bytes: Some(bytes),
            score: None,
            floor: None,
            notes: Vec::new(),
        }
    }
}

/// Compress one Source File. Never fails: a failure is a `Row` with
/// `Outcome::Failed` and a plain-language reason.
#[must_use]
pub fn compress_file(source: &Path, options: &Options) -> Row {
    let started = Instant::now();

    let bytes = match std::fs::read(source) {
        Ok(bytes) => bytes,
        Err(err) => {
            let mut row = Row::failed(source, 0, format!("could not read the file: {err}"));
            row.elapsed_ms = elapsed_ms(started);
            return row;
        }
    };

    let source_len = bytes.len() as u64;
    let mut row = match run(source, &bytes, options) {
        Ok(row) => row,
        Err(err) => Row::failed(source, source_len, err.reason()),
    };

    row.source_bytes = source_len;
    row.elapsed_ms = elapsed_ms(started);
    row
}

fn run(source: &Path, bytes: &[u8], options: &Options) -> Result<Row, EngineError> {
    let file_type = detect::sniff(bytes).ok_or(EngineError::UnrecognisedType)?;
    let spec = presets::spec_for(options.preset);

    match file_type {
        FileType::Png => {
            let mut produced = Produced::lossless(png::compress(bytes, spec, options.strip_metadata)?);
            if options.mode == Mode::Lossy {
                produced
                    .notes
                    .push("Packed without changing a single pixel.".to_string());
            }
            conclude(source, bytes.len(), file_type, Mode::Lossless, None, spec, produced)
        }

        FileType::Pdf => {
            let mut produced = Produced::lossless(pdf::compress(source)?);
            if options.mode == Mode::Lossy {
                produced.notes.push(
                    "Repacked without changing the text, links or images.".to_string(),
                );
            }
            conclude(source, bytes.len(), file_type, Mode::Lossless, None, spec, produced)
        }

        FileType::Jpeg => {
            if options.mode == Mode::Lossless {
                return Err(EngineError::Unsupported(
                    "JPG has no lossless re-encode in this version; switch this file to Lossy Mode."
                        .to_string(),
                ));
            }
            if jpeg::is_truncated(bytes) {
                return Err(EngineError::decode(
                    "JPEG",
                    "the file is truncated or incomplete",
                ));
            }
            let decoded = jpeg::decode_rgb(bytes)?;

            let produced = match jpeg::compress(bytes, &decoded, spec)? {
                Some(attempt) => Produced {
                    bytes: Some(attempt.bytes),
                    score: Some(attempt.score),
                    floor: Some(spec.floor),
                    notes: Vec::new(),
                },
                None => Produced {
                    bytes: None,
                    score: None,
                    floor: Some(spec.floor),
                    notes: vec![format!(
                        "no quality from {} to {} cleared the {:.1} Quality Floor",
                        spec.quality_min, spec.quality_max, spec.floor
                    )],
                },
            };

            conclude(
                source,
                bytes.len(),
                file_type,
                Mode::Lossy,
                Some(spec.preset),
                spec,
                produced,
            )
        }
    }
}

/// Decide the Outcome, write the Output File if it wins, and build the row.
fn conclude(
    source: &Path,
    source_len: usize,
    file_type: FileType,
    mode: Mode,
    preset: Option<Preset>,
    spec: PresetSpec,
    produced: Produced,
) -> Result<Row, EngineError> {
    let mut notes = produced.notes;
    let output_path = naming::output_path(source);

    if output_path == source {
        return Err(EngineError::Unsupported(
            "refusing to overwrite the Source File".to_string(),
        ));
    }

    let mut row = Row {
        source: source.to_path_buf(),
        output: None,
        file_type: Some(file_type),
        mode,
        preset,
        outcome: Outcome::AlreadyOptimal,
        source_bytes: source_len as u64,
        output_bytes: None,
        score: produced.score,
        floor: produced.floor,
        calibration: spec.calibration(),
        notes: Vec::new(),
        elapsed_ms: 0,
    };

    let Some(bytes) = produced.bytes else {
        row.notes = notes;
        return Ok(row);
    };

    if bytes.len() >= source_len {
        notes.push(format!(
            "the best result was {} bytes against {} in the source, so nothing was written",
            bytes.len(),
            source_len
        ));
        row.notes = notes;
        return Ok(row);
    }

    std::fs::write(&output_path, &bytes)
        .map_err(|err| EngineError::Write(format!("{}: {err}", output_path.display())))?;

    row.outcome = Outcome::Compressed;
    row.output = Some(output_path);
    row.output_bytes = Some(bytes.len() as u64);
    row.notes = notes;
    Ok(row)
}

/// Compress a Batch. A failure is recorded and the Batch continues.
#[must_use]
pub fn compress_batch(sources: &[PathBuf], options: &Options) -> RunReport {
    compress_batch_with_progress(sources, options, &mut |_| {})
}

/// Compress a Batch, reporting each row as it finishes so a UI can stream them.
pub fn compress_batch_with_progress(
    sources: &[PathBuf],
    options: &Options,
    on_row: &mut dyn FnMut(&Row),
) -> RunReport {
    let items: Vec<(PathBuf, Options)> = sources
        .iter()
        .map(|source| (source.clone(), options.clone()))
        .collect();
    compress_pairs_with_progress(&items, on_row)
}

/// Compress a Batch in which each file may override the Batch Default.
///
/// This is the one the shell uses: the UI resolves every row's effective
/// `Options` before handing them over, so the engine stays a pure function of
/// its inputs and never needs to know what a dropdown is.
pub fn compress_pairs_with_progress(
    items: &[(PathBuf, Options)],
    on_row: &mut dyn FnMut(&Row),
) -> RunReport {
    let mut report = RunReport::default();

    for (source, options) in items {
        let row = compress_file(source, options);
        on_row(&row);
        report.rows.push(row);
    }

    report
}

fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}
