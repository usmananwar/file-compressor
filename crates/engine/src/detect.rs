//! File Type detection.
//!
//! The bytes decide, not the extension. A `.png` that is really a JPEG gets
//! treated as a JPEG, and a file that is neither gets a clear refusal rather
//! than a decode error three layers down.

use crate::types::FileType;

const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
const JPEG_MAGIC: [u8; 3] = [0xFF, 0xD8, 0xFF];
const PDF_MAGIC: &[u8] = b"%PDF";

#[must_use]
pub fn sniff(bytes: &[u8]) -> Option<FileType> {
    if bytes.starts_with(&PNG_MAGIC) {
        return Some(FileType::Png);
    }
    if bytes.starts_with(&JPEG_MAGIC) {
        return Some(FileType::Jpeg);
    }
    // A PDF's header may be preceded by junk in the wild, so look for `%PDF`
    // near the start rather than insisting it is byte zero.
    let head = &bytes[..bytes.len().min(1024)];
    if head
        .windows(PDF_MAGIC.len())
        .any(|window| window == PDF_MAGIC)
    {
        return Some(FileType::Pdf);
    }
    None
}
