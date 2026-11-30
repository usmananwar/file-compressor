//! PDF support, v1: lossless structural optimisation through qpdf.
//!
//! ADR 0003 forbids flattening and forbids re-encoding whole pages. This module
//! goes further and re-encodes nothing at all: qpdf only repacks the container —
//! object streams, cross-reference streams, and re-deflating streams that were
//! already deflated. Text, vectors, links, forms, the Text Layer of an OCR'd
//! scan and every image object come out byte-identical.
//!
//! The consequence is honest and modest: PDFs typically save 5–20%, not 60%.
//! Image re-encoding inside PDFs is the next milestone, and it is deliberately
//! not attempted here — a wrong rewrite of an image XObject produces a file that
//! opens fine and renders wrong, which is the worst failure this product can have.
//!
//! Every result is checked with `qpdf --check` before it is allowed out.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::EngineError;

/// Where a bundled qpdf lives, relative to the executable.
const BUNDLED_RELATIVE: &str = "resources/qpdf/qpdf";
/// Where it lives during `tauri dev`: beside the crate, not beside the binary.
/// Without this, a developer has to install qpdf separately just to run the dev
/// build, even though the shipping build carries its own copy.
const DEV_QPDF: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/resources/qpdf/qpdf.exe");

/// Locate qpdf: an explicit override, then the bundled copy, then the PATH.
fn find_qpdf() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("FCF_QPDF") {
        let path = PathBuf::from(explicit);
        if works(&path) {
            return Some(path);
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let mut candidate = dir.join(BUNDLED_RELATIVE);
            if cfg!(windows) {
                candidate.set_extension("exe");
            }
            if works(&candidate) {
                return Some(candidate);
            }
        }
    }

    // Dev builds run out of `target/debug`, where the shipping resource layout
    // does not exist. Fall back to the copy in the source tree.
    #[cfg(windows)]
    {
        let candidate = PathBuf::from(DEV_QPDF);
        if works(&candidate) {
            return Some(candidate);
        }
    }

    let on_path = PathBuf::from(if cfg!(windows) { "qpdf.exe" } else { "qpdf" });
    if works(&on_path) {
        return Some(on_path);
    }

    None
}

fn works(candidate: &Path) -> bool {
    command(candidate)
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success())
}

fn command(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Repack a PDF losslessly. Returns the new bytes, or an explanation.
pub fn compress(source: &Path) -> Result<Vec<u8>, EngineError> {
    let qpdf = find_qpdf().ok_or(EngineError::QpdfMissing)?;

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_out = std::env::temp_dir().join(format!(
        "file-compressor-{}-{stamp}.pdf",
        std::process::id()
    ));

    let result = repack(&qpdf, source, &temp_out);
    let _ = std::fs::remove_file(&temp_out);
    result
}

fn repack(qpdf: &Path, source: &Path, temp_out: &Path) -> Result<Vec<u8>, EngineError> {
    let output = command(qpdf)
        .arg("--object-streams=generate")
        .arg("--recompress-flate")
        .arg("--compression-level=9")
        .arg("--stream-data=compress")
        .arg("--")
        .arg(source)
        .arg(temp_out)
        .output()
        .map_err(|err| EngineError::QpdfFailed(format!("could not run qpdf: {err}")))?;

    if !output.status.success() {
        return Err(interpret_failure(&output.stderr));
    }

    // A PDF that repacks but no longer parses would be worse than no output.
    let check = command(qpdf)
        .arg("--check")
        .arg(temp_out)
        .output()
        .map_err(|err| EngineError::QpdfFailed(format!("could not run qpdf --check: {err}")))?;

    // Exit code 3 means "completed with warnings", which is normal for real
    // files. Anything else is a hard failure.
    if !matches!(check.status.code(), Some(0 | 3)) {
        return Err(EngineError::Verification(format!(
            "qpdf --check rejected the result: {}",
            first_line(&check.stdout, &check.stderr)
        )));
    }

    let bytes = std::fs::read(temp_out)
        .map_err(|err| EngineError::Read(format!("could not read qpdf output: {err}")))?;

    if !bytes.starts_with(b"%PDF") {
        return Err(EngineError::Verification(
            "the repacked file is not a PDF".to_string(),
        ));
    }

    Ok(bytes)
}

fn interpret_failure(stderr: &[u8]) -> EngineError {
    let text = String::from_utf8_lossy(stderr);
    let lowered = text.to_lowercase();

    if lowered.contains("password") || lowered.contains("encrypted") {
        return EngineError::Unsupported(
            "this PDF is password-protected; remove the password and try again".to_string(),
        );
    }

    EngineError::QpdfFailed(first_line(&[], stderr))
}

fn first_line(stdout: &[u8], stderr: &[u8]) -> String {
    let combined = if stderr.is_empty() { stdout } else { stderr };
    String::from_utf8_lossy(combined)
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("qpdf gave no reason")
        .to_string()
}
