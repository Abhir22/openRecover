use super::*;
use std::io::{Seek, SeekFrom, Write};

fn write_at(file: &mut tempfile::NamedTempFile, offset: u64, bytes: &[u8]) {
    file.seek(SeekFrom::Start(offset)).unwrap();
    file.write_all(bytes).unwrap();
}
fn volume(kind: FilesystemKind, root: u32) -> tempfile::NamedTempFile {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.as_file().set_len(64 * 512).unwrap();
    let mut boot = [0u8; 512];
    match kind {
        FilesystemKind::Fat32 => {
            boot[82..90].copy_from_slice(b"FAT32   ");
            boot[11..13].copy_from_slice(&512u16.to_le_bytes());
            boot[13] = 1;
            boot[14..16].copy_from_slice(&1u16.to_le_bytes());
            boot[16] = 1;
            boot[32..36].copy_from_slice(&64u32.to_le_bytes());
            boot[36..40].copy_from_slice(&1u32.to_le_bytes());
            boot[44..48].copy_from_slice(&root.to_le_bytes());
        }
        FilesystemKind::Exfat => {
            boot[3..11].copy_from_slice(b"EXFAT   ");
            boot[72..80].copy_from_slice(&64u64.to_le_bytes());
            boot[80..84].copy_from_slice(&1u32.to_le_bytes());
            boot[84..88].copy_from_slice(&1u32.to_le_bytes());
            boot[88..92].copy_from_slice(&2u32.to_le_bytes());
            boot[92..96].copy_from_slice(&62u32.to_le_bytes());
            boot[96..100].copy_from_slice(&root.to_le_bytes());
            boot[108] = 9;
            boot[110] = 1;
        }
        _ => unreachable!(),
    }
    write_at(&mut file, 0, &boot);
    file
}
fn cluster_offset(cluster: u32) -> u64 {
    cluster as u64 * 512
}
fn fat(file: &mut tempfile::NamedTempFile, cluster: u32, next: u32) {
    write_at(file, 512 + cluster as u64 * 4, &next.to_le_bytes());
}
fn short(name: &[u8; 11], deleted: bool, directory: bool, cluster: u32) -> [u8; 32] {
    let mut entry = [0u8; 32];
    entry[..11].copy_from_slice(name);
    if deleted {
        entry[0] = 0xe5;
    }
    entry[11] = if directory { 0x10 } else { 0x20 };
    entry[20..22].copy_from_slice(&((cluster >> 16) as u16).to_le_bytes());
    entry[26..28].copy_from_slice(&(cluster as u16).to_le_bytes());
    entry[28..32].copy_from_slice(&1234u32.to_le_bytes());
    entry
}
fn fat_padding() -> [u8; 512] {
    let mut bytes = [0u8; 512];
    for entry in bytes.chunks_exact_mut(32) {
        entry[0] = b'L';
        entry[11] = 8;
    }
    bytes
}
fn exfat_padding() -> [u8; 512] {
    let mut bytes = [0u8; 512];
    for entry in bytes.chunks_exact_mut(32) {
        entry[0] = 0x83;
    }
    bytes
}
fn exfat_set(
    name: &str,
    deleted: bool,
    directory: bool,
    cluster: u32,
    size: u64,
    contiguous: bool,
) -> Vec<u8> {
    let units: Vec<_> = name.encode_utf16().collect();
    let name_entries = units.len().div_ceil(15);
    let mut set = vec![0u8; (2 + name_entries) * 32];
    set[0] = 0x85;
    set[1] = (1 + name_entries) as u8;
    set[4] = if directory { 0x10 } else { 0x20 };
    set[32] = 0xc0;
    set[33] = if contiguous { 3 } else { 1 };
    set[35] = units.len() as u8;
    set[40..48].copy_from_slice(&size.to_le_bytes());
    set[52..56].copy_from_slice(&cluster.to_le_bytes());
    set[56..64].copy_from_slice(&size.to_le_bytes());
    for (i, unit) in units.iter().enumerate() {
        let entry = 64 + (i / 15) * 32;
        set[entry] = 0xc1;
        let p = entry + 2 + (i % 15) * 2;
        set[p..p + 2].copy_from_slice(&unit.to_le_bytes());
    }
    let checksum = exfat_checksum(&set, false);
    set[2..4].copy_from_slice(&checksum.to_le_bytes());
    if deleted {
        for entry in set.chunks_exact_mut(32) {
            entry[0] &= 0x7f;
        }
    }
    set
}
fn lfn_entries(name: &str, short: &[u8; 11], deleted: bool) -> Vec<u8> {
    let mut units: Vec<_> = name.encode_utf16().collect();
    units.push(0);
    while units.len() % 13 != 0 {
        units.push(0xffff);
    }
    let mut entries = Vec::new();
    for (i, part) in units.chunks_exact(13).enumerate().rev() {
        let mut e = [0u8; 32];
        e[0] = if deleted {
            0xe5
        } else {
            (i + 1) as u8 | if i + 1 == units.len() / 13 { 0x40 } else { 0 }
        };
        e[11] = 0x0f;
        e[13] = short_checksum(short);
        for (p, unit) in [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30]
            .into_iter()
            .zip(part)
        {
            e[p..p + 2].copy_from_slice(&unit.to_le_bytes());
        }
        entries.extend_from_slice(&e);
    }
    entries
}

