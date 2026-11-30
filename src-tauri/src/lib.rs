//! The desktop shell. Everything interesting lives in `file-compressor-engine`;
//! this file only moves paths in and rows out.
//!
//! There is one setting, and it lives in `Options::default()`. The shell does
//! not offer modes or presets: the user drops files and asks for smaller files.

use std::path::PathBuf;

use file_compressor_engine::{compress_batch_with_progress, Options, RunReport};
use serde::Serialize;
use tauri::Emitter;

/// What the UI needs to show as soon as a file is added, before any work runs.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FileInfo {
    path: String,
    bytes: Option<u64>,
}

/// Current size on disk. No compression happens here.
#[tauri::command]
fn describe_files(files: Vec<String>) -> Vec<FileInfo> {
    files
        .into_iter()
        .map(|path| FileInfo {
            bytes: std::fs::metadata(&path).ok().map(|meta| meta.len()),
            path,
        })
        .collect()
}

/// Native file picker, owned by the app window so it cannot open behind it.
#[tauri::command]
async fn pick_files(window: tauri::WebviewWindow) -> Vec<String> {
    tauri::async_runtime::spawn_blocking(move || {
        rfd::FileDialog::new()
            .set_parent(&window)
            .set_title("Choose images or PDFs to compress")
            .add_filter("Images and PDFs", &["pdf", "png", "jpg", "jpeg"])
            .pick_files()
            .unwrap_or_default()
            .into_iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
    })
    .await
    .unwrap_or_default()
}

/// Compress a Batch, streaming each row to the UI as it finishes.
///
/// Runs on a blocking thread: quality measurement is CPU-bound, and a frozen
/// window during a large Batch would read as a hang.
#[tauri::command]
async fn compress(app: tauri::AppHandle, files: Vec<String>) -> Result<RunReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let paths: Vec<PathBuf> = files.into_iter().map(PathBuf::from).collect();
        compress_batch_with_progress(&paths, &Options::default(), &mut |row| {
            let _ = app.emit("row", row);
        })
    })
    .await
    .map_err(|err| err.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![pick_files, describe_files, compress])
        .run(tauri::generate_context!())
        .expect("File Compressor failed to start");
}
