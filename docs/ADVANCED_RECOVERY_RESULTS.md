# Advanced Recovery Results

Synthetic results only:

- Complete JPEG: exact SHA-256 recovery, marker/entropy parsing, dimensions.
- Complete PNG: exact SHA-256 recovery, chunks/CRC/IEND/dimensions.
- MP4/HEIF: top-level structural parsing only; excluded from eligible recovery.
- Fragmented media: no verified reconstruction.
- Filesystem metadata: one synthetic FAT32 deleted root entry test passes.
- Malformed inputs: JPEG truncation, invalid BMFF sizes, extended/truncated boxes,
  and PNG CRC corruption are handled without process crashes in current tests.

No decoder, real deletion filesystem, SD card, or Android-device result exists.

