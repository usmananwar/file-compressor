//! The vocabulary of the product, as data.
//!
//! These names come from `CONTEXT.md` and must not drift from it. Anything the
//! UI shows or the user chooses is one of these types; nothing here is a
//! convenience alias.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// One of the formats the app accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FileType {
    Pdf,
    Png,
    Jpeg,
}

impl FileType {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Png => "PNG",
            Self::Jpeg => "JPG",
        }
    }
}

/// Whether the Output File may differ in content from the Source File.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    Lossless,
    Lossy,
}

/// A named choice inside Lossy Mode. Never changes how much visible quality may
/// be lost — only how hard the encoder hunts for size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Preset {
    /// The one simple setting the UI uses: smaller file, still easy to read.
    Readable,
    VisuallyLossless,
    Compact,
    Tiny,
}

impl Preset {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Readable => "Readable",
            Self::VisuallyLossless => "Visually Lossless",
            Self::Compact => "Compact",
            Self::Tiny => "Tiny",
        }
    }
}

/// The final state recorded for a Source File in a Run Report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Compressed,
    AlreadyOptimal,
    Failed,
}

/// Whether the Quality Floor values in use have been calibrated against a real
/// corpus, as ADR 0001 requires, or are still the provisional placeholders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Calibration {
    Provisional,
    Calibrated,
}

/// What the user asked for, before any per-file reality is applied.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    /// The Batch Default. Any single file may override it.
    pub mode: Mode,
    pub preset: Preset,
    /// Remove Strippable Metadata. Off by default: nothing is stripped unless
    /// the user asks.
    pub strip_metadata: bool,
}

impl Default for Options {
    fn default() -> Self {
        // The simple product: one setting that actually makes files smaller.
        // The strict rungs and Lossless Mode stay in the engine for callers that
        // need them, but the UI does not ask the user to choose between them.
        Self {
            mode: Mode::Lossy,
            preset: Preset::Readable,
            strip_metadata: false,
        }
    }
}

/// One row of a Run Report: everything known about one Source File.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub source: PathBuf,
    pub output: Option<PathBuf>,
    pub file_type: Option<FileType>,
    /// The Compression Mode actually used, which may be safer than the one
    /// requested. See `notes`.
    pub mode: Mode,
    pub preset: Option<Preset>,
    pub outcome: Outcome,
    pub source_bytes: u64,
    pub output_bytes: Option<u64>,
    /// SSIMULACRA2 score of the written Output File. Lossy Mode only.
    pub score: Option<f64>,
    /// The Quality Floor the score had to clear. Lossy Mode only.
    pub floor: Option<f64>,
    pub calibration: Calibration,
    /// Plain-language reasons for a Failed row, or explanations of a mode
    /// downgrade. Empty when there is nothing worth saying.
    pub notes: Vec<String>,
    pub elapsed_ms: u64,
}

impl Row {
    #[must_use]
    pub fn percent_saved(&self) -> Option<f64> {
        let out = self.output_bytes?;
        if self.source_bytes == 0 {
            return None;
        }
        Some((1.0 - (out as f64 / self.source_bytes as f64)) * 100.0)
    }

    #[must_use]
    pub fn failed(source: &Path, source_bytes: u64, reason: impl Into<String>) -> Self {
        Self {
            source: source.to_path_buf(),
            output: None,
            file_type: None,
            mode: Mode::Lossless,
            preset: None,
            outcome: Outcome::Failed,
            source_bytes,
            output_bytes: None,
            score: None,
            floor: None,
            calibration: Calibration::Provisional,
            notes: vec![reason.into()],
            elapsed_ms: 0,
        }
    }
}

/// The record shown after a run, holding one row per Source File.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunReport {
    pub rows: Vec<Row>,
}

impl RunReport {
    #[must_use]
    pub fn compressed(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.outcome == Outcome::Compressed)
            .count()
    }

    #[must_use]
    pub fn already_optimal(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.outcome == Outcome::AlreadyOptimal)
            .count()
    }

    #[must_use]
    pub fn failed(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.outcome == Outcome::Failed)
            .count()
    }

    /// Bytes across every Source File in the Batch.
    #[must_use]
    pub fn source_bytes(&self) -> u64 {
        self.rows.iter().map(|r| r.source_bytes).sum()
    }

    /// Bytes actually written. Files that were Already Optimal or Failed count
    /// as their source size, because nothing new was produced for them.
    #[must_use]
    pub fn output_bytes(&self) -> u64 {
        self.rows
            .iter()
            .map(|r| r.output_bytes.unwrap_or(r.source_bytes))
            .sum()
    }

    #[must_use]
    pub fn bytes_saved(&self) -> u64 {
        self.source_bytes().saturating_sub(self.output_bytes())
    }
}
