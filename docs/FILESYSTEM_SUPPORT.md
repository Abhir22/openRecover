# Filesystem Support

| Filesystem | Implemented support | Limitations |
|---|---|---|
| FAT32 | Geometry validation, directory FAT chains, live subdirectories, deleted entries and retained long names, original metadata paths, size and first-cluster offset | Deleted short-name first character is lost; retained deleted long names provisional; no allocation verification or deleted file extent reconstruction |
| exFAT | Geometry validation, directory FAT chains/contiguous streams, live subdirectories, checksum-valid deleted entry sets and original metadata paths | No allocation bitmap ownership verification or traversal of deleted directory contents; no deleted file extent reconstruction |
| ext4 | Signature identification only | No inode, extent, directory, or deletion parsing |
| F2FS | Signature identification only | No checkpoint/NAT/SIT/node parsing |

All reads are bounded through `storage-reader`. `filesystem inspect` reports the
support level; `filesystem deleted` fails for identification-only filesystems
instead of implying support.

Synthetic tests cover non-default root clusters, nested directories, chains,
exFAT contiguous directories and entry sets, long names, truncation, invalid
geometry, end markers, and cycles. No real-device filesystem validation is implied.

