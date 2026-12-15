# Changelog

## 0.1.0 — Unreleased

- Added bounded read-only image inspection and JPEG/PNG/BMFF candidate scanning.
- Added structural validation, SHA-256, provenance, confidence, and synthetic lab.
- Added transactional SQLite cases, acquisitions, images, scans, candidates,
  validation, hashes, snapshots, and activity.
- Added mock-tested authorized ADB shared-media acquisition.
- Added limited FAT32/exFAT deleted-root analysis and ext4/F2FS identification.
- Added Angular 21/Electron desktop prototype with isolated allowlisted IPC.
- Added Windows packaging configuration and release documentation.
- Fixed renderer database-path override and relative-path IPC acceptance.
- Passed 21 Rust tests, documentation tests, Clippy, five IPC tests, TypeScript,
  Angular build, and RustSec audit.

Release remains NO-GO: optimized binary is blocked by Windows protection;
installer, clean-VM, real-device, export/report, and advanced
recovery validation are incomplete.
