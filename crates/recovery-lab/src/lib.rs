use image::{ImageFormat, Rgb, RgbImage};
use openrecover_core::{MediaType, OpenRecoverError, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    time::Instant,
};

const IMAGE_NAME: &str = "controlled-media.img";
const MANIFEST_NAME: &str = "manifest.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabFixture {
    pub name: String,
    pub media_type: MediaType,
    pub condition: String,
    pub eligible_exact_recovery: bool,
    pub source_offset: u64,
    pub length: u64,
    pub sha256: String,
    pub fixture_path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabManifest {
    pub schema_version: u32,
    pub disk_image: PathBuf,
    pub fixtures: Vec<LabFixture>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FormatMetrics {
    pub media_type: Option<MediaType>,
    pub eligible_originals: u64,
    pub candidates_detected: u64,
    pub structurally_valid: u64,
    pub exact_sha256_matches: u64,
    pub invalid_candidates: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabRunReport {
    pub image: PathBuf,
    pub elapsed_millis: u128,
    pub formats: Vec<FormatMetrics>,
    pub recovery_rate_percent: f64,
    pub exact_match_rate_percent: f64,
    pub false_positive_rate_percent: f64,
}

fn encode_image(format: ImageFormat) -> Result<Vec<u8>> {
    let image = RgbImage::from_fn(8, 6, |x, y| {
        Rgb([(x * 31) as u8, (y * 41) as u8, ((x + y) * 17) as u8])
    });
    let mut output = Cursor::new(Vec::new());
    image
        .write_to(&mut output, format)
        .map_err(|e| OpenRecoverError::InvalidInput(format!("fixture encoding failed: {e}")))?;
    Ok(output.into_inner())
}

fn bmff_box(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let size = 8u32 + payload.len() as u32;
    let mut output = Vec::with_capacity(size as usize);
    output.extend_from_slice(&size.to_be_bytes());
    output.extend_from_slice(kind);
    output.extend_from_slice(payload);
    output
}

fn synthetic_mp4() -> Vec<u8> {
    let mut data = bmff_box(b"ftyp", b"isom\0\0\x02\0isomiso2mp41");
    data.extend(bmff_box(b"moov", &[]));
    data.extend(bmff_box(b"mdat", b"synthetic-not-a-decodable-video"));
    data
}

fn synthetic_heif() -> Vec<u8> {
    let mut data = bmff_box(b"ftyp", b"heic\0\0\0\0heicmif1");
    data.extend(bmff_box(b"meta", &[0, 0, 0, 0]));
    data
}

fn write_fixture(root: &Path, relative: &str, data: &[u8]) -> Result<PathBuf> {
    let path = root.join("fixtures").join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, data)?;
    Ok(path)
}

pub fn generate(root: &Path) -> Result<LabManifest> {
    fs::create_dir_all(root.join("disk-images"))?;
    fs::create_dir_all(root.join("expected-results"))?;
    fs::create_dir_all(root.join("benchmark-results"))?;

    let jpeg = encode_image(ImageFormat::Jpeg)?;
    let png = encode_image(ImageFormat::Png)?;
    let mp4 = synthetic_mp4();
    let heif = synthetic_heif();
    let mut truncated_jpeg = jpeg.clone();
    truncated_jpeg.truncate(jpeg.len().saturating_sub(2));
    let mut corrupt_png = png.clone();
    if corrupt_png.len() > 32 {
        corrupt_png[29] ^= 0x80;
    }
    let mut incomplete_mp4 = mp4.clone();
    incomplete_mp4.truncate(mp4.len().saturating_sub(7));
    let mut invalid_mp4 = mp4.clone();
    invalid_mp4[0..4].copy_from_slice(&u32::MAX.to_be_bytes());
    let mut truncated_heif = heif.clone();
    truncated_heif.truncate(heif.len().saturating_sub(3));

    let cases = vec![
        ("jpeg/complete.jpg", MediaType::Jpeg, "complete", true, jpeg),
        ("png/complete.png", MediaType::Png, "complete", true, png),
        (
            "mp4/structural.mp4",
            MediaType::Mp4,
            "structural_only",
            false,
            mp4,
        ),
        (
            "heic/structural.heic",
            MediaType::Heic,
            "structural_only",
            false,
            heif,
        ),
        (
            "jpeg/truncated.jpg",
            MediaType::Jpeg,
            "truncated",
            false,
            truncated_jpeg,
        ),
        (
            "png/corrupt-crc.png",
            MediaType::Png,
            "corrupt",
            false,
            corrupt_png,
        ),
        (
            "mp4/incomplete.mp4",
            MediaType::Mp4,
            "truncated",
            false,
            incomplete_mp4,
        ),
        (
            "mp4/invalid-size.mp4",
            MediaType::Mp4,
            "invalid",
            false,
            invalid_mp4,
        ),
        (
            "heic/truncated.heic",
            MediaType::Heic,
            "truncated",
            false,
            truncated_heif,
        ),
    ];

    let mut disk = vec![0x5a; 4096];
    let mut fixtures = Vec::new();
    for (index, (relative, media_type, condition, eligible, data)) in cases.into_iter().enumerate()
    {
        let path = write_fixture(root, relative, &data)?;
        let alignment = (4096 - (disk.len() % 4096)) % 4096;
        disk.extend(std::iter::repeat_n(0xa5, alignment + index * 17));
        let offset = disk.len() as u64;
        disk.extend_from_slice(&data);
        fixtures.push(LabFixture {
            name: relative.replace(['/', '\\'], "_"),
            media_type,
            condition: condition.into(),
            eligible_exact_recovery: eligible,
            source_offset: offset,
            length: data.len() as u64,
            sha256: media_validation::sha256(&data),
            fixture_path: path,
        });
    }
    disk.extend(std::iter::repeat_n(0x3c, 4096));
    let disk_image = root.join("disk-images").join(IMAGE_NAME);
    fs::write(&disk_image, disk)?;
    let manifest = LabManifest {
        schema_version: 1,
        disk_image,
        fixtures,
        notes: vec![
            "JPEG and PNG complete fixtures are decoder-generated synthetic images".into(),
            "MP4 and HEIF fixtures test container structure only and contain no decodable media"
                .into(),
            "Fragment fixtures are deferred to the experimental fragment module".into(),
        ],
    };
    fs::write(
        root.join("expected-results").join(MANIFEST_NAME),
        serde_json::to_vec_pretty(&manifest)
            .map_err(|e| OpenRecoverError::InvalidInput(e.to_string()))?,
    )?;
    Ok(manifest)
}

fn candidate_extent(data: &[u8], media_type: MediaType) -> Option<usize> {
    match media_type {
        MediaType::Jpeg => recovery_engine::find_jpeg_end(data),
        MediaType::Png => recovery_engine::find_png_end(data),
        MediaType::Mp4 | MediaType::Heic => recovery_engine::bmff_extent(data).ok(),
    }
}

pub fn run(root: &Path) -> Result<LabRunReport> {
    let manifest_data = fs::read(root.join("expected-results").join(MANIFEST_NAME))?;
    let manifest: LabManifest = serde_json::from_slice(&manifest_data)
        .map_err(|e| OpenRecoverError::InvalidInput(e.to_string()))?;
    let start = Instant::now();
    let mut formats = Vec::new();
    for media_type in [
        MediaType::Jpeg,
        MediaType::Png,
        MediaType::Mp4,
        MediaType::Heic,
    ] {
        let mut image = storage_reader::StorageImage::open(&manifest.disk_image)?;
        let found = recovery_engine::scan_image(
            &mut image,
            recovery_engine::scanner_for(media_type).as_ref(),
        )?;
        let eligible: Vec<_> = manifest
            .fixtures
            .iter()
            .filter(|f| f.media_type == media_type && f.eligible_exact_recovery)
            .collect();
        let mut metrics = FormatMetrics {
            media_type: Some(media_type),
            eligible_originals: eligible.len() as u64,
            candidates_detected: found.len() as u64,
            ..Default::default()
        };
        for candidate in found {
            let available = (image.info().size - candidate.signature.offset).min(16 * 1024 * 1024);
            let data = image.read_at(candidate.signature.offset, available as usize)?;
            let Some(length) = candidate_extent(&data, media_type) else {
                metrics.invalid_candidates += 1;
                continue;
            };
            let recovered = &data[..length];
            let validation = media_validation::validate(recovered, media_type);
            if validation.structurally_valid {
                metrics.structurally_valid += 1;
            } else {
                metrics.invalid_candidates += 1;
            }
            let hash = media_validation::sha256(recovered);
            if eligible
                .iter()
                .any(|f| f.sha256 == hash && f.source_offset == candidate.signature.offset)
            {
                metrics.exact_sha256_matches += 1;
            }
        }
        formats.push(metrics);
    }
    let eligible: u64 = formats.iter().map(|m| m.eligible_originals).sum();
    let exact: u64 = formats.iter().map(|m| m.exact_sha256_matches).sum();
    let valid: u64 = formats.iter().map(|m| m.structurally_valid).sum();
    let candidates: u64 = formats.iter().map(|m| m.candidates_detected).sum();
    let invalid: u64 = formats.iter().map(|m| m.invalid_candidates).sum();
    let percent = |part: u64, total: u64| {
        if total == 0 {
            0.0
        } else {
            part as f64 * 100.0 / total as f64
        }
    };
    let report = LabRunReport {
        image: manifest.disk_image,
        elapsed_millis: start.elapsed().as_millis(),
        formats,
        recovery_rate_percent: percent(valid.min(eligible), eligible),
        exact_match_rate_percent: percent(exact, eligible),
        false_positive_rate_percent: percent(invalid, candidates),
    };
    fs::write(
        root.join("benchmark-results").join("openrecover.json"),
        serde_json::to_vec_pretty(&report)
            .map_err(|e| OpenRecoverError::InvalidInput(e.to_string()))?,
    )?;
    Ok(report)
}

pub fn read_report(root: &Path) -> Result<LabRunReport> {
    let data = fs::read(root.join("benchmark-results").join("openrecover.json"))?;
    serde_json::from_slice(&data).map_err(|e| OpenRecoverError::InvalidInput(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generated_lab_recovers_complete_jpeg_and_png_exactly() {
        let temp = tempfile::tempdir().unwrap();
        let manifest = generate(temp.path()).unwrap();
        assert!(manifest.disk_image.is_file());
        let report = run(temp.path()).unwrap();
        let jpeg = report
            .formats
            .iter()
            .find(|m| m.media_type == Some(MediaType::Jpeg))
            .unwrap();
        let png = report
            .formats
            .iter()
            .find(|m| m.media_type == Some(MediaType::Png))
            .unwrap();
        assert_eq!(jpeg.exact_sha256_matches, 1);
        assert_eq!(png.exact_sha256_matches, 1);
    }
}
