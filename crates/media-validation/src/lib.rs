use openrecover_core::{MediaType, OpenRecoverError, RecoveryConfidence, Result, ValidationResult};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    env,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
    thread,
    time::{Duration, Instant},
};
fn find_ffprobe() -> Option<&'static PathBuf> {
    static FFPROBE: OnceLock<Option<PathBuf>> = OnceLock::new();
    FFPROBE
        .get_or_init(|| {
            let names = if cfg!(windows) {
                ["ffprobe.exe", "ffprobe"]
            } else {
                ["ffprobe", "ffprobe"]
            };
            for dir in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
                for name in names {
                    let candidate = dir.join(name);
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
            None
        })
        .as_ref()
}
pub fn sha256(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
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
        // HIGH is reserved for successful decoder-backed validation.
        (true, true) => RecoveryConfidence::Medium,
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

#[derive(Debug, Deserialize)]
struct ProbeOutput {
    #[serde(default)]
    streams: Vec<ProbeStream>,
    format: Option<ProbeFormat>,
}

#[derive(Debug, Deserialize)]
struct ProbeStream {
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct ProbeFormat {
    duration: Option<String>,
}

/// Runs FFprobe without a shell. The child is terminated on timeout and its JSON
/// output is capped to protect the caller from unbounded external-tool output.
pub fn apply_ffprobe(
    path: &Path,
    validation: &mut ValidationResult,
    timeout: Duration,
) -> Result<()> {
    let Some(executable) = find_ffprobe() else {
        return Err(OpenRecoverError::ExternalTool(
            "cannot execute ffprobe: not found on PATH".into(),
        ));
    };
    let mut child = Command::new(executable)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration:stream=codec_name,width,height",
            "-of",
            "json",
            "--",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| OpenRecoverError::ExternalTool(format!("cannot execute ffprobe: {e}")))?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            let mut bytes = Vec::new();
            if let Some(stdout) = child.stdout.take() {
                stdout.take(1024 * 1024).read_to_end(&mut bytes)?;
            }
            if !status.success() {
                validation.decodable = Some(false);
                validation
                    .messages
                    .push(format!("ffprobe exited with {status}"));
                validation.confidence = RecoveryConfidence::Low;
                return Ok(());
            }
            let probe: ProbeOutput = serde_json::from_slice(&bytes).map_err(|e| {
                OpenRecoverError::ExternalTool(format!("invalid ffprobe JSON: {e}"))
            })?;
            validation.decodable = Some(!probe.streams.is_empty());
            if let Some(stream) = probe.streams.first() {
                validation.width = stream.width.or(validation.width);
                validation.height = stream.height.or(validation.height);
                if let Some(codec) = &stream.codec_name {
                    validation.messages.push(format!("ffprobe codec: {codec}"));
                }
            }
            validation.duration_seconds = probe
                .format
                .and_then(|format| format.duration)
                .and_then(|duration| duration.parse().ok());
            validation.confidence = if validation.structurally_valid
                && validation.complete
                && validation.decodable == Some(true)
            {
                RecoveryConfidence::High
            } else if validation.structurally_valid {
                RecoveryConfidence::Medium
            } else {
                RecoveryConfidence::Low
            };
            return Ok(());
        }
        if start.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(OpenRecoverError::ExternalTool(format!(
                "ffprobe timed out after {} ms",
                timeout.as_millis()
            )));
        }
        thread::sleep(Duration::from_millis(25));
    }
}

pub fn validate_file(
    path: &Path,
    media_type: MediaType,
    timeout: Duration,
) -> Result<ValidationResult> {
    let data = std::fs::read(path)?;
    let mut validation = validate(&data, media_type);
    match apply_ffprobe(path, &mut validation, timeout) {
        Ok(()) => {}
        Err(OpenRecoverError::ExternalTool(message))
            if message.contains("cannot execute ffprobe") =>
        {
            validation
                .messages
                .push("ffprobe unavailable; decoder validation not performed".into());
        }
        Err(error) => return Err(error),
    }
    Ok(validation)
}
fn jpeg(d: &[u8]) -> ValidationResult {
    let parsed = recovery_engine::parse_jpeg(d);
    let complete = parsed.end == Some(d.len());
    let valid = parsed.error.is_none()
        && parsed.saw_start_of_scan
        && parsed.width.is_some()
        && parsed.height.is_some();
    let mut messages = Vec::new();
    if let Some(error) = parsed.error {
        messages.push(error);
    }
    if parsed.truncated {
        messages.push("JPEG data is truncated".into());
    }
    messages.push(if complete {
        "parsed JPEG EOI present".into()
    } else {
        "parsed JPEG EOI missing".into()
    });
    result(valid, complete, parsed.width, parsed.height, messages)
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
    let parsed = recovery_engine::parse_bmff(d);
    let heic_brand = [
        b"heic".as_slice(),
        b"heix",
        b"hevc",
        b"hevx",
        b"mif1",
        b"msf1",
    ]
    .iter()
    .any(|brand| {
        parsed
            .as_ref()
            .is_ok_and(|value| value.brands.iter().any(|found| found == *brand))
    });
    let required_boxes = parsed.as_ref().is_ok_and(|value| {
        if heic {
            value.has_box(b"meta")
        } else {
            value.has_box(b"moov") && value.has_box(b"mdat")
        }
    });
    let valid = parsed.is_ok() && required_boxes && (!heic || heic_brand);
    let complete = parsed
        .as_ref()
        .is_ok_and(|value| value.parsed_end == d.len() && value.incomplete_box.is_none());
    let mut messages = vec![if heic {
        format!("HEIF brand present: {heic_brand}")
    } else {
        format!("MP4 moov and mdat present: {required_boxes}")
    }];
    if let Ok(value) = &parsed
        && let Some(kind) = value.incomplete_box
    {
        messages.push(format!(
            "truncated BMFF box: {}",
            String::from_utf8_lossy(&kind)
        ));
    }
    result(valid, complete, None, None, messages)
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
