//! Every way a single Source File can fail to become an Output File.
//!
//! These never escape the engine: `compress_file` turns each one into a `Row`
//! with `Outcome::Failed` and a plain-language reason, because a Batch must
//! never abort.

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("could not read the file: {0}")]
    Read(String),

    #[error("could not write the output: {0}")]
    Write(String),

    #[error("this file is not a PDF, PNG or JPG")]
    UnrecognisedType,

    #[error("the {kind} could not be decoded: {message}")]
    Decode { kind: &'static str, message: String },

    #[error("the image could not be encoded: {0}")]
    Encode(String),

    #[error("{0}")]
    Quality(String),

    #[error("this image is too large for the encoder ({width}x{height})")]
    TooLarge { width: u32, height: u32 },

    #[error("qpdf is required for PDF support but was not found")]
    QpdfMissing,

    #[error("qpdf rejected the file: {0}")]
    QpdfFailed(String),

    #[error("the result failed verification and was discarded: {0}")]
    Verification(String),

    #[error("{0}")]
    Unsupported(String),
}

impl EngineError {
    /// The one-line reason shown in the Run Report.
    #[must_use]
    pub fn reason(&self) -> String {
        self.to_string()
    }

    #[must_use]
    pub fn decode(kind: &'static str, err: impl std::fmt::Display) -> Self {
        Self::Decode {
            kind,
            message: err.to_string(),
        }
    }
}

/// Convenience for attaching the path to an I/O failure without a custom error
/// variant per call site.
#[must_use]
pub fn io_reason(path: &PathBuf, err: &std::io::Error) -> String {
    format!("{}: {err}", path.display())
}
