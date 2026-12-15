use openrecover_core::{OpenRecoverError, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashSet, VecDeque},
    path::Path,
};
use storage_reader::StorageImage;

const MAX_DIRECTORY_BYTES: usize = 64 * 1024 * 1024;
const MAX_SCAN_BYTES: usize = 256 * 1024 * 1024;
const MAX_DIRECTORIES: usize = 16_384;
const MAX_DEPTH: u16 = 128;
const MAX_RESULTS: usize = 100_000;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FilesystemKind {
    Fat32,
    Exfat,
    Ext4,
    F2fs,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilesystemProfile {
    pub kind: FilesystemKind,
    pub bytes_per_sector: Option<u32>,
    pub sectors_per_cluster: Option<u32>,
    pub cluster_size: Option<u64>,
    pub cluster_count: Option<u64>,
    pub root_directory_offset: Option<u64>,
    pub support_level: String,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeletedEntry {
    pub filesystem: FilesystemKind,
    pub original_name: Option<String>,
    /// Volume-relative metadata path; '?' marks a lost FAT short-name character.
    #[serde(default)]
    pub original_path: Option<String>,
    #[serde(default)]
    pub is_directory: bool,
    pub original_size: Option<u64>,
    pub directory_entry_offset: u64,
    pub first_data_offset: Option<u64>,
    pub extent_information_available: bool,
    pub metadata_status: String,
}

fn invalid(message: &str) -> OpenRecoverError {
    OpenRecoverError::InvalidInput(message.into())
}
fn le16(d: &[u8], p: usize) -> u16 {
    u16::from_le_bytes(d[p..p + 2].try_into().unwrap())
}
fn le32(d: &[u8], p: usize) -> u32 {
    u32::from_le_bytes(d[p..p + 4].try_into().unwrap())
}
fn le64(d: &[u8], p: usize) -> u64 {
    u64::from_le_bytes(d[p..p + 8].try_into().unwrap())
}

pub fn inspect(path: &Path) -> Result<FilesystemProfile> {
    let mut image = StorageImage::open(path)?;
    let boot = image.read_at(0, 512)?;
    if let Some(geometry) = Geometry::parse(&boot, image.info().size)? {
        return Ok(geometry.profile());
    }
    let superblock = if image.info().size >= 1024 {
        image.read_at(1024, 1024)?
    } else {
        Vec::new()
    };
    let (kind, support_level, note) = if superblock.get(56..58) == Some(&[0x53, 0xef]) {
        (
            FilesystemKind::Ext4,
            "identification_only",
            "ext4 metadata and deleted entries are not parsed",
        )
    } else if superblock.get(0..4) == Some(&[0x10, 0x20, 0xf5, 0xf2]) {
        (
            FilesystemKind::F2fs,
            "identification_only",
            "F2FS metadata and deleted entries are not parsed",
        )
    } else {
        (
            FilesystemKind::Unknown,
            "unsupported",
            "no supported filesystem signature found",
        )
    };
    Ok(FilesystemProfile {
        kind,
        bytes_per_sector: None,
        sectors_per_cluster: None,
        cluster_size: None,
        cluster_count: None,
        root_directory_offset: None,
        support_level: support_level.into(),
        notes: vec![note.into()],
    })
}

struct Geometry {
    kind: FilesystemKind,
    bps: u32,
    spc: u32,
    cluster_size: u64,
    cluster_count: u64,
    data_start: u64,
    fat_start: u64,
    root: u32,
}

impl Geometry {
    fn parse(b: &[u8], image_size: u64) -> Result<Option<Self>> {
        if b.len() < 512 {
            return Err(invalid("image is smaller than one boot sector"));
        }
        let g = if b.get(82..90) == Some(b"FAT32   ") {
            let bps = le16(b, 11) as u32;
            let spc = b[13] as u32;
            let reserved = le16(b, 14) as u64;
            let fats = b[16] as u64;
            let fat_size = le32(b, 36) as u64;
            let total = if le16(b, 19) != 0 {
                le16(b, 19) as u64
            } else {
                le32(b, 32) as u64
            };
            if !(512..=4096).contains(&bps)
                || !bps.is_power_of_two()
                || spc == 0
                || spc > 128
                || !spc.is_power_of_two()
                || reserved == 0
                || !(1..=2).contains(&fats)
                || fat_size == 0
            {
                return Err(invalid("invalid FAT32 geometry"));
            }
            let first_data = reserved + fats * fat_size;
            if total <= first_data || total * bps as u64 > image_size {
                return Err(invalid(
                    "FAT32 volume exceeds image or has no data clusters",
                ));
            }
            let count = (total - first_data) / spc as u64;
            if count == 0 || count > 0x0fff_ffee || (count + 2) * 4 > fat_size * bps as u64 {
                return Err(invalid("FAT32 cluster count exceeds FAT bounds"));
            }
            let flags = le16(b, 40);
            let active = if flags & 0x80 != 0 {
                (flags & 0x0f) as u64
            } else {
                0
            };
            if active >= fats {
                return Err(invalid("invalid active FAT32 table"));
            }
            Self {
                kind: FilesystemKind::Fat32,
                bps,
                spc,
                cluster_size: bps as u64 * spc as u64,
                cluster_count: count,
                data_start: first_data * bps as u64,
                fat_start: (reserved + active * fat_size) * bps as u64,
                root: le32(b, 44),
            }
        } else if b.get(3..11) == Some(b"EXFAT   ") {
            let sector_shift = b[108];
            let cluster_shift = b[109];
            if !(9..=12).contains(&sector_shift) || cluster_shift > 25 - sector_shift {
                return Err(invalid("invalid exFAT geometry shifts"));
            }
            let bps = 1u32 << sector_shift;
            let spc = 1u32 << cluster_shift;
            let fat = le32(b, 80) as u64;
            let fat_size = le32(b, 84) as u64;
            let heap = le32(b, 88) as u64;
            let count = le32(b, 92) as u64;
            let total = le64(b, 72);
            let fats = b[110] as u64;
            let active = (le16(b, 106) & 1) as u64;
            if !(1..=2).contains(&fats)
                || active >= fats
                || fat == 0
                || fat_size == 0
                || count == 0
                || count > 0xffff_fff5
                || heap < fat + fats * fat_size
                || (count + 2) * 4 > fat_size * bps as u64
                || total > image_size / bps as u64
                || heap + count * spc as u64 > total
            {
                return Err(invalid("invalid or out-of-bounds exFAT geometry"));
            }
            Self {
                kind: FilesystemKind::Exfat,
                bps,
                spc,
                cluster_size: bps as u64 * spc as u64,
                cluster_count: count,
                data_start: heap * bps as u64,
                fat_start: (fat + active * fat_size) * bps as u64,
                root: le32(b, 96),
            }
        } else {
            return Ok(None);
        };
        if g.cluster_offset(g.root).is_none() {
            return Err(invalid("root directory cluster is outside the data heap"));
        }
        if g.cluster_size > 16 * 1024 * 1024 {
            return Err(invalid("cluster size exceeds the 16 MiB parser limit"));
        }
        Ok(Some(g))
    }

    fn cluster_offset(&self, cluster: u32) -> Option<u64> {
        (cluster >= 2 && (cluster as u64 - 2) < self.cluster_count)
            .then(|| self.data_start + (cluster as u64 - 2) * self.cluster_size)
    }

    fn profile(&self) -> FilesystemProfile {
        FilesystemProfile { kind: self.kind, bytes_per_sector: Some(self.bps), sectors_per_cluster: Some(self.spc),
            cluster_size: Some(self.cluster_size), cluster_count: Some(self.cluster_count),
            root_directory_offset: self.cluster_offset(self.root), support_level: "deleted_directory_entries".into(),
            notes: vec![
                "Reads directory chains and live subdirectories; paths are volume-relative metadata, not verified recovered files".into(),
                "Deleted directories are listed but their freed/reused contents are not traversed; deleted file extents and allocation ownership are not verified".into(),
                "Corrupt chains retain readable entries marked incomplete_directory_chain; no entries beyond an end marker are inferred".into(),
                "Safety limits: 64 MiB per directory, 256 MiB total directory data, 16384 directories, depth 128, 100000 deleted entries; exceeding a limit reports an error".into(),
                "FAT OEM code pages are not decoded; '?' marks a deleted first character and retained deleted long names remain provisional".into(),
            ] }
    }
}

struct Directory {
    cluster: u32,
    path: String,
    depth: u16,
    length: Option<u64>,
    contiguous: bool,
}
struct DirectoryData {
    bytes: Vec<u8>,
    offsets: Vec<u64>,
    incomplete: bool,
}
impl DirectoryData {
    fn offset(&self, position: usize, g: &Geometry) -> u64 {
        self.offsets[position / g.cluster_size as usize] + position as u64 % g.cluster_size
    }
}

fn read_directory(
    image: &mut StorageImage,
    g: &Geometry,
    dir: &Directory,
    seen_clusters: &mut HashSet<u32>,
    remaining: &mut usize,
) -> Result<DirectoryData> {
    let mut out = DirectoryData {
        bytes: Vec::new(),
        offsets: Vec::new(),
        incomplete: false,
    };
    let mut cluster = dir.cluster;
    let mut consumed = 0u64;
    loop {
        let Some(offset) = g.cluster_offset(cluster) else {
            out.incomplete = true;
            break;
        };
        if !seen_clusters.insert(cluster) {
            out.incomplete = true;
            break;
        }
        let size = g.cluster_size as usize;
        if out.bytes.len() + size > MAX_DIRECTORY_BYTES || *remaining < size {
            return Err(invalid(
                "directory scan safety byte limit reached; results would be incomplete",
            ));
        }
        let bytes = image.read_at(offset, size)?;
        *remaining -= size;
        if bytes.len() != size {
            out.incomplete = true;
            break;
        }
        out.offsets.push(offset);
        // An end marker terminates the whole directory, including later clusters.
        if let Some(end) = bytes.chunks_exact(32).position(|e| e[0] == 0) {
            out.bytes.extend_from_slice(&bytes[..end * 32]);
            break;
        }
        out.bytes.extend_from_slice(&bytes);
        consumed += g.cluster_size;
        if dir.length.is_some_and(|length| consumed >= length) {
            break;
        }
        if dir.contiguous {
            cluster = cluster
                .checked_add(1)
                .ok_or_else(|| invalid("directory cluster overflow"))?;
            continue;
        }
        let entry = image.read_at(g.fat_start + cluster as u64 * 4, 4)?;
        if entry.len() != 4 {
            out.incomplete = true;
            break;
        }
        let raw = le32(&entry, 0);
        let next = if g.kind == FilesystemKind::Fat32 {
            raw & 0x0fff_ffff
        } else {
            raw
        };
        let end = if g.kind == FilesystemKind::Fat32 {
            next >= 0x0fff_fff8
        } else {
            next == 0xffff_ffff
        };
        if end {
            out.incomplete = dir.length.is_some_and(|length| consumed < length);
            break;
        }
        if g.cluster_offset(next).is_none() {
            out.incomplete = true;
            break;
        }
        cluster = next;
    }
    Ok(out)
}

/// Lists metadata only. A first cluster does not establish recoverable file extents.
pub fn deleted(path: &Path) -> Result<Vec<DeletedEntry>> {
    let mut image = StorageImage::open(path)?;
    let boot = image.read_at(0, 512)?;
    let g = Geometry::parse(&boot, image.info().size)?.ok_or_else(|| {
        invalid("deleted-entry parsing supports FAT32 and exFAT volume images only")
    })?;
    let mut queue = VecDeque::from([Directory {
        cluster: g.root,
        path: String::new(),
        depth: 0,
        length: None,
        contiguous: false,
    }]);
    let mut seen_dirs = HashSet::new();
    let mut seen_clusters = HashSet::new();
    let mut remaining = MAX_SCAN_BYTES;
    let mut out = Vec::new();
    while let Some(dir) = queue.pop_front() {
        if !seen_dirs.insert(dir.cluster) {
            continue;
        }
        if seen_dirs.len() > MAX_DIRECTORIES || dir.depth > MAX_DEPTH {
            return Err(invalid(
                "directory count/depth safety limit reached; results would be incomplete",
            ));
        }
        let data = read_directory(&mut image, &g, &dir, &mut seen_clusters, &mut remaining)?;
        match g.kind {
            FilesystemKind::Fat32 => parse_fat32(&data, &g, &dir, &mut out, &mut queue)?,
            FilesystemKind::Exfat => parse_exfat(&data, &g, &dir, &mut out, &mut queue)?,
            _ => unreachable!(),
        }
        if out.len() > MAX_RESULTS || seen_dirs.len() + queue.len() > MAX_DIRECTORIES {
            return Err(invalid(
                "directory/result safety limit reached; results would be incomplete",
            ));
        }
    }
    Ok(out)
}

fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '\\' | ':'))
}
fn full_path(parent: &str, name: &str) -> String {
    format!("{parent}/{name}")
}
fn status(base: &str, data: &DirectoryData) -> String {
    if data.incomplete {
        format!("{base};incomplete_directory_chain")
    } else {
        base.into()
    }
}
fn short_name(e: &[u8]) -> Option<String> {
    let mut stem = e[..8].to_vec();
    if stem[0] == 0xe5 {
        stem[0] = b'?';
    } else if stem[0] == 0x05 {
        stem[0] = 0xe5;
    }
    let mut stem = String::from_utf8_lossy(&stem).trim_end().to_string();
    let mut ext = String::from_utf8_lossy(&e[8..11]).trim_end().to_string();
    if e[12] & 0x08 != 0 {
        stem.make_ascii_lowercase();
    }
    if e[12] & 0x10 != 0 {
        ext.make_ascii_lowercase();
    }
    let name = if ext.is_empty() {
        stem
    } else {
        format!("{stem}.{ext}")
    };
    safe_name(&name).then_some(name)
}
fn short_checksum(name: &[u8]) -> u8 {
    name.iter()
        .fold(0u8, |sum, b| sum.rotate_right(1).wrapping_add(*b))
}
fn long_name(entries: &[[u8; 32]], short: &[u8], deleted: bool) -> Option<String> {
    if entries.is_empty() || entries.len() > 20 {
        return None;
    }
    let checksum = entries[0][13];
    if entries
        .iter()
        .any(|e| e[13] != checksum || e[12] != 0 || le16(e, 26) != 0)
    {
        return None;
    }
    if deleted {
        if entries.iter().any(|e| e[0] != 0xe5) {
            return None;
        }
        let mut original = short[..11].to_vec();
        // The deleted first byte and LFN ordinals are lost, so this remains provisional.
        if !(1..=255u8).filter(|b| *b != 0xe5).any(|first| {
            original[0] = first;
            short_checksum(&original) == checksum
        }) {
            return None;
        }
    } else {
        if entries[0][0] != (entries.len() as u8 | 0x40) || short_checksum(&short[..11]) != checksum
        {
            return None;
        }
        for (i, e) in entries.iter().enumerate().skip(1) {
            if e[0] != (entries.len() - i) as u8 {
                return None;
            }
        }
    }
    let mut units = Vec::new();
    for e in entries.iter().rev() {
        for p in [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30] {
            units.push(le16(e, p));
        }
    }
    let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
    if end > 255
        || units[..end].contains(&0xffff)
        || units[end..].iter().any(|u| *u != 0 && *u != 0xffff)
    {
        return None;
    }
    let name = String::from_utf16(&units[..end]).ok()?;
    safe_name(&name).then_some(name)
}

