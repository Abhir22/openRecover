use anyhow::{Context, Result};
mod output;
use clap::{Parser, Subcommand};
use openrecover_core::{MediaType, RecoveredFile, RecoveryStatus};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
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
    Acquire {
        #[arg(long)]
        device: Option<String>,
        #[arg(long, default_value = "acquired")]
        destination: PathBuf,
        #[arg(long)]
        case_id: Option<i64>,
        #[arg(long, default_value = "openrecover.db")]
        database: PathBuf,
        #[arg(
            long,
            help = "Confirm explicit authorization for this device acquisition"
        )]
        authorize: bool,
    },
    Filesystem {
        #[command(subcommand)]
        command: FilesystemCommand,
    },
    Cases {
        #[command(subcommand)]
        command: CasesCommand,
    },
    Lab {
        #[command(subcommand)]
        command: LabCommand,
    },
    Scan {
        image: PathBuf,
        #[arg(long = "type", default_value = "all")]
        media_type: String,
        #[arg(short, long, default_value = "recovered")]
        output: PathBuf,
        #[arg(long, default_value_t = 256)]
        max_mib: u64,
        #[arg(long)]
        case_id: Option<i64>,
        #[arg(long, default_value = "openrecover.db")]
        database: PathBuf,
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

#[derive(Subcommand)]
enum LabCommand {
    /// Generate deterministic synthetic fixtures and a disposable storage image.
    Generate {
        #[arg(long, default_value = "tests/recovery-lab")]
        root: PathBuf,
    },
    /// Scan the generated image and calculate measured recovery metrics.
    Run {
        #[arg(long, default_value = "tests/recovery-lab")]
        root: PathBuf,
    },
    /// Print the most recently measured OpenRecover laboratory report.
    Report {
        #[arg(long, default_value = "tests/recovery-lab")]
        root: PathBuf,
    },
    /// Run the available benchmark. PhotoRec is reported separately when absent.
    Benchmark {
        #[arg(long, default_value = "tests/recovery-lab")]
        root: PathBuf,
    },
}
#[derive(Subcommand)]
enum FilesystemCommand {
    Inspect { image: PathBuf },
    Deleted { image: PathBuf },
}

#[derive(Subcommand)]
enum CasesCommand {
    Create {
        name: String,
        #[arg(long)]
        description: Option<String>,
        #[arg(long, default_value = "openrecover.db")]
        database: PathBuf,
    },
    List {
        #[arg(long, default_value = "openrecover.db")]
        database: PathBuf,
    },
    Show {
        case_id: i64,
        #[arg(long, default_value = "openrecover.db")]
        database: PathBuf,
    },
    Snapshot {
        case_id: i64,
        #[arg(long, default_value = "openrecover.db")]
        database: PathBuf,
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
        Command::Devices => {
            let adb = device_manager::SystemAdb::discover()?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "adb_path": adb.executable_path(),
                    "adb_version": adb.version()?,
                    "devices": device_manager::inspect(&adb)?
                }))?
            );
        }
        Command::Acquire {
            device,
            destination,
            case_id,
            database,
            authorize,
        } => {
            use acquisition::AcquisitionProvider;
            let adb = device_manager::SystemAdb::discover()?;
            let devices = device_manager::inspect(&adb)?;
            let serial = match device {
                Some(serial) => serial,
                None => {
                    let authorized: Vec<_> = devices
                        .iter()
                        .filter(|entry| entry.adb_authorized)
                        .collect();
                    if authorized.len() != 1 {
                        anyhow::bail!(
                            "--device is required unless exactly one authorized device is connected"
                        )
                    }
                    authorized[0].device_id.clone()
                }
            };
            let provider = acquisition::AdbLogicalProvider::new(adb, serial, authorize);
            let report = provider.acquire(&destination)?;
            let mut db = case_manager::CaseDatabase::open(&database)?;
            let case = db.resolve_case(case_id)?;
            let persisted = db.persist_adb_acquisition(case.id, &report)?;
            let carved_out = report.destination.join("recovered");
            let all_types = [
                MediaType::Jpeg,
                MediaType::Png,
                MediaType::Mp4,
                MediaType::Heic,
            ];
            let (mut recovered, total_bytes, mut warnings) = collect_directory_media(
                &report.destination.join("files"),
                &all_types,
                &carved_out,
                256,
                &carved_out,
            )?;
            warnings.extend(
                report
                    .failed_operations
                    .iter()
                    .map(|failure| format!("{}: {}", failure.operation, failure.error)),
            );
            for result in &mut recovered {
                if let Some(acquired) = report
                    .collected_files
                    .iter()
                    .find(|file| result.source_path.as_deref() == file.local_path.to_str())
                {
                    result.source_path = Some(acquired.source_path.clone());
                    if result.provenance.starts_with("carved_container:") {
                        result.original_path = None;
                        result.provenance = format!(
                            "carved_container:{}@0x{:x}",
                            acquired.source_path, result.source_offset
                        );
                    } else {
                        // The observed phone location is known; pre-trash names may not be.
                        result.original_path = if acquired.category == "shared_media" {
                            Some(acquired.source_path.clone())
                        } else {
                            None
                        };
                        result.provenance =
                            format!("{}:{}", acquired.category, acquired.source_path);
                    }
                }
            }
            let manifest = write_manifest(&carved_out, &recovered, &warnings)?;
            if !recovered.is_empty() {
                let _ = db.persist_scan(
                    case.id,
                    &report.destination,
                    total_bytes,
                    "",
                    MediaType::Jpeg,
                    &serde_json::json!({"source":"adb_acquisition","output":carved_out,"warnings":warnings})
                        .to_string(),
                    &recovered,
                )?;
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "persistence": persisted,
                    "acquisition": report,
                    "recovered_count": recovered.len(),
                    "warnings": warnings,
                    "output": carved_out,
                    "manifest": manifest
                }))?
            );
        }
        Command::Filesystem { command } => match command {
            FilesystemCommand::Inspect { image } => println!(
                "{}",
                serde_json::to_string_pretty(&filesystem_analysis::inspect(&image)?)?
            ),
            FilesystemCommand::Deleted { image } => println!(
                "{}",
                serde_json::to_string_pretty(&filesystem_analysis::deleted(&image)?)?
            ),
        },
        Command::Cases { command } => match command {
            CasesCommand::Create {
                name,
                description,
                database,
            } => {
                let mut db = case_manager::CaseDatabase::open(&database)?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&db.create_case(&name, description.as_deref())?)?
                );
            }
            CasesCommand::List { database } => {
                let db = case_manager::CaseDatabase::open(&database)?;
                println!("{}", serde_json::to_string_pretty(&db.list_cases()?)?);
            }
            CasesCommand::Show { case_id, database } => {
                let db = case_manager::CaseDatabase::open(&database)?;
                let case = db
                    .show_case(case_id)?
                    .with_context(|| format!("case {case_id} does not exist"))?;
                println!("{}", serde_json::to_string_pretty(&case)?);
            }
            CasesCommand::Snapshot { case_id, database } => {
                let db = case_manager::CaseDatabase::open(&database)?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&db.case_snapshot(case_id)?)?
                );
            }
        },
        Command::Lab { command } => match command {
            LabCommand::Generate { root } => {
                let manifest = recovery_lab::generate(&root)?;
                println!("{}", serde_json::to_string_pretty(&manifest)?);
            }
            LabCommand::Run { root } => {
                let report = recovery_lab::run(&root).with_context(|| {
                    format!(
                        "run laboratory at {} (execute `openrecover lab generate` first)",
                        root.display()
                    )
                })?;
                println!("{}", serde_json::to_string_pretty(&report)?);
            }
            LabCommand::Report { root } => {
                let report = recovery_lab::read_report(&root).with_context(|| {
                    format!(
                        "read laboratory report at {} (execute `openrecover lab run` first)",
                        root.display()
                    )
                })?;
                println!("{}", serde_json::to_string_pretty(&report)?);
            }
            LabCommand::Benchmark { root } => {
                let report = recovery_lab::run(&root).with_context(|| {
                    format!(
                        "benchmark laboratory at {} (execute `openrecover lab generate` first)",
                        root.display()
                    )
                })?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "openrecover": report,
                        "photorec": photorec_adapter::detect(None),
                        "photorec_measured": false
                    }))?
                );
            }
        },
        Command::Scan {
            image,
            media_type,
            output,
            max_mib,
            case_id,
            database,
        } => scan(&image, &media_type, &output, max_mib, case_id, &database)?,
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
fn parse_scan_types(spec: &str) -> Result<Vec<MediaType>> {
    if spec.eq_ignore_ascii_case("all") {
        return Ok(vec![
            MediaType::Jpeg,
            MediaType::Png,
            MediaType::Mp4,
            MediaType::Heic,
        ]);
    }
    Ok(vec![spec.parse::<MediaType>()?])
}
fn scan(
    path: &Path,
    type_spec: &str,
    out: &Path,
    max_mib: u64,
    requested_case: Option<i64>,
    database: &Path,
) -> Result<()> {
    if max_mib == 0 || max_mib > 4096 {
        anyhow::bail!("--max-mib must be between 1 and 4096")
    }
    let types = parse_scan_types(type_spec)?;
    let primary_type = types[0];
    let path = &fs::canonicalize(path).context("open scan source")?;
    output::validate_targets(path, out, database)?;
    let mut db = case_manager::CaseDatabase::open(database)?;
    let case = db.resolve_case(requested_case)?;
    let session = output::session(out, path)?;
    let is_dir_target = path.is_dir();
    if is_dir_target {
        let (results, total_bytes, warnings) =
            collect_directory_media(path, &types, &session, max_mib, out)?;
        let manifest = write_manifest(&session, &results, &warnings)?;
        let persisted = db.persist_scan(
            case.id,
            path,
            total_bytes,
            "",
            primary_type,
            &serde_json::json!({"mode":"directory","types":type_spec,"max_mib":max_mib,"output":session,"warnings":warnings}).to_string(),
            &results,
        )?;
        println!(
            "{}",
            serde_json::to_string_pretty(
                &serde_json::json!({"persistence":persisted,"results":results,"warnings":warnings,"output":session,"manifest":manifest})
            )?
        );
        return Ok(());
    }
    let mut results = Vec::new();
    let image_size = carve_file_into(path, &types, &session, max_mib, None, &mut results)?;
    let manifest = write_manifest(&session, &results, &[])?;
    let image_sha256 = media_validation::sha256_file(path)?;
    let persisted = db.persist_scan(
        case.id,
        path,
        image_size,
        &image_sha256,
        primary_type,
        &serde_json::json!({"types":type_spec,"max_mib":max_mib,"output":session}).to_string(),
        &results,
    )?;
    println!(
        "{}",
        serde_json::to_string_pretty(
            &serde_json::json!({"persistence":persisted,"results":results,"warnings":[],"output":session,"manifest":manifest})
        )?
    );
    Ok(())
}
fn carve_file_into(
    path: &Path,
    types: &[MediaType],
    out: &Path,
    max_mib: u64,
    provenance_override: Option<&str>,
    results: &mut Vec<RecoveredFile>,
) -> Result<u64> {
    let mut image = storage_reader::StorageImage::open(path)?;
    let size = image.info().size;
    for &t in types {
        let candidates =
            recovery_engine::scan_image(&mut image, recovery_engine::scanner_for(t).as_ref())?;
        for c in candidates {
            let remaining = size - c.signature.offset;
            let take = remaining.min(max_mib * 1024 * 1024) as usize;
            let data = read_candidate(&mut image, c.signature.offset, take, t)?;
            if t == MediaType::Mp4
                && data.get(8..12).is_some_and(|brand| {
                    matches!(
                        brand,
                        b"heic" | b"heix" | b"hevc" | b"hevx" | b"mif1" | b"msf1"
                    )
                })
            {
                continue;
            }
            let n = extent(&data, t).unwrap_or(data.len());
            let body = &data[..n];
            let idx = results.len();
            let file = out.join("carved").join(format!(
                "{:06}_offset_{:016x}.{}",
                idx,
                c.signature.offset,
                t.extension()
            ));
            let file = output::write_unique(&file, body)?;
            let v = media_validation::validate_file(&file, t, Duration::from_secs(10))?;
            let provenance = provenance_override
                .map(|p| format!("{p}@0x{:x}", c.signature.offset))
                .unwrap_or_else(|| {
                    format!(
                        "carved_container:{}@0x{:x}",
                        path.display(),
                        c.signature.offset
                    )
                });
            results.push(RecoveredFile {
                path: file,
                source_path: Some(path.to_string_lossy().into_owned()),
                original_path: None,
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
                provenance,
                validation: v,
            });
        }
    }
    Ok(size)
}
fn read_candidate(
    image: &mut storage_reader::StorageImage,
    offset: u64,
    limit: usize,
    kind: MediaType,
) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    while data.len() < limit {
        let length = (limit - data.len()).min(storage_reader::DEFAULT_CHUNK_SIZE);
        let chunk = image.read_at(offset + data.len() as u64, length)?;
        if chunk.is_empty() {
            break;
        }
        data.try_reserve(chunk.len())
            .context("candidate exceeds available memory; reduce --max-mib")?;
        data.extend_from_slice(&chunk);
        // BMFF extent is the sequence of boxes, so it cannot be finalized at an
        // arbitrary read boundary. JPEG/PNG carry explicit end markers.
        if matches!(kind, MediaType::Jpeg | MediaType::Png) {
            if let Some(end) = extent(&data, kind) {
                data.truncate(end);
                break;
            }
        }
    }
    Ok(data)
}
fn write_manifest(out: &Path, results: &[RecoveredFile], warnings: &[String]) -> Result<PathBuf> {
    let body = serde_json::to_vec_pretty(&serde_json::json!({
        "version": 1,
        "source_preserved": true,
        "path_policy": "Known paths recreated below restored/. Carved originals may be unknown. Files are never written back to the source.",
        "results": results,
        "warnings": warnings,
    }))?;
    output::write_unique(&out.join("recovery-manifest.json"), &body)
}

