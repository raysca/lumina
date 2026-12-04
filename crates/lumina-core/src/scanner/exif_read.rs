//! Reading a file's EXIF without reading the whole file.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// Most bytes read from the start of a TIFF-based file (TIFF, DNG, NEF, ARW,
/// CR2) to find its EXIF. Cameras write it at the start.
const TIFF_HEAD: u64 = 1024 * 1024;

/// Largest TIFF-based file read whole when its EXIF is not in the head (some
/// software writes the directory after the pixels). Above this the file is
/// catalogued with its file dates rather than held in memory.
const TIFF_WHOLE_MAX: u64 = 512 * 1024 * 1024;

/// The EXIF of the image at `path`, `None` when it has none or cannot be
/// read.
///
/// The EXIF library reads a TIFF-based file to its end, which for a RAW
/// library is every byte of every photo on each first scan (and one
/// allocation the size of the file). Only the head is read here; the whole
/// file is the fallback when the head does not hold the EXIF.
pub(crate) fn read_exif(path: &Path) -> Option<exif::Exif> {
    let file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    read_exif_from(&mut BufReader::new(file), len)
}

fn read_exif_from(reader: &mut (impl BufRead + Seek), len: u64) -> Option<exif::Exif> {
    let mut magic = [0u8; 4];
    let is_tiff = reader.read_exact(&mut magic).is_ok() && matches!(&magic, b"II*\0" | b"MM\0*");
    reader.seek(SeekFrom::Start(0)).ok()?;
    if !is_tiff || len <= TIFF_HEAD {
        // JPEG, HEIF, PNG and WebP are read segment by segment.
        return exif::Reader::new().read_from_container(reader).ok();
    }
    let mut head = Vec::new();
    reader
        .by_ref()
        .take(TIFF_HEAD)
        .read_to_end(&mut head)
        .ok()?;
    // An offset past the head is an error, not a partial answer.
    if let Ok(exif) = exif::Reader::new().read_raw(head) {
        return Some(exif);
    }
    if len > TIFF_WHOLE_MAX {
        return None;
    }
    reader.seek(SeekFrom::Start(0)).ok()?;
    exif::Reader::new().read_from_container(reader).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// A reader that counts the bytes read through it.
    struct Counting {
        inner: Cursor<Vec<u8>>,
        read: u64,
    }

    impl Read for Counting {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = self.inner.read(buf)?;
            self.read += n as u64;
            Ok(n)
        }
    }

    impl Seek for Counting {
        fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
            self.inner.seek(pos)
        }
    }

    /// A little-endian TIFF of `total` bytes whose only directory, holding
    /// Make = "Lum", sits at `ifd_at`.
    fn tiff(ifd_at: usize, total: usize) -> Vec<u8> {
        let mut bytes = vec![0u8; total];
        bytes[..4].copy_from_slice(b"II*\0");
        bytes[4..8].copy_from_slice(&(ifd_at as u32).to_le_bytes());
        let entry: [u8; 14] = [1, 0, 0x0F, 0x01, 2, 0, 4, 0, 0, 0, b'L', b'u', b'm', 0];
        bytes[ifd_at..ifd_at + 14].copy_from_slice(&entry);
        bytes
    }

    fn make(bytes: Vec<u8>) -> (Option<String>, u64) {
        let len = bytes.len() as u64;
        let mut reader = BufReader::new(Counting {
            inner: Cursor::new(bytes),
            read: 0,
        });
        let make = read_exif_from(&mut reader, len).and_then(|exif| {
            exif.get_field(exif::Tag::Make, exif::In::PRIMARY)
                .map(|field| field.display_value().to_string())
        });
        (make, reader.get_ref().read)
    }

    #[test]
    fn a_large_raw_is_read_from_its_head_only() {
        let total = 3 * TIFF_HEAD as usize;
        let (make, read) = make(tiff(8, total));
        assert_eq!(make.as_deref(), Some("\"Lum\""), "the EXIF is found");
        assert!(
            read <= TIFF_HEAD + 64 * 1024,
            "a file with its EXIF at the start must not be read to its end: \
             read {read} of {total} bytes"
        );
    }

    #[test]
    fn a_value_stored_past_the_head_is_still_found() {
        let total = 3 * TIFF_HEAD as usize;
        let mut bytes = tiff(8, total);
        // Make = "Lumina!" is 8 bytes with its NUL: too long to sit in the
        // entry, so the entry points at it, past the head.
        let at = 2 * TIFF_HEAD as usize;
        bytes[8 + 6..8 + 10].copy_from_slice(&8u32.to_le_bytes());
        bytes[8 + 10..8 + 14].copy_from_slice(&(at as u32).to_le_bytes());
        bytes[at..at + 8].copy_from_slice(b"Lumina!\0");
        let (make, _) = make(bytes);
        assert_eq!(
            make.as_deref(),
            Some("\"Lumina!\""),
            "a directory in the head whose value lies past it must not lose that value"
        );
    }

    #[test]
    fn exif_after_the_pixels_is_still_found() {
        let total = 3 * TIFF_HEAD as usize;
        let (make, _) = make(tiff(2 * TIFF_HEAD as usize, total));
        assert_eq!(
            make.as_deref(),
            Some("\"Lum\""),
            "a directory past the head falls back to the whole file"
        );
    }
}