#[test]
fn fat32_root_not_two_uses_data_heap_for_offsets() {
    let mut file = volume(FilesystemKind::Fat32, 5);
    write_at(
        &mut file,
        cluster_offset(5),
        &short(b"IMG0001 JPG", true, false, 3),
    );
    let entries = deleted(file.path()).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].original_path.as_deref(), Some("/?MG0001.JPG"));
    assert_eq!(entries[0].first_data_offset, Some(cluster_offset(3)));
    assert_eq!(entries[0].directory_entry_offset, cluster_offset(5));
    assert_eq!(entries[0].original_size, Some(1234));
    assert!(!entries[0].extent_information_available);
    assert!(!entries[0].is_directory);
}

#[test]
fn follows_fat_chain_and_nested_directories_preserving_offsets() {
    let mut file = volume(FilesystemKind::Fat32, 5);
    let mut root = fat_padding();
    root[..32].copy_from_slice(&short(b"PHOTOS     ", false, true, 7));
    write_at(&mut file, cluster_offset(5), &root);
    fat(&mut file, 5, 9);
    write_at(
        &mut file,
        cluster_offset(9),
        &short(b"ROOT    JPG", true, false, 3),
    );
    write_at(
        &mut file,
        cluster_offset(7),
        &short(b"NESTED  JPG", true, false, 4),
    );
    let entries = deleted(file.path()).unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].directory_entry_offset, cluster_offset(9));
    assert_eq!(
        entries[1].original_path.as_deref(),
        Some("/PHOTOS/?ESTED.JPG")
    );
    assert_eq!(entries[1].first_data_offset, Some(cluster_offset(4)));
}

#[test]
fn fat_long_parent_and_deleted_name_are_retained() {
    let mut file = volume(FilesystemKind::Fat32, 2);
    let mut root = lfn_entries("Photos from 2024", b"PHOTOS~1   ", false);
    root.extend_from_slice(&short(b"PHOTOS~1   ", false, true, 5));
    write_at(&mut file, cluster_offset(2), &root);
    let mut child = lfn_entries("Holiday photo.jpg", b"HOLIDA~1JPG", true);
    child.extend_from_slice(&short(b"HOLIDA~1JPG", true, false, 3));
    write_at(&mut file, cluster_offset(5), &child);
    let entries = deleted(file.path()).unwrap();
    assert_eq!(
        entries[0].original_path.as_deref(),
        Some("/Photos from 2024/Holiday photo.jpg")
    );
    assert_eq!(entries[0].metadata_status, "partial_deleted_long_name");
}

#[test]
fn deleted_directory_is_metadata_only_and_never_scanned_as_live_parent() {
    let mut file = volume(FilesystemKind::Fat32, 2);
    write_at(
        &mut file,
        cluster_offset(2),
        &short(b"REMOVED    ", true, true, 5),
    );
    write_at(
        &mut file,
        cluster_offset(5),
        &short(b"STALE   JPG", true, false, 3),
    );
    let entries = deleted(file.path()).unwrap();
    assert_eq!(entries.len(), 1);
    assert!(entries[0].is_directory);
    assert_eq!(entries[0].original_path.as_deref(), Some("/?EMOVED"));
}