fn parse_fat32(
    data: &DirectoryData,
    g: &Geometry,
    dir: &Directory,
    out: &mut Vec<DeletedEntry>,
    queue: &mut VecDeque<Directory>,
) -> Result<()> {
    let mut lfn = Vec::new();
    for (i, e) in data.bytes.as_chunks::<32>().0.iter().enumerate() {
        if e[11] == 0x0f {
            if lfn.len() == 20 {
                lfn.clear();
            }
            lfn.push(*e);
            continue;
        }
        let deleted = e[0] == 0xe5;
        let long = long_name(&lfn, e, deleted);
        lfn.clear();
        if e[11] & 0xc8 != 0 {
            continue;
        }
        let Some(name) = long.clone().or_else(|| short_name(e)) else {
            continue;
        };
        let path = full_path(&dir.path, &name);
        let cluster = (((le16(e, 20) as u32) << 16) | le16(e, 26) as u32) & 0x0fff_ffff;
        let is_directory = e[11] & 0x10 != 0;
        if deleted {
            if out.len() >= MAX_RESULTS {
                return Err(invalid(
                    "deleted-entry safety limit reached; results would be incomplete",
                ));
            }
            out.push(DeletedEntry {
                filesystem: g.kind,
                original_name: Some(name),
                original_path: Some(path),
                is_directory,
                original_size: Some(le32(e, 28) as u64),
                directory_entry_offset: data.offset(i * 32, g),
                first_data_offset: g.cluster_offset(cluster),
                extent_information_available: false,
                metadata_status: status(
                    if long.is_some() {
                        "partial_deleted_long_name"
                    } else {
                        "partial_first_character_lost"
                    },
                    data,
                ),
            });
        } else if is_directory && g.cluster_offset(cluster).is_some() {
            if queue.len() >= MAX_DIRECTORIES {
                return Err(invalid(
                    "directory safety limit reached; results would be incomplete",
                ));
            }
            queue.push_back(Directory {
                cluster,
                path,
                depth: dir.depth + 1,
                length: None,
                contiguous: false,
            });
        }
    }
    Ok(())
}

