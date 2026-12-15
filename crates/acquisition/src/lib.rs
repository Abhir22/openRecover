use device_manager::{AdbRunner, DeviceCapabilities, DeviceInfo, SystemAdb};
use openrecover_core::{OpenRecoverError, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const MEDIA_ROOTS: [&str; 25] = [
    "/storage/emulated/0/.Trash",
    "/storage/emulated/0/DCIM/.Trash",
    "/storage/emulated/0/Pictures/.Trash",
    "/storage/emulated/0/Movies/.Trash",
    "/storage/emulated/0/DCIM/.globalTrash",
    "/storage/emulated/0/MIUI/Gallery/cloud/.trashBin",
    "/storage/emulated/0/Android/data/com.miui.gallery/files/trashBin",
    "/storage/emulated/0/Android/data/com.miui.cleaner/cache/.thumbnail",
    "/storage/emulated/0/Android/data/com.mi.android.globalFileexplorer/cache/image_manager_disk_cache",
    "/storage/emulated/0/Android/data/com.mi.android.globalFileexplorer/files/.uriTemp",
    "/storage/emulated/0/Pictures/.Gallery2/trash",
    "/storage/emulated/0/LOST.DIR",
    "/storage/emulated/0/DCIM/.thumbnails",
    "/storage/emulated/0/Pictures/.thumbnails",
    "/storage/emulated/0/Movies/.thumbnails",
    "/storage/emulated/0/Android/data/com.miui.gallery/files/gallery_disk_cache",
    "/storage/emulated/0/Android/data/com.miui.gallery/cache/localThumbnailFile",
    "/storage/emulated/0/Android/data/com.miui.gallery/cache/searchCache",
    "/storage/emulated/0/Android/data/com.gallery.player/cache/MIUI/Video/thumb",
    "/storage/emulated/0/Android/data/com.gallery.player/cache/MIUI/Video/thumbsmall",
    "/storage/emulated/0/MIUI/Gallery/cloud/.cache",
    "/storage/emulated/0/MIUI/Gallery/cloud/.microthumbnailFile",
    "/storage/emulated/0/Android/media/com.whatsapp/WhatsApp/.Thumbs",
    "/storage/emulated/0/Android/media/com.whatsapp/WhatsApp/.Shared",
    "/storage/emulated/0/Android/data/org.telegram.messenger/cache",
];
fn default_category() -> String {
    "shared_media".into()
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcquiredFile {
    pub source_path: String,
    pub local_path: PathBuf,
    pub size_bytes: u64,
    pub sha256: String,
    pub acquired_utc: String,
    pub source_timestamp: Option<String>,
    #[serde(default = "default_category")]
    pub category: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcquisitionFailure {
    pub source_path: Option<String>,
    pub operation: String,
    pub error: String,
}
#[derive(Debug, Clone)]
pub struct MediaCandidate {
    pub source_path: String,
    pub category: String,
}
#[derive(Debug, Default)]
pub struct MediaListing {
    pub files: Vec<MediaCandidate>,
    pub failed_operations: Vec<AcquisitionFailure>,
    pub notes: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcquisitionReport {
    pub acquisition_id: String,
    pub method: String,
    pub device: DeviceInfo,
    pub destination: PathBuf,
    pub source_preserved: bool,
    pub started_utc: String,
    pub completed_utc: String,
    pub collected_files: Vec<AcquiredFile>,
    pub failed_operations: Vec<AcquisitionFailure>,
    pub skipped_operations: Vec<String>,
    pub notes: Vec<String>,
}
pub trait AcquisitionProvider {
    fn identify_device(&self) -> Result<DeviceInfo>;
    fn inspect_capabilities(&self) -> Result<DeviceCapabilities>;
    fn acquire(&self, destination: &Path) -> Result<AcquisitionReport>;
}
pub trait AdbLogicalClient {
    fn device(&self, serial: &str) -> Result<DeviceInfo>;
    fn list_media(&self, serial: &str) -> Result<Vec<String>>;
    fn list_media_details(&self, serial: &str) -> Result<MediaListing> {
        Ok(MediaListing {
            files: self
                .list_media(serial)?
                .into_iter()
                .map(|source_path| MediaCandidate {
                    category: classify_phone_path(&source_path).into(),
                    source_path,
                })
                .collect(),
            ..Default::default()
        })
    }
    fn pull(&self, serial: &str, remote: &str, local: &Path) -> Result<()>;
}
impl AdbLogicalClient for SystemAdb {
    fn device(&self, serial: &str) -> Result<DeviceInfo> {
        device_manager::inspect(self)?
            .into_iter()
            .find(|d| d.device_id == serial)
            .ok_or_else(|| {
                OpenRecoverError::InvalidInput(format!("ADB device not found: {serial}"))
            })
    }
    fn list_media(&self, serial: &str) -> Result<Vec<String>> {
        Ok(self
            .list_media_details(serial)?
            .files
            .into_iter()
            .map(|file| file.source_path)
            .collect())
    }
    fn list_media_details(&self, serial: &str) -> Result<MediaListing> {
        let mut roots: Vec<String> = MEDIA_ROOTS.iter().map(|s| (*s).to_owned()).collect();
        let mut volumes = vec!["/storage/emulated/0".to_owned()];
        if let Ok(device) = self.device(serial) {
            for volume in &device.storage {
                if !volume.path.contains("/emulated") && !volume.path.ends_with("/self") {
                    volumes.push(volume.path.clone());
                    for sub in [
                        "LOST.DIR",
                        ".Trash",
                        "DCIM/.Trash",
                        "DCIM/.thumbnails",
                        "Pictures/.Trash",
                        "Pictures/.thumbnails",
                    ] {
                        roots.push(format!("{}/{sub}", volume.path.trim_end_matches('/')));
                    }
                }
            }
        }
        Ok(list_recovery_media(self, serial, &roots, &volumes))
    }
    fn pull(&self, serial: &str, remote: &str, local: &Path) -> Result<()> {
        SystemAdb::pull(self, serial, remote, local)
    }
}

const QUERY_STATUS: &str = "__OPENRECOVER_QUERY_STATUS__";
const FIND_STATUS: &str = "__OPENRECOVER_FIND_STATUS__";

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn parse_media_store(output: &str) -> Result<(HashSet<String>, Vec<String>)> {
    let (rows, status) = output.rsplit_once(QUERY_STATUS).ok_or_else(|| {
        OpenRecoverError::ExternalTool("MediaStore output was incomplete or truncated".into())
    })?;
    if status.trim() != "0" {
        return Err(OpenRecoverError::ExternalTool(
            "MediaStore query failed; thumbnail deletion status is unknown".into(),
        ));
    }
    let mut active = HashSet::new();
    let mut trashed = Vec::new();
    let mut recognized = false;
    for line in rows.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if line == "No result found." {
            recognized = true;
            continue;
        }
        let parsed = line
            .strip_prefix("Row: ")
            .and_then(|row| row.split_once("_id="))
            .and_then(|(_, row)| row.split_once(", _data="))
            .and_then(|(id, row)| {
                row.rsplit_once(", is_trashed=")
                    .map(|(path, trashed)| (id.trim(), path, trashed.trim()))
            });
        let Some((id, path, state)) = parsed else {
            return Err(OpenRecoverError::ExternalTool(
                "MediaStore returned an error or an unsupported response; thumbnail deletion status is unknown".into(),
            ));
        };
        if id.is_empty()
            || !id.bytes().all(|byte| byte.is_ascii_digit())
            || !matches!(state, "0" | "1")
        {
            return Err(OpenRecoverError::ExternalTool(
                "MediaStore returned incomplete media metadata".into(),
            ));
        }
        recognized = true;
        if state == "1" {
            if path.starts_with('/') && is_supported_media_category(path, "deleted_or_trash") {
                trashed.push(path.to_owned());
            }
        } else {
            active.insert(id.to_owned());
        }
    }
    if !recognized {
        return Err(OpenRecoverError::ExternalTool(
            "MediaStore returned no usable status; thumbnail deletion status is unknown".into(),
        ));
    }
    Ok((active, trashed))
}

fn recovery_find_command(root: &str, named_only: bool) -> String {
    let quoted = shell_quote(root);
    let directory = shell_quote(&format!("{}/", root.trim_end_matches('/')));
    let filter = if named_only {
        "\\( -name '.trashed-*' -o -name '.thumbdata*' -o -name '.thumbcache*' \\) "
    } else {
        ""
    };
    // NUL records preserve spaces and newlines in source names. The status record
    // detects remote permission errors and the runner's bounded output truncation.
    format!(
        "if [ -d {quoted} ]; then find {directory} {filter}-type f -print0 2>/dev/null; printf '\\0{FIND_STATUS}%s\\0' \"$?\"; else printf '\\0{FIND_STATUS}0\\0'; fi"
    )
}

fn media_store_query(collection: &str, include_trashed: bool) -> String {
    // MediaStore excludes trash by default. Modern content shells support escaped
    // colons in typed extras; older versions need the read-only default fallback.
    let extra = if include_trashed {
        " --extra 'android\\:query-arg-match-trashed:i:1'"
    } else {
        ""
    };
    format!(
        "content query --uri content://media/external/{collection}/media --projection _id:_data:is_trashed{extra} 2>&1; printf '\\n{QUERY_STATUS}%s\\n' \"$?\""
    )
}

fn list_recovery_media(
    runner: &impl AdbRunner,
    serial: &str,
    roots: &[String],
    volumes: &[String],
) -> MediaListing {
    let mut listing = MediaListing::default();
    let mut active_ids = HashSet::new();
    let mut media_store_complete = true;
    let mut candidates = BTreeMap::new();
    for collection in ["images", "video"] {
        let query = |include_trashed| {
            runner
                .run(&[
                    "-s",
                    serial,
                    "shell",
                    &media_store_query(collection, include_trashed),
                ])
                .and_then(|output| parse_media_store(&output))
        };
        let result = query(true).or_else(|initial_error| {
            let fallback = query(false);
            if fallback.is_ok() {
                listing.failed_operations.push(AcquisitionFailure {
                    source_path: Some(format!("content://media/external/{collection}/media")),
                    operation: "mediastore_trash_query".into(),
                    error: initial_error.to_string(),
                });
                listing.notes.push(format!("The {collection} MediaStore query could not explicitly include trash. Active-media filtering used the compatible query; trash discovery relies on accessible filesystem locations."));
            }
            fallback
        });
        match result {
            Ok((active, trashed)) => {
                active_ids.extend(active);
                for source_path in trashed {
                    candidates.insert(source_path, "deleted_or_trash".to_owned());
                }
            }
            Err(error) => {
                media_store_complete = false;
                listing.failed_operations.push(AcquisitionFailure {
                    source_path: Some(format!("content://media/external/{collection}/media")),
                    operation: "mediastore_query".into(),
                    error: error.to_string(),
                });
            }
        }
    }
    for (root, named_only) in roots
        .iter()
        .map(|root| (root, false))
        .chain(volumes.iter().map(|root| (root, true)))
    {
        let command = recovery_find_command(root, named_only);
        match runner.run(&["-s", serial, "shell", &command]) {
            Ok(output) => {
                let mut complete = false;
                for record in output.split_inclusive('\0') {
                    // Ignore an incomplete final path after output truncation.
                    let Some(path) = record.strip_suffix('\0') else {
                        continue;
                    };
                    if let Some(status) = path.strip_prefix(FIND_STATUS) {
                        complete = status == "0";
                        continue;
                    }
                    if !path.starts_with('/') || !is_supported_media(path) {
                        continue;
                    }
                    let path = path.replace("//", "/");
                    if media_store_complete && is_active_mediastore_thumbnail(&path, &active_ids) {
                        continue;
                    }
                    let category = classify_phone_path(&path).to_owned();
                    candidates.entry(path).or_insert(category);
                }
                if !complete {
                    listing.failed_operations.push(AcquisitionFailure {
                        source_path: Some(root.clone()),
                        operation: "list_media".into(),
                        error: "Directory enumeration was incomplete (access denied, remote error, or output limit); accessible results were retained".into(),
                    });
                }
            }
            Err(error) => listing.failed_operations.push(AcquisitionFailure {
                source_path: Some(root.clone()),
                operation: "list_media".into(),
                error: error.to_string(),
            }),
        }
    }
    listing.files = candidates
        .into_iter()
        .map(|(source_path, category)| MediaCandidate {
            source_path,
            category,
        })
        .collect();
    listing
        .files
        .sort_by_key(|file| match file.category.as_str() {
            "deleted_or_trash" => 0u8,
            "orphaned_media" => 1u8,
            "thumbdata_container" => 2u8,
            "thumbnail_cache" => 3u8,
            _ => 4u8,
        });
    listing.notes.push("No file-count, file-size, or depth cutoff is applied to recovery locations. ADB timeouts and incomplete listings are reported; absent or inaccessible roots may be unavailable.".into());
    listing.notes.push("Cached thumbnails and LOST.DIR files do not prove that an original was deleted. Files in active gallery folders are considered only when MediaStore marks them trashed or their names identify trash/cache artifacts.".into());
    if !media_store_complete {
        listing.notes.push("MediaStore could not be fully read. Cached thumbnails are retained with unknown deletion status, and active-gallery thumbnail filtering was unavailable.".into());
    }
    listing
}

pub struct AdbLogicalProvider<C> {
    client: C,
    serial: String,
    explicit_authorization: bool,
}
impl<C> AdbLogicalProvider<C> {
    pub fn new(client: C, serial: impl Into<String>, explicit_authorization: bool) -> Self {
        Self {
            client,
            serial: serial.into(),
            explicit_authorization,
        }
    }
}
impl<C: AdbLogicalClient> AcquisitionProvider for AdbLogicalProvider<C> {
    fn identify_device(&self) -> Result<DeviceInfo> {
        self.client.device(&self.serial)
    }
    fn inspect_capabilities(&self) -> Result<DeviceCapabilities> {
        Ok(self.identify_device()?.capabilities)
    }
    fn acquire(&self, destination: &Path) -> Result<AcquisitionReport> {
        if !self.explicit_authorization {
            return Err(OpenRecoverError::InvalidInput(
                "explicit acquisition authorization is required".into(),
            ));
        }
        let device = self.identify_device()?;
        if !device.adb_authorized || !device.capabilities.logical_acquisition {
            return Err(OpenRecoverError::InvalidInput(
                "device is not authorized for logical acquisition".into(),
            ));
        }
        let started_utc = now_utc();
        let listing = self.client.list_media_details(&self.serial)?;
        let destination = reserve_acquisition_destination(destination)?;
        let mut collected = Vec::new();
        let mut failed = listing.failed_operations;
        for candidate in &listing.files {
            let remote = &candidate.source_path;
            let category = &candidate.category;
            let local = match reserve_media_path(&destination.join("files"), remote) {
                Ok(local) => local,
                Err(error) => {
                    failed.push(AcquisitionFailure {
                        source_path: Some(remote.clone()),
                        operation: "create_local_path".into(),
                        error: error.to_string(),
                    });
                    continue;
                }
            };
            match self.client.pull(&self.serial, remote, &local) {
                Ok(()) => match fs::metadata(&local)
                    .map_err(OpenRecoverError::from)
                    .and_then(|m| {
                        if !m.is_file() {
                            return Err(OpenRecoverError::InvalidInput(
                                "pulled path is not a regular file".into(),
                            ));
                        }
                        let sha = media_validation::sha256_file(&local)?;
                        Ok((m.len(), sha))
                    }) {
                    Ok((size_bytes, sha256)) => collected.push(AcquiredFile {
                        source_path: remote.clone(),
                        local_path: local.clone(),
                        size_bytes,
                        sha256,
                        acquired_utc: now_utc(),
                        source_timestamp: None,
                        category: category.clone(),
                    }),
                    Err(error) => failed.push(AcquisitionFailure {
                        source_path: Some(remote.clone()),
                        operation: "post_pull_hash".into(),
                        error: error.to_string(),
                    }),
                },
                Err(error) => failed.push(AcquisitionFailure {
                    source_path: Some(remote.clone()),
                    operation: "adb_pull".into(),
                    error: error.to_string(),
                }),
            }
        }
        let report = AcquisitionReport {
            acquisition_id: format!(
                "adb-{}-{}",
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos(),
                std::process::id()
            ),
            method: "adb_logical_shared_media".into(),
            device,
            destination: destination.clone(),
            source_preserved: true,
            started_utc,
            completed_utc: now_utc(),
            collected_files: collected,
            failed_operations: failed,
            skipped_operations: vec![
                "app-private data: inaccessible without app-supported export or existing root"
                    .into(),
                "raw internal storage: not exposed by authorized ADB".into(),
            ],
            notes: listing.notes,
        };
        let report_path = destination.join("acquisition.json");
        let mut report_file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&report_path)?;
        report_file.write_all(
            &serde_json::to_vec_pretty(&report)
                .map_err(|e| OpenRecoverError::InvalidInput(e.to_string()))?,
        )?;
        Ok(report)
    }
}

fn reserve_acquisition_destination(destination: &Path) -> Result<PathBuf> {
    fs::create_dir_all(destination)?;
    if !destination.join("acquisition.json").exists() && !destination.join("recovered").exists() {
        match fs::create_dir(destination.join("files")) {
            Ok(()) => return Ok(destination.canonicalize()?),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
    }
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    for counter in 0u64.. {
        let run = destination.join(format!("acquisition-{timestamp}-{counter}"));
        match fs::create_dir(&run) {
            Ok(()) => {
                fs::create_dir(run.join("files"))?;
                return Ok(run.canonicalize()?);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        }
    }
    unreachable!("acquisition destination counter exhausted")
}

pub fn classify_phone_path(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase().replace('\\', "/");
    let name = Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if name.starts_with(".thumbdata")
        || name.starts_with("thumbdata")
        || name.starts_with(".thumbcache")
        || name.starts_with("thumbcache")
        || name.starts_with(".microthumbnail")
    {
        "thumbdata_container"
    } else if name.starts_with(".trashed-")
        || lower.contains("/.trash/")
        || lower.contains("/.globaltrash/")
        || lower.contains("/.trashbin/")
        || lower.contains("/trashbin/")
        || lower.contains("/trash/")
    {
        "deleted_or_trash"
    } else if lower.contains("/lost.dir/") {
        "orphaned_media"
    } else if lower.contains("/.thumbnail/")
        || lower.contains("/.thumbnails/")
        || lower.contains("/image_manager_disk_cache/")
        || lower.contains("/.uritemp/")
        || lower.contains("/localthumbnailfile/")
        || lower.contains("/searchcache/")
        || lower.contains("/video/thumb/")
        || lower.contains("/video/thumbsmall/")
        || lower.contains("/whatsapp/.thumbs/")
        || lower.contains("/whatsapp/.shared/")
        || lower.contains("/org.telegram.messenger/cache/")
        || lower.contains("/gallery_disk_cache/")
        || lower.contains("/.cache/")
        || lower.contains("/.microthumbnailfile/")
    {
        "thumbnail_cache"
    } else {
        "shared_media"
    }
}
fn is_active_mediastore_thumbnail(path: &str, active_ids: &HashSet<String>) -> bool {
    if active_ids.is_empty() {
        return false;
    }
    let lower = path.to_ascii_lowercase().replace('\\', "/");
    if !lower.contains("/.thumbnails/") {
        return false;
    }
    let Some(stem) = Path::new(path).file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    !stem.is_empty() && stem.chars().all(|c| c.is_ascii_digit()) && active_ids.contains(stem)
}
fn is_supported_media(path: &str) -> bool {
    is_supported_media_category(path, classify_phone_path(path))
}
fn is_supported_media_category(path: &str, category: &str) -> bool {
    let name = Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if name.is_empty() || name == ".nomedia" || name == ".database_uuid" {
        return false;
    }
    let ext = Path::new(&name)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if matches!(
        ext.as_deref(),
        Some(
            "nomedia"
                | "json"
                | "xml"
                | "txt"
                | "log"
                | "ck"
                | "idx"
                | "journal"
                | "db-wal"
                | "db-shm"
        )
    ) {
        return false;
    }
    if matches!(
        category,
        "thumbdata_container" | "deleted_or_trash" | "thumbnail_cache" | "orphaned_media"
    ) {
        return true;
    }
    matches!(
        ext.as_deref(),
        Some("jpg" | "jpeg" | "png" | "heic" | "heif" | "mp4" | "mov" | "3gp" | "webp")
    )
}
fn encode_path_component(name: &str) -> String {
    let base = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || matches!(
            base.strip_prefix("COM"),
            Some("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
        )
        || matches!(
            base.strip_prefix("LPT"),
            Some("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
        );
    let mut encoded = String::new();
    for (index, character) in name.char_indices() {
        if character.is_control()
            || matches!(
                character,
                '%' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*'
            )
            || (matches!(character, '.' | ' ') && index + character.len_utf8() == name.len())
            || (reserved && index == 0)
            || matches!(name, "." | "..")
        {
            let mut bytes = [0u8; 4];
            for byte in character.encode_utf8(&mut bytes).bytes() {
                encoded.push_str(&format!("%{byte:02X}"));
            }
        } else {
            encoded.push(character);
        }
    }
    encoded
}

fn reserve_media_path(files_root: &Path, remote: &str) -> Result<PathBuf> {
    if !remote.starts_with('/') {
        return Err(OpenRecoverError::InvalidInput(
            "remote media path must be absolute".into(),
        ));
    }
    let mut local = files_root.to_path_buf();
    for part in remote.split('/').filter(|part| !part.is_empty()) {
        local.push(encode_path_component(part));
    }
    if local == files_root {
        return Err(OpenRecoverError::InvalidInput(
            "remote media path has no filename".into(),
        ));
    }
    let parent = local
        .parent()
        .ok_or_else(|| OpenRecoverError::InvalidInput("invalid local media path".into()))?;
    fs::create_dir_all(parent)?;
    let stem = local
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("media");
    let extension = local.extension().and_then(|extension| extension.to_str());
    for counter in 0u64.. {
        let candidate = if counter == 0 {
            local.clone()
        } else {
            let suffix = extension
                .map(|extension| format!(".{extension}"))
                .unwrap_or_default();
            parent.join(format!("{stem}__{counter}{suffix}"))
        };
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(_) => return Ok(candidate),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        }
    }
    unreachable!("media path collision counter exhausted")
}
fn now_utc() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}
pub struct ExternalAdapter {
    pub executable: PathBuf,
    pub name: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use device_manager::DeviceConnectionStatus;
    struct MockClient {
        authorized: bool,
    }
    impl AdbLogicalClient for MockClient {
        fn device(&self, serial: &str) -> Result<DeviceInfo> {
            Ok(DeviceInfo {
                device_id: serial.into(),
                manufacturer: Some("Example".into()),
                model: Some("Mock".into()),
                codename: Some("mock".into()),
                android_version: Some("14".into()),
                api_level: Some(34),
                build_fingerprint: Some("mock/fingerprint".into()),
                security_patch_level: Some("2026-10-01".into()),
                architectures: vec!["arm64-v8a".into()],
                usb_state: Some("adb".into()),
                adb_authorized: self.authorized,
                connection_status: if self.authorized {
                    DeviceConnectionStatus::Device
                } else {
                    DeviceConnectionStatus::Unauthorized
                },
                storage: vec![],
                capabilities: DeviceCapabilities {
                    logical_acquisition: self.authorized,
                    shared_media_access: self.authorized,
                    ..Default::default()
                },
            })
        }
        fn list_media(&self, _: &str) -> Result<Vec<String>> {
            Ok(vec![
                "/sdcard/DCIM/photo.jpg".into(),
                "/sdcard/Movies/video.mp4".into(),
            ])
        }
        fn pull(&self, _: &str, remote: &str, local: &Path) -> Result<()> {
            fs::write(local, remote.as_bytes())?;
            Ok(())
        }
    }
    #[test]
    fn requires_explicit_authorization() {
        let temp = tempfile::tempdir().unwrap();
        let provider = AdbLogicalProvider::new(MockClient { authorized: true }, "mock", false);
        assert!(provider.acquire(temp.path()).is_err())
    }
    #[test]
    fn acquires_and_hashes_mocked_shared_media() {
        let temp = tempfile::tempdir().unwrap();
        let provider = AdbLogicalProvider::new(MockClient { authorized: true }, "mock", true);
        let report = provider.acquire(temp.path()).unwrap();
        assert_eq!(report.collected_files.len(), 2);
        assert!(temp.path().join("acquisition.json").is_file());
        assert!(
            report
                .collected_files
                .iter()
                .all(|file| file.sha256.len() == 64)
        );
        assert!(report.destination.is_absolute());
        assert!(
            report.collected_files[0]
                .local_path
                .ends_with("files/sdcard/DCIM/photo.jpg")
        );
        assert!(
            report.collected_files[1]
                .local_path
                .ends_with("files/sdcard/Movies/video.mp4")
        );
    }

    #[test]
    fn repeated_acquisition_preserves_previous_files_and_report() {
        let temp = tempfile::tempdir().unwrap();
        let provider = AdbLogicalProvider::new(MockClient { authorized: true }, "mock", true);
        let first = provider.acquire(temp.path()).unwrap();
        let first_manifest = fs::read(first.destination.join("acquisition.json")).unwrap();
        fs::create_dir(first.destination.join("recovered")).unwrap();
        let previous_recovery = first.destination.join("recovered/previous.jpg");
        fs::write(&previous_recovery, b"previous recovery").unwrap();
        let second = provider.acquire(temp.path()).unwrap();
        assert_ne!(first.destination, second.destination);
        assert_ne!(first.acquisition_id, second.acquisition_id);
        assert_eq!(
            fs::read(first.destination.join("acquisition.json")).unwrap(),
            first_manifest
        );
        assert_eq!(fs::read(previous_recovery).unwrap(), b"previous recovery");
        assert!(second.destination.join("acquisition.json").is_file());
        for (old, new) in first.collected_files.iter().zip(&second.collected_files) {
            assert_ne!(old.local_path, new.local_path);
            assert_eq!(
                fs::read(&old.local_path).unwrap(),
                old.source_path.as_bytes()
            );
        }
    }

    #[test]
    fn cache_pending_and_orphan_paths_do_not_claim_deletion() {
        for path in [
            "/storage/emulated/0/Pictures/.thumbnails/17.jpg",
            "/storage/emulated/0/Android/data/com.miui.cleaner/cache/.thumbnail/image",
            "/storage/emulated/0/Android/data/com.mi.android.globalFileexplorer/cache/image_manager_disk_cache/image",
            "/storage/emulated/0/Android/data/com.mi.android.globalFileexplorer/files/.uriTemp/image.jpg",
        ] {
            assert_eq!(classify_phone_path(path), "thumbnail_cache", "{path}");
        }
        assert_eq!(
            classify_phone_path("/sdcard/DCIM/.pending-123-photo.jpg"),
            "shared_media"
        );
        assert_eq!(
            classify_phone_path("/sdcard/LOST.DIR/123"),
            "orphaned_media"
        );
        assert!(is_supported_media("/sdcard/LOST.DIR/123"));
        assert_eq!(
            classify_phone_path("/sdcard/DCIM/.trashed-123-photo.jpg"),
            "deleted_or_trash"
        );
        assert_eq!(
            classify_phone_path("/sdcard/.Trash/nested/photo.jpg"),
            "deleted_or_trash"
        );
        assert_eq!(
            classify_phone_path("/sdcard/DCIM/my_deleted_or_trash.jpg"),
            "shared_media"
        );
    }

    struct ListingRunner {
        images: String,
        video: String,
        files: String,
    }
    impl AdbRunner for ListingRunner {
        fn run(&self, args: &[&str]) -> Result<String> {
            let command = args.last().unwrap();
            if command.contains("content://media/external/images/") {
                Ok(self.images.clone())
            } else if command.contains("content://media/external/video/") {
                Ok(self.video.clone())
            } else {
                assert!(command.contains("-print0"));
                assert!(!command.contains("-maxdepth"));
                assert!(!command.contains("-size"));
                assert!(!command.contains(".pending-"));
                Ok(self.files.clone())
            }
        }
    }
    fn listing_runner(paths: &[String]) -> ListingRunner {
        ListingRunner {
            images: format!("No result found.\n{QUERY_STATUS}0\n"),
            video: format!("No result found.\n{QUERY_STATUS}0\n"),
            files: format!("{}\0{FIND_STATUS}0\0", paths.join("\0")),
        }
    }
    fn mock_listing(runner: &ListingRunner) -> MediaListing {
        list_recovery_media(runner, "mock", &["/sdcard/.Trash".into()], &[])
    }

    #[test]
    fn lists_all_candidates_without_a_count_or_depth_cutoff() {
        let mut paths: Vec<_> = (0..300)
            .map(|index| format!("/sdcard/.Trash/a/b/c/d/e/f/{index}.jpg"))
            .collect();
        paths.push("/sdcard/.Trash/name with\nnewline.jpg".into());
        paths.push(paths[0].clone());
        let listing = mock_listing(&listing_runner(&paths));
        assert_eq!(listing.files.len(), 301);
        assert!(listing.failed_operations.is_empty());
        assert!(
            listing
                .files
                .iter()
                .any(|file| file.source_path.contains('\n'))
        );
    }

    #[test]
    fn mediastore_trash_evidence_overrides_normal_path_classification() {
        let mut runner = listing_runner(&["/sdcard/DCIM/.thumbnails/4.jpg".into()]);
        runner.images = format!(
            "Row: 0 _id=4, _data=/sdcard/DCIM/active.jpg, is_trashed=0\nRow: 1 _id=5, _data=/sdcard/DCIM/trash, with comma, is_trashed=1\n{QUERY_STATUS}0\n"
        );
        let listing = mock_listing(&runner);
        assert_eq!(listing.files.len(), 1);
        assert_eq!(
            listing.files[0].source_path,
            "/sdcard/DCIM/trash, with comma"
        );
        assert_eq!(listing.files[0].category, "deleted_or_trash");
        assert!(listing.failed_operations.is_empty());
    }

    #[test]
    fn unavailable_mediastore_keeps_thumbnails_as_unknown_caches() {
        let mut runner = listing_runner(&["/sdcard/DCIM/.thumbnails/4.jpg".into()]);
        runner.images =
            format!("java.lang.SecurityException: Permission denied\n{QUERY_STATUS}0\n");
        let listing = mock_listing(&runner);
        assert_eq!(listing.files.len(), 1);
        assert_eq!(listing.files[0].category, "thumbnail_cache");
        assert_eq!(listing.failed_operations.len(), 1);
        assert!(
            listing
                .notes
                .iter()
                .any(|note| note.contains("unknown deletion status"))
        );
    }

    #[test]
    fn partial_listing_retains_complete_paths_and_reports_incompleteness() {
        let mut runner = listing_runner(&[]);
        runner.files = "/sdcard/.Trash/complete.jpg\0/sdcard/.Trash/truncated.jpg".into();
        let listing = mock_listing(&runner);
        assert_eq!(listing.files.len(), 1);
        assert_eq!(listing.files[0].source_path, "/sdcard/.Trash/complete.jpg");
        assert_eq!(listing.failed_operations.len(), 1);
        runner.files = format!("/sdcard/.Trash/complete.jpg\0{FIND_STATUS}1\0");
        let denied = mock_listing(&runner);
        assert_eq!(denied.files.len(), 1);
        assert_eq!(denied.failed_operations.len(), 1);
    }

    #[test]
    fn truncated_mediastore_is_not_treated_as_complete() {
        assert!(parse_media_store("Row: 0 _id=4, _data=/sdcard/photo.jpg, is_trashed=0").is_err());
        assert!(parse_media_store(&format!("{QUERY_STATUS}0\n")).is_err());
        assert!(parse_media_store(&format!("No result found.\n{QUERY_STATUS}1\n")).is_err());
    }

    #[test]
    fn shell_find_quotes_roots_and_only_targets_named_artifacts_on_full_volumes() {
        let command = recovery_find_command("/storage/a'b c", true);
        assert!(command.contains("'/storage/a'\\''b c'"));
        assert!(command.contains("find '/storage/a'\\''b c/'"));
        assert!(command.contains("-name '.trashed-*'"));
        assert!(command.contains("-name '.thumbcache*'"));
        assert!(!command.contains(".pending"));
    }

    #[test]
    fn older_content_shell_keeps_active_filtering_and_reports_trash_limit() {
        struct LegacyRunner;
        impl AdbRunner for LegacyRunner {
            fn run(&self, args: &[&str]) -> Result<String> {
                let command = args.last().unwrap();
                if command.contains("content query") {
                    if command.contains("--extra") {
                        assert!(command.contains("'android\\:query-arg-match-trashed:i:1'"));
                        Ok(format!(
                            "[ERROR] Unsupported argument: --extra\n{QUERY_STATUS}0\n"
                        ))
                    } else {
                        Ok(format!(
                            "Row: 0 _id=4, _data=/sdcard/DCIM/live.jpg, is_trashed=0\n{QUERY_STATUS}0\n"
                        ))
                    }
                } else {
                    Ok(format!(
                        "/sdcard/DCIM/.thumbnails/4.jpg\0/sdcard/.Trash/deleted.jpg\0{FIND_STATUS}0\0"
                    ))
                }
            }
        }
        let listing = list_recovery_media(&LegacyRunner, "mock", &["/sdcard/.Trash".into()], &[]);
        assert_eq!(listing.files.len(), 1);
        assert_eq!(listing.files[0].category, "deleted_or_trash");
        assert_eq!(listing.failed_operations.len(), 2);
        assert!(
            listing
                .failed_operations
                .iter()
                .all(|failure| failure.operation == "mediastore_trash_query")
        );
    }

    struct DetailedClient;
    impl AdbLogicalClient for DetailedClient {
        fn device(&self, serial: &str) -> Result<DeviceInfo> {
            MockClient { authorized: true }.device(serial)
        }
        fn list_media(&self, _: &str) -> Result<Vec<String>> {
            panic!("provider must use detailed listing evidence")
        }
        fn list_media_details(&self, _: &str) -> Result<MediaListing> {
            Ok(MediaListing {
                files: vec![MediaCandidate {
                    source_path: "/sdcard/DCIM/photo.jpg".into(),
                    category: "deleted_or_trash".into(),
                }],
                failed_operations: vec![AcquisitionFailure {
                    source_path: None,
                    operation: "list_media".into(),
                    error: "mock inaccessible directory".into(),
                }],
                notes: vec!["mock partial listing".into()],
            })
        }
        fn pull(&self, serial: &str, remote: &str, local: &Path) -> Result<()> {
            MockClient { authorized: true }.pull(serial, remote, local)
        }
    }
    #[test]
    fn provider_persists_listing_category_and_failures() {
        let temp = tempfile::tempdir().unwrap();
        let report = AdbLogicalProvider::new(DetailedClient, "mock", true)
            .acquire(temp.path())
            .unwrap();
        assert_eq!(report.collected_files[0].category, "deleted_or_trash");
        assert_eq!(report.failed_operations.len(), 1);
        assert_eq!(report.notes, ["mock partial listing"]);
    }

    #[test]
    fn media_paths_preserve_hierarchy_encode_unsafe_names_and_avoid_collisions() {
        let temp = tempfile::tempdir().unwrap();
        let files = temp.path().join("files");
        fs::create_dir(&files).unwrap();
        let original =
            reserve_media_path(&files, "/storage/emulated/0/DCIM/Trip/photo.jpg").unwrap();
        assert!(original.ends_with("storage/emulated/0/DCIM/Trip/photo.jpg"));
        fs::write(&original, b"original").unwrap();
        let duplicate =
            reserve_media_path(&files, "/storage/emulated/0/DCIM/Trip/photo.jpg").unwrap();
        assert_ne!(original, duplicate);
        assert!(duplicate.ends_with("photo__1.jpg"));
        assert_eq!(fs::read(original).unwrap(), b"original");

        let unsafe_path = reserve_media_path(&files, "/sdcard/../CON/a:b?.jpg").unwrap();
        assert!(unsafe_path.ends_with("sdcard/%2E%2E/%43ON/a%3Ab%3F.jpg"));
        assert!(unsafe_path.starts_with(&files));
        let literal_encoded = reserve_media_path(&files, "/sdcard/../CON/a%3Ab%3F.jpg").unwrap();
        assert_ne!(unsafe_path, literal_encoded);
        assert!(reserve_media_path(&files, "../outside.jpg").is_err());
        assert!(reserve_media_path(&files, "/").is_err());
    }

    #[test]
    fn empty_acquisition_still_creates_canonical_files_directory() {
        struct EmptyClient;
        impl AdbLogicalClient for EmptyClient {
            fn device(&self, serial: &str) -> Result<DeviceInfo> {
                MockClient { authorized: true }.device(serial)
            }
            fn list_media(&self, _: &str) -> Result<Vec<String>> {
                Ok(vec![])
            }
            fn pull(&self, _: &str, _: &str, _: &Path) -> Result<()> {
                panic!("empty acquisition must not pull files")
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let report = AdbLogicalProvider::new(EmptyClient, "mock", true)
            .acquire(temp.path())
            .unwrap();
        assert!(report.destination.is_absolute());
        assert!(report.destination.join("files").is_dir());
        assert!(report.collected_files.is_empty());
    }

    #[test]
    fn manifest_write_failure_is_reported_without_overwriting_existing_content() {
        struct ManifestCollisionClient;
        impl AdbLogicalClient for ManifestCollisionClient {
            fn device(&self, serial: &str) -> Result<DeviceInfo> {
                MockClient { authorized: true }.device(serial)
            }
            fn list_media(&self, _: &str) -> Result<Vec<String>> {
                Ok(vec!["/sdcard/.Trash/photo.jpg".into()])
            }
            fn pull(&self, serial: &str, remote: &str, local: &Path) -> Result<()> {
                MockClient { authorized: true }.pull(serial, remote, local)?;
                let run = local
                    .ancestors()
                    .find(|parent| parent.file_name().is_some_and(|name| name == "files"))
                    .unwrap()
                    .parent()
                    .unwrap();
                fs::write(run.join("acquisition.json"), b"existing manifest")?;
                Ok(())
            }
        }
        let temp = tempfile::tempdir().unwrap();
        assert!(
            AdbLogicalProvider::new(ManifestCollisionClient, "mock", true)
                .acquire(temp.path())
                .is_err()
        );
        assert_eq!(
            fs::read(temp.path().join("acquisition.json")).unwrap(),
            b"existing manifest"
        );
    }
}