#[test]
fn end_marker_prevents_stale_entries_and_following_clusters() {
    let mut file = volume(FilesystemKind::Fat32, 2);
    write_at(
        &mut file,
        cluster_offset(2) + 32,
        &short(b"STALE   JPG", true, false, 4),
    );
    fat(&mut file, 2, 5);
    write_at(
        &mut file,
        cluster_offset(5),
        &short(b"STALE2  JPG", true, false, 4),
    );
    assert!(deleted(file.path()).unwrap().is_empty());
}

#[test]
fn cyclic_and_out_of_bounds_chains_stop_and_mark_metadata_incomplete() {
    for next in [2, 1000, 0, 0x0fff_fff7] {
        let mut file = volume(FilesystemKind::Fat32, 2);
        let mut root = fat_padding();
        root[..32].copy_from_slice(&short(b"IMAGE   JPG", true, false, 1000));
        write_at(&mut file, cluster_offset(2), &root);
        fat(&mut file, 2, next);
        let entries = deleted(file.path()).unwrap();
        assert_eq!(entries.len(), 1);
        assert!(
            entries[0]
                .metadata_status
                .contains("incomplete_directory_chain")
        );
        assert_eq!(entries[0].first_data_offset, None);
    }
}

#[test]
fn directory_cycles_do_not_duplicate_entries() {
    let mut file = volume(FilesystemKind::Fat32, 2);
    let mut root = short(b"LOOP       ", false, true, 2).to_vec();
    root.extend_from_slice(&short(b"IMAGE   JPG", true, false, 3));
    write_at(&mut file, cluster_offset(2), &root);
    assert_eq!(deleted(file.path()).unwrap().len(), 1);
}

#[test]
fn exfat_root_not_two_and_contiguous_nested_directories() {
    let mut file = volume(FilesystemKind::Exfat, 5);
    let mut root = exfat_set("Photos from 2024", false, true, 7, 1024, true);
    root.extend_from_slice(&exfat_set("root.jpg", true, false, 3, 1000, true));
    write_at(&mut file, cluster_offset(5), &root);
    write_at(&mut file, cluster_offset(7), &exfat_padding());
    write_at(
        &mut file,
        cluster_offset(8),
        &exfat_set("holiday.jpg", true, false, 4, 1234, true),
    );
    let entries = deleted(file.path()).unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].first_data_offset, Some(cluster_offset(3)));
    assert_eq!(
        entries[1].original_path.as_deref(),
        Some("/Photos from 2024/holiday.jpg")
    );
    assert_eq!(entries[1].directory_entry_offset, cluster_offset(8));
    assert!(!entries[1].extent_information_available);
}

#[test]
fn exfat_entry_set_spans_noncontiguous_directory_clusters() {
    let mut file = volume(FilesystemKind::Exfat, 5);
    let set = exfat_set("photo.jpg", true, false, 3, 1234, true);
    let mut root = exfat_padding();
    root[480..].copy_from_slice(&set[..32]);
    write_at(&mut file, cluster_offset(5), &root);
    fat(&mut file, 5, 9);
    write_at(&mut file, cluster_offset(9), &set[32..]);
    let entries = deleted(file.path()).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].directory_entry_offset, cluster_offset(5) + 480);
    assert_eq!(entries[0].original_path.as_deref(), Some("/photo.jpg"));
}

#[test]
fn exfat_invalid_checksum_or_truncated_entry_set_is_not_reported() {
    let mut file = volume(FilesystemKind::Exfat, 2);
    let mut set = exfat_set("photo.jpg", true, false, 3, 1234, true);
    set[2] ^= 1;
    write_at(&mut file, cluster_offset(2), &set);
    assert!(deleted(file.path()).unwrap().is_empty());
    set[1] = 255;
    write_at(&mut file, cluster_offset(2), &set);
    assert!(deleted(file.path()).unwrap().is_empty());
}