// Microsoft exFAT specification section 6.3.3. Restore InUse bits only for
// checksum comparison of deleted sets; source bytes are never changed.
fn exfat_checksum(set: &[u8], deleted: bool) -> u16 {
    set.iter()
        .enumerate()
        .filter(|(i, _)| *i != 2 && *i != 3)
        .fold(0u16, |sum, (i, b)| {
            let byte = if deleted && i % 32 == 0 {
                *b | 0x80
            } else {
                *b
            };
            sum.rotate_right(1).wrapping_add(byte as u16)
        })
}
fn parse_exfat(
    data: &DirectoryData,
    g: &Geometry,
    dir: &Directory,
    out: &mut Vec<DeletedEntry>,
    queue: &mut VecDeque<Directory>,
) -> Result<()> {
    let mut i = 0;
    while i + 32 <= data.bytes.len() {
        let e = &data.bytes[i..i + 32];
        if e[0] != 0x05 && e[0] != 0x85 {
            i += 32;
            continue;
        }
        let deleted = e[0] == 0x05;
        let count = e[1] as usize;
        let end = i + (count + 1) * 32;
        if count < 2 || end > data.bytes.len() {
            i += 32;
            continue;
        }
        let set = &data.bytes[i..end];
        let stream = &set[32..64];
        let in_use = if deleted { 0 } else { 0x80 };
        let name_len = stream[3] as usize;
        let name_entries = name_len.div_ceil(15);
        if stream[0] != (0x40 | in_use)
            || stream[1] & 1 == 0
            || name_len == 0
            || name_entries + 1 > count
            || exfat_checksum(set, deleted) != le16(e, 2)
        {
            i += 32;
            continue;
        }
        let mut units = Vec::new();
        let mut valid = true;
        for n in set[64..64 + name_entries * 32].chunks_exact(32) {
            if n[0] != (0x41 | in_use) {
                valid = false;
                break;
            }
            for pair in n[2..32].chunks_exact(2) {
                units.push(le16(pair, 0));
            }
        }
        let name = String::from_utf16(&units[..units.len().min(name_len)]).ok();
        let Some(name) = name.filter(|n| valid && units.len() >= name_len && safe_name(n)) else {
            i += 32;
            continue;
        };
        let cluster = le32(stream, 20);
        let size = le64(stream, 24);
        if le64(stream, 8) > size {
            i = end;
            continue;
        }
        let path = full_path(&dir.path, &name);
        let is_directory = le16(e, 4) & 0x10 != 0;
        if deleted {
            if out.len() >= MAX_RESULTS {
                return Err(invalid(
                    "deleted-entry safety limit reached; results would be incomplete",
                ));
            }
            out.push(DeletedEntry {
                filesystem: g.kind,
                original_name: Some(name),
                original_path: Some(path),
                is_directory,
                original_size: Some(size),
                directory_entry_offset: data.offset(i, g),
                first_data_offset: g.cluster_offset(cluster),
                extent_information_available: false,
                metadata_status: status("partial_deleted_entry_set", data),
            });
        } else if is_directory
            && size > 0
            && size % g.cluster_size == 0
            && le64(stream, 8) == size
            && g.cluster_offset(cluster).is_some()
        {
            if queue.len() >= MAX_DIRECTORIES {
                return Err(invalid(
                    "directory safety limit reached; results would be incomplete",
                ));
            }
            queue.push_back(Directory {
                cluster,
                path,
                depth: dir.depth + 1,
                length: Some(size),
                contiguous: stream[1] & 2 != 0,
            });
        }
        i = end;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
