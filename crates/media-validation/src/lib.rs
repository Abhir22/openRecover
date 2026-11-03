use openrecover_core::{MediaType, RecoveryConfidence, ValidationResult};
use sha2::{Digest, Sha256};
pub fn sha256(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
pub fn validate(data: &[u8], t: MediaType) -> ValidationResult {
    match t {
        MediaType::Jpeg => jpeg(data),
        MediaType::Png => png(data),
        MediaType::Mp4 => bmff(data, false),
        MediaType::Heic => bmff(data, true),
    }
}
fn result(
    valid: bool,
    complete: bool,
    width: Option<u32>,
    height: Option<u32>,
    messages: Vec<String>,
) -> ValidationResult {
    let confidence = match (valid, complete) {
        (true, true) => RecoveryConfidence::High,
        (true, false) => RecoveryConfidence::Medium,
        (false, false) => RecoveryConfidence::Low,
        (false, true) => RecoveryConfidence::Low,
    };
    ValidationResult {
        structurally_valid: valid,
        complete,
        decodable: None,
        width,
        height,
        duration_seconds: None,
        messages,
        confidence,
    }
}
fn jpeg(d: &[u8]) -> ValidationResult {
    if !d.starts_with(&[0xff, 0xd8, 0xff]) {
        return result(false, false, None, None, vec!["missing JPEG SOI".into()]);
    }
    let mut p = 2;
    let mut dims = None;
    while p + 4 <= d.len() {
        if d[p] != 0xff {
            p += 1;
            continue;
        }
        let marker = d[p + 1];
        if marker == 0xd9 {
            break;
        }
        if marker == 0x00 || marker == 0xd8 || (0xd0..=0xd7).contains(&marker) {
            p += 2;
            continue;
        }
        let len = u16::from_be_bytes([d[p + 2], d[p + 3]]) as usize;
        if len < 2 || p + 2 + len > d.len() {
            break;
        }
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
        ) && len >= 7
        {
            dims = Some((
                u16::from_be_bytes([d[p + 5], d[p + 6]]) as u32,
                u16::from_be_bytes([d[p + 7], d[p + 8]]) as u32,
            ))
        }
        p += 2 + len
    }
    let complete = d.windows(2).any(|w| w == [0xff, 0xd9]);
    let (w, h) = dims.unwrap_or((0, 0));
    result(
        dims.is_some(),
        complete,
        (w > 0).then_some(w),
        (h > 0).then_some(h),
        vec![
            if complete {
                "JPEG EOI present"
            } else {
                "JPEG EOI missing"
            }
            .into(),
        ],
    )
}
fn png(d: &[u8]) -> ValidationResult {
    if !d.starts_with(b"\x89PNG\r\n\x1a\n") {
        return result(
            false,
            false,
            None,
            None,
            vec!["missing PNG signature".into()],
        );
    }
    let (mut p, mut dims, mut complete, mut crc_ok) = (8, None, false, true);
    while p + 12 <= d.len() {
        let n = u32::from_be_bytes(d[p..p + 4].try_into().unwrap()) as usize;
        if n > 64 * 1024 * 1024 || p.checked_add(12 + n).is_none() || p + 12 + n > d.len() {
            break;
        }
        let kind = &d[p + 4..p + 8];
        let expected = u32::from_be_bytes(d[p + 8 + n..p + 12 + n].try_into().unwrap());
        let mut h = crc32fast::Hasher::new();
        h.update(kind);
        h.update(&d[p + 8..p + 8 + n]);
        crc_ok &= h.finalize() == expected;
        if kind == b"IHDR" && n >= 8 {
            dims = Some((
                u32::from_be_bytes(d[p + 8..p + 12].try_into().unwrap()),
                u32::from_be_bytes(d[p + 12..p + 16].try_into().unwrap()),
            ))
        }
        if kind == b"IEND" {
            complete = true;
            break;
        }
        p += 12 + n
    }
    let (w, h) = dims.unwrap_or((0, 0));
    result(
        dims.is_some() && crc_ok,
        complete,
        (w > 0).then_some(w),
        (h > 0).then_some(h),
        vec![format!("chunk CRCs valid: {crc_ok}")],
    )
}
fn bmff(d: &[u8], heic: bool) -> ValidationResult {
    let extent = recovery_engine::bmff_extent(d);
    let ftyp = d.get(4..8) == Some(b"ftyp");
    let brands = d.get(8..32.min(d.len())).unwrap_or(&[]);
    let heic_brand = [
        b"heic".as_slice(),
        b"heix",
        b"hevc",
        b"hevx",
        b"mif1",
        b"msf1",
    ]
    .iter()
    .any(|b| brands.windows(4).any(|w| w == *b));
    let valid = ftyp && extent.is_ok() && (!heic || heic_brand);
    result(
        valid,
        extent.as_ref().is_ok_and(|n| *n == d.len()),
        None,
        None,
        vec![if heic {
            format!("HEIF brand present: {heic_brand}")
        } else {
            "ISO BMFF ftyp parsed".into()
        }],
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incomplete_jpeg_is_medium() {
        let v = validate(
            &[0xff, 0xd8, 0xff, 0xc0, 0, 7, 8, 0, 1, 0, 1],
            MediaType::Jpeg,
        );
        assert!(!v.complete)
    }
}
