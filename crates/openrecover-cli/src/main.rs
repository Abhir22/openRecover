use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use openrecover_core::{MediaType, RecoveredFile, RecoveryStatus};
use std::{
    fs,
    path::{Path, PathBuf},
};
#[derive(Parser)]
#[command(
    name = "openrecover",
    version,
    about = "Read-only forensic media recovery"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    Inspect {
        image: PathBuf,
    },
    Devices,
    Scan {
        image: PathBuf,
        #[arg(long = "type")]
        media_type: MediaType,
        #[arg(short, long, default_value = "recovered")]
        output: PathBuf,
        #[arg(long, default_value_t = 256)]
        max_mib: u64,
    },
    Validate {
        directory: PathBuf,
    },
    Report {
        #[arg(long, default_value = "json")]
        format: String,
        #[arg(short, long, default_value = "openrecover-report.json")]
        output: PathBuf,
    },
}
fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Inspect { image } => {
            let i = storage_reader::StorageImage::open(&image)?;
            println!(
                "{}",
                serde_json::json!({"path":i.info().path,"size_bytes":i.info().size,"read_only":true})
            );
        }
        Command::Devices => println!(
            "{}",
            serde_json::to_string_pretty(&device_manager::inspect(&device_manager::SystemAdb)?)?
        ),
        Command::Scan {
            image,
            media_type,
            output,
            max_mib,
        } => scan(&image, media_type, &output, max_mib)?,
        Command::Validate { directory } => validate_dir(&directory)?,
        Command::Report { format, output } => {
            if format != "json" {
                anyhow::bail!("only json reports are currently implemented")
            }
            let r = reporting::ForensicReport {
                tool_version: env!("CARGO_PKG_VERSION").into(),
                generated_utc: "not recorded: supply acquisition timestamp in case metadata".into(),
                source: None,
                results: vec![],
                limitations: vec![
                    "Standalone report command has no persisted case database yet".into(),
                ],
            };
            reporting::write_json(&r, &output)?;
            println!("wrote {}", output.display())
        }
    }
    Ok(())
}
fn extent(data: &[u8], t: MediaType) -> Option<usize> {
    match t {
        MediaType::Jpeg => recovery_engine::find_jpeg_end(data),
        MediaType::Png => recovery_engine::find_png_end(data),
        MediaType::Mp4 | MediaType::Heic => recovery_engine::bmff_extent(data).ok(),
    }
}
fn scan(path: &Path, t: MediaType, out: &Path, max_mib: u64) -> Result<()> {
    if max_mib == 0 || max_mib > 4096 {
        anyhow::bail!("--max-mib must be between 1 and 4096")
    }
    fs::create_dir_all(out)?;
    let mut image = storage_reader::StorageImage::open(path)?;
    let candidates =
        recovery_engine::scan_image(&mut image, recovery_engine::scanner_for(t).as_ref())?;
    let mut results = Vec::new();
    for (i, c) in candidates.iter().enumerate() {
        let remaining = image.info().size - c.signature.offset;
        let take = remaining.min(max_mib * 1024 * 1024) as usize;
        let data = image.read_at(c.signature.offset, take)?;
        let n = extent(&data, t).unwrap_or(data.len());
        let body = &data[..n];
        let v = media_validation::validate(body, t);
        let file = out.join(format!(
            "{:06}_offset_{:016x}.{}",
            i,
            c.signature.offset,
            t.extension()
        ));
        fs::write(&file, body).with_context(|| format!("write {}", file.display()))?;
        results.push(RecoveredFile {
            path: file,
            source_offset: c.signature.offset,
            length: n as u64,
            media_type: t,
            status: if v.complete {
                RecoveryStatus::Complete
            } else if v.structurally_valid {
                RecoveryStatus::Partial
            } else {
                RecoveryStatus::SignatureOnly
            },
            confidence: v.confidence,
            sha256: media_validation::sha256(body),
            provenance: c.provenance.clone(),
            validation: v,
        })
    }
    println!("{}", serde_json::to_string_pretty(&results)?);
    Ok(())
}
fn infer(path: &Path) -> Option<MediaType> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => Some(MediaType::Jpeg),
        "png" => Some(MediaType::Png),
        "mp4" | "mov" => Some(MediaType::Mp4),
        "heic" | "heif" => Some(MediaType::Heic),
        _ => None,
    }
}
fn validate_dir(dir: &Path) -> Result<()> {
    let mut rows = Vec::new();
    for e in walkdir::WalkDir::new(dir).follow_links(false) {
        let e = e?;
        if !e.file_type().is_file() {
            continue;
        }
        let Some(t) = infer(e.path()) else { continue };
        let data = fs::read(e.path())?;
        rows.push(serde_json::json!({"path":e.path(),"sha256":media_validation::sha256(&data),"validation":media_validation::validate(&data,t)}))
    }
    println!("{}", serde_json::to_string_pretty(&rows)?);
    Ok(())
}
