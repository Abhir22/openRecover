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
        .filter(|(_, window)| *window == needle)
        .map(|(i, _)| RecoveryCandidate {
            signature: FileSignature {
                media_type: t,
                offset: base + i as u64,
            },
            estimated_length: None,
            provenance: p.into(),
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
                if !(16..=DEFAULT_MAX_CANDIDATE).contains(&size) {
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JpegStructure {
    pub end: Option<usize>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub saw_start_of_scan: bool,
    pub truncated: bool,
    pub error: Option<String>,
}

/// Parses a JPEG marker stream conservatively. Entropy-coded scan data is handled
/// separately so stuffed `FF 00` bytes and restart markers are never mistaken for
/// structural markers.
pub fn parse_jpeg(d: &[u8]) -> JpegStructure {
    let mut out = JpegStructure {
        end: None,
        width: None,
        height: None,
        saw_start_of_scan: false,
        truncated: false,
        error: None,
    };
    if !d.starts_with(&[0xff, 0xd8]) {
        out.error = Some("missing JPEG SOI".into());
        return out;
    }
    let mut p = 2usize;
    let mut entropy = false;
    while p < d.len() {
        if entropy {
            if d[p] != 0xff {
                p += 1;
                continue;
            }
            let marker_start = p;
            while p < d.len() && d[p] == 0xff {
                p += 1;
            }
            if p == d.len() {
                out.truncated = true;
                return out;
            }
            match d[p] {
                0x00 => {
                    p += 1;
                    continue;
                }
                0xd0..=0xd7 => {
                    p += 1;
                    continue;
                }
                0xd9 => {
                    out.end = Some(p + 1);
                    return out;
                }
                _ => {
                    entropy = false;
                    p = marker_start;
                }
            }
        }

        if p + 1 >= d.len() {
            out.truncated = true;
            return out;
        }
        if d[p] != 0xff {
            out.error = Some(format!("expected marker at byte {p}"));
            return out;
        }
        while p < d.len() && d[p] == 0xff {
            p += 1;
        }
        if p == d.len() {
            out.truncated = true;
            return out;
        }
        let marker = d[p];
        p += 1;
        match marker {
            0xd9 => {
                out.end = Some(p);
                return out;
            }
            0xd8 | 0x01 | 0xd0..=0xd7 => continue,
            0x00 => {
                out.error = Some("stuffed byte outside entropy-coded data".into());
                return out;
            }
            _ => {}
        }
        if p + 2 > d.len() {
            out.truncated = true;
            return out;
        }
        let length = u16::from_be_bytes([d[p], d[p + 1]]) as usize;
        if length < 2 {
            out.error = Some(format!("invalid marker length for FF{marker:02X}"));
            return out;
        }
        let segment_end = match p.checked_add(length) {
            Some(end) if end <= d.len() => end,
            _ => {
                out.truncated = true;
                return out;
            }
        };
        if matches!(
            marker,
            0xc0 | 0xc1
                | 0xc2
                | 0xc3
                | 0xc5
                | 0xc6
                | 0xc7
                | 0xc9
                | 0xca
                | 0xcb
                | 0xcd
                | 0xce
                | 0xcf
        ) && length >= 7
        {
            out.height = Some(u16::from_be_bytes([d[p + 3], d[p + 4]]) as u32);
            out.width = Some(u16::from_be_bytes([d[p + 5], d[p + 6]]) as u32);
        }
        p = segment_end;
        if marker == 0xda {
            out.saw_start_of_scan = true;
            entropy = true;
        }
    }
    out.truncated = true;
    out
}

pub fn find_jpeg_end(d: &[u8]) -> Option<usize> {
    parse_jpeg(d).end
}
pub fn find_png_end(d: &[u8]) -> Option<usize> {
    d.windows(12)
        .position(|w| &w[4..8] == b"IEND")
        .map(|i| i + 12)
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BmffBox {
    pub offset: usize,
    pub size: u64,
    pub header_size: u8,
    pub kind: [u8; 4],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BmffStructure {
    pub boxes: Vec<BmffBox>,
    pub brands: Vec<[u8; 4]>,
    pub parsed_end: usize,
    pub incomplete_box: Option<[u8; 4]>,
}

impl BmffStructure {
    pub fn has_box(&self, kind: &[u8; 4]) -> bool {
        self.boxes.iter().any(|entry| &entry.kind == kind)
    }
}

/// Parses consecutive top-level ISO BMFF boxes. Once at least one valid box has
/// been parsed, unrelated trailing bytes terminate the carved extent instead of
/// being included. A declared-but-truncated box is reported separately.
pub fn parse_bmff(d: &[u8]) -> Result<BmffStructure> {
    let mut output = BmffStructure {
        boxes: Vec::new(),
        brands: Vec::new(),
        parsed_end: 0,
        incomplete_box: None,
    };
    let mut p = 0usize;
    while p + 8 <= d.len() {
        let short_size = u32::from_be_bytes(d[p..p + 4].try_into().unwrap()) as u64;
        let kind: [u8; 4] = d[p + 4..p + 8].try_into().unwrap();
        let (size, header_size) = if short_size == 1 {
            if p + 16 > d.len() {
                output.incomplete_box = Some(kind);
                break;
            }
            (
                u64::from_be_bytes(d[p + 8..p + 16].try_into().unwrap()),
                16u8,
            )
        } else if short_size == 0 {
            ((d.len() - p) as u64, 8u8)
        } else {
            (short_size, 8u8)
        };
        let invalid_size = size < header_size as u64 || size > DEFAULT_MAX_CANDIDATE;
        let end = usize::try_from(size)
            .ok()
            .and_then(|size| p.checked_add(size));
        if invalid_size || end.is_none() {
            if output.boxes.is_empty() {
                return Err(OpenRecoverError::InvalidInput(
                    "invalid BMFF box size".into(),
                ));
            }
            break;
        }
        let end = end.unwrap();
        if end > d.len() {
            output.incomplete_box = Some(kind);
            break;
        }
        output.boxes.push(BmffBox {
            offset: p,
            size,
            header_size,
            kind,
        });
        if &kind == b"ftyp" {
            let payload = &d[p + header_size as usize..end];
            if payload.len() >= 4 {
                output.brands.push(payload[0..4].try_into().unwrap());
                for brand in payload.get(8..).unwrap_or_default().as_chunks::<4>().0 {
                    output.brands.push(*brand);
                }
            }
        }
        output.parsed_end = end;
        p = end;
        if short_size == 0 {
            break;
        }
    }
    if !output.has_box(b"ftyp") {
        return Err(OpenRecoverError::InvalidInput(
            "missing complete ftyp box".into(),
        ));
    }
    Ok(output)
}

pub fn bmff_extent(d: &[u8]) -> Result<usize> {
    let parsed = parse_bmff(d)?;
    if parsed.parsed_end == 0 {
        Err(OpenRecoverError::InvalidInput(
            "no complete BMFF boxes".into(),
        ))
    } else {
        Ok(parsed.parsed_end)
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
    #[test]
    fn jpeg_parser_handles_stuffing_and_restart_markers() {
        let jpeg = [
            0xff, 0xd8, 0xff, 0xc0, 0x00, 0x0b, 0x08, 0x00, 0x02, 0x00, 0x03, 0x01, 0x01, 0x11,
            0x00, 0xff, 0xda, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3f, 0x00, 0x12, 0xff, 0x00,
            0xd9, 0xff, 0xd0, 0x34, 0xff, 0xd9,
        ];
        let parsed = parse_jpeg(&jpeg);
        assert_eq!(parsed.width, Some(3));
        assert_eq!(parsed.height, Some(2));
        assert_eq!(parsed.end, Some(jpeg.len()));
        assert!(parsed.saw_start_of_scan);
    }
    #[test]
    fn jpeg_parser_reports_truncation() {
        let parsed = parse_jpeg(&[0xff, 0xd8, 0xff, 0xda, 0x00]);
        assert!(parsed.truncated);
        assert_eq!(parsed.end, None);
    }
    #[test]
    fn bmff_stops_before_unrelated_trailing_bytes() {
        let data = b"\0\0\0\x14ftypisom\0\0\0\0isomtrailing";
        let parsed = parse_bmff(data).unwrap();
        assert_eq!(parsed.parsed_end, 20);
        assert_eq!(parsed.brands, vec![*b"isom", *b"isom"]);
    }
    #[test]
    fn bmff_reports_truncated_extended_box() {
        let data = b"\0\0\0\x14ftypisom\0\0\0\0isom\0\0\0\x01mdat";
        let parsed = parse_bmff(data).unwrap();
        assert_eq!(parsed.incomplete_box, Some(*b"mdat"));
        assert_eq!(parsed.parsed_end, 20);
    }
}