fn collect_directory_media(
    dir: &Path,
    types: &[MediaType],
    out: &Path,
    max_mib: u64,
    excluded_output: &Path,
) -> Result<(Vec<RecoveredFile>, u64, Vec<String>)> {
    anyhow::ensure!(
        dir.is_dir(),
        "source folder does not exist or cannot be read"
    );
    fs::read_dir(dir).context("read source folder")?;
    fs::create_dir_all(out)?;
    let out_canon = fs::canonicalize(excluded_output)?;
    anyhow::ensure!(
        fs::canonicalize(dir)? != out_canon,
        "source and output folders must differ"
    );
    let max_bytes = max_mib * 1024 * 1024;
    let mut results = Vec::new();
    let mut total_bytes = 0u64;
    let mut warnings = Vec::new();
    let walker = walkdir::WalkDir::new(dir)
        .follow_links(false)
        .max_open(32)
        .into_iter()
        .filter_entry(|entry| {
            fs::canonicalize(entry.path())
                .map(|p| !p.starts_with(&out_canon))
                .unwrap_or(true)
        });
    for entry in walker {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                warnings.push(format!("Could not enumerate source: {error}"));
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if file_name.starts_with("$I")
            && path
                .to_string_lossy()
                .to_ascii_lowercase()
                .contains("$recycle.bin")
        {
            continue;
        }
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(error) => {
                warnings.push(format!("Could not inspect {}: {error}", path.display()));
                continue;
            }
        };
        let len = metadata.len();
        if len == 0 {
            continue;
        }
        let recycle_orig = parse_recycle_bin_metadata(path);
        let lower_name = file_name.to_ascii_lowercase();
        let is_container = lower_name.contains("thumbdata")
            || lower_name.contains("thumbcache")
            || matches!(
                path.extension()
                    .and_then(|e| e.to_str())
                    .map(str::to_ascii_lowercase)
                    .as_deref(),
                Some("img" | "dd" | "raw" | "bin")
            );
        // A Recycle Bin payload may have a generic extension; prefer its media
        // signature/original name over container-name heuristics.
        let inferred = infer_or_magic(path).or_else(|| {
            recycle_orig
                .as_deref()
                .and_then(|orig| infer(Path::new(orig)))
        });
        total_bytes = total_bytes.saturating_add(len);
        if is_container && (recycle_orig.is_none() || inferred.is_none()) {
            let prov = format!("carved_container:{}", path.display());
            if let Err(error) =
                carve_file_into(path, types, out, max_mib, Some(&prov), &mut results)
            {
                warnings.push(format!("Could not fully carve {}: {error}", path.display()));
            }
            continue;
        }
        if let Some(t) = inferred {
            if !types.contains(&t) {
                continue;
            }
            if len > max_bytes {
                warnings.push(format!(
                    "Skipped {} ({} bytes exceeds --max-mib {})",
                    path.display(),
                    len,
                    max_mib
                ));
                continue;
            }
            let body = match fs::read(path) {
                Ok(body) => body,
                Err(error) => {
                    warnings.push(format!("Could not read {}: {error}", path.display()));
                    continue;
                }
            };
            let relative = recycle_orig.clone().unwrap_or_else(|| {
                path.strip_prefix(dir)
                    .unwrap_or(path)
                    .to_string_lossy()
                    .into_owned()
            });
            let desired = out.join("restored").join(output::relative_tree(&relative));
            let out_file = output::write_unique(&desired, &body)?;
            let v = media_validation::validate_file(&out_file, t, Duration::from_secs(10))?;
            let provenance = classify_local_provenance(path, recycle_orig.as_deref());
            // Trash locations without metadata are observed paths, not proven
            // pre-deletion locations. Keep them as source_path only.
            let original_path = recycle_orig.or_else(|| {
                provenance
                    .starts_with("filesystem_scan:")
                    .then(|| path.to_string_lossy().into_owned())
            });
            results.push(RecoveredFile {
                path: out_file,
                source_path: Some(path.to_string_lossy().into_owned()),
                original_path,
                source_offset: 0,
                length: body.len() as u64,
                media_type: t,
                status: if v.complete {
                    RecoveryStatus::Complete
                } else if v.structurally_valid {
                    RecoveryStatus::Partial
                } else {
                    RecoveryStatus::SignatureOnly
                },
                confidence: v.confidence,
                sha256: media_validation::sha256(&body),
                provenance,
                validation: v,
            });
        } else {
            let category = classify_local_provenance(path, recycle_orig.as_deref());
            // Metadata sidecars cannot become photos merely because they are in
            // a trash folder. Only scan unknown binary/cache payloads for media.
            if !lower_name.ends_with(".json") && !category.starts_with("filesystem_scan:") {
                let prov = format!("carved_container:{}", path.display());
                if let Err(error) =
                    carve_file_into(path, types, out, max_mib, Some(&prov), &mut results)
                {
                    warnings.push(format!("Could not fully carve {}: {error}", path.display()));
                }
            }
        }
    }
    Ok((results, total_bytes, warnings))
}
fn classify_local_provenance(path: &Path, recycle_original: Option<&str>) -> String {
    if let Some(orig) = recycle_original {
        return format!("windows_recycle_bin:{orig}");
    }
    let display = path.to_string_lossy();
    let lower = display.replace('\\', "/").to_ascii_lowercase();
    let parts: Vec<_> = lower.split('/').collect();
    if parts.contains(&"$recycle.bin") {
        format!("windows_recycle_bin:{display}")
    } else if parts.iter().any(|part| {
        matches!(
            *part,
            "deleted_or_trash" | ".trash" | "trash" | ".globaltrash" | "trashbin" | ".trashbin"
        ) || part.starts_with(".trashed-")
    }) {
        format!("deleted_or_trash:{display}")
    } else if parts.contains(&"lost.dir") {
        format!("orphaned_media:{display}")
    } else if parts.iter().any(|part| {
        matches!(
            *part,
            "thumbnail_cache"
                | ".thumbnails"
                | ".thumbnail"
                | "gallery_disk_cache"
                | ".cache"
                | "cache"
                | "thumb"
                | "thumbsmall"
                | ".thumbs"
        )
    }) {
        format!("thumbnail_cache:{display}")
    } else {
        format!("filesystem_scan:{display}")
    }
}
fn parse_recycle_bin_metadata(r_path: &Path) -> Option<String> {
    // A deleted directory has one $I record beside its $R directory. Children
    // inherit that original folder, rather than losing their path and name.
    for ancestor in r_path.ancestors() {
        let Some(name) = ancestor.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.starts_with("$R") || name.len() < 3 {
            continue;
        }
        let Some(parent) = ancestor.parent() else {
            continue;
        };
        let metadata = parent.join(format!("$I{}", &name[2..]));
        if let Some(mut original) = read_recycle_original(&metadata) {
            let suffix = r_path.strip_prefix(ancestor).ok()?;
            for component in suffix.components() {
                if !original.ends_with(['/', '\\']) {
                    original.push('\\');
                }
                original.push_str(&component.as_os_str().to_string_lossy());
            }
            return Some(original);
        }
    }
    None
}
fn read_recycle_original(i_path: &Path) -> Option<String> {
    use std::io::Read;
    let mut file = fs::File::open(i_path).ok()?;
    if file.metadata().ok()?.len() > 8220 {
        return None;
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    if bytes.len() < 28 {
        return None;
    }
    let version = u64::from_le_bytes(bytes[0..8].try_into().ok()?);
    let utf16_slice = match version {
        1 => bytes.get(24..544)?,
        2 => {
            let char_count = u32::from_le_bytes(bytes[24..28].try_into().ok()?) as usize;
            if char_count == 0 || char_count > 4096 {
                return None;
            }
            let byte_len = char_count.checked_mul(2)?;
            bytes.get(28..28 + byte_len)?
        }
        _ => return None,
    };
    let units: Vec<u16> = utf16_slice
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|&u| u != 0)
        .collect();
    if units.is_empty() {
        None
    } else {
        String::from_utf16(&units).ok()
    }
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
fn infer_or_magic(path: &Path) -> Option<MediaType> {
    if let Some(t) = infer(path) {
        return Some(t);
    }
    use std::io::Read;
    let mut file = fs::File::open(path).ok()?;
    let mut header = [0u8; 16];
    let n = file.read(&mut header).ok()?;
    let slice = &header[..n];
    if slice.starts_with(&[0xff, 0xd8, 0xff]) {
        Some(MediaType::Jpeg)
    } else if slice.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        Some(MediaType::Png)
    } else if slice.len() >= 12 && &slice[4..8] == b"ftyp" {
        if matches!(&slice[8..12], b"heic" | b"heix" | b"mif1" | b"msf1") {
            Some(MediaType::Heic)
        } else {
            Some(MediaType::Mp4)
        }
    } else {
        None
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
        rows.push(serde_json::json!({"path":e.path(),"sha256":media_validation::sha256(&data),"validation":media_validation::validate_file(e.path(),t,Duration::from_secs(10))?}))
    }
    println!("{}", serde_json::to_string_pretty(&rows)?);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn recycle_record(path: &Path, original: &str) {
        let units: Vec<u16> = original.encode_utf16().chain([0]).collect();
        let mut bytes = vec![0; 28];
        bytes[0..8].copy_from_slice(&2u64.to_le_bytes());
        bytes[24..28].copy_from_slice(&(units.len() as u32).to_le_bytes());
        for unit in units {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        fs::write(path, bytes).unwrap();
    }
    #[test]
    fn restores_deleted_folder_children_and_duplicate_contents_without_overwrite() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("$Recycle.Bin");
        let deleted = source.join("$Rfolder");
        fs::create_dir_all(deleted.join("Nested")).unwrap();
        recycle_record(&source.join("$Ifolder"), r"C:\Photos from 2024");
        let data = [0xff, 0xd8, 0xff, 0xd9];
        fs::write(deleted.join("one.jpg"), data).unwrap();
        fs::write(deleted.join("Nested/two.jpg"), data).unwrap();
        fs::write(deleted.join("one.jpg.json"), b"{\"title\":\"one.jpg\"}").unwrap();
        let root = temp.path().join("output");
        let first = output::session(&root, &source).unwrap();
        let (files, _, warnings) =
            collect_directory_media(&source, &[MediaType::Jpeg], &first, 1, &root).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].sha256, files[1].sha256);
        assert!(first.join("restored/C/Photos from 2024/one.jpg").is_file());
        assert!(
            first
                .join("restored/C/Photos from 2024/Nested/two.jpg")
                .is_file()
        );
        assert!(files.iter().all(|f| {
            f.original_path
                .as_deref()
                .unwrap()
                .starts_with(r"C:\Photos from 2024")
        }));
        let second = output::session(&root, &source).unwrap();
        let (again, _, _) =
            collect_directory_media(&source, &[MediaType::Jpeg], &second, 1, &root).unwrap();
        assert_eq!(again.len(), 2);
        for file in files {
            assert_eq!(fs::read(file.path).unwrap(), data);
        }
        assert_eq!(fs::read(deleted.join("one.jpg")).unwrap(), data);
    }
    #[test]
    fn reports_skipped_large_media_and_excludes_prior_outputs() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        fs::create_dir(&source).unwrap();
        fs::File::create(source.join("large.jpg"))
            .unwrap()
            .set_len(2 * 1024 * 1024)
            .unwrap();
        let root = source.join("outputs");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("old.jpg"), [0xff, 0xd8, 0xff, 0xd9]).unwrap();
        let run = temp.path().join("run");
        let (files, _, warnings) =
            collect_directory_media(&source, &[MediaType::Jpeg], &run, 1, &root).unwrap();
        assert!(files.is_empty());
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("exceeds --max-mib"));
    }
    #[test]
    fn rejects_truncated_recycle_metadata_and_supports_v1() {
        let temp = tempfile::tempdir().unwrap();
        let record = temp.path().join("record");
        recycle_record(&record, r"D:\Photos\a.jpg");
        let mut bytes = fs::read(&record).unwrap();
        bytes.pop();
        fs::write(&record, bytes).unwrap();
        assert!(read_recycle_original(&record).is_none());
        let mut bytes = vec![0; 544];
        bytes[0] = 1;
        for (i, unit) in r"D:\Photos\a.jpg".encode_utf16().enumerate() {
            bytes[24 + i * 2..26 + i * 2].copy_from_slice(&unit.to_le_bytes());
        }
        fs::write(&record, bytes).unwrap();
        assert_eq!(
            read_recycle_original(&record).as_deref(),
            Some(r"D:\Photos\a.jpg")
        );
    }
    #[test]
    fn reads_candidates_from_large_images_without_exceeding_reader_bound() {
        use std::io::Write;
        let mut temp = tempfile::NamedTempFile::new().unwrap();
        temp.write_all(&[0xff, 0xd8, 0xff, 0xd9]).unwrap();
        temp.as_file().set_len(70 * 1024 * 1024).unwrap();
        let mut image = storage_reader::StorageImage::open(temp.path()).unwrap();
        let data = read_candidate(&mut image, 0, 70 * 1024 * 1024, MediaType::Jpeg).unwrap();
        assert_eq!(data, [0xff, 0xd8, 0xff, 0xd9]);
    }
    #[test]
    fn keeps_candidates_beyond_the_old_150_limit_without_inventing_paths() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("thumbdata.bin");
        fs::write(&source, [0xff, 0xd8, 0xff, 0xd9].repeat(151)).unwrap();
        let out = temp.path().join("out");
        let mut results = Vec::new();
        carve_file_into(&source, &[MediaType::Jpeg], &out, 1, None, &mut results).unwrap();
        assert_eq!(results.len(), 151);
        assert_eq!(results.last().unwrap().source_offset, 600);
        assert!(results.iter().all(|r| r.original_path.is_none() && r.provenance.starts_with("carved_container:")));
    }
    #[test]
    fn carves_all_images_in_containers_that_start_with_an_image_header() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        fs::create_dir(&source).unwrap();
        fs::write(
            source.join(".thumbdata4"),
            [0xff, 0xd8, 0xff, 0xd9].repeat(2),
        )
        .unwrap();
        let out = temp.path().join("out");
        let (files, _, warnings) =
            collect_directory_media(&source, &[MediaType::Jpeg], &out, 1, &out).unwrap();
        assert!(warnings.is_empty());
        assert_eq!(files.len(), 2);
        assert_eq!(files[1].source_offset, 4);
        assert!(files.iter().all(|f| f.original_path.is_none()));
    }
    #[test]
    fn local_cache_and_pending_names_do_not_prove_deletion() {
        assert!(
            classify_local_provenance(Path::new("C:/Photos/.pending-123.jpg"), None)
                .starts_with("filesystem_scan:")
        );
        assert!(
            classify_local_provenance(Path::new("C:/trash-project/photo.jpg"), None)
                .starts_with("filesystem_scan:")
        );
        assert!(
            classify_local_provenance(Path::new("C:/LOST.DIR/photo.jpg"), None)
                .starts_with("orphaned_media:")
        );
    }
    #[test]
    fn parses_windows_recycle_bin_v2_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let r_file = dir.path().join("$R123456.jpg");
        let i_file = dir.path().join("$I123456.jpg");
        fs::write(&r_file, [0xff, 0xd8, 0xff, 0xd9]).unwrap();
        let orig = r"C:\Users\Examiner\Pictures\deleted_photo.jpg";
        let mut units: Vec<u16> = orig.encode_utf16().collect();
        units.push(0);
        let mut header = Vec::new();
        header.extend_from_slice(&2u64.to_le_bytes());
        header.extend_from_slice(&1024u64.to_le_bytes());
        header.extend_from_slice(&0u64.to_le_bytes());
        header.extend_from_slice(&(units.len() as u32).to_le_bytes());
        for u in units {
            header.extend_from_slice(&u.to_le_bytes());
        }
        fs::write(&i_file, header).unwrap();
        assert_eq!(parse_recycle_bin_metadata(&r_file).as_deref(), Some(orig));
    }
    #[test]
    fn parses_all_and_single_scan_types() {
        assert_eq!(parse_scan_types("all").unwrap().len(), 4);
        assert_eq!(parse_scan_types("jpeg").unwrap(), vec![MediaType::Jpeg]);
    }
}