#[test]
fn geometry_rejects_truncated_volume_bad_root_and_excessive_shift() {
    let file = volume(FilesystemKind::Fat32, 1000);
    assert!(deleted(file.path()).is_err());
    let file = volume(FilesystemKind::Fat32, 2);
    file.as_file().set_len(2048).unwrap();
    assert!(inspect(file.path()).is_err());
    let mut file = volume(FilesystemKind::Exfat, 2);
    write_at(&mut file, 109, &[25]);
    assert!(inspect(file.path()).is_err());
}

#[test]
fn rejects_parent_components_and_separator_names() {
    let mut file = volume(FilesystemKind::Exfat, 2);
    for name in ["..", "a/b.jpg", "a\\b.jpg", "C:bad.jpg"] {
        write_at(
            &mut file,
            cluster_offset(2),
            &exfat_set(name, true, false, 3, 1234, true),
        );
        assert!(deleted(file.path()).unwrap().is_empty());
    }
}

#[test]
fn identifies_ext4_without_claiming_deleted_support() {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.as_file().set_len(4096).unwrap();
    write_at(&mut file, 1080, &[0x53, 0xef]);
    let profile = inspect(file.path()).unwrap();
    assert_eq!(profile.kind, FilesystemKind::Ext4);
    assert_eq!(profile.support_level, "identification_only");
    assert!(deleted(file.path()).is_err());
}

#[test]
fn follows_selected_fat32_table_when_mirroring_is_disabled() {
    let mut file = volume(FilesystemKind::Fat32, 2);
    write_at(&mut file, 16, &[2]);
    write_at(&mut file, 40, &0x81u16.to_le_bytes());
    write_at(&mut file, 3 * 512, &fat_padding());
    fat(&mut file, 2, 1000); // inactive table intentionally corrupt
    write_at(&mut file, 1024 + 2 * 4, &4u32.to_le_bytes());
    write_at(&mut file, 5 * 512, &short(b"IMAGE   JPG", true, false, 6));
    let entries = deleted(file.path()).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].directory_entry_offset, 5 * 512);
    assert_eq!(entries[0].first_data_offset, Some(7 * 512));
}

#[test]
fn exfat_noncontiguous_nested_directory_uses_fat_chain() {
    let mut file = volume(FilesystemKind::Exfat, 5);
    write_at(
        &mut file,
        cluster_offset(5),
        &exfat_set("Photos", false, true, 7, 1024, false),
    );
    write_at(&mut file, cluster_offset(7), &exfat_padding());
    fat(&mut file, 7, 10);
    write_at(
        &mut file,
        cluster_offset(10),
        &exfat_set("image.jpg", true, false, 3, 1234, true),
    );
    let entries = deleted(file.path()).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0].original_path.as_deref(),
        Some("/Photos/image.jpg")
    );
    assert_eq!(entries[0].directory_entry_offset, cluster_offset(10));
}

#[test]
fn exfat_cyclic_directory_retains_only_readable_metadata() {
    let mut file = volume(FilesystemKind::Exfat, 5);
    let mut root = exfat_padding();
    let set = exfat_set("image.jpg", true, false, 3, 1234, true);
    root[..set.len()].copy_from_slice(&set);
    write_at(&mut file, cluster_offset(5), &root);
    fat(&mut file, 5, 5);
    let entries = deleted(file.path()).unwrap();
    assert_eq!(entries.len(), 1);
    assert!(
        entries[0]
            .metadata_status
            .contains("incomplete_directory_chain")
    );
}

#[test]
fn directory_read_budget_reports_error_instead_of_silent_partial_success() {
    let file = volume(FilesystemKind::Fat32, 2);
    let mut image = StorageImage::open(file.path()).unwrap();
    let boot = image.read_at(0, 512).unwrap();
    let geometry = Geometry::parse(&boot, image.info().size).unwrap().unwrap();
    let dir = Directory {
        cluster: 2,
        path: String::new(),
        depth: 0,
        length: None,
        contiguous: false,
    };
    assert!(read_directory(&mut image, &geometry, &dir, &mut HashSet::new(), &mut 0).is_err());
}
