//! Output Name: `photo.jpg` becomes `photo.min.jpg`.
//!
//! The suffix goes before the final extension, so `archive.tar.gz` becomes
//! `archive.tar.min.gz` and the file still opens as what it is.

use std::path::{Path, PathBuf};

pub const SUFFIX: &str = "min";

#[must_use]
pub fn output_path(source: &Path) -> PathBuf {
    let stem = source
        .file_stem()
        .map_or_else(|| "output".to_string(), |s| s.to_string_lossy().into_owned());

    let mut name = format!("{stem}.{SUFFIX}");
    if let Some(ext) = source.extension() {
        name.push('.');
        name.push_str(&ext.to_string_lossy());
    }

    source.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inserts_before_the_extension() {
        assert_eq!(
            output_path(Path::new(r"C:\photos\trip.jpg")),
            PathBuf::from(r"C:\photos\trip.min.jpg")
        );
    }

    #[test]
    fn keeps_a_double_extension_intact() {
        assert_eq!(
            output_path(Path::new("backup.tar.gz")),
            PathBuf::from("backup.tar.min.gz")
        );
    }

    #[test]
    fn handles_a_file_with_no_extension() {
        assert_eq!(output_path(Path::new("scan")), PathBuf::from("scan.min"));
    }

    #[test]
    fn never_collides_with_the_source() {
        let source = Path::new("photo.jpg");
        assert_ne!(output_path(source), source);
    }
}
