use openrecover_core::{FileSignature, MediaType, OpenRecoverError, RecoveryCandidate, Result};
use storage_reader::{DEFAULT_CHUNK_SIZE, StorageImage};
const SCAN_OVERLAP: usize = 64;
pub const DEFAULT_MAX_CANDIDATE: u64 = 256 * 1024 * 1024;
pub trait Scanner: Send + Sync {
    fn media_type(&self) -> MediaType;
    fn scan_chunk(&self, data: &[u8], base: u64, provenance: &str) -> Vec<RecoveryCandidate>;
}
pub fn scanner_for(t: MediaType) -> Box<dyn Scanner> {
    match t {
        MediaType::Jpeg => Box::new(JpegScanner),
        MediaType::Png => Box::new(PngScanner),
        MediaType::Mp4 => Box::new(Mp4Scanner),
        MediaType::Heic => Box::new(HeicScanner),
    }
}
pub fn scan_image(
    image: &mut StorageImage,
    scanner: &dyn Scanner,
) -> Result<Vec<RecoveryCandidate>> {
    let provenance = image.info().path.display().to_string();
    let mut found = Vec::new();
    let mut last = None;
    for item in image.chunks(DEFAULT_CHUNK_SIZE, SCAN_OVERLAP)? {
        let chunk = item?;
        for c in scanner.scan_chunk(&chunk.data, chunk.offset, &provenance) {
            if last != Some(c.signature.offset) {
                last = Some(c.signature.offset);
                found.push(c)
            }
        }
    }
    Ok(found)
}
fn candidates(
    data: &[u8],
    base: u64,
    needle: &[u8],
    t: MediaType,
    p: &str,
) -> Vec<RecoveryCandidate> {
    if data.len() < needle.len() {
        return vec![];
    }
    data.windows(needle.len())
        .enumerate()
        .filter_map(|(i, w)| {
            (w == needle).then(|| RecoveryCandidate {
                signature: FileSignature {
                    media_type: t,
                    offset: base + i as u64,
                },
                estimated_length: None,
                provenance: p.into(),
            })
        })
        .collect()
}
pub struct JpegScanner;
impl Scanner for JpegScanner {
    fn media_type(&self) -> MediaType {
        MediaType::Jpeg
    }
    fn scan_chunk(&self, d: &[u8], b: u64, p: &str) -> Vec<RecoveryCandidate> {
        candidates(d, b, &[0xff, 0xd8, 0xff], self.media_type(), p)
    }
}
pub struct PngScanner;
impl Scanner for PngScanner {
    fn media_type(&self) -> MediaType {
        MediaType::Png
    }
    fn scan_chunk(&self, d: &[u8], b: u64, p: &str) -> Vec<RecoveryCandidate> {
        candidates(d, b, b"\x89PNG\r\n\x1a\n", self.media_type(), p)
    }
}
pub struct Mp4Scanner;
impl Scanner for Mp4Scanner {
    fn media_type(&self) -> MediaType {
        MediaType::Mp4
    }
    fn scan_chunk(&self, d: &[u8], b: u64, p: &str) -> Vec<RecoveryCandidate> {
        candidates(d, b, b"ftyp", self.media_type(), p)
            .into_iter()
            .filter_map(|mut c| {
                if c.signature.offset < 4 {
                    return None;
                }
                let local = (c.signature.offset - b) as usize;
                let size = u32::from_be_bytes(d.get(local - 4..local)?.try_into().ok()?) as u64;
                if size < 16 || size > DEFAULT_MAX_CANDIDATE {
                    return None;
                }
                c.signature.offset -= 4;
                Some(c)
            })
            .collect()
    }
}
pub struct HeicScanner;
impl Scanner for HeicScanner {
    fn media_type(&self) -> MediaType {
        MediaType::Heic
    }
    fn scan_chunk(&self, d: &[u8], b: u64, p: &str) -> Vec<RecoveryCandidate> {
        Mp4Scanner
            .scan_chunk(d, b, p)
            .into_iter()
            .filter_map(|mut c| {
                let i = (c.signature.offset - b) as usize;
                let end = (i + 32).min(d.len());
                let brands = d.get(i + 8..end)?;
                [
                    b"heic".as_slice(),
                    b"heix",
                    b"hevc",
                    b"hevx",
                    b"mif1",
                    b"msf1",
                ]
                .iter()
                .any(|brand| brands.windows(4).any(|w| w == *brand))
                .then(|| {
                    c.signature.media_type = MediaType::Heic;
                    c
                })
            })
            .collect()
    }
}
pub fn find_jpeg_end(d: &[u8]) -> Option<usize> {
    d.windows(2).position(|w| w == [0xff, 0xd9]).map(|i| i + 2)
}
pub fn find_png_end(d: &[u8]) -> Option<usize> {
    d.windows(12)
        .position(|w| &w[4..8] == b"IEND")
        .map(|i| i + 12)
}
pub fn bmff_extent(d: &[u8]) -> Result<usize> {
    let mut p = 0usize;
    let mut f = false;
    while p + 8 <= d.len() {
        let s = u32::from_be_bytes(d[p..p + 4].try_into().unwrap()) as u64;
        let h = if s == 1 { 16 } else { 8 };
        let a = if s == 1 {
            if p + 16 > d.len() {
                break;
            }
            u64::from_be_bytes(d[p + 8..p + 16].try_into().unwrap())
        } else if s == 0 {
            (d.len() - p) as u64
        } else {
            s
        };
        if a < h || a > DEFAULT_MAX_CANDIDATE || p.checked_add(a as usize).is_none() {
            return Err(OpenRecoverError::InvalidInput(
                "invalid BMFF box size".into(),
            ));
        }
        if &d[p + 4..p + 8] == b"ftyp" {
            f = true
        }
        if p + a as usize > d.len() {
            break;
        }
        p += a as usize
    }
    if f && p > 0 {
        Ok(p)
    } else {
        Err(OpenRecoverError::InvalidInput(
            "no complete BMFF boxes".into(),
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_jpeg_offset() {
        let c = JpegScanner.scan_chunk(b"xx\xff\xd8\xffyy", 100, "x");
        assert_eq!(c[0].signature.offset, 102)
    }
    #[test]
    fn rejects_random_ftyp() {
        assert!(Mp4Scanner.scan_chunk(b"xxxxftypjunk", 0, "x").is_empty())
    }
}
