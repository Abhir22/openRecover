# Development Roadmap

1. Extend the implemented deterministic lab with filesystem deletion images,
   large-image/peak-memory measurements, fragmentation fixtures, and fuzzing.
2. Continue the implemented JPEG entropy-safe parser with all PNG chunk rules and nested BMFF `moov`/`mdat`,
   fragmented `moof`, HEIF meta/item location/reference boxes.
3. Install FFmpeg and exercise the implemented timeout-bounded FFprobe validation.
4. Extend completed scan persistence to case-derived reports, filesystem profiles,
   extents/fragments, ISO-8601 timestamps, cancellation, and resumable scans.
5. Implement authorized ADB logical media acquisition, AndroidQF execution, and
   complete the implemented PhotoRec adapter's hash/validation comparator.
6. Add E01 through a proven library/tool boundary and read-only removable-media
   imaging.
7. Package and interactively smoke-test the implemented Angular/Electron forensic
   prototype; add cancellation/progress IPC without weakening the allowlist.
8. Add FAT32/exFAT cluster-chain and subdirectory traversal, then evaluate reliable
   ext4/F2FS libraries before advertising metadata recovery.

